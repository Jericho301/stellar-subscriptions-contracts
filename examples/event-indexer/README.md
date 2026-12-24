# Event indexer example

`indexer.mjs` replays the subscription contract's events from RPC
(`getEvents`, cursor-paged), rebuilds `status` and `total_charged` for every
subscription id, then calls `get_subscription` through the `stellar` CLI and
prints any id where the two disagree (exit code 1 if any).

Events needed: `subscribed`, `charged`, `paused`, `resumed`, `cancelled`,
`merchant_ended` (field layout in `docs/events.md`).

```
cd examples/event-indexer
npm install        # not run; see below
SUBSCRIPTION_CONTRACT_ID=C... START_LEDGER=123456 SOURCE=my-identity node indexer.mjs
```

Notes:
- Adds a new `package.json` here (dependency `@stellar/stellar-sdk`); no lockfile
  is committed and no other manifest changed.
- RPC only keeps recent events, so a full rebuild needs a start ledger inside
  the retention window or an external archive.
- No secrets are used. Nothing was run when written.
