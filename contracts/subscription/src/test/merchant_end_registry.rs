//! End to end: `merchant_end` reports `MerchantEnded` (4) to a real registry,
//! and the registry mirrors it instead of rejecting it as `InvalidStatus`.

use registry::{RegistryContract, RegistryContractClient, STATUS_ACTIVE, STATUS_MERCHANT_ENDED};
use soroban_sdk::{testutils::Address as _, Address};

use super::setup::Setup;

fn linked() -> (Setup, RegistryContractClient<'static>) {
    let s = Setup::new();
    let index = RegistryContractClient::new(&s.env, &s.env.register(RegistryContract, ()));
    index.initialize(&s.admin);
    // The plan writer is not exercised here, so any address will do.
    index.set_writers(&s.admin, &s.client.address, &Address::generate(&s.env));
    s.client.set_registry(&s.admin, &index.address);
    (s, index)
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
    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 0);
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
    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 1);
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_cancel() {
    let (s, index) = linked();
    let cancelled = s.subscribe();
    let kept = s.subscribe();
    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 2);

    s.client.cancel(&s.subscriber, &cancelled);

    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 1);
    assert_eq!(index.get_stats().active_subscriptions, 1);
    assert!(index.get_active_subscriptions().contains(kept));
}

#[test]
fn subscriber_count_tracks_active_subscribers_after_exhaustion() {
    let (s, index) = linked();
    let exhausted = s.subscribe();
    let kept = s.subscribe();
    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 2);

    s.client.exhaust(&s.subscriber, &exhausted);

    assert_eq!(s.client.get_plan(&s.plan_id).subscriber_count, 1);
    assert_eq!(index.get_stats().active_subscriptions, 1);
    assert!(index.get_active_subscriptions().contains(kept));
}

#[test]
fn merchant_end_removes_subscription_from_plan_index() {
    let (s, index) = linked();
    let plan = s.create_plan();
    let ended = s.subscribe_to_plan(&plan);
    let kept = s.subscribe_to_plan(&plan);

    assert_eq!(s.client.count_by_plan(&plan), 2);
    assert!(s.client.get_by_plan(&plan).contains(ended));

    s.client.merchant_end(&s.merchant, &ended);

    // Registry mirroring still happens.
    assert_eq!(
        index.get_subscription_record(&ended).status,
        STATUS_MERCHANT_ENDED
    );

    // ...but the plan index no longer lists the ended subscription.
    let by_plan = s.client.get_by_plan(&plan);
    assert!(!by_plan.contains(ended));
    assert!(by_plan.contains(kept));
    assert_eq!(s.client.count_by_plan(&plan), 1);

    let page = s.client.get_by_plan_page(&plan, &0, &10);
    assert!(!page.contains(ended));
    assert!(page.contains(kept));
}
