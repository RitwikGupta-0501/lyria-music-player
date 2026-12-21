use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex, Notify};
use uuid::Uuid;

pub const DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS: u64 = 60;
pub const SANDBOX_IDLE_TIMEOUT_SETTING_KEY: &str = "sandbox_idle_timeout_secs";

/// Parses the `sandbox_idle_timeout_secs` setting string into an optional idle duration.
/// `None` (unset) defaults to 60s; `"0"` disables automatic idle hibernation.
pub fn parse_idle_timeout_setting(raw: Option<&str>) -> Option<Duration> {
    match raw.map(str::trim) {
        None | Some("") => Some(Duration::from_secs(DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS)),
        Some(s) => match s.parse::<u64>() {
            Ok(0) => None,
            Ok(secs) => Some(Duration::from_secs(secs)),
            Err(_) => Some(Duration::from_secs(DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS)),
        },
    }
}

#[derive(Serialize)]
struct HelperRequest<'a> {
    req_id: &'a str,
    script: &'a str,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HelperMessage {
    Log {
        kind: String,
        level: Option<String>,
        message: String,
    },
    Response(HelperResponse),
}

#[derive(Debug, Deserialize)]
struct HelperResponse {
    req_id: String,
    result: Option<serde_json::Value>,
    error: Option<String>,
}

type PendingMap = Arc<StdMutex<HashMap<String, oneshot::Sender<Result<HelperResponse, String>>>>>;

#[derive(Clone)]
pub struct SandboxClient {
    inner: Arc<Mutex<Option<Arc<ChildProcessSession>>>>,
    idle_timeout_ms: Arc<AtomicU64>,
    last_activity_ms: Arc<AtomicU64>,
    session_gen: Arc<AtomicU64>,
    cancel_notify: Arc<Notify>,
}

struct ChildProcessSession {
    gen: u64,
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    pending: PendingMap,
}

impl ChildProcessSession {
    async fn terminate(&self, reason: &str) {
        // Close stdin first so the helper exits cleanly via EOF.
        if let Some(stdin) = self.stdin.lock().await.take() {
            drop(stdin);
        }
        if let Ok(mut pending) = self.pending.lock() {
            for (_, tx) in pending.drain() {
                let _ = tx.send(Err(reason.to_string()));
            }
        }
        let child_opt = self.child.lock().await.take();
        if let Some(mut child) = child_opt {
            match tokio::time::timeout(Duration::from_millis(250), child.wait()).await {
                Ok(_) => {}
                Err(_) => {
                    let _ = child.start_kill();
                    let _ = tokio::time::timeout(Duration::from_millis(250), child.wait()).await;
                }
            }
        }
    }

    fn terminate_blocking_best_effort(&self, reason: &str) {
        if let Ok(mut guard) = self.stdin.try_lock() {
            drop(guard.take());
        }
        if let Ok(mut pending) = self.pending.lock() {
            for (_, tx) in pending.drain() {
                let _ = tx.send(Err(reason.to_string()));
            }
        }
        if let Ok(mut guard) = self.child.try_lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.start_kill();
                let _ = child.try_wait();
            }
        }
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn resolve_helper_executable() -> std::path::PathBuf {
    let bin_name = format!("lyria-sandbox-helper{}", std::env::consts::EXE_SUFFIX);
    let mut candidates = Vec::new();
    if let Ok(cur) = std::env::current_exe() {
        if let Some(p) = cur.parent() {
            candidates.push(p.join(&bin_name));
            if let Some(pp) = p.parent() {
                candidates.push(pp.join(&bin_name));
            }
        }
    }
    candidates.push(std::path::PathBuf::from("target/debug").join(&bin_name));
    candidates.push(std::path::PathBuf::from("target/release").join(&bin_name));
    candidates
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from(bin_name))
}

impl Default for SandboxClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SandboxClient {
    pub fn new() -> Self {
        Self::with_idle_timeout(Some(Duration::from_secs(DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS)))
    }

    pub fn with_idle_timeout(idle_timeout: Option<Duration>) -> Self {
        let timeout_ms = idle_timeout.map(|d| d.as_millis().max(1) as u64).unwrap_or(0);
        Self {
            inner: Arc::new(Mutex::new(None)),
            idle_timeout_ms: Arc::new(AtomicU64::new(timeout_ms)),
            last_activity_ms: Arc::new(AtomicU64::new(now_epoch_ms())),
            session_gen: Arc::new(AtomicU64::new(0)),
            cancel_notify: Arc::new(Notify::new()),
        }
    }

    /// Updates the inactivity hibernation timeout dynamically at runtime.
    pub fn set_idle_timeout(&self, idle_timeout: Option<Duration>) {
        let timeout_ms = idle_timeout.map(|d| d.as_millis().max(1) as u64).unwrap_or(0);
        self.idle_timeout_ms.store(timeout_ms, Ordering::Release);
    }

    pub fn idle_timeout(&self) -> Option<Duration> {
        let ms = self.idle_timeout_ms.load(Ordering::Acquire);
        if ms == 0 {
            None
        } else {
            Some(Duration::from_millis(ms))
        }
    }

    pub async fn is_session_active(&self) -> bool {
        self.inner.lock().await.is_some()
    }

    fn spawn_stdout_dispatcher(
        &self,
        session: Arc<ChildProcessSession>,
        stdout: tokio::process::ChildStdout,
    ) {
        let inner = self.inner.clone();
        let session_gen = self.session_gen.clone();
        let last_activity_ms = self.last_activity_ms.clone();

        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            let exit_reason = loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        last_activity_ms.store(now_epoch_ms(), Ordering::Release);
                        match serde_json::from_str::<HelperMessage>(&line) {
                            Ok(HelperMessage::Log { kind, level, message }) if kind == "log" => {
                                crate::logger::sandbox_log(
                                    Some("JS Sandbox".to_string()),
                                    level,
                                    message,
                                );
                            }
                            Ok(HelperMessage::Log { .. }) => {}
                            Ok(HelperMessage::Response(resp)) => {
                                if resp.req_id.is_empty() {
                                    tracing::warn!(
                                        "Sandbox helper returned unattributed response: {:?}",
                                        resp.error
                                    );
                                    continue;
                                }
                                let waiter = session
                                    .pending
                                    .lock()
                                    .ok()
                                    .and_then(|mut map| map.remove(&resp.req_id));
                                if let Some(tx) = waiter {
                                    let _ = tx.send(Ok(resp));
                                } else {
                                    tracing::debug!(
                                        "Dropping stale/unmatched sandbox response for req_id={}",
                                        resp.req_id
                                    );
                                }
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "Failed to deserialize sandbox helper message: {} (line={})",
                                    e,
                                    line
                                );
                            }
                        }
                    }
                    Ok(None) => break "Sandbox helper closed stdout unexpectedly".to_string(),
                    Err(e) => break format!("Failed to read response line from sandbox helper: {e}"),
                }
            };

            // Only evict if this dispatcher still owns the active session generation.
            let evicted = {
                let mut guard = inner.lock().await;
                if guard.as_ref().is_some_and(|s| s.gen == session.gen) {
                    session_gen.fetch_add(1, Ordering::AcqRel);
                    guard.take()
                } else {
                    None
                }
            };
            if let Some(s) = evicted {
                s.terminate(&exit_reason).await;
            } else {
                session.terminate(&exit_reason).await;
            }
        });
    }

    fn spawn_idle_watchdog(&self, expected_gen: u64) {
        let inner = self.inner.clone();
        let idle_timeout_ms = self.idle_timeout_ms.clone();
        let last_activity_ms = self.last_activity_ms.clone();
        let session_gen = self.session_gen.clone();

        tokio::spawn(async move {
            loop {
                let timeout_ms = idle_timeout_ms.load(Ordering::Acquire);
                let sleep_ms = if timeout_ms == 0 {
                    5_000
                } else {
                    let last = last_activity_ms.load(Ordering::Acquire);
                    let elapsed = now_epoch_ms().saturating_sub(last);
                    if elapsed >= timeout_ms {
                        if session_gen.load(Ordering::Acquire) != expected_gen {
                            return;
                        }
                        let evicted = {
                            let mut guard = inner.lock().await;
                            let has_pending = guard
                                .as_ref()
                                .and_then(|s| s.pending.lock().ok().map(|m| !m.is_empty()))
                                .unwrap_or(false);
                            if !has_pending
                                && session_gen.load(Ordering::Acquire) == expected_gen
                                && now_epoch_ms()
                                    .saturating_sub(last_activity_ms.load(Ordering::Acquire))
                                    >= idle_timeout_ms.load(Ordering::Acquire)
                                && idle_timeout_ms.load(Ordering::Acquire) > 0
                            {
                                session_gen.fetch_add(1, Ordering::AcqRel);
                                guard.take()
                            } else {
                                None
                            }
                        };
                        if let Some(session) = evicted {
                            tracing::debug!(
                                "Hibernating idle lyria-sandbox-helper (gen={}, idle_ms={})",
                                expected_gen,
                                timeout_ms
                            );
                            session.terminate("Sandbox helper hibernated due to inactivity").await;
                            return;
                        }
                        timeout_ms
                    } else {
                        (timeout_ms - elapsed).max(50)
                    }
                };

                tokio::time::sleep(Duration::from_millis(sleep_ms.min(5_000))).await;
                if session_gen.load(Ordering::Acquire) != expected_gen {
                    return;
                }
            }
        });
    }

    async fn get_or_spawn_session(&self) -> Result<Arc<ChildProcessSession>, String> {
        let mut guard = self.inner.lock().await;
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }

        let helper_exe = resolve_helper_executable();
        let mut cmd = Command::new(&helper_exe);
        cmd.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit());
        #[cfg(target_os = "windows")]
        {
            // CREATE_NO_WINDOW prevents Windows from allocating a console window for the helper.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn sandbox helper {:?}: {}", helper_exe, e))?;

        let stdin = child.stdin.take().ok_or("Failed to capture child stdin")?;
        let stdout = child.stdout.take().ok_or("Failed to capture child stdout")?;

        let gen = self.session_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let session = Arc::new(ChildProcessSession {
            gen,
            child: Mutex::new(Some(child)),
            stdin: Mutex::new(Some(stdin)),
            pending: Arc::new(StdMutex::new(HashMap::new())),
        });

        *guard = Some(session.clone());
        self.last_activity_ms.store(now_epoch_ms(), Ordering::Release);
        drop(guard);

        self.spawn_stdout_dispatcher(session.clone(), stdout);
        self.spawn_idle_watchdog(gen);
        Ok(session)
    }

    async fn evict_session(&self, target_gen: u64, reason: &str) {
        let evicted = {
            let mut guard = self.inner.lock().await;
            if guard.as_ref().is_some_and(|s| s.gen == target_gen) {
                self.session_gen.fetch_add(1, Ordering::AcqRel);
                guard.take()
            } else {
                None
            }
        };
        if let Some(session) = evicted {
            session.terminate(reason).await;
        }
    }

    pub async fn execute_javascript(&self, script: &str) -> Result<serde_json::Value, String> {
        let session = self.get_or_spawn_session().await?;
        self.last_activity_ms.store(now_epoch_ms(), Ordering::Release);

        let req_id = Uuid::new_v4().to_string();
        let payload = HelperRequest {
            req_id: &req_id,
            script,
        };
        let mut json_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        json_bytes.push(b'\n');

        let (tx, rx) = oneshot::channel();
        {
            let mut pending = session
                .pending
                .lock()
                .map_err(|_| "Sandbox pending map poisoned".to_string())?;
            pending.insert(req_id.clone(), tx);
        }

        // Hold `stdin` lock only for the write/flush syscall, never across the 15s wait.
        let write_res: Result<(), String> = {
            let mut stdin_guard = session.stdin.lock().await;
            match stdin_guard.as_mut() {
                Some(stdin) => {
                    if let Err(e) = stdin.write_all(&json_bytes).await {
                        Err(format!("Failed to write request to sandbox helper: {e}"))
                    } else if let Err(e) = stdin.flush().await {
                        Err(format!("Failed to flush request to sandbox helper: {e}"))
                    } else {
                        Ok(())
                    }
                }
                None => Err("Sandbox helper stdin already closed".to_string()),
            }
        };

        if let Err(err) = write_res {
            if let Ok(mut pending) = session.pending.lock() {
                pending.remove(&req_id);
            }
            self.evict_session(session.gen, &err).await;
            return Err(err);
        }

        let wait_res = tokio::select! {
            biased;
            _ = self.cancel_notify.notified() => {
                Err("Sandbox helper execution cancelled for shutdown".to_string())
            }
            res = tokio::time::timeout(Duration::from_secs(15), rx) => {
                match res {
                    Ok(Ok(Ok(resp))) => Ok(resp),
                    Ok(Ok(Err(err))) => Err(err),
                    Ok(Err(_)) => Err("Sandbox helper closed stdout unexpectedly".to_string()),
                    Err(_) => Err("Sandbox helper execution timeout after 15s".to_string()),
                }
            }
        };

        self.last_activity_ms.store(now_epoch_ms(), Ordering::Release);

        let resp = match wait_res {
            Ok(resp) => resp,
            Err(err) => {
                if let Ok(mut pending) = session.pending.lock() {
                    pending.remove(&req_id);
                }
                self.evict_session(session.gen, &err).await;
                return Err(err);
            }
        };

        // Defense-in-depth validation: dispatcher matches req_id, verify explicitly here too.
        if resp.req_id != req_id {
            return Err(format!(
                "Sandbox response req_id mismatch: expected {}, got {}",
                req_id, resp.req_id
            ));
        }

        if let Some(err) = resp.error {
            Err(err)
        } else {
            Ok(resp.result.unwrap_or(serde_json::Value::Null))
        }
    }

    pub async fn shutdown(&self) {
        self.cancel_notify.notify_waiters();
        let session = {
            let mut guard = self.inner.lock().await;
            self.session_gen.fetch_add(1, Ordering::AcqRel);
            guard.take()
        };
        if let Some(s) = session {
            s.terminate("Sandbox helper shut down").await;
        }
    }

    /// Terminates any active helper session from synchronous contexts (e.g., `AppState::shutdown`)
    /// without panicking inside an entered Tokio runtime guard.
    pub fn shutdown_blocking(&self) {
        self.cancel_notify.notify_waiters();
        if let Ok(mut guard) = self.inner.try_lock() {
            self.session_gen.fetch_add(1, Ordering::AcqRel);
            if let Some(session) = guard.take() {
                session.terminate_blocking_best_effort("Sandbox helper shut down");
            }
            return;
        }

        let client = self.clone();
        let _ = std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(client.shutdown());
            }
        })
        .join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_idle_timeout_setting() {
        assert_eq!(
            parse_idle_timeout_setting(None),
            Some(Duration::from_secs(DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS))
        );
        assert_eq!(parse_idle_timeout_setting(Some("0")), None);
        assert_eq!(
            parse_idle_timeout_setting(Some("30")),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            parse_idle_timeout_setting(Some("invalid")),
            Some(Duration::from_secs(DEFAULT_SANDBOX_IDLE_TIMEOUT_SECS))
        );
    }

    #[tokio::test]
    async fn test_sandbox_client_roundtrip() {
        let client = SandboxClient::new();
        let res = client.execute_javascript("return 21 * 2;").await;
        assert_eq!(res.unwrap(), serde_json::json!(42));

        let res_str = client.execute_javascript("return 'echo-player-sandbox';").await;
        assert_eq!(res_str.unwrap(), serde_json::json!("echo-player-sandbox"));
        client.shutdown().await;
    }

    #[tokio::test]
    async fn test_sandbox_eval_expressions_and_csp_and_logs() {
        let client = SandboxClient::new();

        // Expression without explicit `return` must evaluate properly (#96)
        let expr = client.execute_javascript("21 * 2").await.unwrap();
        assert_eq!(expr, serde_json::json!(42));

        // Async IIFE expression without explicit `return`
        let async_expr = client
            .execute_javascript("(async () => 'eval-async-ok')()")
            .await
            .unwrap();
        assert_eq!(async_expr, serde_json::json!("eval-async-ok"));

        // Global state persistence across sequential calls (botguard/cipher invariant)
        client
            .execute_javascript("window.__test_state = 123; 'ok';")
            .await
            .unwrap();
        let persisted = client
            .execute_javascript("window.__test_state === 123")
            .await
            .unwrap();
        assert_eq!(persisted, serde_json::json!(true));

        // Strict CSP must block external fetch requests (#96)
        let csp_res = client
            .execute_javascript(
                "(async () => { try { await fetch('https://example.com'); return 'ALLOWED'; } catch (e) { return 'BLOCKED'; } })()",
            )
            .await
            .unwrap();
        assert_eq!(csp_res, serde_json::json!("BLOCKED"));

        // Console log forwarding into crate::logger (#96)
        let marker = format!("sandbox_log_probe_{}", Uuid::new_v4());
        client
            .execute_javascript(&format!("console.warn('{marker}'); 'logged';"))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let logs = crate::logger::get_debug_logs();
        assert!(
            logs.iter()
                .any(|e| e.category == "JS Sandbox" && e.message.contains(&marker)),
            "expected console.warn output to reach JS Sandbox debug logs"
        );

        client.shutdown().await;
    }

    #[tokio::test]
    async fn test_sandbox_client_concurrent_req_id_multiplexing() {
        let client = SandboxClient::new();
        let (r1, r2, r3) = tokio::join!(
            client.execute_javascript("10 + 1"),
            client.execute_javascript("(async () => { await new Promise(r => setTimeout(r, 40)); return 20 + 2; })()"),
            client.execute_javascript("'fast-third'"),
        );
        assert_eq!(r1.unwrap(), serde_json::json!(11));
        assert_eq!(r2.unwrap(), serde_json::json!(22));
        assert_eq!(r3.unwrap(), serde_json::json!("fast-third"));
        client.shutdown().await;
    }

    #[tokio::test]
    async fn test_sandbox_client_idle_hibernation_and_respawn() {
        let client = SandboxClient::with_idle_timeout(Some(Duration::from_millis(250)));
        let first = client.execute_javascript("return 10 + 5;").await.unwrap();
        assert_eq!(first, serde_json::json!(15));
        assert!(client.is_session_active().await);

        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(
            !client.is_session_active().await,
            "idle watchdog should hibernate helper after inactivity timeout"
        );

        let second = client.execute_javascript("return 'respawned';").await.unwrap();
        assert_eq!(second, serde_json::json!("respawned"));
        assert!(client.is_session_active().await);
        client.shutdown().await;
    }

    #[tokio::test]
    async fn test_sandbox_client_shutdown() {
        let client = SandboxClient::new();
        let res = client.execute_javascript("return true;").await.unwrap();
        assert_eq!(res, serde_json::json!(true));
        assert!(client.is_session_active().await);

        client.shutdown().await;
        assert!(!client.is_session_active().await);
    }
}
