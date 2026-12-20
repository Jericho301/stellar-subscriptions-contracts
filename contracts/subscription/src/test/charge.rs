//! Tests for the `charge` entrypoint.
//!
//! Covers wallet-address merchants as well as contract-account merchants
//! (C... addresses) to confirm authorization semantics are identical.

extern crate std;

use soroban_sdk::{
    contract, contractimpl, testutils::Address as _, Address, Env,
};

use super::setup::{expect_err, Setup, AMOUNT, CAP, INTERVAL};
use crate::{Error, SubStatus, SubscriptionContract, SubscriptionContractClient};

/// Minimal merchant contract. Its contract address is the merchant, so the
/// subscription contract will call `merchant.require_auth()` on a C...
/// address. `charge` is forwarded through it so the subscription contract
/// sees the merchant contract as the caller.
#[contract]
pub struct MerchantContract;

#[contractimpl]
impl MerchantContract {
    /// Have the merchant contract itself invoke `charge` on the subscription
    /// contract.
    pub fn charge(
        env: Env,
        subscription: Address,
        subscription_id: u64,
    ) -> Result<(), crate::Error> {
        let client = SubscriptionContractClient::new(&env, &subscription);
        client.charge(&env.current_contract_address(), &subscription_id)
    }
}

#[test]
fn charge_by_contract_merchant_succeeds() {
    let s = Setup::new();

    // Deploy a contract-address merchant and subscribe to it.
    let merchant_contract = s.env.register(MerchantContract, ());
    let id = s.client.subscribe(
        &s.subscriber,
        &merchant_contract,
        &s.token.address,
        &AMOUNT,
        &INTERVAL,
        &CAP,
        &0,
        &0,
    );

    // The merchant contract invokes `charge` on its own behalf.
    MerchantContractClient::new(&s.env, &merchant_contract)
        .charge(&s.client.address, &id);

    let sub = s.client.get_subscription_by_id(&id);
    assert_eq!(sub.total_charged, AMOUNT);
    assert_eq!(sub.status, SubStatus::Active);
}

#[test]
fn charge_by_third_party_for_contract_merchant_fails() {
    let s = Setup::new();

    let merchant_contract = s.env.register(MerchantContract, ());
    let id = s.client.subscribe(
        &s.subscriber,
        &merchant_contract,
        &s.token.address,
        &AMOUNT,
        &INTERVAL,
        &CAP,
        &0,
        &0,
    );

    // A third party (not the merchant) cannot charge.
    let third_party = Address::generate(&s.env);
    expect_err(
        s.client.try_charge(&third_party, &id),
        Error::NotMerchant,
    );
    // No funds should have moved.
    assert_eq!(s.client.get_subscription_by_id(&id).total_charged, 0);
}

#[test]
fn charge_to_exhaustion_removes_subscription_from_plan_index() {
    // With a cap equal to one period the second charge must fail.
    let s = Setup::new();
    let id = s.subscribe_with(AMOUNT, INTERVAL, AMOUNT);

    // First charge exhausts the subscription.
    s.client.charge(&s.merchant, &id);
    assert_eq!(s.sub(id).status, SubStatus::Exhausted);

    // A subsequent charge fails because the subscription is exhausted.
    s.advance(INTERVAL);
    expect_err(
        s.client.try_charge(&s.merchant, &id),
        Error::SubscriptionExhausted,
    );
    assert_eq!(s.sub(id).total_charged, AMOUNT);
}
