use std::{sync::Arc, time::Duration};

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use thiserror::Error;

use crate::{config::AuthConfig, error::ApiError};

mod claims;
mod extractor;
mod jwks;

pub use claims::EntraClaims;
pub use extractor::{AuthenticatedUser, AuthorizedUser, WriteAuthorizedUser};
pub use jwks::JwksCache;

#[derive(Clone)]
pub struct JwtValidator {
    jwks: Arc<JwksCache>,
    validation: Validation,
    tenant_id: String,
    required_role: String,
    write_role: String,
    admin_role: String,
}

impl JwtValidator {
    pub fn new(config: AuthConfig) -> Self {
        let mut validation = Validation::new(Algorithm::RS256);
        validation.leeway = 60;
        validation.validate_nbf = true;
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);
        validation.set_audience(&[config.api_client_id.clone(), config.api_audience.clone()]);
        validation.set_issuer(&config.issuers);

        Self {
            jwks: Arc::new(JwksCache::new(
                config.jwks_url,
                Duration::from_secs(12 * 60 * 60),
            )),
            validation,
            tenant_id: config.tenant_id,
            required_role: config.required_role,
            write_role: config.write_role,
            admin_role: config.admin_role,
        }
    }

    pub async fn validate(&self, token: &str) -> Result<EntraClaims, AuthError> {
        let header = decode_header(token)?;
        if header.alg != Algorithm::RS256 {
            return Err(AuthError::UnsupportedAlgorithm);
        }

        let kid = header.kid.ok_or(AuthError::MissingKeyId)?;
        let jwk = self.jwks.get_key(&kid).await?;
        let key = DecodingKey::from_jwk(&jwk)?;
        let token_data = decode::<EntraClaims>(token, &key, &self.validation)?;

        if token_data.claims.tid != self.tenant_id {
            return Err(AuthError::WrongTenant);
        }

        Ok(token_data.claims)
    }

    pub fn required_role(&self) -> &str {
        &self.required_role
    }

    pub fn write_role(&self) -> &str {
        &self.write_role
    }

    pub fn admin_role(&self) -> &str {
        &self.admin_role
    }
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("token header is missing a key id")]
    MissingKeyId,
    #[error("token uses an unsupported signing algorithm")]
    UnsupportedAlgorithm,
    #[error("token is invalid: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),
    #[error("failed to fetch signing keys: {0}")]
    JwksFetch(#[from] reqwest::Error),
    #[error("signing keys are temporarily unavailable")]
    JwksUnavailable,
    #[error("no signing key matches key id {0}")]
    UnknownKeyId(String),
    #[error("token tenant does not match this API")]
    WrongTenant,
}

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::JwksFetch(_) | AuthError::JwksUnavailable => {
                tracing::warn!(%error, "signing key dependency is unavailable");
                ApiError::ServiceUnavailable(
                    "token validation is temporarily unavailable; retry later".to_string(),
                )
            }
            _ => {
                tracing::debug!(%error, "bearer token rejected");
                ApiError::Unauthorized("the bearer token is missing or invalid".to_string())
            }
        }
    }
}
