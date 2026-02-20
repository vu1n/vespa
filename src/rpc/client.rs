use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use super::protocol::{RpcRequest, RpcResponse, decode_line, encode_line};
use crate::state::socket_path;

/// Synchronous RPC client for CLI one-shot commands.
pub struct RpcClient {
    timeout: Duration,
}

impl RpcClient {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }

    pub fn with_default_timeout() -> Self {
        Self::new(Duration::from_secs(10))
    }

    /// Send an RPC request and wait for response.
    pub fn call(&self, method: &str, params: Value) -> Result<Value> {
        let path = socket_path();
        let stream = UnixStream::connect(&path)
            .with_context(|| format!("failed to connect to haruko at {}", path.display()))?;

        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;

        let request = RpcRequest::new(method, params);
        let request_id = request.id.clone();
        let line = encode_line(&request)?;

        let mut writer = stream.try_clone()?;
        writer.write_all(line.as_bytes())?;
        writer.flush()?;

        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let line = line.context("failed to read response")?;
            if line.trim().is_empty() {
                continue;
            }
            let response: RpcResponse = decode_line(&line)?;
            if response.id != request_id {
                continue;
            }
            if response.ok {
                return Ok(response.result.unwrap_or(Value::Null));
            } else {
                bail!(
                    "haruko error: {}",
                    response.error.unwrap_or_else(|| "unknown".to_string())
                );
            }
        }

        bail!("no response from haruko")
    }

    /// Ping the daemon, returns true if alive.
    pub fn ping(&self) -> bool {
        self.call("daemon.ping", serde_json::json!({})).is_ok()
    }
}
