use std::io::{self, BufRead, Write};
use std::time::Duration;
use serde::{Deserialize, Serialize};
use wry::WebViewBuilder;

#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

#[derive(Debug, Deserialize)]
struct SandboxRequest {
    req_id: String,
    script: String,
}

#[derive(Debug, Serialize)]
struct SandboxResponse {
    req_id: String,
    result: Option<serde_json::Value>,
    error: Option<String>,
}

fn execute_script_in_webview(webview: &wry::WebView, req_id: String, script: String) {
    let req_id_json = serde_json::to_string(&req_id).unwrap_or_default();
    let script_json = serde_json::to_string(&script).unwrap_or_default();
    let wrapped_js = format!(
        r#"
        (async () => {{
            try {{
                const fn = new Function({script_json});
                const res = await fn();
                window.ipc.postMessage(JSON.stringify({{
                    req_id: {req_id_json},
                    result: res !== undefined ? res : null,
                    error: null
                }}));
            }} catch (err) {{
                window.ipc.postMessage(JSON.stringify({{
                    req_id: {req_id_json},
                    result: null,
                    error: String(err && err.message ? err.message : err)
                }}));
            }}
        }})();
        "#
    );

    if let Err(e) = webview.evaluate_script(&wrapped_js) {
        let err_resp = SandboxResponse {
            req_id,
            result: None,
            error: Some(format!("Failed to evaluate script in webview: {e}")),
        };
        let mut stdout = io::stdout().lock();
        let _ = writeln!(stdout, "{}", serde_json::to_string(&err_resp).unwrap_or_default());
        let _ = stdout.flush();
    }
}

#[cfg(target_os = "linux")]
fn run_linux() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);

    let builder = WebViewBuilder::new()
        .with_html("<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body></body></html>")
        .with_ipc_handler(|req| {
            let msg = req.into_body();
            let mut stdout = io::stdout().lock();
            let _ = writeln!(stdout, "{msg}");
            let _ = stdout.flush();
        });

    let webview = builder.build_gtk(&window)?;

    let (tx, rx) = std::sync::mpsc::channel::<Option<SandboxRequest>>();

    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(line_str) => {
                    let trimmed = line_str.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<SandboxRequest>(trimmed) {
                        Ok(req) => {
                            if tx.send(Some(req)).is_err() {
                                break;
                            }
                        }
                        Err(e) => {
                            let err_resp = SandboxResponse {
                                req_id: "".to_string(),
                                result: None,
                                error: Some(format!("Invalid request JSON: {e}")),
                            };
                            let mut stdout = io::stdout().lock();
                            let _ = writeln!(stdout, "{}", serde_json::to_string(&err_resp).unwrap_or_default());
                            let _ = stdout.flush();
                        }
                    }
                }
                Err(_) => break, // EOF or parent closed pipe
            }
        }
        let _ = tx.send(None);
    });

    glib::timeout_add_local(Duration::from_millis(5), move || {
        while let Ok(msg_opt) = rx.try_recv() {
            match msg_opt {
                Some(req) => {
                    execute_script_in_webview(&webview, req.req_id, req.script);
                }
                None => {
                    gtk::main_quit();
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });

    gtk::main();
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    {
        run_linux()?;
    }
    Ok(())
}
