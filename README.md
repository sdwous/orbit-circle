# 🪐 OrbitCircle — Arisan, on Stellar

**Rotating savings circles enforced by a Soroban smart contract: automatic
rotating payouts, defaulter-proof rounds, and portable on-chain reputation.**

Arisan (Indonesia), ajo/esusu (West Africa), tanda (Latin America), chit
funds (India) — rotating savings and credit associations (ROSCAs) are how
hundreds of millions of people save outside banks. The mechanism is simple
and brilliant: every member contributes a fixed amount each round, and each
round one member collects the whole pot, rotating until everyone has had
their turn. The weak point has always been trust: the admin holds the money,
and one defaulter can freeze the circle.

OrbitCircle moves that trust into a Soroban contract on Stellar — the chain
built for payments and stablecoins:

- **Automatic rotation.** Contributions are escrowed by the contract. The
  moment the last member pays, the pot is paid to that round's recipient in
  the same transaction. No admin ever touches the money.
- **Defaulter-proof rounds.** If the round deadline passes with a member
  unpaid, anyone can call `advance_round`: the collected pot still pays out,
  and the defaulter's reputation is slashed. One bad actor cannot hold the
  circle hostage.
- **Portable reputation.** On-time payments, misses, and completed circles
  build a global 0–1000 score per address that any Stellar app can read —
  credit history for people banks never scored.
- **Any SEP-41 token.** Circles run in native XLM or stablecoins like USDC,
  so a circle saves in the currency it trusts.

## Live demo

- Web app: https://orbit-circle.pages.dev
- Contract (testnet): CDD44LG3LCOF5U2DG7OHRX653IKIJS6ZALCAY5PN437T22FK2ICOLO6K
- One click in the web app creates four Friendbot-funded wallets and runs a
  complete 4-round circle in real testnet XLM, with every transaction linked
  to stellar.expert.

## How it works

```
create_circle(creator, name, token, contribution, period_secs, max_members)
join(circle_id, member)          // join order = payout order, host first
start(circle_id)                 // creator starts round 1 (>= 2 members)
contribute(circle_id, member)    // fixed amount; last payer triggers payout
advance_round(circle_id)         // after deadline: settle + slash defaulters
leave / cancel                   // only before start, when no funds are at risk
get_circle / current_recipient / has_contributed / reputation   // views
```

Reputation score: on-time ratio dominates (up to 900), each completed
circle adds +25 (cap +100), a miss is expensive by construction. A brand-new
address starts neutral at 500.

Safety: funds only ever move member → contract escrow → scheduled
recipient. There is no admin withdrawal path. Double contributions,
non-member contributions, joining a full/active circle, and early forced
settlement are all rejected (covered by tests).

## Run it

```bash
# Contract tests (4 tests: full rotation, defaulter, guards, leave/cancel)
cd contracts/orbit-circle && cargo test

# Build the WASM
cargo build --target wasm32v1-none --release

# End-to-end testnet demo: deploy + 4 wallets + full circle + reputations
npm install
node scripts/demo.mjs

# Web app (static)
npx serve web
```

## Why Stellar

ROSCAs need cheap, fast, final payments in stable value — exactly Stellar's
home turf. Soroban gives the escrow/rotation logic, SEP-41 gives
stablecoin contributions, and sub-cent fees mean a 10 XLM arisan round costs
fractions of a cent to enforce — cheaper than the bus fare to the admin's
house.

## Roadmap

- Bid-based payout order (members bid a discount for earlier pots — the
  classic chit-fund auction) as an optional circle mode.
- SEP-41 USDC circles with anchor on/off-ramp links for cash-in/out.
- Reputation-gated circles (minimum score to join) and score-based seat
  ordering.
- Mobile-first PWA with passkey wallets so members never see a seed phrase.

MIT licensed. Built for Stellar Hacks: Full Orbit — the 2026 Year in Review
Hackathon. Testnet demo only; not financial advice.
