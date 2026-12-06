use axum::{
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use rust_entra_api::routes::router;
use serde_json::Value;
use tower::ServiceExt;

async fn get(uri: &str) -> Response {
    router()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn post_json(uri: &str, body: &str) -> Response {
    router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn json_body(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn assert_problem_content_type(response: &Response) {
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
}

#[tokio::test]
async fn healthz_returns_ok() {
    let response = get("/healthz").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn unknown_route_returns_problem_details() {
    let response = get("/does-not-exist").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert_eq!(body["status"], 404);
    assert_eq!(body["title"], "Not Found");
}

#[tokio::test]
async fn list_orders_returns_sample_data() {
    let response = get("/api/v1/orders").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body.as_array().unwrap().len(), 3);
    assert_eq!(body[0]["id"], 1001);
}

#[tokio::test]
async fn get_missing_order_returns_404_problem() {
    let response = get("/api/v1/orders/9999").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert_eq!(body["status"], 404);
    assert!(body["detail"].as_str().unwrap().contains("9999"));
}

#[tokio::test]
async fn create_order_validates_quantity() {
    let response = post_json(
        "/api/v1/orders",
        r#"{"customer":"Acme","item":"Rust mug","quantity":0}"#,
    )
    .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert_eq!(body["status"], 400);
    assert!(body["detail"].as_str().unwrap().contains("quantity"));
}

#[tokio::test]
async fn create_order_returns_201() {
    let response = post_json(
        "/api/v1/orders",
        r#"{"customer":"Acme","item":"Rust mug","quantity":2}"#,
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    let body = json_body(response).await;
    assert_eq!(body["customer"], "Acme");
    assert_eq!(body["item"], "Rust mug");
    assert_eq!(body["quantity"], 2);
}

#[tokio::test]
async fn openapi_document_is_served() {
    let response = get("/api-docs/openapi.json").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert!(body["openapi"].as_str().unwrap().starts_with("3."));
    assert!(body["paths"]["/api/v1/orders"].is_object());
    assert_eq!(
        body["components"]["securitySchemes"]["bearer_auth"]["scheme"],
        "bearer"
    );
}
