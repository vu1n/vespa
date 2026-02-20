use thiserror::Error;

#[derive(Debug, Error)]
pub enum VespaError {
    #[error("state error: {0}")]
    State(String),

    #[error("haruko error: {0}")]
    Daemon(String),

    #[error("jj error: {0}")]
    Jj(String),

    #[error("zellij error: {0}")]
    Zellij(String),

    #[error("rpc error: {0}")]
    Rpc(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}
