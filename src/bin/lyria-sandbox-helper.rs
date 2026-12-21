#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::io::{self, BufRead, Write};
use serde::{Deserialize, Serialize};
use wry::WebViewBuilder;

#[cfg(target_os = "linux")]
use std::time::Duration;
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

fn write_response_line(resp: &SandboxResponse) {
    let mut stdout = io::stdout().lock();
    let _ = writeln!(stdout, "{}", serde_json::to_string(resp).unwrap_or_default());
    let _ = stdout.flush();
}

const SANDBOX_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>Lyria Sandbox VM</title>
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-eval' 'unsafe-inline' blob:; worker-src blob:; connect-src 'none';">
    <script>
        (function() {
            function forwardLog(level, args) {
                try {
                    var message = Array.from(args).map(function(a) {
                        if (typeof a === 'object' && a !== null) {
                            try { return JSON.stringify(a); } catch (_) { return String(a); }
                        }
                        return String(a);
                    }).join(' ');
                    if (window.ipc && typeof window.ipc.postMessage === 'function') {
                        window.ipc.postMessage(JSON.stringify({
                            kind: 'log',
                            level: level.toUpperCase(),
                            message: message
                        }));
                    }
                } catch (_) {}
            }

            var _origLog = console.log;
            var _origWarn = console.warn;
            var _origErr = console.error;
            console.log = function() { _origLog.apply(console, arguments); forwardLog('info', arguments); };
            console.warn = function() { _origWarn.apply(console, arguments); forwardLog('warn', arguments); };
            console.error = function() { _origErr.apply(console, arguments); forwardLog('error', arguments); };

            window.onerror = function(msg, url, line) {
                forwardLog('error', ['Uncaught JS Error: ' + msg + ' at ' + url + ':' + line]);
            };

            document.addEventListener('securitypolicyviolation', function(e) {
                forwardLog('warn', ['CSP Violation: ' + e.violatedDirective + ' on ' + e.blockedURI]);
            });
        })();
    </script>
</head>
<body></body>
</html>"#;

fn configure_base_webview<'a>(builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
    let builder = builder
        .with_visible(false)
        .with_html(SANDBOX_HTML)
        .with_ipc_handler(|req| {
            let msg = req.into_body();
            let mut stdout = io::stdout().lock();
            let _ = writeln!(stdout, "{msg}");
            let _ = stdout.flush();
        });

    #[cfg(not(debug_assertions))]
    let builder = builder.with_devtools(false);

    builder
}

#[cfg(target_os = "linux")]
fn build_base_webview() -> WebViewBuilder<'static> {
    configure_base_webview(WebViewBuilder::new())
}

fn spawn_stdin_reader<FReq, FEof>(on_request: FReq, on_eof: FEof)
where
    FReq: Fn(SandboxRequest) -> bool + Send + 'static,
    FEof: FnOnce() + Send + 'static,
{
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
                            if !on_request(req) {
                                break;
                            }
                        }
                        Err(e) => {
                            write_response_line(&SandboxResponse {
                                req_id: String::new(),
                                result: None,
                                error: Some(format!("Invalid request JSON: {e}")),
                            });
                        }
                    }
                }
                Err(_) => break,
            }
        }
        on_eof();
    });
}

fn execute_script_in_webview(webview: &wry::WebView, req_id: String, script: String) {
    let req_id_json = serde_json::to_string(&req_id).unwrap_or_default();
    let script_json = serde_json::to_string(&script).unwrap_or_default();
    let wrapped_js = format!(
        r#"
        (async () => {{
            try {{
                const src = {script_json};
                let raw;
                try {{
                    raw = (0, eval)(src);
                }} catch (evalErr) {{
                    // Preserve compatibility for callers passing statements with top-level `return`
                    if (evalErr instanceof SyntaxError && /\breturn\b/.test(src)) {{
                        const fn = new Function(src);
                        raw = fn();
                    }} else {{
                        throw evalErr;
                    }}
                }}
                const res = (raw && typeof raw.then === 'function') ? await raw : raw;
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
        write_response_line(&SandboxResponse {
            req_id,
            result: None,
            error: Some(format!("Failed to evaluate script in webview: {e}")),
        });
    }
}

#[cfg(target_os = "linux")]
fn run_linux() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let webview = build_base_webview().build_gtk(&window)?;

    let (tx, rx) = std::sync::mpsc::channel::<Option<SandboxRequest>>();
    let tx_eof = tx.clone();
    spawn_stdin_reader(
        move |req| tx.send(Some(req)).is_ok(),
        move || {
            let _ = tx_eof.send(None);
        },
    );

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

#[cfg(not(target_os = "linux"))]
fn run_winit() -> Result<(), Box<dyn std::error::Error>> {
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
    use winit::window::{Window, WindowId};

    #[derive(Debug)]
    enum HelperEvent {
        Execute(SandboxRequest),
        Shutdown,
    }

    struct SandboxWinitApp {
        proxy: EventLoopProxy<HelperEvent>,
        web_context: Option<wry::WebContext>,
        profile_dir: std::path::PathBuf,
        webview: Option<wry::WebView>,
        window: Option<Window>,
        stdin_started: bool,
    }

    impl Drop for SandboxWinitApp {
        fn drop(&mut self) {
            // Destroy webview before its host window, then release WebContext and temp profile.
            self.webview.take();
            self.window.take();
            self.web_context.take();
            let _ = std::fs::remove_dir_all(&self.profile_dir);
        }
    }

    impl ApplicationHandler<HelperEvent> for SandboxWinitApp {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.window.is_none() {
                let attrs = Window::default_attributes()
                    .with_title("lyria-sandbox-helper")
                    .with_visible(false)
                    .with_decorations(false);

                #[cfg(target_os = "windows")]
                let attrs = {
                    use winit::platform::windows::WindowAttributesExtWindows;
                    attrs.with_skip_taskbar(true)
                };

                match event_loop.create_window(attrs) {
                    Ok(window) => {
                        let webview_res = {
                            let ctx = self.web_context.get_or_insert_with(|| {
                                let _ = std::fs::create_dir_all(&self.profile_dir);
                                wry::WebContext::new(Some(self.profile_dir.clone()))
                            });
                            configure_base_webview(WebViewBuilder::with_web_context(ctx))
                                .build(&window)
                        };
                        match webview_res {
                            Ok(webview) => {
                                self.window = Some(window);
                                self.webview = Some(webview);
                            }
                            Err(e) => {
                                eprintln!("Failed to create sandbox webview: {e}");
                                write_response_line(&SandboxResponse {
                                    req_id: String::new(),
                                    result: None,
                                    error: Some(format!("Failed to create sandbox webview: {e}")),
                                });
                                event_loop.exit();
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Failed to create hidden sandbox window: {e}");
                        write_response_line(&SandboxResponse {
                            req_id: String::new(),
                            result: None,
                            error: Some(format!("Failed to create hidden sandbox window: {e}")),
                        });
                        event_loop.exit();
                        return;
                    }
                }
            }

            if !self.stdin_started {
                self.stdin_started = true;
                let proxy_req = self.proxy.clone();
                let proxy_eof = self.proxy.clone();
                spawn_stdin_reader(
                    move |req| proxy_req.send_event(HelperEvent::Execute(req)).is_ok(),
                    move || {
                        let _ = proxy_eof.send_event(HelperEvent::Shutdown);
                    },
                );
            }
        }

        fn user_event(&mut self, event_loop: &ActiveEventLoop, event: HelperEvent) {
            match event {
                HelperEvent::Execute(req) => {
                    if let Some(ref webview) = self.webview {
                        execute_script_in_webview(webview, req.req_id, req.script);
                    }
                }
                HelperEvent::Shutdown => {
                    self.webview.take();
                    self.window.take();
                    event_loop.exit();
                }
            }
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            _window_id: WindowId,
            event: WindowEvent,
        ) {
            if matches!(event, WindowEvent::CloseRequested) {
                self.webview.take();
                self.window.take();
                event_loop.exit();
            }
        }
    }

    let mut builder = EventLoop::<HelperEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }

    let event_loop = builder.build()?;
    let proxy = event_loop.create_proxy();
    let profile_dir =
        std::env::temp_dir().join(format!("lyria-sandbox-helper-{}", std::process::id()));
    let mut app = SandboxWinitApp {
        proxy,
        web_context: None,
        profile_dir,
        webview: None,
        window: None,
        stdin_started: false,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    {
        run_linux()?;
    }
    #[cfg(not(target_os = "linux"))]
    {
        run_winit()?;
    }
    Ok(())
}
