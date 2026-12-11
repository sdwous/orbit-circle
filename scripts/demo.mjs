// OrbitCircle end-to-end testnet demo.
// Deploys the contract (if CONTRACT_ID not set), funds 4 demo members via
// Friendbot, runs a full 4-round arisan circle in native XLM, and prints
// every transaction hash for verification on stellar.expert.
import {
  Keypair, Networks, TransactionBuilder, Operation, Address, Contract,
  nativeToScVal, scValToNative, rpc, BASE_FEE, xdr,
} from "@stellar/stellar-sdk";
import { readFileSync, writeFileSync, existsSync } from "node:fs";

const RPC_URL = "https://soroban-testnet.stellar.org";
const PASSPHRASE = Networks.TESTNET;
const NATIVE_SAC = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
const server = new rpc.Server(RPC_URL);
const log = [];
const say = (m) => { console.log(m); log.push(m); };

async function friendbot(pub) {
  const r = await fetch(`https://friendbot.stellar.org/?addr=${pub}`);
  if (!r.ok && r.status !== 400) throw new Error(`friendbot ${r.status}`);
}

async function send(kp, op) {
  const account = await server.getAccount(kp.publicKey());
  let tx = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: PASSPHRASE })
    .addOperation(op).setTimeout(120).build();
  tx = await server.prepareTransaction(tx);
  tx.sign(kp);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") throw new Error(JSON.stringify(sent.errorResult));
  let res = await server.getTransaction(sent.hash);
  for (let i = 0; i < 40 && res.status === "NOT_FOUND"; i++) {
    await new Promise((r) => setTimeout(r, 1500));
    res = await server.getTransaction(sent.hash);
  }
  if (res.status !== "SUCCESS") throw new Error(`tx ${sent.hash} ${res.status}`);
  return { hash: sent.hash, returnValue: res.returnValue };
}

const invoke = (contractId, method, ...args) =>
  Operation.invokeContractFunction({ contract: contractId, function: method, args });
const addr = (a) => new Address(a).toScVal();
const u64 = (n) => nativeToScVal(BigInt(n), { type: "u64" });
const u32 = (n) => nativeToScVal(n, { type: "u32" });
const i128 = (n) => nativeToScVal(BigInt(n), { type: "i128" });
const str = (s) => nativeToScVal(s, { type: "string" });

async function main() {
  const members = ["Sari (host)", "Budi", "Citra", "Dedi"].map((name) => ({
    name, kp: Keypair.random(),
  }));
  for (const m of members) {
    await friendbot(m.kp.publicKey());
    say(`${m.name}: ${m.kp.publicKey()}`);
  }

  let contractId = process.env.CONTRACT_ID;
  if (!contractId) {
    const wasm = readFileSync(new URL("../contracts/orbit-circle/target/wasm32v1-none/release/orbit_circle.wasm", import.meta.url));
    const up = await send(members[0].kp, Operation.uploadContractWasm({ wasm }));
    const wasmHash = scValToNative(up.returnValue);
    say(`wasm uploaded: ${up.hash}`);
    const salt = Buffer.alloc(32, 7);
    const create = await send(members[0].kp, Operation.createCustomContract({
      address: new Address(members[0].kp.publicKey()),
      wasmHash: Buffer.from(wasmHash, "hex"),
      salt,
    }));
    contractId = Address.fromScVal(create.returnValue).toString();
    say(`contract deployed: ${contractId} (tx ${create.hash})`);
  }
  say(`CONTRACT_ID=${contractId}`);

  const CONTRIBUTION = 100_000_000; // 10 XLM in stroops
  const created = await send(members[0].kp, invoke(contractId, "create_circle",
    addr(members[0].kp.publicKey()), str("Arisan Orbit Demo"), addr(NATIVE_SAC),
    i128(CONTRIBUTION), u64(3600), u32(4)));
  const circleId = Number(scValToNative(created.returnValue));
  say(`circle #${circleId} created, 10 XLM/round (tx ${created.hash})`);

  for (const m of members.slice(1)) {
    const r = await send(m.kp, invoke(contractId, "join", u64(circleId), addr(m.kp.publicKey())));
    say(`${m.name} joined slot ${scValToNative(r.returnValue)} (tx ${r.hash})`);
  }
  const started = await send(members[0].kp, invoke(contractId, "start", u64(circleId)));
  say(`circle started (tx ${started.hash})`);

  for (let round = 1; round <= 4; round++) {
    for (const m of members) {
      const r = await send(m.kp, invoke(contractId, "contribute", u64(circleId), addr(m.kp.publicKey())));
      say(`round ${round}: ${m.name} contributed 10 XLM (tx ${r.hash})`);
    }
    say(`round ${round}: pot 40 XLM paid to ${members[round - 1].name}`);
  }

  // Read back final state + reputations (simulation, no fee).
  const view = async (method, ...args) => {
    const account = await server.getAccount(members[0].kp.publicKey());
    const tx = new TransactionBuilder(account, { fee: BASE_FEE, networkPassphrase: PASSPHRASE })
      .addOperation(invoke(contractId, method, ...args)).setTimeout(60).build();
    const sim = await server.simulateTransaction(tx);
    return scValToNative(sim.result.retval);
  };
  const circle = await view("get_circle", u64(circleId));
  say(`final phase: ${JSON.stringify(circle.phase)} pot=${circle.pot}`);
  for (const m of members) {
    const rep = await view("reputation", addr(m.kp.publicKey()));
    say(`${m.name} reputation: score=${rep.score} on_time=${rep.on_time} missed=${rep.missed} completed=${rep.circles_completed}`);
  }

  const out = { contractId, circleId, members: members.map((m) => ({ name: m.name, publicKey: m.kp.publicKey() })), log };
  writeFileSync(new URL("../demo-result.json", import.meta.url), JSON.stringify(out, null, 2));
  say("DEMO OK — full rotation completed on testnet");
}

main().catch((e) => { console.error("FAILED:", e.message); process.exit(1); });
