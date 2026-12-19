//! Property test: `charge_status`, `is_chargeable` and `charge` always agree.
//!
//! The module name starts with `fuzz` so the CI fuzz job
//! (`cargo test -p subscription fuzz`, with `PROPTEST_CASES=500`) runs it.

extern crate std;

use proptest::prelude::*;

use super::setup::Setup;
use crate::{ChargeStatus, SubStatus};

#[derive(Clone, Copy, Debug)]
enum Finish {
    None,
    Pause,
    Cancel,
    MerchantEnd,
}

fn finish() -> impl Strategy<Value = Finish> {
    prop_oneof![
        6 => Just(Finish::None),
        1 => Just(Finish::Pause),
        1 => Just(Finish::Cancel),
        1 => Just(Finish::MerchantEnd),
    ]
}

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(48)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]

    #[test]
    fn status_is_chargeable_and_charge_agree(
        amount in 1i128..=500,
        interval in 1u32..=2_000,
        periods in 1i128..=6,
        remainder in 0i128..500,
        trial in 0u32..=3_000,
        expires_in in prop::option::of(1u32..=20_000),
        pre_charges in 0usize..=4,
        wait in 0u32..=25_000,
        end in finish(),
    ) {
        let s = Setup::new();
        let cap = periods * amount + remainder % amount;
        // Expiry and trial are mutually exclusive in this generator.
        let id = match (expires_in, trial) {
            (Some(e), 0) => s.client.subscribe_until(
                &s.subscriber, &s.merchant, &s.token.address,
                &amount, &interval, &cap, &0, &(s.ledger() + e),
            ),
            _ => s.client.subscribe(
                &s.subscriber, &s.merchant, &s.token.address,
                &amount, &interval, &cap, &0, &trial,
            ),
        };

        // Charge a few times when due, so exhausted / cap-limited states occur.
        for _ in 0..pre_charges {
            s.advance(interval);
            if s.client.is_chargeable(&id) {
                s.client.charge(&s.merchant, &id);
            }
        }
        s.advance(wait);

        match end {
            Finish::None => {}
            Finish::Pause => {
                if s.sub(id).status == SubStatus::Active {
                    s.client.pause(&s.subscriber, &id);
                }
            }
            Finish::Cancel => {
                let _ = s.client.try_cancel(&s.subscriber, &id);
            }
            Finish::MerchantEnd => {
                let _ = s.client.try_merchant_end(&s.merchant, &id);
            }
        }

        let status = s.client.charge_status(&id);
        let chargeable = s.client.is_chargeable(&id);
        prop_assert_eq!(status == ChargeStatus::Chargeable, chargeable);

        let result = s.client.try_charge(&s.merchant, &id);
        if chargeable {
            // The subscriber holds ample balance and allowance, so a charge
            // that passes every contract check must succeed.
            prop_assert!(result.is_ok(), "chargeable but charge failed: {:?}", result);
        } else {
            prop_assert!(result.is_err(), "status {:?} but charge succeeded", status);
        }
    }
}
