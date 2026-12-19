#!/usr/bin/env bash
#
# examples/keeper/keeper.sh
#
# Reference off-chain keeper: finds a merchant's due subscriptions and charges
# them in batches. Dry-run by default.
#
# Flow: page `due_for_merchant` (which applies the same checks as
# `is_chargeable`) until the cursor is null, then submit `batch_charge_soft` in
# chunks of at most MAX_BATCH (20), one chunk per transaction. A snapshot can go
# stale, so each id is re-checked with `charge_status` right before submit and
# failures are logged and retried next run. Re-running is safe: an id that was
# charged is no longer due (interval not elapsed), so it is skipped.
#
# Environment:
#   SUBSCRIPTION_CONTRACT_ID  required
#   MERCHANT                  required, merchant address (G...)
#   SOURCE                    required, `stellar keys` identity of the merchant
#   NETWORK                   default: testnet
#   APPLY                     set to 1 to submit (default: only log)
#   BATCH_SIZE                default 20, max 20
#
# Signing goes through the CLI identity; no secret is read or printed.
# Not compiled or run against a network when written; review before use.

set -euo pipefail

: "${SUBSCRIPTION_CONTRACT_ID:?set SUBSCRIPTION_CONTRACT_ID}"
: "${MERCHANT:?set MERCHANT}"
: "${SOURCE:?set SOURCE to a stellar CLI identity name}"
NETWORK="${NETWORK:-testnet}"
APPLY="${APPLY:-0}"
BATCH_SIZE="${BATCH_SIZE:-20}"
(( BATCH_SIZE >= 1 && BATCH_SIZE <= 20 )) || { echo "BATCH_SIZE must be 1..20" >&2; exit 2; }

for cmd in stellar jq; do
  command -v "${cmd}" >/dev/null 2>&1 || { echo "error: ${cmd} not found on PATH" >&2; exit 1; }
done

log() { echo "$(date -u +%FT%TZ) $*"; }

view() {
  stellar contract invoke --id "${SUBSCRIPTION_CONTRACT_ID}" --source "${SOURCE}" \
    --network "${NETWORK}" --send=no -- "$@"
}

# 1. Collect due ids, following the cursor.
due=()
start=0
while :; do
  res="$(view due_for_merchant --merchant "${MERCHANT}" --start "${start}" --limit 50)"
  # Result is a tuple: [ [ids...], next_position | null ]
  mapfile -t got < <(jq -r '.[0][] | tostring' <<<"${res}")
  (( ${#got[@]} > 0 )) && due+=("${got[@]}")
  next="$(jq -r '.[1] // "null"' <<<"${res}")"
  [[ "${next}" == "null" ]] && break
  start="${next}"
done
log "found ${#due[@]} due subscription(s) for ${MERCHANT}"

# 2. Re-check right before submitting (the view is only a snapshot).
ready=()
for id in "${due[@]}"; do
  status="$(view charge_status --subscription_id "${id}" | jq -r '.')"
  if [[ "${status}" == *Chargeable* ]]; then
    ready+=("${id}")
  else
    log "skip id=${id} status=${status}"
  fi
done

# 3. Charge in batches. batch_charge_soft does not abort the whole batch when
#    one subscription fails, so a bad id cannot block the rest.
i=0
while (( i < ${#ready[@]} )); do
  chunk=("${ready[@]:i:BATCH_SIZE}")
  ids_json="$(printf '%s\n' "${chunk[@]}" | jq -sc '.')"
  if [[ "${APPLY}" != "1" ]]; then
    log "[dry-run] would batch_charge_soft ids=${ids_json}"
  elif out="$(stellar contract invoke --id "${SUBSCRIPTION_CONTRACT_ID}" --source "${SOURCE}" \
      --network "${NETWORK}" -- batch_charge_soft --merchant "${MERCHANT}" \
      --ids "${ids_json}" 2>&1)"; then
    log "charged ids=${ids_json} result=${out}"
  else
    # Safe to retry on the next run: charged ids are no longer due.
    log "FAILED ids=${ids_json} error=${out}"
  fi
  i=$(( i + BATCH_SIZE ))
done
log "done (apply=${APPLY})"
