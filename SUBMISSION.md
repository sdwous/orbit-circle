# OrbitCircle — DoraHacks BUIDL submission package
Hackathon: Stellar Hacks: Full Orbit (https://dorahacks.io/hackathon/stellar-hacks-full-orbit/detail)
Deadline: 29 Dec 2026 (aggregator lists 20:00 UTC = 30 Dec 03:00 WIB — submit well before)

## Project name
OrbitCircle

## Tagline
Arisan, without the group-chat admin — rotating savings circles enforced by a Soroban contract.

## Description (paste-ready)
Rotating savings circles — arisan in Indonesia, ajo/esusu in West Africa, tanda in Latin America, chit funds in India — are how hundreds of millions of people save outside banks. Every member contributes a fixed amount each round; each round one member collects the whole pot, rotating until everyone has had their turn. The weak point has always been trust: an admin holds the cash, and one defaulter can freeze the circle.

OrbitCircle moves that trust into a Soroban smart contract on Stellar:

- **Automatic rotation.** Contributions are escrowed by the contract. The moment the last member pays, the pot is paid to that round's recipient in the same transaction. No admin ever touches the money.
- **Defaulter-proof rounds.** If the round deadline passes with a member unpaid, anyone can call `advance_round`: the collected pot still pays out and the defaulter's on-chain reputation is slashed. One bad actor cannot hold the circle hostage.
- **Portable reputation.** On-time payments, misses, and completed circles build a global 0–1000 score per address that any Stellar app can read — credit history for people banks never scored.
- **Any SEP-41 token.** Circles run in native XLM or stablecoins such as USDC.

## Proof it works (Stellar testnet, live)
- Contract: `CDD44LG3LCOF5U2DG7OHRX653IKIJS6ZALCAY5PN437T22FK2ICOLO6K`
  https://stellar.expert/explorer/testnet/contract/CDD44LG3LCOF5U2DG7OHRX653IKIJS6ZALCAY5PN437T22FK2ICOLO6K
- Deploy tx: `7b3ffa10092e6f91a3d3252cc1807a6e340aab496cdca8b2a6c8879a2bc57cb4`
- A complete 4-member, 4-round circle (10 XLM/member/round, 40 XLM pots) already ran end-to-end on testnet: circle #1 reached phase Completed, pot 0, all four members reputation score 925/1000 (4 on-time, 0 missed, 1 circle completed). Full tx list in demo-result.json.
- Web demo: one click creates four Friendbot wallets and runs a fresh live circle in the browser, every step linked to the explorer.
- Contract tests: 4/4 passing (full rotation pays everyone once; defaulter cannot block payout and loses reputation; guards; leave/cancel before start).

## Links to fill at submit time
- GitHub repo: https://github.com/sdwous/orbit-circle (public, pushed 11 Dec 2026)
- Demo URL: https://orbit-circle.pages.dev (verified 200) · mirror https://sdwous.github.io/orbit-circle/ (verified 200)
- Demo video: https://github.com/sdwous/orbit-circle/releases/download/v1.0-demo/orbitcircle-demo-hd.mp4 (65s, 1920x1080, 13.8 Mbps; release page https://github.com/sdwous/orbit-circle/releases/tag/v1.0-demo)

## Tech
Rust + soroban-sdk 25 (contract, 30 KB WASM), @stellar/stellar-sdk 17.5 (demo script + web app), vanilla JS static frontend, Friendbot testnet wallets.

## Roadmap
Bid-based payout order (chit-fund auction mode) · USDC circles with anchor on/off-ramp · reputation-gated circles · passkey mobile PWA.

## Remaining steps (blockers, exact)
1. DONE 11 Dec: repo public https://github.com/sdwous/orbit-circle
2. DONE: demo https://orbit-circle.pages.dev + mirror https://sdwous.github.io/orbit-circle/ (both 200)
3. DONE: HD video rendered + uploaded as GitHub release asset (link above). YouTube unlisted optional upgrade via browser.
4. DoraHacks: login/register at the hackathon page (site is behind AWS WAF from the VM; cannot be done via curl), create BUIDL with the text above, attach repo/demo/video links, submit before 29 Dec 2026 20:00 UTC.
5. KYC/vermuk only if prize claim requires it (per user: later).
