# Handling a dependency advisory

CI checks dependencies two ways: `cargo audit` (`.github/workflows/audit.yml`)
and `cargo deny check` (`.github/workflows/deny.yml`, configured in
`deny.toml`). Both read the RustSec advisory database. `cargo deny` also
checks licences, banned crates and registry sources.

Run it locally with `cargo install cargo-deny --locked && cargo deny check`.

## When an advisory fails the build

1. **Read it.** The output links the RustSec entry (`RUSTSEC-YYYY-NNNN`).
   Find out whether the vulnerable code is reachable from the contracts.
2. **Prefer upgrading.** Run `cargo update -p <crate>` or bump the
   `soroban-sdk` version in the workspace `Cargo.toml`, then run `make check`.
3. **If no fixed version exists**, and the affected code is not reachable
   from the contracts, add a reviewed exception to `ignore` in `deny.toml`
   with a comment giving the advisory id, the reason, and a date or condition
   to revisit. Open an issue to track removing it.
4. **Never ignore silently.** An exception without a reason is rejected in
   review. Exceptions in `deny.toml` must not be used to hide a dependency
   that a contract path actually reaches.

## Unmaintained and yanked crates

These fail the deny job. Treat them like advisories: upgrade or replace if
possible, otherwise add a documented exception.

## New licences

If a new dependency brings a licence not in `[licenses] allow`, check it is
compatible with this repository before adding it to the list.

## Reviewed exceptions

The following advisories are ignored in `deny.toml` because the affected
crates are pinned transitively by `soroban-sdk` and no fixed version can be
selected without upgrading the SDK itself. With these exceptions in place,
both the Audit and Deny workflows pass on `main`.

### RUSTSEC-2026-0387 — `crypto-bigint`

- **Affected crate:** `crypto-bigint`
- **Why it is not reachable:** the advisory concerns big-integer arithmetic
  used by the elliptic-curve and signature backends that `soroban-sdk` pulls
  in for host-side signing. The contracts in this workspace never call those
  code paths: they only use the Soroban host functions exposed through
  `soroban-sdk`, and no contract entry point performs big-integer or
  signature verification with `crypto-bigint`.
- **Why it cannot be upgraded:** the version of `crypto-bigint` is selected
  by `soroban-sdk` (and its `curve25519-dalek` / `elliptic-curve` chain), so
  `cargo update -p crypto-bigint` cannot move past the pinned release without
  bumping `soroban-sdk` in the workspace `Cargo.toml`.
- **Revisit:** when the next `soroban-sdk` release that pulls in a fixed
  `crypto-bigint` is adopted, or by 2026-12-31, whichever comes first. Remove
  the `deny.toml` ignore entry once the lockfile resolves a fixed version.

### RUSTSEC-2026-0620 — `curve25519-dalek`

- **Affected crate:** `curve25519-dalek`
- **Why it is not reachable:** the advisory affects curve arithmetic in the
  Ed25519 signing path used by the SDK's host-side tooling. The contracts do
  not perform Ed25519 operations themselves; signature verification is done
  by the Soroban host, and the workspace code never invokes
  `curve25519-dalek` directly.
- **Why it cannot be upgraded:** `curve25519-dalek` is pinned by
  `soroban-sdk`, so `cargo update -p curve25519-dalek` cannot select a fixed
  release without upgrading `soroban-sdk` in the workspace `Cargo.toml`.
- **Revisit:** when the next `soroban-sdk` release that pulls in a fixed
  `curve25519-dalek` is adopted, or by 2026-12-31, whichever comes first.
  Remove the `deny.toml` ignore entry once the lockfile resolves a fixed
  version.
