use std::sync::Arc;

use anyhow::Result;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::RwLock;
use tracing::{error, info};

use super::protocol::{RpcRequest, RpcResponse, decode_line, encode_line};
use crate::daemon::DaemonState;

/// Start the RPC server on a Unix socket.
pub async fn serve(listener: UnixListener, state: Arc<RwLock<DaemonState>>) -> Result<()> {
    info!("RPC server listening");

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let state = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(stream, state).await {
                        error!("connection error: {e}");
                    }
                });
            }
            Err(e) => {
                error!("accept error: {e}");
            }
        }
    }
}

async fn handle_connection(stream: UnixStream, state: Arc<RwLock<DaemonState>>) -> Result<()> {
    let (reader, mut writer) = stream.into_split();
    let reader = BufReader::new(reader);
    let mut lines = reader.lines();

    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }

        let request: RpcRequest = match decode_line(&line) {
            Ok(req) => req,
            Err(e) => {
                let resp = RpcResponse::error("", &format!("invalid request: {e}"));
                let resp_line = encode_line(&resp)?;
                writer.write_all(resp_line.as_bytes()).await?;
                continue;
            }
        };

        let response = crate::daemon::handlers::dispatch(&request, &state).await;
        let resp_line = encode_line(&response)?;
        writer.write_all(resp_line.as_bytes()).await?;
        writer.flush().await?;
    }

    Ok(())
}
