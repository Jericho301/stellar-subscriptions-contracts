#!/usr/bin/env bash
#
# examples/restore-archived/restore-subscriber.sh
#
# Restore the archived persistent entries that belong to one subscriber, so
# `cancel`, `pause` and `charge` work again. Dry-run by default.
#
# Keys restored (see contracts/subscription/src/storage.rs, `DataKey`):
#   * BySubscriber(<subscriber>)  the subscriber's id index
#   * Sub(<id>)                   one record per subscription id
# The contract instance is not restored here (use `stellar contract restore
# --id <contract>` if it is archived too). Index entries for the merchant or
# plan (ByMerchant, ByPlan) are not touched either.
#
# Usage:
#   SUBSCRIPTION_CONTRACT_ID=C... SOURCE=<stellar-cli-identity> \
#     ./restore-subscriber.sh <subscriber-address> [id ...]
#   Add APPLY=1 to submit the restore transactions.
#
# Environment:
#   SUBSCRIPTION_CONTRACT_ID  required
#   SOURCE                    required, a `stellar keys` identity that pays fees
#   NETWORK                   default: testnet
#   APPLY                     set to 1 to submit (default: print only)
#
# If ids are given they are used as-is. Otherwise the index is restored first
# and ids are read with get_by_subscriber_page (needs jq).
# Secrets are never read or printed here: signing goes through the CLI identity.
#
# Not compiled or run against a network when written; review before use.

set -euo pipefail

: "${SUBSCRIPTION_CONTRACT_ID:?set SUBSCRIPTION_CONTRACT_ID}"
: "${SOURCE:?set SOURCE to a stellar CLI identity name}"
NETWORK="${NETWORK:-testnet}"
APPLY="${APPLY:-0}"

if (( $# < 1 )); then
  echo "usage: $0 <subscriber-address> [id ...]" >&2
  exit 2
fi
SUBSCRIBER="$1"
shift
IDS=("$@")

for cmd in stellar jq; do
  command -v "${cmd}" >/dev/null 2>&1 || { echo "error: ${cmd} not found on PATH" >&2; exit 1; }
done

# Encode a DataKey (a contracttype enum = ScVal vec of [Symbol, payload]).
key_xdr() {
  stellar xdr encode --type ScVal --input json <<<"$1"
}

restore_key() {
  local label="$1" json="$2" xdr
  xdr="$(key_xdr "${json}")"
  if [[ "${APPLY}" != "1" ]]; then
    echo "[dry-run] would restore ${label}"
    return 0
  fi
  echo "restoring ${label}"
  stellar contract restore \
    --id "${SUBSCRIPTION_CONTRACT_ID}" \
    --key-xdr "${xdr}" \
    --durability persistent \
    --source "${SOURCE}" \
    --network "${NETWORK}"
}

restore_key "BySubscriber(${SUBSCRIBER})" \
  "{\"vec\":[{\"symbol\":\"BySubscriber\"},{\"address\":\"${SUBSCRIBER}\"}]}"

if (( ${#IDS[@]} == 0 )); then
  if [[ "${APPLY}" != "1" ]]; then
    echo "[dry-run] pass ids explicitly, or set APPLY=1 so the index can be restored and read"
    exit 0
  fi
  offset=0
  page=50
  while :; do
    out="$(stellar contract invoke --id "${SUBSCRIPTION_CONTRACT_ID}" --source "${SOURCE}" \
      --network "${NETWORK}" --send=no -- get_by_subscriber_page \
      --subscriber "${SUBSCRIBER}" --offset "${offset}" --limit "${page}")"
    mapfile -t got < <(jq -r '.[].id' <<<"${out}")
    (( ${#got[@]} == 0 )) && break
    IDS+=("${got[@]}")
    offset=$(( offset + page ))
  done
  # get_by_subscriber_page reads every Sub record, so any still-archived record
  # fails the call: pass ids explicitly in that case (see README).
fi

for id in "${IDS[@]}"; do
  restore_key "Sub(${id})" "{\"vec\":[{\"symbol\":\"Sub\"},{\"u64\":\"${id}\"}]}"
done
echo "done (${#IDS[@]} subscription entries, apply=${APPLY})"
