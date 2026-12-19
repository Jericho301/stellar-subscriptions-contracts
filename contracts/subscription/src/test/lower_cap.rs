//! `lower_cap`: a subscriber may only decrease a cap, never below
//! `total_charged`, and the allowance follows.

use super::setup::{expect_err, Setup, AMOUNT, CAP, INTERVAL};
use crate::Error;

#[test]
fn lowering_the_cap_updates_the_subscription_and_the_allowance() {
    let s = Setup::new();
    let id = s.subscribe();
    s.client.lower_cap(&s.subscriber, &id, &(5 * AMOUNT));
    assert_eq!(s.client.get_subscription(&id).total_cap, 5 * AMOUNT);
    assert_eq!(s.allowance(), 5 * AMOUNT);
}

#[test]
fn cap_cannot_be_raised_or_left_unchanged() {
    let s = Setup::new();
    let id = s.subscribe();
    expect_err(
        s.client.try_lower_cap(&s.subscriber, &id, &CAP),
        Error::CapNotLowered,
    );
    expect_err(
        s.client.try_lower_cap(&s.subscriber, &id, &(CAP + 1)),
        Error::CapNotLowered,
    );
}

#[test]
fn cap_cannot_drop_below_total_charged() {
    let s = Setup::new();
    let id = s.subscribe();
    s.client.charge(&s.merchant, &id);
    s.advance(INTERVAL);
    s.client.charge(&s.merchant, &id);
    expect_err(
        s.client.try_lower_cap(&s.subscriber, &id, &(AMOUNT)),
        Error::InvalidCap,
    );
    s.client.lower_cap(&s.subscriber, &id, &(2 * AMOUNT));
    assert_eq!(s.client.remaining_cap(&id), 0);
}

#[test]
fn only_the_subscriber_can_lower_and_not_after_cancel() {
    let s = Setup::new();
    let id = s.subscribe();
    expect_err(
        s.client.try_lower_cap(&s.merchant, &id, &AMOUNT),
        Error::NotSubscriber,
    );
    s.client.cancel(&s.subscriber, &id);
    expect_err(
        s.client.try_lower_cap(&s.subscriber, &id, &AMOUNT),
        Error::SubscriptionCancelled,
    );
}
