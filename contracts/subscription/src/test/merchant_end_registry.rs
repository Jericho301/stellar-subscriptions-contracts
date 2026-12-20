//! End to end: `merchant_end` reports `MerchantEnded` (4) to a real registry,
//! and the registry mirrors it instead of rejecting it as `InvalidStatus`.

use plan::{PlanContract, PlanContractClient};
use registry::{RegistryContract, RegistryContractClient, STATUS_ACTIVE, STATUS_MERCHANT_ENDED};
use soroban_sdk::{testutils::Address as _, Address, String};

use super::setup::{Setup, AMOUNT, CAP, INTERVAL};

fn linked() -> (Setup, RegistryContractClient<'static>) {
    let s = Setup::new();
    let index = RegistryContractClient::new(&s.env, &s.env.register(RegistryContract, ()));
    index.initialize(&s.admin);
    // The plan writer is not exercised here, so any address will do.
    index.set_writers(&s.admin, &s.client.address, &Address::generate(&s.env));
    s.client.set_registry(&s.admin, &index.address);
    (s, index)
}

struct FullLinked {
    s: Setup,
    index: RegistryContractClient<'static>,
    plans: PlanContractClient<'static>,
    plan_id: u64,
}

/// Deploys all three contracts (subscription, plan, registry) and links them.
/// Creates one default plan matching Setup's AMOUNT/INTERVAL/CAP/token/merchant.
fn linked_with_plan() -> FullLinked {
    let s = Setup::new();

    let plans = PlanContractClient::new(&s.env, &s.env.register(PlanContract, ()));
    plans.initialize(&s.admin);
    s.client.set_plan_contract(&s.admin, &plans.address);

    let index = RegistryContractClient::new(&s.env, &s.env.register(RegistryContract, ()));
    index.initialize(&s.admin);
    index.set_writers(&s.admin, &s.client.address, &plans.address);
    s.client.set_registry(&s.admin, &index.address);

    let plan_id = plans.create_plan(
        &s.merchant,
        &String::from_str(&s.env, "Default"),
        &s.token.address,
        &AMOUNT,
        &INTERVAL,
        &CAP,
        &None,
    );

    FullLinked {
        s,
        index,
        plans,
        plan_id,
    }
}

impl FullLinked {
    /// Subscribe to the default plan.
    fn subscribe(&self) -> u64 {
        self.s.client.subscribe(
            &self.s.subscriber,
            &self.s.merchant,
            &self.s.token.address,
            &AMOUNT,
            &INTERVAL,
            &CAP,
            &self.plan_id,
            &0,
        )
    }

    /// Subscribe to an arbitrary plan id.
    fn subscribe_to_plan(&self, plan_id: u64) -> u64 {
        self.s.client.subscribe(
            &self.s.subscriber,
            &self.s.merchant,
            &self.s.token.address,
            &AMOUNT,
            &INTERVAL,
            &CAP,
            &plan_id,
            &0,
        )
    }

    /// Create a new plan via the plan contract and return its id.
    fn create_plan(&self) -> u64 {
        self.plans.create_plan(
            &self.s.merchant,
            &String::from_str(&self.s.env, "Extra"),
            &self.s.token.address,
            &AMOUNT,
            &INTERVAL,
            &CAP,
            &None,
        )
    }

    /// Exhaust a subscription by charging it until total_charged == total_cap.
    fn exhaust(&self, id: u64) {
        loop {
            let sub = self.s.client.get_subscription_by_id(&id);
            if sub.total_charged >= sub.total_cap {
                break;
            }
            self.s.client.charge(&self.s.merchant, &id);
            self.s.advance(INTERVAL);
        }
    }
}

#[test]
fn merchant_end_is_mirrored_in_the_registry_as_status_4() {
    let (s, index) = linked();
    let id = s.subscribe();
    assert_eq!(index.get_subscription_record(&id).status, STATUS_ACTIVE);

    // Must not fail with RegistryUpdateFailed.
    s.client.merchant_end(&s.merchant, &id);

    assert_eq!(STATUS_MERCHANT_ENDED, 4);
    assert_eq!(
        index.get_subscription_record(&id).status,
        STATUS_MERCHANT_ENDED
    );
    assert_eq!(index.get_stats().active_subscriptions, 0);
}

#[test]
fn merchant_ended_subscription_is_not_in_get_active_subscriptions() {
    let (s, index) = linked();
    let ended = s.subscribe();
    let kept = s.subscribe();

    s.client.merchant_end(&s.merchant, &ended);

    let active = index.get_active_subscriptions();
    assert!(!active.contains(ended));
    assert!(active.contains(kept));
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_cancel() {
    let f = linked_with_plan();
    let cancelled = f.subscribe();
    let kept = f.subscribe();

    f.s.client.cancel(&f.s.subscriber, &cancelled);

    // The cancelled subscription is gone from the active registry listing.
    assert_eq!(f.index.get_stats().active_subscriptions, 1);
    assert!(f.index.get_active_subscriptions().contains(kept));
    // The plan-index count tracks only non-final subscriptions.
    assert_eq!(f.s.client.count_by_plan(&f.plan_id), 1);
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_exhaustion() {
    let f = linked_with_plan();
    let exhausted = f.subscribe();
    let kept = f.subscribe();

    f.exhaust(exhausted);

    // Exhausted subscription is removed from active registry and plan index.
    assert_eq!(f.index.get_stats().active_subscriptions, 1);
    assert!(f.index.get_active_subscriptions().contains(kept));
    assert_eq!(f.s.client.count_by_plan(&f.plan_id), 1);
}

#[test]
fn subscriber_count_decrements_after_merchant_end() {
    let f = linked_with_plan();
    let ended = f.subscribe();
    let kept = f.subscribe();

    f.s.client.merchant_end(&f.s.merchant, &ended);

    // Ended subscription is removed from the active registry listing.
    assert_eq!(f.index.get_stats().active_subscriptions, 1);
    assert!(f.index.get_active_subscriptions().contains(kept));
    // The plan index no longer lists the ended subscription.
    assert_eq!(f.s.client.count_by_plan(&f.plan_id), 1);
}

#[test]
fn merchant_end_removes_subscription_from_plan_index() {
    let f = linked_with_plan();
    let plan = f.create_plan();
    let ended = f.subscribe_to_plan(plan);
    let kept = f.subscribe_to_plan(plan);

    assert_eq!(f.s.client.count_by_plan(&plan), 2);
    assert!(f.s.client.get_by_plan(&plan).contains(ended));

    f.s.client.merchant_end(&f.s.merchant, &ended);

    // Registry mirroring still happens.
    assert_eq!(
        f.index.get_subscription_record(&ended).status,
        STATUS_MERCHANT_ENDED
    );

    // ...but the plan index no longer lists the ended subscription.
    let by_plan = f.s.client.get_by_plan(&plan);
    assert!(!by_plan.contains(ended));
    assert!(by_plan.contains(kept));
    assert_eq!(f.s.client.count_by_plan(&plan), 1);

    let page = f.s.client.get_by_plan_page(&plan, &0, &10);
    assert!(!page.contains(ended));
    assert!(page.contains(kept));
}

// ── Issue #390: registry_updated flag in MerchantEnded event ─────────────────

#[test]
fn merchant_end_emits_registry_updated_true_when_registry_accepts() {
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::Event;
    use crate::events::MerchantEnded;

    let (s, _index) = linked();
    let id = s.subscribe();
    s.client.charge(&s.merchant, &id);

    s.client.merchant_end(&s.merchant, &id);

    let events = s.env.events().all().filter_by_contract(&s.client.address);
    let sub = s.client.get_subscription_by_id(&id);
    assert_eq!(
        events,
        [MerchantEnded {
            subscription_id: id,
            merchant: s.merchant.clone(),
            token: s.token.address.clone(),
            amount_per_period: AMOUNT,
            total_charged: sub.total_charged,
            registry_updated: true,
        }
        .to_xdr(&s.env, &s.client.address)]
    );
}

#[test]
fn merchant_end_emits_registry_updated_false_when_registry_refuses() {
    use soroban_sdk::testutils::Events as _;
    use soroban_sdk::Event;
    use crate::events::MerchantEnded;
    use super::mock_registry::{MockRegistry, MockRegistryClient};

    let s = Setup::new();
    // Link the mock registry and arm it to refuse the update.
    let mock = MockRegistryClient::new(&s.env, &s.env.register(MockRegistry, ()));
    s.client.set_registry(&s.admin, &mock.address);
    let id = s.subscribe();
    // Arm after subscribe so registration succeeds; only the update fails.
    mock.arm();

    // merchant_end must succeed despite the registry refusal.
    s.client.merchant_end(&s.merchant, &id);

    let events = s.env.events().all().filter_by_contract(&s.client.address);
    assert_eq!(
        events,
        [MerchantEnded {
            subscription_id: id,
            merchant: s.merchant.clone(),
            token: s.token.address.clone(),
            amount_per_period: AMOUNT,
            total_charged: 0,
            registry_updated: false,
        }
        .to_xdr(&s.env, &s.client.address)]
    );
}
