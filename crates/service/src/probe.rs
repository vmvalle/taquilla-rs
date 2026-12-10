//! The `--health` flag: the binary asks itself whether it is ready.
//!
//! The runtime image has no shell, `curl` or `wget` (less to attack, fewer
//! megabytes), so the container health check runs the service's own binary
//! with `--health`. It sends a bare HTTP/1.0 request to `/ready` on the
//! loopback interface and exits with 0 if the answer is 200.

use std::time::Duration;

use anyhow::{Context, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// `GET path` on `127.0.0.1:port`; `Ok` if the status is 200.
///
/// # Errors
/// If the connection fails, times out or the status is not 200.
pub async fn get(port: u16, path: &str) -> anyhow::Result<()> {
    let exchange = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
        stream
            .write_all(format!("GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n").as_bytes())
            .await?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await?;
        anyhow::Ok(response)
    };
    let response = tokio::time::timeout(Duration::from_secs(2), exchange)
        .await
        .context("no answer within 2 s")??;
    let status_line = response
        .split(|&byte| byte == b'\n')
        .next()
        .unwrap_or_default();
    let status_line = String::from_utf8_lossy(status_line);
    if status_line.split_whitespace().nth(1) == Some("200") {
        Ok(())
    } else {
        bail!("{}", status_line.trim())
    }
}

/// The port of a listen address such as `0.0.0.0:3000`.
#[must_use]
pub fn port_of(addr: &str, default: u16) -> u16 {
    addr.rsplit(':')
        .next()
        .and_then(|port| port.parse().ok())
        .unwrap_or(default)
}

/// If the process was started with `--health`, probes `/ready` on the port
/// of `addr` and exits: 0 if ready, 1 otherwise. Call it first in `main`.
pub async fn exit_if_health_check(addr: &str) {
    if !std::env::args().any(|arg| arg == "--health") {
        return;
    }
    match get(port_of(addr, 80), "/ready").await {
        Ok(()) => {
            println!("READY");
            std::process::exit(0);
        }
        Err(error) => {
            eprintln!("not ready: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_read_from_addresses() {
        assert_eq!(port_of("0.0.0.0:3000", 80), 3000);
        assert_eq!(port_of("[::]:8080", 80), 8080);
        assert_eq!(port_of("nonsense", 80), 80);
    }

    #[tokio::test]
    async fn a_ready_server_passes_and_a_closed_port_fails() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = crate::admin::routes(crate::admin::Checks::default());
        // `/ready` with nothing to check answers 200; an unknown path, 404.
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        assert!(get(port, "/ready").await.is_ok());
        assert!(get(port, "/nothing").await.is_err());
        drop(get(1, "/ready").await.unwrap_err());
    }
}
