# Upgrade path for data written before `trial_ledgers` and `expires_at`

`Subscription` gained `expires_at` (commit `8b47ca5`, #139) and
`trial_ledgers` (commit `680ea32`, #144) after the first deployment.
`#[contracttype]` structs are stored as maps keyed by field name, and
decoding expects every field of the current struct to be present.

## Is in-place upgrade supported?

No. Two independent reasons:

1. No contract has an upgrade entry point (see
   [versioning-and-upgrades.md](versioning-and-upgrades.md)), so Wasm cannot be
   replaced at an existing address at all.
2. Even if it could, entries written with the old field set lack the two
   fields and are expected to fail to decode (pinned by
   `test/legacy_entry_decode.rs`; written without being run, so verify).
   Subscriptions in such an instance would be unreadable and uncharged.

## Procedure: redeploy

1. Deploy new plan, registry and subscription instances and link them
   (`set_registry`, `set_plan_contract`, `set_writers`).
2. Stop new sign-ups on the old instance. Existing subscribers keep their token
   allowance toward the old contract; let them run off or cancel.
3. Have subscribers re-subscribe on the new instance. Old state is not moved;
   if history is needed, rebuild it off-chain from events.
4. Revoke or let lapse the allowance granted to the old contract.
