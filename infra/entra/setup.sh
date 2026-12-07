#!/usr/bin/env bash
set -euo pipefail

source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib.sh"

require_command az
require_command jq
require_az_login

TENANT_ID="$(az account show --query tenantId -o tsv)"
SUBSCRIPTION_ID="$(az account show --query id -o tsv)"
PREFIX="${RESOURCE_PREFIX:-rust-entra-api}"
GITHUB_REPO="${GITHUB_REPO:-gjmoyer/rust-entra-api}"
GITHUB_BRANCH="${GITHUB_BRANCH:-main}"
ROTATE_CLIENT_SECRET="${ROTATE_CLIENT_SECRET:-0}"

log "tenant: $TENANT_ID"
log "subscription: $SUBSCRIPTION_ID"

# --- API application -------------------------------------------------------

API_APP_ID="$(ensure_app "$PREFIX-api")"
API_OBJECT_ID="$(az ad app show --id "$API_APP_ID" --query id -o tsv)"
API_AUDIENCE="api://${API_APP_ID}"

log "configuring API app identifier URI and app roles"
az ad app update \
  --id "$API_APP_ID" \
  --identifier-uris "$API_AUDIENCE" \
  --requested-access-token-version 2 \
  --app-roles "@$ROOT/infra/entra/app-roles.json" \
  -o none

API_SP_ID="$(ensure_service_principal "$API_APP_ID")"
API_READ_ROLE_ID="$(jq -r '.[] | select(.value == "Api.Read") | .id' "$ROOT/infra/entra/app-roles.json")"
API_WRITE_ROLE_ID="$(jq -r '.[] | select(.value == "Api.Write") | .id' "$ROOT/infra/entra/app-roles.json")"
API_ADMIN_ROLE_ID="$(jq -r '.[] | select(.value == "Api.Admin") | .id' "$ROOT/infra/entra/app-roles.json")"

# --- Client application used for local token acquisition -------------------

CLIENT_APP_ID="$(ensure_app "$PREFIX-client")"
CLIENT_OBJECT_ID="$(az ad app show --id "$CLIENT_APP_ID" --query id -o tsv)"
CLIENT_SP_ID="$(ensure_service_principal "$CLIENT_APP_ID")"

CLIENT_SECRET=""
if [[ -f "$ENTRA_OUT" ]]; then
  CLIENT_SECRET="$(jq -r '.clientSecret // empty' "$ENTRA_OUT")"
fi

if [[ -z "$CLIENT_SECRET" || "$ROTATE_CLIENT_SECRET" == "1" ]]; then
  log "creating a client secret for the local demo client"
  CLIENT_SECRET="$(az ad app credential reset \
    --id "$CLIENT_APP_ID" \
    --append \
    --display-name "local-demo" \
    --years 1 \
    --query password -o tsv)"
else
  log "reusing the client secret from $ENTRA_OUT"
fi

ensure_app_role_assignment "$CLIENT_SP_ID" "$API_SP_ID" "$API_READ_ROLE_ID"
ensure_app_role_assignment "$CLIENT_SP_ID" "$API_SP_ID" "$API_WRITE_ROLE_ID"

# --- Deployment application used by GitHub Actions -------------------------

DEPLOY_APP_ID="$(ensure_app "$PREFIX-deploy")"
DEPLOY_OBJECT_ID="$(az ad app show --id "$DEPLOY_APP_ID" --query id -o tsv)"
DEPLOY_SP_ID="$(ensure_service_principal "$DEPLOY_APP_ID")"

# Repositories created after July 2026 use GitHub's immutable OIDC subject
# format, which includes the numeric owner and repository IDs. Keep a
# name-based credential as well so the setup works for older repositories.
GITHUB_SUBJECT="${GITHUB_SUBJECT:-}"
if [[ -z "$GITHUB_SUBJECT" ]] && command -v gh >/dev/null 2>&1; then
  GITHUB_IDS="$(gh api "repos/${GITHUB_REPO}" \
    --jq '[.owner.login, (.owner.id | tostring), .name, (.id | tostring)] | @tsv' 2>/dev/null || true)"
  if [[ -n "$GITHUB_IDS" ]]; then
    IFS=$'\t' read -r OWNER OWNER_ID REPO_NAME REPO_ID <<< "$GITHUB_IDS"
    GITHUB_SUBJECT="repo:${OWNER}@${OWNER_ID}/${REPO_NAME}@${REPO_ID}:ref:refs/heads/${GITHUB_BRANCH}"
  fi
fi
GITHUB_SUBJECT="${GITHUB_SUBJECT:-repo:${GITHUB_REPO}:ref:refs/heads/${GITHUB_BRANCH}}"
GITHUB_SUBJECT_NAME="repo:${GITHUB_REPO}:ref:refs/heads/${GITHUB_BRANCH}"

ensure_federated_credential \
  "$DEPLOY_APP_ID" \
  "github-${GITHUB_BRANCH}" \
  "$GITHUB_SUBJECT"

if [[ "$GITHUB_SUBJECT" != "$GITHUB_SUBJECT_NAME" ]]; then
  ensure_federated_credential \
    "$DEPLOY_APP_ID" \
    "github-${GITHUB_BRANCH}-name" \
    "$GITHUB_SUBJECT_NAME"
fi

# The deployment identity also gets Api.Read so CI can smoke-test the API
# without storing a client secret in GitHub.
ensure_app_role_assignment "$DEPLOY_SP_ID" "$API_SP_ID" "$API_READ_ROLE_ID"

# --- Persist the generated identifiers -------------------------------------

TMP_OUT="$(mktemp)"
jq -n \
  --arg tenantId "$TENANT_ID" \
  --arg subscriptionId "$SUBSCRIPTION_ID" \
  --arg apiAppId "$API_APP_ID" \
  --arg apiObjectId "$API_OBJECT_ID" \
  --arg apiServicePrincipalId "$API_SP_ID" \
  --arg apiAudience "$API_AUDIENCE" \
  --arg apiReadRoleId "$API_READ_ROLE_ID" \
  --arg apiWriteRoleId "$API_WRITE_ROLE_ID" \
  --arg apiAdminRoleId "$API_ADMIN_ROLE_ID" \
  --arg clientAppId "$CLIENT_APP_ID" \
  --arg clientObjectId "$CLIENT_OBJECT_ID" \
  --arg clientServicePrincipalId "$CLIENT_SP_ID" \
  --arg clientSecret "$CLIENT_SECRET" \
  --arg deployAppId "$DEPLOY_APP_ID" \
  --arg deployObjectId "$DEPLOY_OBJECT_ID" \
  --arg deployServicePrincipalId "$DEPLOY_SP_ID" \
  --arg githubRepo "$GITHUB_REPO" \
  --arg githubBranch "$GITHUB_BRANCH" \
  --arg githubSubject "$GITHUB_SUBJECT" \
  '{
    tenantId: $tenantId,
    subscriptionId: $subscriptionId,
    apiAppId: $apiAppId,
    apiObjectId: $apiObjectId,
    apiServicePrincipalId: $apiServicePrincipalId,
    apiAudience: $apiAudience,
    apiReadRoleId: $apiReadRoleId,
    apiWriteRoleId: $apiWriteRoleId,
    apiAdminRoleId: $apiAdminRoleId,
    clientAppId: $clientAppId,
    clientObjectId: $clientObjectId,
    clientServicePrincipalId: $clientServicePrincipalId,
    clientSecret: $clientSecret,
    deployAppId: $deployAppId,
    deployObjectId: $deployObjectId,
    deployServicePrincipalId: $deployServicePrincipalId,
    githubRepo: $githubRepo,
    githubBranch: $githubBranch,
    githubSubject: $githubSubject
  }' > "$TMP_OUT"
chmod 600 "$TMP_OUT"
mv "$TMP_OUT" "$ENTRA_OUT"

# --- Local API configuration ----------------------------------------------

cat > "$ROOT/.env.local" <<EOF
PORT=8080
RUST_LOG=info,rust_entra_api=debug,tower_http=debug
LOG_FORMAT=pretty
AZURE_TENANT_ID=$TENANT_ID
AZURE_API_CLIENT_ID=$API_APP_ID
AZURE_API_AUDIENCE=$API_AUDIENCE
AZURE_REQUIRED_ROLE=Api.Read
AZURE_WRITE_ROLE=Api.Write
AZURE_ADMIN_ROLE=Api.Admin
EOF
chmod 600 "$ROOT/.env.local"

log "wrote $ENTRA_OUT"
log "wrote $ROOT/.env.local"
log "next: ./infra/azure/bootstrap-state.sh"
