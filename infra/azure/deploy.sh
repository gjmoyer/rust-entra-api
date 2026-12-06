#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENTRA_FILE="$ROOT/infra/entra/entra.generated.json"
STATE_FILE="$ROOT/terraform/state.generated.json"
BACKEND_FILE="$ROOT/terraform/backend.hcl"

log() {
  printf '==> %s\n' "$*" >&2
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

command -v az >/dev/null 2>&1 || die "Azure CLI (az) is not installed"
command -v terraform >/dev/null 2>&1 || die "Terraform is not installed"
command -v jq >/dev/null 2>&1 || die "jq is not installed"
az account show -o none 2>/dev/null || die "run 'az login' first"

[[ -f "$ENTRA_FILE" ]] || die "missing $ENTRA_FILE; run ./infra/entra/setup.sh"
[[ -f "$STATE_FILE" ]] || die "missing $STATE_FILE; run ./infra/azure/bootstrap-state.sh"
[[ -f "$BACKEND_FILE" ]] || die "missing $BACKEND_FILE; run ./infra/azure/bootstrap-state.sh"

export TF_VAR_tenant_id="$(jq -r '.tenantId' "$ENTRA_FILE")"
export TF_VAR_api_client_id="$(jq -r '.apiAppId' "$ENTRA_FILE")"
export TF_VAR_deploy_principal_id="$(jq -r '.deployServicePrincipalId' "$ENTRA_FILE")"
export TF_VAR_state_storage_account_id="$(jq -r '.storageAccountId' "$STATE_FILE")"

IMAGE_TAG="${IMAGE_TAG:-local-$(date +%Y%m%d-%H%M%S)}"

cd "$ROOT/terraform"
terraform init -input=false -backend-config="$BACKEND_FILE"

# The Container App cannot be created until its image exists, so create the
# registry first, build the image in ACR, then apply the rest of the stack.
terraform apply -auto-approve -target=azurerm_container_registry.main

ACR_NAME="$(terraform output -raw acr_name)"
log "building rust-entra-api:$IMAGE_TAG in $ACR_NAME"
az acr build \
  --registry "$ACR_NAME" \
  --image "rust-entra-api:$IMAGE_TAG" \
  "$ROOT"

log "applying the Container Apps stack"
terraform apply -auto-approve -var "image_tag=$IMAGE_TAG"

API_URL="$(terraform output -raw api_base_url)"
log "API deployed at $API_URL"
log "anonymous health check: curl -fsS $API_URL/healthz"
