use std::{
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rust_entra_api::{auth::JwtValidator, config::AuthConfig, routes::router, state::AppState};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const TENANT_ID: &str = "06abec55-d5a2-43a9-a24d-24547e12d242";
const API_CLIENT_ID: &str = "11111111-2222-3333-4444-555555555555";
const CLIENT_ID: &str = "99999999-8888-7777-6666-555555555555";
const TEST_KID: &str = "test-key";
const READ_ROLE: &str = "Api.Read";
const WRITE_ROLE: &str = "Api.Write";
const ADMIN_ROLE: &str = "Api.Admin";

// Test-only RSA key. It is intentionally public and never used outside this test binary.
const TEST_PRIVATE_KEY: &str = r#"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQCxABHXyzaSDATl
EvY4oSrqvKdIJadqc5oWOEwyKrsvaKugBpLoj5J9R+Q9xMKwwl6ZTc2tZk9Nz/lV
0N9p0eGjgV6ypcLoBeXztXmlGSqoe/hhpBm6PZArMjysumwjrWtgAcwLxkidaEM2
1izXHNw29dGqwlwg/qvNP2QGbOqy5oqCmPCRIroStGIPjXfsJdEtkcQ6isY/PXv8
FYTRLyf6JY+g1OtWcRHrPEDW5Yih7pBMwrboscA1nzr+qr9Rnar4vhN8ks75x0NR
SW2rfVm4TDrIYNAJrptUGvIdEZSzf2pKIIE9hWd9cLtr8XzKwmrh8o/5FG3ILGvP
al+KIUV7AgMBAAECggEASXcHcONqM4UklPXhV5DhcMu7vPDQA5mWx4k3aw0cY2mU
7pc766YHvdMUk2SzEE2kmQnXiBSybtAXI7zNtizEdCpypUCy3L3x+00D//gpogPO
jKxhd1EtIRi5YVIBJ2/H5PHqAKscoaTQXRbZRrG2X2N5UmBYf+NkaIzaleYoJfdk
k5CwMTuWJyxGSoXUmwbbChJQvT1kF56SmK7mTW3PPKdmNIpzY9LFkgbP0On6ULda
94gEKo8RP78er5pmqZIFgrM1/dPPUm7Wu6VVeHPnnMnuUQqFYvKvP38kt5XgjWYb
dXAH1OYouDgZFjb8TEZmFI2WNl4lwXNVY1JnOaI5oQKBgQDbwjsWkJdwp4C4ukSv
j5jhJK0LxlCeM9Qcn64qWsgDwqFtf4QUXJR6D4nDZPhgJjD2lerJ8NkdTUVkERvz
i6M7z3WtL1xBMjGQJeobWLeSaHVyuRwre0I+Q1QBgs4LXpAthYQLG4f9Q9TB+rOg
ADc6ERVJLbw9uh2gL6hDu4jxYQKBgQDOMKnvMm4z0UgUWa7T3QiBtRelhKAC3rwg
1b4yHjy/OG2BW7+tOG9/wNCrLUX3F2CjnuHxK2iDOMHUavKdJnq8ql2JFJxsqL9P
ZXBpSyG+oNAc1OpM26HqmEf/u9U1BfL6zKmgELOXjjHO1a63oODWzqMUYPJsOYvb
t0Ar/A54WwKBgA7xHeNi4WkfenkU8SaetN5aCAoM6d5X18w6bzUiBwd6bE9tpCVe
RhomhE9sxhaDgkDB4LzqS1jasCUlpKjija67ZFzqI3OrXgNXEJvbZF/oClRKkcfD
EbX6DfQsWKYdP+BYe6nlrVFjE0w9J4lxek/QaYoYOfxYczs5Ak/YqG8BAoGAeRlV
xTnORbrF5cXii2ZHJ78Pe1QQkn706SgAQ/lEXl6q2g3j3r3Fpre9FrxJWl0tkguv
0fBXurIsDTEe+zNtZL9+nhMv6BWX/u6p/f11fTt/318hmTBpwZnct5M/Hpw24Bwy
B+OnRvzpvfv8WLcxNpg4abCi0PNfdBUFqI+qg/8CgYEAsWpd8+4Li7v1B4Yqig0C
pJtwRH4MhgudjhmZ4ZzoawarZNBa/E/EdA3N0tLrxi97t4PIZ7JnhZfNW38kj/W7
sZmHEHqD512fON6yT2q8b/MsHxxXF1WzQcX9s7MNrFe0bbo/0abb+CGAAoIMPOM4
NN6ZsyZqQGvzJQK/PtoUV/0=
-----END PRIVATE KEY-----"#;

const TEST_JWK_N: &str = "sQAR18s2kgwE5RL2OKEq6rynSCWnanOaFjhMMiq7L2iroAaS6I-SfUfkPcTCsMJemU3NrWZPTc_5VdDfadHho4FesqXC6AXl87V5pRkqqHv4YaQZuj2QKzI8rLpsI61rYAHMC8ZInWhDNtYs1xzcNvXRqsJcIP6rzT9kBmzqsuaKgpjwkSK6ErRiD4137CXRLZHEOorGPz17_BWE0S8n-iWPoNTrVnER6zxA1uWIoe6QTMK26LHANZ86_qq_UZ2q-L4TfJLO-cdDUUltq31ZuEw6yGDQCa6bVBryHRGUs39qSiCBPYVnfXC7a_F8ysJq4fKP-RRtyCxrz2pfiiFFew";
const TEST_JWK_E: &str = "AQAB";

static ENCODING_KEY: OnceLock<EncodingKey> = OnceLock::new();

fn encoding_key() -> &'static EncodingKey {
    ENCODING_KEY.get_or_init(|| {
        EncodingKey::from_rsa_pem(TEST_PRIVATE_KEY.as_bytes())
            .expect("test RSA key should be a valid PKCS#8 PEM")
    })
}

fn jwks() -> Value {
    json!({
        "keys": [{
            "kty": "RSA",
            "use": "sig",
            "kid": TEST_KID,
            "alg": "RS256",
            "n": TEST_JWK_N,
            "e": TEST_JWK_E,
        }]
    })
}

async fn test_app() -> (Router, MockServer) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/keys"))
        .respond_with(ResponseTemplate::new(200).set_body_json(jwks()))
        .mount(&server)
        .await;

    let app = router(AppState::new(JwtValidator::new(auth_config(format!(
        "{}/keys",
        server.uri()
    )))));
    (app, server)
}

fn auth_config(jwks_url: String) -> AuthConfig {
    AuthConfig {
        tenant_id: TENANT_ID.to_string(),
        api_client_id: API_CLIENT_ID.to_string(),
        api_audience: format!("api://{API_CLIENT_ID}"),
        required_role: READ_ROLE.to_string(),
        write_role: WRITE_ROLE.to_string(),
        admin_role: ADMIN_ROLE.to_string(),
        jwks_url,
        issuers: vec![
            format!("https://sts.windows.net/{TENANT_ID}/"),
            format!("https://login.microsoftonline.com/{TENANT_ID}/v2.0"),
        ],
    }
}

fn token(roles: &[&str]) -> String {
    token_with(
        roles,
        API_CLIENT_ID,
        &format!("https://login.microsoftonline.com/{TENANT_ID}/v2.0"),
        3600,
    )
}

fn token_with(roles: &[&str], audience: &str, issuer: &str, expires_in: i64) -> String {
    token_with_kid(TEST_KID, roles, audience, issuer, expires_in)
}

fn token_with_kid(
    kid: &str,
    roles: &[&str],
    audience: &str,
    issuer: &str,
    expires_in: i64,
) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let claims = json!({
        "aud": audience,
        "iss": issuer,
        "iat": now,
        "nbf": now - 60,
        "exp": now + expires_in,
        "tid": TENANT_ID,
        "oid": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "azp": CLIENT_ID,
        "ver": "2.0",
        "roles": roles,
    });

    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_string());
    encode(&header, &claims, encoding_key()).unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> Response {
    app.clone().oneshot(request).await.unwrap()
}

async fn get(app: &Router, uri: &str) -> Response {
    send(
        app,
        Request::builder().uri(uri).body(Body::empty()).unwrap(),
    )
    .await
}

async fn get_with_token(app: &Router, uri: &str, token: &str) -> Response {
    send(
        app,
        Request::builder()
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

async fn post_json(app: &Router, uri: &str, token: &str, body: &str) -> Response {
    send(
        app,
        Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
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
async fn healthz_returns_ok_without_a_token() {
    let (app, _server) = test_app().await;
    let response = get(&app, "/healthz").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn unknown_route_returns_problem_details() {
    let (app, _server) = test_app().await;
    let response = get(&app, "/does-not-exist").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert_eq!(body["status"], 404);
    assert_eq!(body["title"], "Not Found");
}

#[tokio::test]
async fn orders_require_a_bearer_token() {
    let (app, _server) = test_app().await;
    let response = get(&app, "/api/v1/orders").await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_problem_content_type(&response);
    assert_eq!(
        response.headers()[header::WWW_AUTHENTICATE],
        "Bearer realm=\"rust-entra-api\""
    );

    let body = json_body(response).await;
    assert_eq!(body["status"], 401);
}

#[tokio::test]
async fn orders_reject_a_token_without_the_required_role() {
    let (app, _server) = test_app().await;
    let token = token(&[]);
    let response = get_with_token(&app, "/api/v1/orders", &token).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert!(body["detail"].as_str().unwrap().contains(READ_ROLE));
}

#[tokio::test]
async fn unknown_key_ids_do_not_force_a_fetch_per_request() {
    let (app, server) = test_app().await;

    let valid = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/orders", &valid).await;
    assert_eq!(response.status(), StatusCode::OK);

    for index in 0..5 {
        let unknown = token_with_kid(
            &format!("unknown-{index}"),
            &[READ_ROLE],
            API_CLIENT_ID,
            &format!("https://login.microsoftonline.com/{TENANT_ID}/v2.0"),
            3600,
        );
        let response = get_with_token(&app, "/api/v1/orders", &unknown).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests.len(),
        1,
        "unknown key IDs should be negatively cached instead of triggering a fetch per request"
    );
}

#[tokio::test]
async fn jwks_outage_returns_503_with_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/keys"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;

    let app = router(AppState::new(JwtValidator::new(auth_config(format!(
        "{}/keys",
        server.uri()
    )))));
    let token = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/orders", &token).await;

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_problem_content_type(&response);
    assert_eq!(response.headers()[header::RETRY_AFTER], "5");
}

#[tokio::test]
async fn list_orders_returns_sample_data_for_an_authorized_token() {
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/orders", &token).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body.as_array().unwrap().len(), 3);
    assert_eq!(body[0]["id"], 1001);
}

#[tokio::test]
async fn get_missing_order_returns_404_problem() {
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/orders/9999", &token).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert_eq!(body["status"], 404);
    assert!(body["detail"].as_str().unwrap().contains("9999"));
}

#[tokio::test]
async fn create_order_requires_the_write_role() {
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE]);
    let response = post_json(
        &app,
        "/api/v1/orders",
        &token,
        r#"{"customer":"Acme","item":"Rust mug","quantity":2}"#,
    )
    .await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_problem_content_type(&response);

    let body = json_body(response).await;
    assert!(body["detail"].as_str().unwrap().contains(WRITE_ROLE));
}

#[tokio::test]
async fn create_order_validates_quantity() {
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE, WRITE_ROLE]);
    let response = post_json(
        &app,
        "/api/v1/orders",
        &token,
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
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE, WRITE_ROLE]);
    let response = post_json(
        &app,
        "/api/v1/orders",
        &token,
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
async fn me_returns_claims_from_the_validated_token() {
    let (app, _server) = test_app().await;
    let token = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/me", &token).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body["tenant_id"], TENANT_ID);
    assert_eq!(body["oid"], "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee");
    assert_eq!(body["client_id"], CLIENT_ID);
    assert_eq!(body["roles"], json!([READ_ROLE]));
    assert_eq!(body["token_version"], "2.0");
}

#[tokio::test]
async fn admin_endpoint_requires_the_admin_role() {
    let (app, _server) = test_app().await;

    let read_only = token(&[READ_ROLE]);
    let response = get_with_token(&app, "/api/v1/admin/summary", &read_only).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    let admin = token(&[READ_ROLE, ADMIN_ROLE]);
    let response = get_with_token(&app, "/api/v1/admin/summary", &admin).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert_eq!(body["message"], "admin access granted");
}

#[tokio::test]
async fn expired_tokens_are_rejected() {
    let (app, _server) = test_app().await;
    let token = token_with(
        &[READ_ROLE],
        API_CLIENT_ID,
        &format!("https://login.microsoftonline.com/{TENANT_ID}/v2.0"),
        -3600,
    );
    let response = get_with_token(&app, "/api/v1/orders", &token).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn tokens_for_another_audience_are_rejected() {
    let (app, _server) = test_app().await;
    let token = token_with(
        &[READ_ROLE],
        "api://some-other-api",
        &format!("https://login.microsoftonline.com/{TENANT_ID}/v2.0"),
        3600,
    );
    let response = get_with_token(&app, "/api/v1/orders", &token).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn v1_tokens_are_accepted() {
    let (app, _server) = test_app().await;
    let token = token_with(
        &[READ_ROLE],
        &format!("api://{API_CLIENT_ID}"),
        &format!("https://sts.windows.net/{TENANT_ID}/"),
        3600,
    );
    let response = get_with_token(&app, "/api/v1/orders", &token).await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn openapi_document_is_served() {
    let (app, _server) = test_app().await;
    let response = get(&app, "/api-docs/openapi.json").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = json_body(response).await;
    assert!(body["openapi"].as_str().unwrap().starts_with("3."));
    assert!(body["paths"]["/api/v1/orders"].is_object());
    assert_eq!(
        body["components"]["securitySchemes"]["bearer_auth"]["scheme"],
        "bearer"
    );
}
