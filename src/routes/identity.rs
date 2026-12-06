use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

use crate::auth::AuthenticatedUser;

#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub oid: String,
    pub tenant_id: String,
    pub client_id: Option<String>,
    pub roles: Vec<String>,
    pub token_version: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/me",
    tag = "identity",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Claims from the validated bearer token", body = MeResponse),
        (status = 401, description = "Missing or invalid bearer token", body = crate::error::ProblemDetails)
    )
)]
pub async fn me(AuthenticatedUser(claims): AuthenticatedUser) -> Json<MeResponse> {
    let client_id = claims.client_id().map(str::to_string);

    Json(MeResponse {
        oid: claims.oid,
        tenant_id: claims.tid,
        client_id,
        roles: claims.roles,
        token_version: claims.ver,
    })
}
