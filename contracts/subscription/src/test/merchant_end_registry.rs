//! End to end against a real registry contract: `merchant_end` reports
//! `MerchantEnded` (4) and is mirrored, and a subscriber's later `cancel`
//! of that merchant-ended subscription is mirrored as `Cancelled` (2)
//! instead of being refused with `AlreadyFinal` (issue #391).

extern crate std;

use plan::{PlanContract, PlanContractClient};
use registry::{
    RegistryContract, RegistryContractClient, STATUS_ACTIVE, STATUS_CANCELLED,
    STATUS_MERCHANT_ENDED,
};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Register as _},
    String,
};

use super::setup::{Setup, AMOUNT, CAP, INTERVAL};
use crate::{events::Cancelled, SubStatus};

/// Everything linked: subscription contract, plan contract and registry, the
/// way scripts/deploy.sh wires them up.
struct Linked {
    s: Setup,
    plans: PlanContractClient<'static>,
    index: RegistryContractClient<'static>,
}

fn linked() -> Linked {
    let s = Setup::new();
    let plans = PlanContractClient::new(&s.env, &s.env.register(PlanContract, ()));
    let index = RegistryContractClient::new(&s.env, &s.env.register(RegistryContract, ()));

    plans.initialize(&s.admin);
    index.initialize(&s.admin);
    index.set_writers(&s.admin, &s.client.address, &plans.address);
    s.client.set_plan_contract(&s.admin, &plans.address);
    s.client.set_registry(&s.admin, &index.address);

    Linked { s, plans, index }
}

impl Linked {
    fn subscribe(&self) -> u64 {
        self.s.subscribe()
    }

    fn create_plan(&self) -> u64 {
        self.plans.create_plan(
            &self.s.merchant,
            &String::from_str(&self.s.env, "Pro"),
            &self.s.token.address,
            &AMOUNT,
            &INTERVAL,
            &CAP,
            &None,
        )
    }

    /// Subscribe against `plan_id` with the plan's exact terms and a cap of
    /// exactly one period, so a single charge exhausts the subscription.
    fn subscribe_to_plan_one_period(&self, plan_id: u64) -> u64 {
        self.s.client.subscribe(
            &self.s.subscriber,
            &self.s.merchant,
            &self.s.token.address,
            &AMOUNT,
            &INTERVAL,
            &AMOUNT,
            &plan_id,
            &0,
        )
    }

    /// Ids of the subscriptions a plan view returns.
    fn plan_view_ids(&self, plan_id: u64) -> std::vec::Vec<u64> {
        self.s
            .client
            .get_by_plan(&plan_id)
            .iter()
            .map(|sub| sub.id)
            .collect()
    }
}

#[test]
fn merchant_end_is_mirrored_in_the_registry_as_status_4() {
    let l = linked();
    let id = l.subscribe();
    assert_eq!(l.index.get_subscription_record(&id).status, STATUS_ACTIVE);

    // Must not fail with RegistryUpdateFailed.
    l.s.client.merchant_end(&l.s.merchant, &id);

    assert_eq!(STATUS_MERCHANT_ENDED, 4);
    assert_eq!(
        l.index.get_subscription_record(&id).status,
        STATUS_MERCHANT_ENDED
    );
    assert_eq!(l.index.get_stats().active_subscriptions, 0);
}

#[test]
fn cancelling_a_merchant_ended_subscription_is_mirrored_as_cancelled() {
    let l = linked();
    let id = l.subscribe();
    l.s.client.merchant_end(&l.s.merchant, &id);
    assert_eq!(
        l.index.get_subscription_record(&id).status,
        STATUS_MERCHANT_ENDED
    );

    // The subscriber cancels the merchant-ended subscription to trigger the
    // allowance clean-up. This must not end with the contracts disagreeing:
    // before issue #391 the registry refused the 4 -> 2 report with
    // AlreadyFinal, so the subscription contract kept status Cancelled while
    // the registry kept MerchantEnded, and the Cancelled event carried
    // registry_updated: false.
    let now = l.s.ledger();
    l.s.client.cancel(&l.s.subscriber, &id);

    assert_eq!(l.s.sub(id).status, SubStatus::Cancelled);
    assert_eq!(l.index.get_subscription_record(&id).status, STATUS_CANCELLED);
    assert_eq!(l.index.get_stats().active_subscriptions, 0);
    assert_eq!(l.index.get_stats().total_subscriptions, 1);

    // The cancellation is listed under the Cancelled status index.
    let cancelled = l
        .index
        .get_sub_records_by_status(&STATUS_CANCELLED, &0, &10);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled.get(0).unwrap(), id);

    // The cancel event reports that the registry recorded the change.
    let expected = Cancelled {
        subscription_id: id,
        subscriber: l.s.subscriber.clone(),
        ledger: now,
        total_charged: 0,
        unused_cap: CAP,
        allowance_updated: true,
        registry_updated: true,
    };
    assert!(l
        .s
        .env
        .events()
        .all()
        .filter_by_contract(&l.s.client.address)
        .contains(&expected.to_xdr(&l.s.env, &l.s.client.address)));
}

#[test]
fn merchant_ended_subscription_is_not_in_get_active_subscriptions() {
    let l = linked();
    let ended = l.subscribe();
    let kept = l.subscribe();

    l.s.client.merchant_end(&l.s.merchant, &ended);

    let active = l.index.get_active_subscriptions();
    assert!(!active.contains(ended));
    assert!(active.contains(kept));
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_cancel() {
    let l = linked();
    let plan = l.create_plan();
    let cancelled = l.subscribe_to_plan_one_period(plan);
    let kept = l.subscribe_to_plan_one_period(plan);
    assert_eq!(l.plans.get_plan(&plan).subscriber_count, 2);

    l.s.client.cancel(&l.s.subscriber, &cancelled);

    assert_eq!(l.plans.get_plan(&plan).subscriber_count, 1);
    assert_eq!(l.index.get_stats().active_subscriptions, 1);
    assert!(l.index.get_active_subscriptions().contains(kept));
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_exhaustion() {
    let l = linked();
    let plan = l.create_plan();
    let exhausted = l.subscribe_to_plan_one_period(plan);
    let kept = l.subscribe_to_plan_one_period(plan);
    assert_eq!(l.plans.get_plan(&plan).subscriber_count, 2);

    l.s.client.charge(&l.s.merchant, &exhausted);

    assert_eq!(l.s.sub(exhausted).status, SubStatus::Exhausted);
    assert_eq!(l.plans.get_plan(&plan).subscriber_count, 1);
    assert_eq!(l.index.get_stats().active_subscriptions, 1);
    assert!(l.index.get_active_subscriptions().contains(kept));
}

#[test]
fn merchant_end_removes_subscription_from_plan_index() {
    let l = linked();
    let plan = l.create_plan();
    let ended = l.subscribe_to_plan_one_period(plan);
    let kept = l.subscribe_to_plan_one_period(plan);

    assert_eq!(l.s.client.count_by_plan(&plan), 2);
    assert!(l.plan_view_ids(plan).contains(&ended));

    l.s.client.merchant_end(&l.s.merchant, &ended);

    // Registry mirroring still happens.
    assert_eq!(
        l.index.get_subscription_record(&ended).status,
        STATUS_MERCHANT_ENDED
    );

    // ...but the plan index no longer lists the ended subscription.
    let by_plan = l.plan_view_ids(plan);
    assert!(!by_plan.contains(&ended));
    assert!(by_plan.contains(&kept));
    assert_eq!(l.s.client.count_by_plan(&plan), 1);

    let page: std::vec::Vec<u64> = l
        .s
        .client
        .get_by_plan_page(&plan, &0, &10)
        .iter()
        .map(|sub| sub.id)
        .collect();
    assert!(!page.contains(&ended));
    assert!(page.contains(&kept));
}
