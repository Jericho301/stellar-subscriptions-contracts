# Mutation testing run and triage procedure (issue #447)

Status: the run and survivor triage have NOT been done. The authoring
environment had no Rust toolchain. Someone with one must run the steps below.

1. Confirm the baseline is green: `cargo test --workspace`.
2. Install: `cargo install cargo-mutants`.
3. Run: `cargo mutants --workspace --timeout 300` (config: `.cargo/mutants.toml`).
4. Read `mutants.out/missed.txt`. For each survivor, either add a test that
   fails on the mutant, or add an `exclude_re` entry in `.cargo/mutants.toml`
   and a row in the accepted-survivors table in `docs/mutants.md` with a reason.
5. Re-run until the weekly job (`.github/workflows/mutants.yml`) passes.
