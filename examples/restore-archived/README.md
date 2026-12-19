# Restore archived subscription entries

`restore-subscriber.sh` restores the persistent entries a subscriber needs
before `cancel`, `pause` or `charge` work again after archival (see
`docs/ttl-and-archival.md`): the `BySubscriber(addr)` index and each `Sub(id)`
record. It builds the ledger keys as ScVal XDR (`stellar xdr encode`) and calls
`stellar contract restore --key-xdr`.

```
SUBSCRIPTION_CONTRACT_ID=C... SOURCE=my-identity \
  ./restore-subscriber.sh G... [id ...]      # dry-run
APPLY=1 ... ./restore-subscriber.sh G... 3 7 # submit
```

- Dry-run by default. Signing uses a `stellar keys` identity; no secret is read.
- If a `Sub(id)` entry is archived, `get_by_subscriber_page` fails, so pass the
  ids explicitly (from your indexer or past events) in that case.
- Does not restore the contract instance, `ByMerchant` or `ByPlan` entries.
- Needs `stellar` and `jq`. Nothing was run against a network when written.
