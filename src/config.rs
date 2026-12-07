use std::{
    env,
    net::{AddrParseError, SocketAddr},
};

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub auth: AuthConfig,
}

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub tenant_id: String,
    pub api_client_id: String,
    pub api_audience: String,
    pub required_role: String,
    pub write_role: String,
    pub admin_role: String,
    pub jwks_url: String,
    pub issuers: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("PORT must be a valid TCP port: {0}")]
    InvalidPort(#[from] std::num::ParseIntError),
    #[error("failed to build the bind address: {0}")]
    InvalidBindAddress(#[from] AddrParseError),
    #[error("missing required environment variable: {0}")]
    MissingEnv(&'static str),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()?;
        let bind_addr = format!("0.0.0.0:{port}").parse()?;
        let auth = AuthConfig::from_env()?;

        Ok(Self { bind_addr, auth })
    }
}

impl AuthConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let tenant_id = required_env("AZURE_TENANT_ID")?;
        let api_client_id = required_env("AZURE_API_CLIENT_ID")?;
        let api_audience =
            env::var("AZURE_API_AUDIENCE").unwrap_or_else(|_| format!("api://{api_client_id}"));
        let required_role =
            env::var("AZURE_REQUIRED_ROLE").unwrap_or_else(|_| "Api.Read".to_string());
        let write_role = env::var("AZURE_WRITE_ROLE").unwrap_or_else(|_| "Api.Write".to_string());
        let admin_role = env::var("AZURE_ADMIN_ROLE").unwrap_or_else(|_| "Api.Admin".to_string());
        let jwks_url = env::var("AZURE_JWKS_URL").unwrap_or_else(|_| {
            format!("https://login.microsoftonline.com/{tenant_id}/discovery/v2.0/keys")
        });

        let issuers = vec![
            format!("https://sts.windows.net/{tenant_id}/"),
            format!("https://login.microsoftonline.com/{tenant_id}/v2.0"),
        ];

        Ok(Self {
            tenant_id,
            api_client_id,
            api_audience,
            required_role,
            write_role,
            admin_role,
            jwks_url,
            issuers,
        })
    }
}

fn required_env(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::MissingEnv(name))
}
