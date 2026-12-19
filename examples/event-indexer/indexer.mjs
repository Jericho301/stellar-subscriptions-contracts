// examples/event-indexer/indexer.mjs
//
// Rebuilds per-subscription status and total_charged purely from the
// subscription contract's events, then compares the result with the on-chain
// views and reports differences.
//
// Events consumed (docs/events.md):
//   subscribed      -> id created, status Active, total_charged 0
//   charged         -> total_charged = data.total_charged; exhausted -> Exhausted
//   paused          -> Paused
//   resumed         -> Active
//   cancelled       -> Cancelled
//   merchant_ended  -> MerchantEnded
// Status codes match SubStatus: 0 Active, 1 Paused, 2 Cancelled, 3 Exhausted,
// then MerchantEnded. plan_associated is not needed for status/total.
//
// Env: SUBSCRIPTION_CONTRACT_ID (required), START_LEDGER (required, e.g. the
// deploy ledger), RPC_URL (default testnet), NETWORK (default testnet),
// SOURCE (optional stellar CLI identity used for read-only simulation).
// No secrets are used. RPC retains events only for a limited window, so start
// inside it or persist state between runs.
//
// Not compiled or run when written; review before use.

import { rpc, scValToNative } from "@stellar/stellar-sdk";
import { execFileSync } from "node:child_process";

const contractId = process.env.SUBSCRIPTION_CONTRACT_ID;
const startLedger = Number(process.env.START_LEDGER);
if (!contractId || !startLedger) {
  console.error("set SUBSCRIPTION_CONTRACT_ID and START_LEDGER");
  process.exit(2);
}
const server = new rpc.Server(process.env.RPC_URL ?? "https://soroban-testnet.stellar.org");
const network = process.env.NETWORK ?? "testnet";
const source = process.env.SOURCE ?? "default";

/** id (string) -> { status, totalCharged (bigint) } */
const state = new Map();

function apply(name, topics, data) {
  const id = String(topics[1]);
  const cur = state.get(id) ?? { status: "Active", totalCharged: 0n };
  switch (name) {
    case "subscribed":
      state.set(id, { status: "Active", totalCharged: 0n });
      return;
    case "charged": {
      // topics: [name, id, merchant]; data: token, amount, total_charged, next, exhausted
      const d = Array.isArray(data) ? data : Object.values(data);
      cur.totalCharged = BigInt(d[2]);
      if (d[4]) cur.status = "Exhausted";
      break;
    }
    case "paused": cur.status = "Paused"; break;
    case "resumed": cur.status = "Active"; break;
    case "cancelled": cur.status = "Cancelled"; break;
    case "merchant_ended": cur.status = "MerchantEnded"; break;
    default: return;
  }
  state.set(id, cur);
}

// 1. Replay events in ledger order, following the cursor.
let cursor;
for (;;) {
  const req = {
    filters: [{ type: "contract", contractIds: [contractId] }],
    limit: 200,
    ...(cursor ? { cursor } : { startLedger }),
  };
  const res = await server.getEvents(req);
  for (const ev of res.events) {
    const topics = ev.topic.map(scValToNative);
    apply(String(topics[0]), topics, scValToNative(ev.value));
  }
  if (res.events.length === 0) break;
  cursor = res.cursor;
}
console.log(`indexed ${state.size} subscription(s) from events`);

// 2. Compare with the on-chain view.
const STATUS = ["Active", "Paused", "Cancelled", "Exhausted", "MerchantEnded"];
let diffs = 0;
for (const [id, local] of state) {
  const out = execFileSync("stellar", [
    "contract", "invoke", "--id", contractId, "--source", source,
    "--network", network, "--send=no", "--", "get_subscription", "--subscription_id", id,
  ], { encoding: "utf8" });
  const chain = JSON.parse(out);
  const chainStatus = typeof chain.status === "number" ? STATUS[chain.status] : String(chain.status);
  const chainTotal = BigInt(chain.total_charged);
  if (chainStatus !== local.status || chainTotal !== local.totalCharged) {
    diffs++;
    console.log(`DIFF id=${id} events=${local.status}/${local.totalCharged} chain=${chainStatus}/${chainTotal}`);
  }
}
console.log(diffs === 0 ? "no differences" : `${diffs} difference(s)`);
process.exit(diffs === 0 ? 0 : 1);
