use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};

use crate::{
    auth::{EntraClaims, JwtValidator},
    error::ApiError,
    state::AppState,
};

pub struct AuthenticatedUser(pub EntraClaims);

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let claims = authenticate(parts, &state.validator).await?;
        Ok(Self(claims))
    }
}

pub struct AuthorizedUser(pub EntraClaims);

impl FromRequestParts<AppState> for AuthorizedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let claims = authenticate(parts, &state.validator).await?;
        require_role(&claims, state.validator.required_role())?;
        Ok(Self(claims))
    }
}

pub struct WriteAuthorizedUser(pub EntraClaims);

impl FromRequestParts<AppState> for WriteAuthorizedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let claims = authenticate(parts, &state.validator).await?;
        require_role(&claims, state.validator.write_role())?;
        Ok(Self(claims))
    }
}

fn require_role(claims: &EntraClaims, role: &str) -> Result<(), ApiError> {
    if !claims.has_role(role) {
        return Err(ApiError::Forbidden(format!(
            "the token does not contain the required role: {role}"
        )));
    }
    Ok(())
}

async fn authenticate(parts: &Parts, validator: &JwtValidator) -> Result<EntraClaims, ApiError> {
    let header = parts
        .headers
        .get(header::AUTHORIZATION)
        .ok_or_else(|| ApiError::Unauthorized("missing Authorization header".to_string()))?
        .to_str()
        .map_err(|_| ApiError::Unauthorized("malformed Authorization header".to_string()))?;

    let (scheme, token) = header
        .split_once(' ')
        .ok_or_else(|| ApiError::Unauthorized("malformed Authorization header".to_string()))?;

    if !scheme.eq_ignore_ascii_case("bearer") || token.is_empty() {
        return Err(ApiError::Unauthorized(
            "expected a Bearer token".to_string(),
        ));
    }

    validator.validate(token).await.map_err(ApiError::from)
}
