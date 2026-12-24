//! Instruction cost of walking a subscriber's history, at 10, 100 and 1,000
//! subscriptions.
//!
//! SECURITY.md documents the large-history cost as a known limit but had no
//! concrete number. `get_by_subscriber` itself refuses more than
//! `MAX_LIST_SIZE` (200) entries, so it cannot be measured directly at 1,000;
//! `get_by_subscriber_page`, which has no such ceiling, is used instead to
//! get a comparable per-subscription cost at every size. This is a separate
//! integration test (not part of `src/test`) so it can be run on its own.

use soroban_sdk::{testutils::Address as _, token::StellarAssetClient, Address, Env};
use subscription::{SubscriptionContract, SubscriptionContractClient};
use subscription_plan::{SubscriptionPlanContract, SubscriptionPlanContractClient};
use subscription_registry::{SubscriptionRegistryContract, SubscriptionRegistryContractClient};

fn setup_with_subscriptions(n: u32) -> (Env, SubscriptionContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let subscriber = Address::generate(&env);
    let merchant = Address::generate(&env);
    let token = env.register_stellar_asset_contract_v2(admin.clone());
    StellarAssetClient::new(&env, &token.address()).mint(&subscriber, &1_000_000_000);

    let contract_id = env.register(SubscriptionContract, ());
    let client = SubscriptionContractClient::new(&env, &contract_id);
    client.initialize(&admin);

    for _ in 0..n {
        client.subscribe(
            &subscriber,
            &merchant,
            &token.address(),
            &100,
            &1_000,
            &1_200,
            &0,
            &0,
        );
    }

    (env, client, subscriber)
}

/// CPU instructions consumed by one `get_by_subscriber_page` call that reads
/// all `n` of the subscriber's subscriptions.
fn instruction_cost_of_reading_all(n: u32) -> u64 {
    let (env, client, subscriber) = setup_with_subscriptions(n);
    env.cost_estimate().budget().reset_default();
    let before = env.cost_estimate().budget().cpu_instruction_cost();
    client.get_by_subscriber_page(&subscriber, &0, &n);
    let after = env.cost_estimate().budget().cpu_instruction_cost();
    after - before
}

#[test]
fn instruction_cost_at_10_100_and_1000_subscriptions() {
    let cost_10 = instruction_cost_of_reading_all(10);
    let cost_100 = instruction_cost_of_reading_all(100);
    let cost_1000 = instruction_cost_of_reading_all(1_000);

    std::println!(
        "get_by_subscriber_page instruction cost: n=10 -> {cost_10}, n=100 -> {cost_100}, n=1000 -> {cost_1000}"
    );
    std::println!(
        "approx per-subscription cost: n=10 -> {}, n=100 -> {}, n=1000 -> {}",
        cost_10 / 10,
        cost_100 / 100,
        cost_1000 / 1_000
    );

    // Cost grows with history size, and roughly linearly rather than
    // super-linearly, which is what justifies a flat per-subscriber cap.
    assert!(cost_100 > cost_10);
    assert!(cost_1000 > cost_100);
}

/// CPU instructions, read entries and write entries consumed by a single
/// `batch_charge` call over `MAX_BATCH` (20) subscriptions, with the plan and
/// registry contracts deployed and linked so the registry is called on every
/// charge and its status index is rewritten.
#[test]
fn instruction_cost_of_batch_charge_at_max_batch_with_plan_and_registry() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let subscriber = Address::generate(&env);
    let merchant = Address::generate(&env);
    let token = env.register_stellar_asset_contract_v2(admin.clone());
    StellarAssetClient::new(&env, &token.address()).mint(&subscriber, &1_000_000_000);

    let contract_id = env.register(SubscriptionContract, ());
    let client = SubscriptionContractClient::new(&env, &contract_id);
    client.initialize(&admin);

    let plan_id = env.register(SubscriptionPlanContract, ());
    let plan_client = SubscriptionPlanContractClient::new(&env, &plan_id);
    plan_client.initialize(&admin);

    let registry_id = env.register(SubscriptionRegistryContract, ());
    let registry_client = SubscriptionRegistryContractClient::new(&env, &registry_id);
    registry_client.initialize(&admin);

    client.set_plan_contract(&plan_id);
    client.set_registry_contract(&registry_id);

    let max_batch = subscription::MAX_BATCH;
    let mut ids = soroban_sdk::Vec::new(&env);
    for _ in 0..max_batch {
        let id = client.subscribe(
            &subscriber,
            &merchant,
            &token.address(),
            &100,
            &1_000,
            &1_200,
            &0,
            &0,
        );
        ids.push_back(id);
    }

    env.cost_estimate().budget().reset_default();
    let before_cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let before_reads = env.cost_estimate().budget().read_entries();
    let before_writes = env.cost_estimate().budget().write_entries();

    client.batch_charge(&ids);

    let after_cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let after_reads = env.cost_estimate().budget().read_entries();
    let after_writes = env.cost_estimate().budget().write_entries();

    let cpu = after_cpu - before_cpu;
    let reads = after_reads - before_reads;
    let writes = after_writes - before_writes;

    let cpu_limit = env.cost_estimate().budget().cpu_instruction_limit();
    let read_limit = env.cost_estimate().budget().read_entries_limit();
    let write_limit = env.cost_estimate().budget().write_entries_limit();

    std::println!(
        "batch_charge at MAX_BATCH={max_batch} (plan+registry linked): cpu={cpu} (limit {cpu_limit}, margin {}), reads={reads} (limit {read_limit}, margin {}), writes={writes} (limit {write_limit}, margin {})",
        cpu_limit.saturating_sub(cpu),
        read_limit.saturating_sub(reads),
        write_limit.saturating_sub(writes),
    );

    assert!(cpu <= cpu_limit, "batch_charge CPU cost exceeds budget");
    assert!(reads <= read_limit, "batch_charge read entries exceed budget");
    assert!(writes <= write_limit, "batch_charge write entries exceed budget");
}
