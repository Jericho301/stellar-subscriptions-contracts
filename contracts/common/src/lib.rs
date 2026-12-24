#![no_std]
#![warn(missing_docs)]
//! Constants shared by the subscription, plan and registry contracts.
//!
//! Keeping these in one place means a change to the ledger-time assumption
//! is made once, not in each contract's `storage.rs`.

/// Ledgers in one day, assuming a ledger closes about every five seconds
/// (86 400 s / 5 s = 17 280).
pub const DAY_IN_LEDGERS: u32 = 17_280;

/// Ledgers an instance-storage extension adds: 30 days. A deployment whose
/// subscriptions bill monthly may see no call for weeks, so every contract
/// uses the same value.
pub const INSTANCE_BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;

/// Instance TTL is re-extended once it falls below this many ledgers.
pub const INSTANCE_LIFETIME_THRESHOLD: u32 = INSTANCE_BUMP_AMOUNT - DAY_IN_LEDGERS;

/// Ledgers a persistent-entry extension adds: 30 days.
pub const PERSISTENT_BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;

/// Persistent TTL is re-extended once it falls below this many ledgers.
pub const PERSISTENT_LIFETIME_THRESHOLD: u32 = PERSISTENT_BUMP_AMOUNT - DAY_IN_LEDGERS;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_bump_is_30_days_for_every_contract() {
        assert_eq!(INSTANCE_BUMP_AMOUNT, 30 * DAY_IN_LEDGERS);
        assert_eq!(INSTANCE_LIFETIME_THRESHOLD, 29 * DAY_IN_LEDGERS);
    }

    #[test]
    fn persistent_bump_is_30_days() {
        assert_eq!(PERSISTENT_BUMP_AMOUNT, 30 * DAY_IN_LEDGERS);
        assert_eq!(PERSISTENT_LIFETIME_THRESHOLD, 29 * DAY_IN_LEDGERS);
    }

    #[test]
    fn day_is_17280_ledgers() {
        assert_eq!(DAY_IN_LEDGERS, 86_400 / 5);
    }
}
