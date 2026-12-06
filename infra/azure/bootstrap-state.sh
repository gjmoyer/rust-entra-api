#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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
command -v jq >/dev/null 2>&1 || die "jq is not installed"
az account show -o none 2>/dev/null || die "run 'az login' first"

LOCATION="${AZURE_LOCATION:-eastus2}"
SUBSCRIPTION_ID="$(az account show --query id -o tsv)"

if [[ -f "$STATE_FILE" ]]; then
  STATE_RG="${TF_STATE_RESOURCE_GROUP:-$(jq -r '.resourceGroup' "$STATE_FILE")}"
  STATE_STORAGE="${TF_STATE_STORAGE_ACCOUNT:-$(jq -r '.storageAccount' "$STATE_FILE")}"
  STATE_CONTAINER="${TF_STATE_CONTAINER:-$(jq -r '.container' "$STATE_FILE")}"
  STATE_KEY="${TF_STATE_KEY:-$(jq -r '.key' "$STATE_FILE")}"
  log "reusing Terraform state configuration from $STATE_FILE"
else
  STATE_RG="${TF_STATE_RESOURCE_GROUP:-rg-rustentraapi-tfstate}"
  STATE_STORAGE="${TF_STATE_STORAGE_ACCOUNT:-sttfstate$(openssl rand -hex 3)}"
  STATE_CONTAINER="${TF_STATE_CONTAINER:-tfstate}"
  STATE_KEY="${TF_STATE_KEY:-rust-entra-api.tfstate}"
fi

log "creating resource group $STATE_RG in $LOCATION"
az group create --name "$STATE_RG" --location "$LOCATION" -o none

if az storage account show --name "$STATE_STORAGE" --resource-group "$STATE_RG" -o none 2>/dev/null; then
  log "storage account $STATE_STORAGE already exists"
else
  log "creating storage account $STATE_STORAGE"
  az storage account create \
    --name "$STATE_STORAGE" \
    --resource-group "$STATE_RG" \
    --location "$LOCATION" \
    --sku Standard_LRS \
    --kind StorageV2 \
    --min-tls-version TLS1_2 \
    --allow-blob-public-access false \
    --https-only true \
    -o none
fi

STORAGE_ID="$(az storage account show \
  --name "$STATE_STORAGE" \
  --resource-group "$STATE_RG" \
  --query id -o tsv)"

# Terraform's azurerm backend uses Entra ID (not the shared key) to read and
# write state, so the signed-in user needs data-plane access to the container.
USER_ID="$(az ad signed-in-user show --query id -o tsv 2>/dev/null || true)"
if [[ -n "$USER_ID" ]]; then
  EXISTING="$(az role assignment list \
    --scope "$STORAGE_ID" \
    --assignee "$USER_ID" \
    --role "Storage Blob Data Contributor" \
    --query "length(@)" -o tsv)"
  if [[ "$EXISTING" == "0" ]]; then
    log "granting Storage Blob Data Contributor to the signed-in user"
    az role assignment create \
      --assignee-object-id "$USER_ID" \
      --assignee-principal-type User \
      --role "Storage Blob Data Contributor" \
      --scope "$STORAGE_ID" \
      -o none
  fi
else
  log "warning: could not resolve the signed-in user; grant Storage Blob Data Contributor on $STORAGE_ID manually"
fi

ACCOUNT_KEY="$(az storage account keys list \
  --account-name "$STATE_STORAGE" \
  --resource-group "$STATE_RG" \
  --query "[0].value" -o tsv)"

az storage container create \
  --name "$STATE_CONTAINER" \
  --account-name "$STATE_STORAGE" \
  --account-key "$ACCOUNT_KEY" \
  -o none

cat > "$BACKEND_FILE" <<EOF
resource_group_name  = "$STATE_RG"
storage_account_name = "$STATE_STORAGE"
container_name       = "$STATE_CONTAINER"
key                  = "$STATE_KEY"
use_azuread_auth     = true
use_cli              = true
EOF

TMP_STATE="$(mktemp)"
jq -n \
  --arg subscriptionId "$SUBSCRIPTION_ID" \
  --arg location "$LOCATION" \
  --arg resourceGroup "$STATE_RG" \
  --arg storageAccount "$STATE_STORAGE" \
  --arg container "$STATE_CONTAINER" \
  --arg key "$STATE_KEY" \
  --arg storageAccountId "$STORAGE_ID" \
  '{
    subscriptionId: $subscriptionId,
    location: $location,
    resourceGroup: $resourceGroup,
    storageAccount: $storageAccount,
    container: $container,
    key: $key,
    storageAccountId: $storageAccountId
  }' > "$TMP_STATE"
mv "$TMP_STATE" "$STATE_FILE"

log "wrote $BACKEND_FILE"
log "wrote $STATE_FILE"
log "next: ./infra/azure/deploy.sh"
