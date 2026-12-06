#!/usr/bin/env bash
set -euo pipefail

source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib.sh"

require_command az
require_command jq

[[ -f "$ENTRA_OUT" ]] || die "run ./infra/entra/setup.sh first"

TENANT_ID="$(jq -r '.tenantId' "$ENTRA_OUT")"
CLIENT_APP_ID="$(jq -r '.clientAppId' "$ENTRA_OUT")"
CLIENT_SECRET="$(jq -r '.clientSecret' "$ENTRA_OUT")"
API_AUDIENCE="$(jq -r '.apiAudience' "$ENTRA_OUT")"

[[ -n "$CLIENT_SECRET" && "$CLIENT_SECRET" != "null" ]] || die "no client secret in $ENTRA_OUT; rerun setup with ROTATE_CLIENT_SECRET=1"

# Use an isolated Azure CLI profile so the demo service principal does not
# replace the developer's normal az login session.
export AZURE_CONFIG_DIR="${AZURE_CONFIG_DIR:-$ROOT/.azure-demo}"
mkdir -p "$AZURE_CONFIG_DIR"

az login \
  --service-principal \
  --username "$CLIENT_APP_ID" \
  --password "$CLIENT_SECRET" \
  --tenant "$TENANT_ID" \
  --allow-no-subscriptions \
  -o none

az account get-access-token \
  --resource "$API_AUDIENCE" \
  --query accessToken \
  -o tsv
