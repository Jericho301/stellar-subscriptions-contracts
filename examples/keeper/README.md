# Keeper example

`keeper.sh` is a reference merchant keeper. It pages `due_for_merchant`
(same eligibility as `is_chargeable`), re-checks each id with `charge_status`,
then calls `batch_charge_soft` in chunks of at most 20 (`MAX_BATCH`). Dry-run
by default; set `APPLY=1` to submit. Every result is logged with a timestamp.

Retries are idempotent: a charged subscription is no longer due until its
interval elapses again, so re-running only picks up what failed or is newly due.
Run it from cron or a loop every few minutes.

Required env: `SUBSCRIPTION_CONTRACT_ID`, `MERCHANT`, `SOURCE` (a `stellar keys`
identity). Optional: `NETWORK`, `BATCH_SIZE`. Needs `stellar` and `jq`.
No secrets are read or printed. Nothing was run against a network when written.
