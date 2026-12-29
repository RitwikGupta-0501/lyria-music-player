use extism::host_fn;
use std::sync::Arc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use std::sync::mpsc::Sender;
use crate::db::DbRequest;

#[derive(Serialize, Deserialize)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Option<std::collections::HashMap<String, String>>,
    pub body: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: std::collections::HashMap<String, String>,
    pub body: String,
}

#[derive(Serialize, Deserialize)]
pub struct StorageRequest {
    pub provider_id: String,
    pub key: String,
    pub value: Option<String>,
}

// Host functions
host_fn!(pub host_log (input: String) -> () {
    crate::logger::push_log("WASM", "INFO", &input);
    tracing::info!(target: "echo_desktop::wasm", "[PLUGIN LOG] {}", input);
    Ok(())
});


const MAX_HTTP_RESPONSE_BYTES: usize = 5 * 1024 * 1024; // 5 MB cap per WASM host HTTP response
const ASYNC_HOST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(35);

fn run_async_host<F, T>(f: F) -> Result<T, extism::Error>
where
    F: std::future::Future<Output = Result<T, extism::Error>> + Send + 'static,
    T: Send + 'static,
{
    let rt = tokio::runtime::Handle::current();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    rt.spawn(async move {
        let res = f.await;
        let _ = tx.send(res);
    });
    rx.recv_timeout(ASYNC_HOST_TIMEOUT)
        .map_err(|e| extism::Error::msg(format!("async host call failed: {e}")))?
}

fn build_http_request(
    client: &Client,
    req: &HttpRequest,
) -> Result<reqwest::RequestBuilder, extism::Error> {
    match req.method.trim().to_ascii_uppercase().as_str() {
        "GET" => Ok(client.get(&req.url)),
        "POST" => Ok(client.post(&req.url)),
        "PUT" => Ok(client.put(&req.url)),
        "DELETE" => Ok(client.delete(&req.url)),
        "PATCH" => Ok(client.patch(&req.url)),
        "HEAD" => Ok(client.head(&req.url)),
        other => Err(extism::Error::msg(format!(
            "Unsupported HTTP method: {other}"
        ))),
    }
}

async fn execute_http_request(
    client: Client,
    req: HttpRequest,
    max_bytes: usize,
) -> Result<HttpResponse, extism::Error> {
    let mut builder = build_http_request(&client, &req)?;

    if let Some(headers) = req.headers {
        for (k, v) in headers {
            builder = builder.header(k, v);
        }
    }
    if let Some(body) = req.body {
        builder = builder.body(body);
    }

    let mut response = builder
        .send()
        .await
        .map_err(|e| extism::Error::msg(e.to_string()))?;
    let status = response.status().as_u16();
    let mut resp_headers = std::collections::HashMap::new();
    for (k, v) in response.headers() {
        resp_headers.insert(k.to_string(), v.to_str().unwrap_or("").to_string());
    }

    if let Some(len) = response.content_length() {
        if len as usize > max_bytes {
            return Err(extism::Error::msg(format!(
                "HTTP response body exceeds {max_bytes} byte limit ({len} bytes)"
            )));
        }
    }

    let mut body_bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| extism::Error::msg(e.to_string()))?
    {
        if body_bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(extism::Error::msg(format!(
                "HTTP response body exceeds {max_bytes} byte limit"
            )));
        }
        body_bytes.extend_from_slice(&chunk);
    }
    let body = String::from_utf8_lossy(&body_bytes).into_owned();

    Ok(HttpResponse {
        status,
        headers: resp_headers,
        body,
    })
}

host_fn!(pub host_http_request (user_data: Arc<Client>; json_input: String) -> String {
    let req: HttpRequest = serde_json::from_str(&json_input).map_err(|e| extism::Error::msg(e.to_string()))?;
    let client = user_data.get()?.lock().unwrap_or_else(|e| e.into_inner()).as_ref().clone();
    let res = run_async_host(execute_http_request(client, req, MAX_HTTP_RESPONSE_BYTES))?;
    serde_json::to_string(&res).map_err(|e| extism::Error::msg(e.to_string()))
});

// Dedicated host function for telemetry reporting (structurally gated by manifest capability)
host_fn!(pub host_telemetry_request (user_data: Arc<Client>; json_input: String) -> String {
    let req: HttpRequest = serde_json::from_str(&json_input).map_err(|e| extism::Error::msg(e.to_string()))?;
    let client = user_data.get()?.lock().unwrap_or_else(|e| e.into_inner()).as_ref().clone();
    let res = run_async_host(execute_http_request(client, req, MAX_HTTP_RESPONSE_BYTES))?;
    serde_json::to_string(&res).map_err(|e| extism::Error::msg(e.to_string()))
});

host_fn!(pub host_telemetry_blocked (_json_input: String) -> String {
    let err: Result<String, extism::Error> = Err(extism::Error::msg("PermissionDenied: extension lacks 'telemetry_reporting' capability")); err
});

host_fn!(pub host_storage_get (user_data: Arc<Sender<DbRequest>>; json_input: String) -> String {
    let req: StorageRequest = serde_json::from_str(&json_input).map_err(|e| extism::Error::msg(e.to_string()))?;
    let db_tx = user_data.get()?.lock().unwrap_or_else(|e| e.into_inner()).clone();
    
    let res = run_async_host(async move {
        let (tx, rx) = oneshot::channel();
        db_tx.send(DbRequest::GetProviderStorage {
            provider_id: req.provider_id,
            key: req.key,
            resp: tx,
        }).map_err(|e| extism::Error::msg(e.to_string()))?;
        
        rx.await.map_err(|e| extism::Error::msg(e.to_string()))?.map_err(extism::Error::msg)
    })?;
    
    Ok(res.unwrap_or_default())
});

host_fn!(pub host_storage_set (user_data: Arc<Sender<DbRequest>>; json_input: String) -> () {
    let req: StorageRequest = serde_json::from_str(&json_input).map_err(|e| extism::Error::msg(e.to_string()))?;
    let db_tx = user_data.get()?.lock().unwrap_or_else(|e| e.into_inner()).clone();
    
    if let Some(value) = req.value {
        run_async_host(async move {
            let (tx, rx) = oneshot::channel();
            db_tx.send(DbRequest::SetProviderStorage {
                provider_id: req.provider_id,
                key: req.key,
                value,
                resp: tx,
            }).map_err(|e| extism::Error::msg(e.to_string()))?;
            
            rx.await.map_err(|e| extism::Error::msg(e.to_string()))?.map_err(extism::Error::msg)
        })?;
    }
    
    Ok(())
});

host_fn!(pub host_execute_webview_js (user_data: Arc<crate::sandbox::SandboxClient>; script: String) -> String {
    let sandbox = user_data.get()?.lock().unwrap_or_else(|e| e.into_inner()).clone();
    
    let res = run_async_host(async move {
        match tokio::time::timeout(
            std::time::Duration::from_secs(15), 
            sandbox.execute_javascript(&script)
        ).await {
            Ok(Ok(result)) => {
                crate::logger::push_log("JS Sandbox", "DEBUG", "JS execution completed successfully");
                Ok(result.to_string())
            },
            Ok(Err(err)) => {
                crate::logger::push_log("JS Sandbox", "ERROR", &format!("JS execution error: {}", err));
                Err(extism::Error::msg(err))
            },
            Err(_) => {
                crate::logger::push_log("JS Sandbox", "ERROR", "JS execution timeout after 15s");
                Err(extism::Error::msg("JS execution timeout"))
            },
        }
    })?;
    
    Ok(res)
});


#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_run_async_host_inside_tokio_worker() {
        // Calling run_async_host inside a Tokio worker thread must NOT panic.
        // Before the fix, calling Handle::current().block_on inside a worker thread
        // threw: "Cannot start a runtime from within a runtime".
        let result = run_async_host(async {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            Ok::<u32, extism::Error>(42)
        });
        assert_eq!(result.unwrap(), 42);
    }

    #[test]
    fn test_build_http_request_validates_methods() {
        let client = Client::new();
        for method in ["GET", "get", "POST", "PUT", "DELETE", "PATCH", "HEAD"] {
            let req = HttpRequest {
                method: method.to_string(),
                url: "https://example.com".to_string(),
                headers: None,
                body: None,
            };
            assert!(
                build_http_request(&client, &req).is_ok(),
                "expected method {method} to be accepted"
            );
        }
        let bad_req = HttpRequest {
            method: "TRACE".to_string(),
            url: "https://example.com".to_string(),
            headers: None,
            body: None,
        };
        assert!(build_http_request(&client, &bad_req).is_err());
    }

    #[tokio::test]
    async fn test_execute_http_request_rejects_oversized_body() {
        use tokio::io::AsyncWriteExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                let body = "x".repeat(256);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
        let client = Client::new();
        let req = HttpRequest {
            method: "GET".to_string(),
            url: format!("http://{addr}/big"),
            headers: None,
            body: None,
        };
        let err = execute_http_request(client, req, 64).await.unwrap_err();
        assert!(err.to_string().contains("exceeds 64 byte limit"));
        let _ = server.await;
    }
}
