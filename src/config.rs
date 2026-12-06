use std::{
    env,
    net::{AddrParseError, SocketAddr},
};

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("PORT must be a valid TCP port: {0}")]
    InvalidPort(#[from] std::num::ParseIntError),
    #[error("failed to build the bind address: {0}")]
    InvalidBindAddress(#[from] AddrParseError),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()?;
        let bind_addr = format!("0.0.0.0:{port}").parse()?;

        Ok(Self { bind_addr })
    }
}
