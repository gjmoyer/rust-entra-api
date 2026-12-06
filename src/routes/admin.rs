use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{auth::AuthenticatedUser, error::ApiError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminSummary {
    pub message: String,
    pub oid: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/summary",
    tag = "admin",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Admin-only sample data", body = AdminSummary),
        (status = 401, description = "Missing or invalid bearer token", body = crate::error::ProblemDetails),
        (status = 403, description = "Token does not contain the admin role", body = crate::error::ProblemDetails)
    )
)]
pub async fn admin_summary(
    State(state): State<AppState>,
    AuthenticatedUser(claims): AuthenticatedUser,
) -> Result<Json<AdminSummary>, ApiError> {
    let admin_role = state.validator.admin_role();

    if !claims.has_role(admin_role) {
        return Err(ApiError::Forbidden(format!(
            "the token does not contain the required role: {admin_role}"
        )));
    }

    Ok(Json(AdminSummary {
        message: "admin access granted".to_string(),
        oid: claims.oid,
    }))
}
