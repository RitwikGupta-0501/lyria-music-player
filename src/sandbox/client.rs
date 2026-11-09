use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize)]
struct HelperRequest<'a> {
    req_id: &'a str,
    script: &'a str,
}

#[derive(Deserialize)]
struct HelperResponse {
    #[allow(dead_code)]
    req_id: String,
    result: Option<serde_json::Value>,
    error: Option<String>,
}

#[derive(Clone)]
pub struct SandboxClient {
    inner: Arc<Mutex<Option<ChildProcessSession>>>,
}

struct ChildProcessSession {
    _child: Child,
    stdin: ChildStdin,
    reader: tokio::io::Lines<BufReader<ChildStdout>>,
}

impl Default for SandboxClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SandboxClient {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }

    async fn get_or_spawn_session(&self) -> Result<tokio::sync::MutexGuard<'_, Option<ChildProcessSession>>, String> {
        let mut guard = self.inner.lock().await;
        if guard.is_none() {
            // Find lyria-sandbox-helper binary (next to current exe, in target/debug, or in PATH)
            let mut candidates = Vec::new();
            if let Ok(cur) = std::env::current_exe() {
                if let Some(p) = cur.parent() {
                    candidates.push(p.join("lyria-sandbox-helper"));
                    if let Some(pp) = p.parent() {
                        candidates.push(pp.join("lyria-sandbox-helper"));
                    }
                }
            }
            candidates.push(std::path::PathBuf::from("target/debug/lyria-sandbox-helper"));
            candidates.push(std::path::PathBuf::from("target/release/lyria-sandbox-helper"));
            let helper_exe = candidates.into_iter().find(|p| p.exists()).unwrap_or_else(|| std::path::PathBuf::from("lyria-sandbox-helper"));

            let mut child = Command::new(&helper_exe)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::inherit())
                .spawn()
                .map_err(|e| format!("Failed to spawn sandbox helper {:?}: {}", helper_exe, e))?;

            let stdin = child.stdin.take().ok_or("Failed to capture child stdin")?;
            let stdout = child.stdout.take().ok_or("Failed to capture child stdout")?;
            let reader = BufReader::new(stdout).lines();

            *guard = Some(ChildProcessSession {
                _child: child,
                stdin,
                reader,
            });
        }
        Ok(guard)
    }

    pub async fn execute_javascript(&self, script: &str) -> Result<serde_json::Value, String> {
        let mut session_guard = self.get_or_spawn_session().await?;
        let session = session_guard.as_mut().ok_or("No session available")?;

        let req_id = Uuid::new_v4().to_string();
        let payload = HelperRequest {
            req_id: &req_id,
            script,
        };
        let mut json_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        json_bytes.push(b'\n');

        session.stdin.write_all(&json_bytes).await.map_err(|e| e.to_string())?;
        session.stdin.flush().await.map_err(|e| e.to_string())?;

        let line = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            session.reader.next_line(),
        )
        .await
        .map_err(|_| "Sandbox helper execution timeout after 15s".to_string())?
        .map_err(|e| format!("Failed to read response line from sandbox helper: {}", e))?
        .ok_or("Sandbox helper closed stdout unexpectedly")?;

        let resp: HelperResponse = serde_json::from_str(&line)
            .map_err(|e| format!("Failed to deserialize sandbox helper response: {}", e))?;

        if let Some(err) = resp.error {
            Err(err)
        } else {
            Ok(resp.result.unwrap_or(serde_json::Value::Null))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_sandbox_client_roundtrip() {
        let client = SandboxClient::new();
        let res = client.execute_javascript("return 21 * 2;").await;
        assert_eq!(res.unwrap(), serde_json::json!(42));

        let res_str = client.execute_javascript("return 'echo-player-sandbox';").await;
        assert_eq!(res_str.unwrap(), serde_json::json!("echo-player-sandbox"));
    }
}
