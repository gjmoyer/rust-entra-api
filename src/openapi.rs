use utoipa::{
    Modify, OpenApi,
    openapi::{
        OpenApi as OpenApiDocument,
        security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rust Entra API",
        version = "0.1.0",
        description = "A small Rust API used to demonstrate Microsoft Entra ID token validation, Azure Container Apps, Terraform, and GitHub Actions OIDC."
    ),
    paths(
        crate::routes::health::healthz,
        crate::routes::orders::list_orders,
        crate::routes::orders::get_order,
        crate::routes::orders::create_order,
    ),
    components(schemas(
        crate::error::ProblemDetails,
        crate::routes::health::HealthResponse,
        crate::routes::orders::CreateOrder,
        crate::routes::orders::Order,
        crate::routes::orders::OrderStatus,
    )),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut OpenApiDocument) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}
