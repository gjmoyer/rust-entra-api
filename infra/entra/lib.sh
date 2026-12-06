#!/usr/bin/env bash
# Shared helpers for the Entra ID setup scripts.
# This file is sourced; callers are responsible for setting shell options.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENTRA_OUT="${ENTRA_OUT:-$ROOT/infra/entra/entra.generated.json}"

log() {
  printf '==> %s\n' "$*" >&2
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

require_az_login() {
  command -v az >/dev/null 2>&1 || die "Azure CLI (az) is not installed"
  az account show -o none 2>/dev/null || die "run 'az login' first"
}

app_id_by_name() {
  local name="$1"
  az ad app list --display-name "$name" --query "[0].appId" -o tsv
}

ensure_app() {
  local name="$1"
  local app_id

  app_id="$(app_id_by_name "$name")"
  if [[ -z "$app_id" ]]; then
    log "creating app registration: $name" >&2
    app_id="$(az ad app create \
      --display-name "$name" \
      --sign-in-audience AzureADMyOrg \
      --query appId -o tsv)"
  else
    log "using existing app registration: $name ($app_id)" >&2
  fi

  printf '%s\n' "$app_id"
}

ensure_service_principal() {
  local app_id="$1"
  local sp_id

  sp_id="$(az ad sp show --id "$app_id" --query id -o tsv 2>/dev/null || true)"
  if [[ -z "$sp_id" ]]; then
    log "creating service principal for app $app_id" >&2
    sp_id="$(az ad sp create --id "$app_id" --query id -o tsv)"
  fi

  printf '%s\n' "$sp_id"
}

ensure_app_role_assignment() {
  local principal_id="$1"
  local resource_id="$2"
  local role_id="$3"
  local existing

  existing="$(az rest --method GET \
    --url "https://graph.microsoft.com/v1.0/servicePrincipals/${principal_id}/appRoleAssignments" \
    --query "value[?resourceId=='${resource_id}' && appRoleId=='${role_id}'] | length(@)" \
    -o tsv)"

  if [[ "$existing" == "0" ]]; then
    log "assigning app role $role_id to service principal $principal_id" >&2
    az rest --method POST \
      --url "https://graph.microsoft.com/v1.0/servicePrincipals/${principal_id}/appRoleAssignments" \
      --headers "Content-Type=application/json" \
      --body "$(jq -n \
        --arg principalId "$principal_id" \
        --arg resourceId "$resource_id" \
        --arg appRoleId "$role_id" \
        '{principalId: $principalId, resourceId: $resourceId, appRoleId: $appRoleId}')" \
      -o none
  fi
}

ensure_federated_credential() {
  local app_id="$1"
  local name="$2"
  local subject="$3"
  local existing

  existing="$(az ad app federated-credential list --id "$app_id" \
    --query "[?name=='${name}'] | length(@)" -o tsv)"

  if [[ "$existing" == "0" ]]; then
    log "creating GitHub federated credential: $name" >&2
    az ad app federated-credential create \
      --id "$app_id" \
      --parameters "$(jq -n \
        --arg name "$name" \
        --arg subject "$subject" \
        '{
          name: $name,
          issuer: "https://token.actions.githubusercontent.com",
          subject: $subject,
          description: "GitHub Actions OIDC deployment",
          audiences: ["api://AzureADTokenExchange"]
        }')" \
      -o none
  fi
}

require_command() {
  local name="$1"
  command -v "$name" >/dev/null 2>&1 || die "required command not found: $name"
}
