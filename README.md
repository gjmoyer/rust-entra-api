# rust-entra-api

[![CI](https://github.com/gjmoyer/rust-entra-api/actions/workflows/ci.yml/badge.svg)](https://github.com/gjmoyer/rust-entra-api/actions/workflows/ci.yml)

A small, production-minded Rust API that answers a question I had as a .NET developer: **what does a typical ASP.NET Core API look like when it is built in Rust and deployed to Azure?**

The API uses Axum, returns RFC 9457 problem details, publishes an OpenAPI document, and will be secured with Microsoft Entra ID (OAuth 2.0 client credentials and an application app role). The Azure workload is provisioned with Terraform and deployed by GitHub Actions using OIDC, so there are no stored Azure credentials.

> **Project status:** the local API, OpenAPI document, tests, and CI are in place. Entra ID validation, Terraform, and the Container Apps deployment are the next phases.

## Architecture

```mermaid
flowchart LR
    subgraph GitHub
        CI[GitHub Actions]
    end

    subgraph Entra["Microsoft Entra ID"]
        APIAPP[API app registration<br/>Api.Read app role]
        CLIENTAPP[Client app registration]
    end

    subgraph Azure
        ACR[Azure Container Registry]
        ACA[Azure Container Apps<br/>Rust + Axum]
        TF[Terraform state<br/>Azure Storage]
    end

    CLIENT[Test client / az CLI] -->|client credentials| Entra
    CI -->|OIDC, no stored secret| Azure
    CI -->|build and push| ACR
    ACR -->|managed identity pull| ACA
    ACA -->|JWKS| Entra
    CLIENT -->|Bearer JWT| ACA
    CI -->|remote state| TF
```

## Stack

| Concern | Choice |
|---|---|
| Language | Rust 2024 edition |
| HTTP | Axum |
| Auth | Microsoft Entra ID, JWT validation, app roles |
| Hosting | Azure Container Apps |
| Image registry | Azure Container Registry |
| Infrastructure | Terraform (`azurerm`) with remote state |
| CI/CD | GitHub Actions with OIDC federation |
| API docs | `utoipa` + Swagger UI |
| Observability | `tracing` + request IDs + structured logs |

## Run locally

The current endpoints do not require Azure yet.

```bash
cp .env.example .env.local
cargo run
```

```bash
curl http://localhost:8080/healthz
curl http://localhost:8080/api/v1/orders
curl http://localhost:8080/api/v1/orders/1001
```

Swagger UI is available at <http://localhost:8080/swagger-ui>, and the raw OpenAPI document at <http://localhost:8080/api-docs/openapi.json>.

### Quality checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## API

| Method | Path | Access | Description |
|---|---|---|---|
| `GET` | `/healthz` | Anonymous | Liveness and version information |
| `GET` | `/api/v1/orders` | `Api.Read` once auth lands | Hard-coded sample orders |
| `GET` | `/api/v1/orders/{id}` | `Api.Read` once auth lands | One sample order or a 404 problem |
| `POST` | `/api/v1/orders` | `Api.Read` once auth lands | Validates and echoes a sample order |
| `GET` | `/swagger-ui` | Anonymous | Swagger UI |
| `GET` | `/api-docs/openapi.json` | Anonymous | OpenAPI 3 document |

Errors use `application/problem+json`:

```json
{
  "type": "https://httpstatuses.com/404",
  "title": "Not Found",
  "status": 404,
  "detail": "order 9999 was not found"
}
```

## Authentication model

The planned Entra setup uses two app registrations:

- **API app registration** with an `Api.Read` application app role and an App ID URI such as `api://<api-client-id>`.
- **Client app registration** with a client secret and the `Api.Read` role assigned. A local script logs in as this service principal with the Azure CLI and requests an app-only token.

The Rust validator will:

- verify the RS256 signature using the tenant's cached JWKS, refreshing on an unknown key ID;
- accept the tenant's v1 and v2 issuers;
- accept both audience spellings (`<api-client-id>` and `api://<api-client-id>`);
- check the tenant ID, expiry, and not-before claims;
- require the `Api.Read` app role for protected routes.

A token with a valid signature but without the role returns `403`; a missing, malformed, expired, or wrong-audience token returns `401` with a `WWW-Authenticate` challenge.

## Deployment plan

- **Entra ID:** idempotent Azure CLI scripts create the API and client app registrations, app roles, role assignment, deployment app, and GitHub federated credential.
- **Azure:** Terraform creates the resource group, ACR, Container Apps environment, user-assigned identity, `AcrPull` assignment, and Container App. Terraform state lives in a private Azure Storage account.
- **CI/CD:** a GitHub Actions workflow logs in with OIDC, runs the test suite, builds the image with `az acr build`, applies Terraform with the commit SHA as the image tag, and smoke-tests both anonymous and authenticated endpoints.

No client secret is stored in Terraform state or GitHub. The deployment identity uses a federated credential instead.

## Coming from .NET

| ASP.NET Core | This project |
|---|---|
| Minimal APIs | Axum router and handlers |
| `AddJwtBearer` | Custom JWT validator + cached JWKS |
| `[Authorize(Roles = "...")]` | Axum extractor + app-role policy |
| `ProblemDetails` | `application/problem+json` responses |
| `ILogger<T>` | `tracing` spans and structured logs |
| `IOptions<T>` | Environment-backed `Config` |
| Swashbuckle | `utoipa` + Swagger UI |
| GitHub Actions OIDC | Same pattern, no stored Azure credentials |

## Roadmap

- [x] Axum service with health and sample order endpoints
- [x] RFC 9457 problem details
- [x] OpenAPI document and Swagger UI
- [x] Request IDs, structured logging, graceful shutdown
- [x] Integration tests and GitHub Actions CI
- [ ] Entra ID app registrations and app-role assignment
- [ ] JWT validation with JWKS caching and role checks
- [ ] Terraform for ACR, Container Apps, and managed identity
- [ ] GitHub Actions OIDC deployment
- [ ] Live demo and final README walkthrough

## Cost and cleanup

The intended demo footprint is deliberately small: Container Apps scales to zero, and ACR Basic is the main recurring cost (roughly $5/month). Terraform will own the workload; the Entra app registrations and Terraform state account will need explicit cleanup.

## License

MIT
