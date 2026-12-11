use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

struct Setup {
    env: Env,
    client: OrbitCircleClient<'static>,
    token: Address,
    members: [Address; 4],
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(OrbitCircle, ());
    let client = OrbitCircleClient::new(&env, &contract_id);
    let issuer = Address::generate(&env);
    let token = env.register_stellar_asset_contract_v2(issuer).address();
    let members = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];
    let sac = StellarAssetClient::new(&env, &token);
    for m in &members {
        sac.mint(m, &10_000);
    }
    Setup { env, client, token, members }
}

fn balance(s: &Setup, who: &Address) -> i128 {
    TokenClient::new(&s.env, &s.token).balance(who)
}

#[test]
fn full_rotation_pays_everyone_once() {
    let s = setup();
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Arisan Keluarga"),
        &s.token,
        &100,
        &3600,
        &4,
    );
    for m in &s.members[1..] {
        s.client.join(&id, m);
    }
    s.client.start(&id);

    // 4 rounds x 4 members x 100 = each member pays 400, receives 400 once.
    for round in 1..=4u32 {
        assert_eq!(
            s.client.current_recipient(&id),
            Some(s.members[(round - 1) as usize].clone())
        );
        for m in &s.members {
            s.client.contribute(&id, m);
        }
    }
    let circle = s.client.get_circle(&id);
    assert_eq!(circle.phase, Phase::Completed);
    assert_eq!(circle.pot, 0);
    for m in &s.members {
        assert_eq!(balance(&s, m), 10_000);
        let rep = s.client.reputation(m);
        assert_eq!(rep.on_time, 4);
        assert_eq!(rep.missed, 0);
        assert_eq!(rep.circles_completed, 1);
        assert_eq!(rep.score, 925); // 900 ratio + 25 completion bonus
    }
}

#[test]
fn defaulter_cannot_block_payout_and_loses_reputation() {
    let s = setup();
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Arisan Kantor"),
        &s.token,
        &100,
        &3600,
        &4,
    );
    for m in &s.members[1..] {
        s.client.join(&id, m);
    }
    s.client.start(&id);

    // Member 3 refuses to pay round 1.
    for m in [&s.members[0], &s.members[1], &s.members[2]] {
        s.client.contribute(&id, m);
    }
    // Too early to force settlement.
    assert!(s.client.try_advance_round(&id).is_err());
    // Deadline passes -> anyone advances; recipient still gets the 300 pot.
    s.env.ledger().with_mut(|l| l.timestamp += 3601);
    s.client.advance_round(&id);
    assert_eq!(balance(&s, &s.members[0]), 10_000 - 100 + 300);
    let rep = s.client.reputation(&s.members[3]);
    assert_eq!(rep.missed, 1);
    assert_eq!(rep.score, 0);
    let circle = s.client.get_circle(&id);
    assert_eq!(circle.round, 2);
    assert_eq!(circle.phase, Phase::Active);
}

#[test]
fn guards() {
    let s = setup();
    // Invalid params.
    assert!(s
        .client
        .try_create_circle(
            &s.members[0],
            &String::from_str(&s.env, "x"),
            &s.token,
            &0,
            &3600,
            &4,
        )
        .is_err());
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Guarded"),
        &s.token,
        &100,
        &3600,
        &2,
    );
    // Duplicate join.
    assert!(s.client.try_join(&id, &s.members[0]).is_err());
    s.client.join(&id, &s.members[1]);
    // Full.
    assert!(s.client.try_join(&id, &s.members[2]).is_err());
    s.client.start(&id);
    // Double contribution.
    s.client.contribute(&id, &s.members[0]);
    assert!(s.client.try_contribute(&id, &s.members[0]).is_err());
    // Non-member cannot contribute.
    assert!(s.client.try_contribute(&id, &s.members[2]).is_err());
    // Unknown circle.
    assert!(s.client.try_get_circle(&999).is_err());
}

#[test]
fn leave_and_cancel_before_start() {
    let s = setup();
    let id = s.client.create_circle(
        &s.members[0],
        &String::from_str(&s.env, "Batal"),
        &s.token,
        &50,
        &60,
        &4,
    );
    s.client.join(&id, &s.members[1]);
    s.client.leave(&id, &s.members[1]);
    assert_eq!(s.client.get_circle(&id).members.len(), 1);
    // Cannot start alone.
    assert!(s.client.try_start(&id).is_err());
    s.client.cancel(&id);
    assert_eq!(s.client.get_circle(&id).phase, Phase::Cancelled);
    // Nobody lost money.
    for m in &s.members {
        assert_eq!(balance(&s, m), 10_000);
    }
}
