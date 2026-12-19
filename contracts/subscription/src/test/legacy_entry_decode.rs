//! Pins what happens when a `Subscription` written before `trial_ledgers`
//! and `expires_at` existed (commits 8b47ca5 and 680ea32) is read by current
//! code. See `docs/versioning-and-upgrades.md`.
//!
//! ASSUMPTION (not run when written): a `#[contracttype]` struct is stored as
//! a map keyed by field-name `Symbol`, and decoding requires every field to
//! be present, so a missing field makes the read fail rather than default.

use super::setup::Setup;
use crate::storage::DataKey;
use soroban_sdk::{IntoVal, Map, Symbol, Val};

#[test]
fn entry_without_trial_ledgers_and_expires_at_does_not_decode() {
    let s = Setup::new();
    let id = s.subscribe();
    let sub = s.sub(id);
    let env = &s.env;

    // Legacy shape: every current field except `trial_ledgers`/`expires_at`.
    let mut m: Map<Symbol, Val> = Map::new(env);
    m.set(Symbol::new(env, "id"), sub.id.into_val(env));
    m.set(Symbol::new(env, "subscriber"), sub.subscriber.into_val(env));
    m.set(Symbol::new(env, "merchant"), sub.merchant.into_val(env));
    m.set(Symbol::new(env, "token"), sub.token.into_val(env));
    m.set(Symbol::new(env, "amount_per_period"), sub.amount_per_period.into_val(env));
    m.set(Symbol::new(env, "interval_ledgers"), sub.interval_ledgers.into_val(env));
    m.set(Symbol::new(env, "total_cap"), sub.total_cap.into_val(env));
    m.set(Symbol::new(env, "total_charged"), sub.total_charged.into_val(env));
    m.set(Symbol::new(env, "start_ledger"), sub.start_ledger.into_val(env));
    m.set(Symbol::new(env, "last_charge_ledger"), sub.last_charge_ledger.into_val(env));
    m.set(Symbol::new(env, "next_charge_ledger"), sub.next_charge_ledger.into_val(env));
    m.set(Symbol::new(env, "status"), sub.status.into_val(env));
    m.set(Symbol::new(env, "plan_id"), sub.plan_id.into_val(env));

    env.as_contract(&s.client.address, || {
        env.storage().persistent().set(&DataKey::Sub(id), &m);
    });

    assert!(s.client.try_get_subscription(&id).is_err());
}
