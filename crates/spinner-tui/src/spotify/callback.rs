use std::time::Duration;

use spinner_core::model::ApiError;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

use crate::spotify::pkce::{constant_time_eq, percent_decode};

pub async fn bind_loopback_listener(
    preferred_port: u16,
) -> Result<(TcpListener, String), ApiError> {
    let listener = match TcpListener::bind(("127.0.0.1", preferred_port)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| ApiError::Network(format!("failed to bind loopback callback: {e}")))?,
    };
    let port = listener
        .local_addr()
        .map_err(|e| ApiError::Network(format!("failed to read loopback port: {e}")))?
        .port();
    Ok((listener, format!("http://127.0.0.1:{port}/callback")))
}

pub fn parse_http_request_target(raw: &str) -> Result<&str, ApiError> {
    let request_line = raw
        .lines()
        .find(|line| !line.trim().is_empty())
        .ok_or_else(|| ApiError::Decode("empty HTTP callback request".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| ApiError::Decode("missing HTTP method".to_string()))?;
    if method != "GET" {
        return Err(ApiError::Decode(format!(
            "unexpected HTTP method in OAuth callback: {method}"
        )));
    }
    parts
        .next()
        .ok_or_else(|| ApiError::Decode("missing HTTP request target".to_string()))
}

pub fn parse_oauth_callback_target(target: &str, expected_state: &str) -> Result<String, ApiError> {
    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for pair in query.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded = percent_decode(v);
        match k {
            "code" => code = Some(decoded),
            "state" => state = Some(decoded),
            "error" => error = Some(decoded),
            _ => {}
        }
    }
    if let Some(err) = error {
        return Err(ApiError::AuthDenied(err));
    }
    match state {
        Some(actual) if constant_time_eq(actual.as_bytes(), expected_state.as_bytes()) => {}
        None => {
            return Err(ApiError::AuthDenied(
                "missing state parameter in OAuth callback".to_string(),
            ));
        }
        Some(_) => {
            return Err(ApiError::AuthDenied(
                "CSRF state mismatch in OAuth callback".to_string(),
            ));
        }
    }
    code.filter(|c| !c.is_empty())
        .ok_or_else(|| ApiError::AuthDenied("missing authorization code".to_string()))
}

pub async fn accept_oauth_callback(
    listener: TcpListener,
    expected_state: &str,
    timeout_cancel: (Duration, Option<watch::Receiver<bool>>),
) -> Result<String, ApiError> {
    let (timeout, mut cancel_rx) = timeout_cancel;
    let deadline = tokio::time::sleep(timeout);
    tokio::pin!(deadline);

    loop {
        let accepted = wait_for_connection(&listener, &mut deadline, cancel_rx.as_mut()).await?;
        let Some(accepted_res) = accepted else {
            continue;
        };
        let (mut stream, _) =
            accepted_res.map_err(|e| ApiError::Network(format!("callback accept failed: {e}")))?;
        if let Some(result) = handle_callback_stream(&mut stream, expected_state).await {
            return result;
        }
    }
}

async fn wait_for_connection(
    listener: &TcpListener,
    deadline: &mut std::pin::Pin<&mut tokio::time::Sleep>,
    cancel_rx: Option<&mut watch::Receiver<bool>>,
) -> Result<Option<std::io::Result<(TcpStream, std::net::SocketAddr)>>, ApiError> {
    if let Some(rx) = cancel_rx {
        return wait_with_cancel(listener, deadline, rx).await;
    }
    tokio::select! {
        _ = &mut *deadline => Err(ApiError::AuthCancelled),
        res = listener.accept() => Ok(Some(res)),
    }
}

async fn wait_with_cancel(
    listener: &TcpListener,
    deadline: &mut std::pin::Pin<&mut tokio::time::Sleep>,
    rx: &mut watch::Receiver<bool>,
) -> Result<Option<std::io::Result<(TcpStream, std::net::SocketAddr)>>, ApiError> {
    tokio::select! {
        _ = &mut *deadline => Err(ApiError::AuthCancelled),
        _ = rx.changed() => {
            if *rx.borrow() { Err(ApiError::AuthCancelled) } else { Ok(None) }
        }
        res = listener.accept() => Ok(Some(res)),
    }
}

async fn handle_callback_stream(
    stream: &mut TcpStream,
    expected_state: &str,
) -> Option<Result<String, ApiError>> {
    let mut buf = [0u8; 4096];
    let n = match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => n,
        _ => return None,
    };
    let raw = String::from_utf8_lossy(&buf[..n]);
    let target = parse_http_request_target(&raw).ok()?;
    if !target.starts_with("/callback") {
        // Best-effort 404 for browser favicon requests while waiting on /callback.
        let _ = write_http_response(stream, "404 Not Found", "Not found").await;
        return None;
    }
    let result = parse_oauth_callback_target(target, expected_state);
    let (status, body) = if result.is_ok() {
        (
            "200 OK",
            "<html><body><h2>Signed in to spinner</h2><p>You can close this tab and return to your terminal.</p></body></html>",
        )
    } else {
        (
            "400 Bad Request",
            "<html><body><h2>Spotify sign-in failed</h2><p>Return to your terminal for details.</p></body></html>",
        )
    };
    // Best-effort response write; the OAuth result itself is returned regardless.
    let _ = write_http_response(stream, status, body).await;
    Some(result)
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await
}
