//! If the subscriber lowers the token allowance outside the contract, a batch
//! that needs more than is left fails as a whole and changes nothing.

use soroban_sdk::Vec;

use super::setup::{Setup, AMOUNT};

#[test]
fn lowered_allowance_rolls_back_the_whole_batch() {
    let s = Setup::new();
    let a = s.subscribe();
    let b = s.subscribe();

    // Both subscriptions share the token. Approve only enough for one charge.
    s.token.approve(
        &s.subscriber,
        &s.client.address,
        &AMOUNT,
        &(s.ledger() + 10_000),
    );

    let before_a = s.snapshot(a);
    let before_b = s.snapshot(b);

    let result = s
        .client
        .try_batch_charge(&s.merchant, &Vec::from_array(&s.env, [a, b]));
    assert!(result.is_err());

    // Neither charge, including the one the allowance could cover, persisted.
    assert_eq!(s.snapshot(a), before_a);
    assert_eq!(s.snapshot(b), before_b);
    assert_eq!(s.balance(&s.merchant), 0);
}
