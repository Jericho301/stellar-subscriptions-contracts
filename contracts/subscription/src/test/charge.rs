//!
//! Covers wallet-address merchants as well as contract-account merchants
//! (C... addresses) to confirm authorization semantics are identical, and
//! the charge-time transition to Exhausted that clears the plan index.

extern crate std;

use plan::{PlanContract, PlanContractClient};
use soroban_sdk::{
    testutils::{Address as _, Register as _},
    Address, String,
};

use super::setup::{expect_err, Setup, AMOUNT, CAP, INTERVAL};
use crate::{Error, SubStatus};

/// A charge by the merchant the subscription names must move funds and
/// update the subscription, for a plain wallet merchant.
#[test]
fn charge_by_wallet_merchant_succeeds() {
    let s = Setup::new();
    let id = s.subscribe();
    s.client.charge(&s.merchant, &id);

    assert_eq!(s.sub(id).status, SubStatus::Active);
    assert_eq!(s.sub(id).total_charged, AMOUNT);
    assert_eq!(s.balance(&s.merchant), AMOUNT);
}

/// A contract-account merchant (a C... address) is treated exactly like a
/// wallet merchant: its forwarded `charge` call succeeds because the
/// subscription names that contract.
#[test]
fn charge_by_contract_merchant_succeeds() {
    let s = Setup::new();
    let merchant = s.env.register(super::setup::MerchantContract, ());
    let merchant_client = super::setup::MerchantContractClient::new(&s.env, &merchant);
    let id = s.subscribe_with_merchant(&merchant);

    merchant_client.charge(&s.client.address, &id);

    let sub = s.sub(id);
    assert_eq!(sub.status, SubStatus::Active);
    assert_eq!(sub.merchant, merchant);
    assert_eq!(s.balance(&merchant), AMOUNT);
}

/// Only the merchant the subscription names may charge it; anyone else,
/// wallet or contract, is refused with NotMerchant.
#[test]
fn charge_by_any_other_merchant_fails() {
    let s = Setup::new();
    let id = s.subscribe();
    let stranger = Address::generate(&s.env);

    expect_err(
        s.client.try_charge(&stranger, &id),
        Error::NotMerchant,
    );
    assert_eq!(s.sub(id).total_charged, 0);
    assert_eq!(s.balance(&s.merchant), 0);
}

/// A charge that brings `total_charged` to `total_cap` marks the
/// subscription Exhausted, and the exhausted subscription leaves the plan
/// index so the plan views only list open subscriptions.
#[test]
fn charge_to_exhaustion_removes_subscription_from_plan_index() {
    let s = Setup::new();
    let plans = PlanContractClient::new(&s.env, &s.env.register(PlanContract, ()));
    plans.initialize(&s.admin);
    s.client.set_plan_contract(&s.admin, &plans.address);
    let plan_id = plans.create_plan(
        &s.merchant,
        &String::from_str(&s.env, "Pro"),
        &s.token.address,
        &AMOUNT,
        &INTERVAL,
        &CAP,
        &None,
    );
    // A cap of exactly one period, so a single charge exhausts.
    let id = s.client.subscribe(
        &s.subscriber,
        &s.merchant,
        &s.token.address,
        &AMOUNT,
        &INTERVAL,
        &AMOUNT,
        &plan_id,
        &0,
    );

    // Before the charge the subscription is indexed under its plan.
    assert_eq!(s.client.count_by_plan(&plan_id), 1);
    assert_eq!(s.client.get_by_plan(&plan_id).len(), 1);

    s.client.charge(&s.merchant, &id);

    assert_eq!(s.sub(id).status, SubStatus::Exhausted);
    // Exhausted subscriptions no longer appear in the plan views.
    assert_eq!(s.client.count_by_plan(&plan_id), 0);
    assert_eq!(s.client.get_by_plan(&plan_id).len(), 0);
    assert_eq!(s.client.get_by_plan_page(&plan_id, &0, &10).len(), 0);
}
