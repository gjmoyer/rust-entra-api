use axum::{Json, extract::Path, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    auth::{AuthorizedUser, WriteAuthorizedUser},
    error::ApiError,
};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Order {
    pub id: u32,
    pub customer: String,
    pub item: String,
    pub quantity: u32,
    pub status: OrderStatus,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Shipped,
    Delivered,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateOrder {
    pub customer: String,
    pub item: String,
    pub quantity: u32,
}

fn sample_orders() -> Vec<Order> {
    vec![
        Order {
            id: 1001,
            customer: "Acme Ltd".to_string(),
            item: "Rust mug".to_string(),
            quantity: 2,
            status: OrderStatus::Pending,
        },
        Order {
            id: 1002,
            customer: "Globex".to_string(),
            item: "Entra ID cap".to_string(),
            quantity: 1,
            status: OrderStatus::Shipped,
        },
        Order {
            id: 1003,
            customer: "Initech".to_string(),
            item: "Azure sticker pack".to_string(),
            quantity: 5,
            status: OrderStatus::Delivered,
        },
    ]
}

#[utoipa::path(
    get,
    path = "/api/v1/orders",
    tag = "orders",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Sample orders", body = [Order]),
        (status = 401, description = "Missing or invalid bearer token", body = crate::error::ProblemDetails),
        (status = 403, description = "Token does not contain the required role", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_orders(_user: AuthorizedUser) -> Json<Vec<Order>> {
    Json(sample_orders())
}

#[utoipa::path(
    get,
    path = "/api/v1/orders/{id}",
    tag = "orders",
    security(("bearer_auth" = [])),
    params(
        ("id" = u32, Path, description = "Order identifier")
    ),
    responses(
        (status = 200, description = "Order found", body = Order),
        (status = 401, description = "Missing or invalid bearer token", body = crate::error::ProblemDetails),
        (status = 403, description = "Token does not contain the required role", body = crate::error::ProblemDetails),
        (status = 404, description = "Order not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn get_order(
    _user: AuthorizedUser,
    Path(id): Path<u32>,
) -> Result<Json<Order>, ApiError> {
    sample_orders()
        .into_iter()
        .find(|order| order.id == id)
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("order {id} was not found")))
}

#[utoipa::path(
    post,
    path = "/api/v1/orders",
    tag = "orders",
    security(("bearer_auth" = [])),
    request_body = CreateOrder,
    responses(
        (status = 201, description = "Order created", body = Order),
        (status = 400, description = "Invalid request", body = crate::error::ProblemDetails),
        (status = 401, description = "Missing or invalid bearer token", body = crate::error::ProblemDetails),
        (status = 403, description = "Token does not contain the Api.Write role", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_order(
    _user: WriteAuthorizedUser,
    Json(input): Json<CreateOrder>,
) -> Result<(StatusCode, Json<Order>), ApiError> {
    let customer = input.customer.trim();
    let item = input.item.trim();

    if customer.is_empty() {
        return Err(ApiError::BadRequest(
            "customer must not be empty".to_string(),
        ));
    }
    if item.is_empty() {
        return Err(ApiError::BadRequest("item must not be empty".to_string()));
    }
    if input.quantity == 0 {
        return Err(ApiError::BadRequest(
            "quantity must be greater than zero".to_string(),
        ));
    }

    Ok((
        StatusCode::CREATED,
        Json(Order {
            id: 9001,
            customer: customer.to_string(),
            item: item.to_string(),
            quantity: input.quantity,
            status: OrderStatus::Pending,
        }),
    ))
}
