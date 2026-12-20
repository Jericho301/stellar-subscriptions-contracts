# WebAssembly Size Budget

The WASM bundle size is tracked in CI so that regressions are caught in review rather than after release. This document explains how to measure sizes, what the current budgets are, when it is acceptable to raise a budget, and how the `size-budget-approved` label workflow works.

## Current budgets

Budgets live in [`.github/wasm-size-budget.json`](../.github/wasm-size-budget.json). Each entry records the maximum allowed size (in bytes) for a build artifact, along with a small tolerance for toolchain noise.

The CI job `wasm-size-budget` (defined in `.github/workflows/ci.yml`) compares the sizes produced by the current commit against these budgets. If any artifact exceeds its budget and the pull request does not carry the `size-budget-approved` label, the job fails.

## Measuring sizes locally

Build the WASM artifacts first:

```sh
make wasm
```

Then run the size check:

```sh
scripts/check-wasm-size.sh
```

The script compares the freshly built artifacts against `.github/wasm-size-budget.json` and exits non-zero if any artifact is over budget. This is the same check CI runs, so a clean local run means the `wasm-size-budget` job will pass.

### Useful flags

- `--json` — emit the results as JSON instead of human-readable text. Useful for scripting or for pasting exact numbers into a review comment:

  ```sh
  scripts/check-wasm-size.sh --json
  ```

- `--update` — rewrite `.github/wasm-size-budget.json` with the sizes of the current build. Only use this when you have decided to raise a budget (see below); it is not a way to make a failing check pass.

  ```sh
  scripts/check-wasm-size.sh --update
  ```

These options are mutually exclusive. Unknown options or using both options prints usage and exits with status 2.

Always run `make wasm` before `scripts/check-wasm-size.sh`; the script measures the artifacts on disk and does not build them itself.

## When it is acceptable to raise a budget

A budget increase is a deliberate decision, not a routine fix. Raise a budget only when the size increase is justified and understood:

- **New functionality that requires it.** A feature that genuinely needs more code (a new parser, a new dependency, a new output format) is a valid reason, provided the increase is proportionate and has been considered.
- **A dependency upgrade.** Upstream growth in a dependency can force an increase. Note the dependency and version in the PR description.
- **Toolchain changes.** A new Rust or `wasm-opt` version can shift output size. If the increase is purely toolchain noise, prefer adjusting the tolerance in the budget file over raising the budget itself, and say so in the PR.

It is **not** acceptable to raise a budget to paper over an accidental regression, to avoid investigating an unexpected jump, or simply because the check is red. If you do not know why the size grew, find out before touching the budget file.

When raising a budget, include in the pull request description:

1. The before and after sizes (from `scripts/check-wasm-size.sh --json`).
2. The reason for the increase.
3. What you considered to avoid it (e.g. feature flags, trimming dependencies, build profile changes).

## Updating the budget file

1. Build and measure:

   ```sh
   make wasm
   scripts/check-wasm-size.sh --json
   ```

2. Confirm the new sizes are what you expect and that the increase is justified as described above.
3. Update the budget file:

   ```sh
   scripts/check-wasm-size.sh --update
   ```

4. Review the diff in `.github/wasm-size-budget.json` — it should touch only the artifacts whose sizes actually changed, and the new numbers should match the `--json` output.
5. Commit the updated budget file together with the change that caused the increase.

## The `size-budget-approved` label workflow

The `wasm-size-budget` CI job enforces the budget. When a pull request exceeds a budget:

1. The job fails with a message pointing at this document.
2. If the increase is justified, a maintainer applies the `size-budget-approved` label to the pull request. The label signals that the overage has been reviewed and accepted.
3. With the label present, the `wasm-size-budget` job is allowed to pass even though an artifact is over budget. The label does not change the numbers — it records that a human approved them.
4. Before merging, the budget file should be updated with `scripts/check-wasm-size.sh --update` so that subsequent pull requests are measured against the new baseline. Leaving the budget stale means the next unrelated PR will trip the same check.

Only maintainers should apply `size-budget-approved`. If you believe your change warrants it, say so in the pull request description with the before/after sizes and the justification, and a maintainer will review and label it.

## Summary checklist

- [ ] Ran `make wasm` and `scripts/check-wasm-size.sh` locally.
- [ ] If over budget: explained the increase in the PR description with before/after sizes.
- [ ] If raising a budget: updated `.github/wasm-size-budget.json` via `scripts/check-wasm-size.sh --update` and reviewed the diff.
- [ ] Requested the `size-budget-approved` label from a maintainer when the increase is justified.