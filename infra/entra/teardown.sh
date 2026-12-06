#!/usr/bin/env bash
set -euo pipefail

source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib.sh"

require_command az
require_command jq

[[ -f "$ENTRA_OUT" ]] || die "nothing to delete: $ENTRA_OUT does not exist"

if [[ "${1:-}" != "--yes" ]]; then
  printf 'Delete the Entra app registrations in %s? [y/N] ' "$ENTRA_OUT" >&2
  read -r answer
  [[ "$answer" == "y" || "$answer" == "Y" ]] || die "aborted"
fi

for key in apiAppId clientAppId deployAppId; do
  app_id="$(jq -r ".${key} // empty" "$ENTRA_OUT")"
  if [[ -n "$app_id" && "$app_id" != "null" ]]; then
    log "deleting service principal and app registration for $key ($app_id)"
    az ad sp delete --id "$app_id" -o none 2>/dev/null || true
    az ad app delete --id "$app_id" -o none 2>/dev/null || true
  fi
done

rm -f "$ENTRA_OUT"
log "removed $ENTRA_OUT"
log "the local .azure-demo profile and .env.local were left in place"
