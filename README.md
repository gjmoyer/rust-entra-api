# rust-entra-api

[![CI](https://github.com/gjmoyer/rust-entra-api/actions/workflows/ci.yml/badge.svg)](https://github.com/gjmoyer/rust-entra-api/actions/workflows/ci.yml)
[![Deploy](https://github.com/gjmoyer/rust-entra-api/actions/workflows/deploy.yml/badge.svg)](https://github.com/gjmoyer/rust-entra-api/actions/workflows/deploy.yml)

A small, production-minded Rust API that answers a question I had as a .NET developer: **what does a typical ASP.NET Core API look like when it is built in Rust and deployed to Azure?**

The API uses Axum, returns RFC 9457 problem details for application errors, publishes an OpenAPI document, and is secured with Microsoft Entra ID using OAuth 2.0 client credentials and application app roles. The Azure workload is provisioned with Terraform and deployed by GitHub Actions using OIDC, so there are no stored Azure credentials.

**Live demo:** [Swagger UI](https://ca-rustentraapi-dev.blackocean-d6162f2c.eastus2.azurecontainerapps.io/swagger-ui/) ·
[OpenAPI](https://ca-rustentraapi-dev.blackocean-d6162f2c.eastus2.azurecontainerapps.io/api-docs/openapi.json) ·
[Health](https://ca-rustentraapi-dev.blackocean-d6162f2c.eastus2.azurecontainerapps.io/healthz)

> The demo is intentionally locked down. Anonymous requests to `/api/v1/orders` return `401`; use the token script below to call the protected endpoints.

## What it demonstrates

- **Rust web API:** Axum, typed extractors, graceful shutdown, request IDs, and structured logs.
- **Entra ID auth:** RS256 JWT validation against tenant JWKS, app-role authorization, `401`/`403` responses, and `503` when signing keys are unavailable.
- **Azure hosting:** Azure Container Apps with scale-to-zero, ACR image pulls through a user-assigned managed identity.
- **Infrastructure as code:** Terraform with remote state in Azure Storage, plus re-runnable Azure CLI scripts for Entra objects.
- **CI/CD:** GitHub Actions with OIDC federation, no stored Azure secrets, and authenticated post-deploy smoke tests.
- **Tests:** 17 integration tests covering token validation, roles, audience/issuer checks, JWKS failures, and API behavior.

## Architecture

```mermaid
flowchart LR
    subgraph GitHub
        CI[CI<br/>fmt, clippy, test]
        DEPLOY[Deploy<br/>OIDC + Terraform]
    end

    subgraph Entra["Microsoft Entra ID"]
        APIAPP[API app registration<br/>Api.Read / Api.Write / Api.Admin]
        CLIENT[Demo client app<br/>client credentials]
        DEPLOYAPP[Deploy app<br/>GitHub federated credential]
    end

    subgraph Azure
        ACR[Azure Container Registry]
        ACA[Azure Container Apps<br/>Rust + Axum]
        STATE[Terraform state<br/>Azure Storage]
    end

    DEV[Developer] -->|push / pull request| CI
    CLIENT -->|client credentials| Entra
    DEPLOY -->|OIDC, no stored secret| DEPLOYAPP
    DEPLOYAPP -->|scoped role assignments| Azure
    DEPLOY -->|build and push| ACR
    ACR -->|managed identity pull| ACA
    ACA -->|JWKS| Entra
    CLIENT -->|Bearer JWT| ACA
    DEPLOY -->|remote state| STATE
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

## Quick start

Prerequisites: Rust 1.88+, Azure CLI, Terraform 1.17+, `jq`, and an Azure subscription where you can create app registrations and role assignments.

```bash
az login
./infra/entra/setup.sh
./infra/azure/bootstrap-state.sh
./infra/azure/deploy.sh
```

What each step does:

1. **`infra/entra/setup.sh`** creates the API, demo client, and GitHub deployment app registrations; defines the `Api.Read`, `Api.Write`, and `Api.Admin` app roles; assigns roles; creates the GitHub federated credentials; and writes `.env.local` plus `infra/entra/entra.generated.json`.
2. **`infra/azure/bootstrap-state.sh`** creates the Terraform state resource group, storage account, and container, then writes `terraform/backend.hcl` and `terraform/state.generated.json`.
3. **`infra/azure/deploy.sh`** initializes the remote backend, creates the ACR first, builds the image with `az acr build`, and applies the rest of the Terraform stack.

The generated files contain local identifiers and a demo client secret. They are gitignored and are not stored in Terraform state or GitHub. Re-running the Entra setup reuses the existing app registrations by display name; set `ROTATE_CLIENT_SECRET=1` when you want a new local client secret.

## Run locally

After the Entra setup has written `.env.local`:

```bash
cargo run
```

The app loads `.env.local` automatically. Then:

```bash
curl http://localhost:8080/healthz

TOKEN="$(./infra/entra/get-token.sh)"
curl -H "Authorization: Bearer $TOKEN" http://localhost:8080/api/v1/orders
curl -H "Authorization: Bearer $TOKEN" http://localhost:8080/api/v1/me
```

`get-token.sh` logs in as the demo client service principal in an isolated `.azure-demo` CLI profile, so it does not replace your normal `az` session.

Swagger UI is available at <http://localhost:8080/swagger-ui/>, and the raw OpenAPI document at <http://localhost:8080/api-docs/openapi.json>.

### Quality checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
terraform -chdir=terraform fmt -check -recursive
terraform -chdir=terraform validate
```

## API

| Method | Path | Access | Description |
|---|---|---|---|
| `GET` | `/healthz` | Anonymous | Liveness and version information |
| `GET` | `/api/v1/orders` | `Api.Read` | Hard-coded sample orders |
| `GET` | `/api/v1/orders/{id}` | `Api.Read` | One sample order or a `404` problem |
| `POST` | `/api/v1/orders` | `Api.Write` | Validates and echoes a sample order |
| `GET` | `/api/v1/me` | Valid token | Validated token claims |
| `GET` | `/api/v1/admin/summary` | `Api.Admin` | Admin-only sample summary |
| `GET` | `/swagger-ui/` | Anonymous | Swagger UI |
| `GET` | `/api-docs/openapi.json` | Anonymous | OpenAPI 3 document |

Application errors use `application/problem+json`:

```json
{
  "type": "https://httpstatuses.com/404",
  "title": "Not Found",
  "status": 404,
  "detail": "order 9999 was not found"
}
```

A missing, malformed, expired, or wrong-audience token returns `401` with a `WWW-Authenticate` challenge. A valid token without the required app role returns `403`. If the tenant JWKS endpoint cannot be reached, the API returns `503` with `Retry-After` instead of misreporting a dependency outage as an authentication failure.

## Authentication model

The setup uses three app registrations:

- **API app registration** with `Api.Read`, `Api.Write`, and `Api.Admin` application app roles and an App ID URI of `api://<api-client-id>`.
- **Demo client app registration** with a client secret and the `Api.Read` and `Api.Write` roles assigned. The local `get-token.sh` script uses it to request an app-only token.
- **Deployment app registration** with GitHub federated credentials, `Api.Read`, and scoped Azure role assignments. GitHub Actions uses it instead of a stored client secret.

The Rust validator:

- verifies the RS256 signature using the tenant's cached JWKS, with rate-limited refresh for unknown key IDs;
- accepts the tenant's v1 and v2 issuers;
- accepts both audience spellings (`<api-client-id>` and `api://<api-client-id>`);
- checks the tenant ID, expiry, and not-before claims;
- requires `Api.Read` for the read order routes, `Api.Write` for `POST /api/v1/orders`, and `Api.Admin` for the admin route; `/api/v1/me` accepts any valid token.

A decoded app-only token looks like this:

```json
{
  "aud": "<api-client-id>",
  "iss": "https://login.microsoftonline.com/<tenant-id>/v2.0",
  "tid": "<tenant-id>",
  "azp": "<client-app-id>",
  "roles": ["Api.Read"],
  "ver": "2.0"
}
```

## Infrastructure

Terraform owns the Azure workload:

- resource group, ACR Basic, Log Analytics workspace;
- Container Apps environment and Container App;
- user-assigned managed identity and `AcrPull` assignment;
- scoped role assignments for the GitHub deployment identity.

State lives in a dedicated Azure Storage account and uses Entra ID authentication. The storage account keeps Azure's default shared-key and public-network settings for this demo. The deployment identity has:

| Scope | Role |
|---|---|
| Workload resource group | `Contributor` |
| Workload resource group | `Role Based Access Control Administrator` |
| Azure Container Registry | `AcrPush` |
| Terraform state storage account | `Reader` |
| Terraform state storage account | `Storage Blob Data Contributor` |
| API app registration | `Api.Read` app role |

The Container App runs with `min_replicas = 0`, so it scales to zero when idle. ACR Basic is the main recurring cost (roughly $5/month). The live demo has a resource-group budget that sends an alert at 80% of the $20 monthly threshold.

## CI/CD

- **CI** runs on pushes and pull requests: formatting, Clippy with warnings as errors, and the integration test suite.
- **Deploy** runs on pushes to `main` and manual dispatch: Azure OIDC login, Terraform init, a targeted ACR apply, `az acr build`, a full Terraform apply with the commit SHA as the image tag, and smoke tests.

The deploy workflow uses `azure/login@v3` and these repository variables:

| Variable | Source |
|---|---|
| `AZURE_CLIENT_ID` | `deployAppId` |
| `AZURE_TENANT_ID` | `tenantId` |
| `AZURE_SUBSCRIPTION_ID` | `subscriptionId` |
| `AZURE_API_CLIENT_ID` | `apiAppId` |
| `AZURE_DEPLOY_PRINCIPAL_ID` | `deployServicePrincipalId` |
| `TF_STATE_RESOURCE_GROUP` | `terraform/state.generated.json` |
| `TF_STATE_STORAGE_ACCOUNT` | `terraform/state.generated.json` |

They can be configured from the generated files:

```bash
ENTRA=infra/entra/entra.generated.json
STATE=terraform/state.generated.json

gh variable set AZURE_CLIENT_ID --body "$(jq -r .deployAppId "$ENTRA")"
gh variable set AZURE_TENANT_ID --body "$(jq -r .tenantId "$ENTRA")"
gh variable set AZURE_SUBSCRIPTION_ID --body "$(jq -r .subscriptionId "$ENTRA")"
gh variable set AZURE_API_CLIENT_ID --body "$(jq -r .apiAppId "$ENTRA")"
gh variable set AZURE_DEPLOY_PRINCIPAL_ID --body "$(jq -r .deployServicePrincipalId "$ENTRA")"
gh variable set TF_STATE_RESOURCE_GROUP --body "$(jq -r .resourceGroup "$STATE")"
gh variable set TF_STATE_STORAGE_ACCOUNT --body "$(jq -r .storageAccount "$STATE")"
```

The deployment identity has no stored secret. GitHub's OIDC token is exchanged through the app registration's federated credential, and the API smoke test uses the deployment identity's `Api.Read` assignment. The smoke test also verifies that this read-only identity gets `403` on `POST /api/v1/orders`.

## Project layout

```text
src/
  auth/            JWT validation, JWKS cache, Axum extractors
  routes/          health, orders, identity, admin
  config.rs        environment-backed configuration
  error.rs         problem+json responses and auth challenges
  openapi.rs       OpenAPI document
  state.rs         shared application state
tests/api.rs       17 integration tests with a mock JWKS endpoint
infra/entra/       re-runnable Entra app registration scripts
infra/azure/       state bootstrap and deployment scripts
terraform/         Azure workload and remote state configuration
.github/workflows/ CI and OIDC deployment
```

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
- [x] Entra ID app registrations and app-role assignment
- [x] JWT validation with JWKS caching and role checks
- [x] Terraform for ACR, Container Apps, and managed identity
- [x] GitHub Actions OIDC deployment
- [x] Live demo and final README walkthrough

## Cost and cleanup

The demo footprint is deliberately small: Container Apps scales to zero, Log Analytics has a 30-day retention, and ACR Basic is the main recurring cost (roughly $5/month). The live demo also has a resource-group budget that alerts at 80% of $20/month so a runaway job or traffic spike does not go unnoticed.

To remove everything:

```bash
# Azure workload (uses the remote backend and generated variables)
export TF_VAR_tenant_id="$(jq -r .tenantId infra/entra/entra.generated.json)"
export TF_VAR_api_client_id="$(jq -r .apiAppId infra/entra/entra.generated.json)"
export TF_VAR_deploy_principal_id="$(jq -r .deployServicePrincipalId infra/entra/entra.generated.json)"
export TF_VAR_state_storage_account_id="$(jq -r .storageAccountId terraform/state.generated.json)"
terraform -chdir=terraform init -input=false -backend-config=backend.hcl
terraform -chdir=terraform destroy

# Terraform state storage
az group delete --name "$(jq -r .resourceGroup terraform/state.generated.json)" --yes --no-wait

# Entra app registrations
./infra/entra/teardown.sh --yes

rm -rf .azure-demo .env.local
```

The Terraform state account must be deleted separately because Terraform cannot destroy the backend that stores its own state.

## License

MIT
