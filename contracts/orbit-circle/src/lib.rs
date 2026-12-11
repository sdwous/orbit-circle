//! OrbitCircle — rotating savings circles (arisan / ROSCA) on Stellar.
//!
//! A circle is a group of members who each contribute a fixed amount every
//! round. Each round the whole pot is paid out to one member, rotating until
//! every member has received it exactly once — the savings discipline of
//! arisan, enforced by a Soroban contract instead of a group-chat admin.
//!
//! Safety properties:
//! - Funds are escrowed by the contract; nobody (not even the creator) can
//!   withdraw another member's contribution.
//! - Payout is automatic the moment the last contribution of a round lands.
//! - A defaulter cannot hold the circle hostage: after the round deadline
//!   anyone can call `advance_round`, the collected pot still pays out, and
//!   the defaulter's on-chain reputation is slashed.
//! - Reputation (on-time / missed / completed circles) is global per address
//!   and readable by any other app — portable credit history for the
//!   underbanked.

#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, Env, String, Vec,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    CircleNotFound = 1,
    InvalidParams = 2,
    CircleFull = 3,
    AlreadyMember = 4,
    NotMember = 5,
    WrongPhase = 6,
    AlreadyContributed = 7,
    NotCreator = 8,
    TooFewMembers = 9,
    RoundNotExpired = 10,
    AlreadyStarted = 11,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    /// Accepting members.
    Open,
    /// Rounds are running.
    Active,
    /// Every member has received the pot.
    Completed,
    /// Cancelled by the creator before starting.
    Cancelled,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Circle {
    pub id: u64,
    pub name: String,
    pub creator: Address,
    /// SEP-41 token used for contributions (e.g. native XLM SAC or USDC).
    pub token: Address,
    /// Fixed contribution per member per round, in token base units.
    pub contribution: i128,
    /// Seconds each round stays open before `advance_round` is allowed.
    pub period_secs: u64,
    pub max_members: u32,
    pub members: Vec<Address>,
    pub phase: Phase,
    /// Current round, 1-based. Recipient of round r is members[r - 1].
    pub round: u32,
    pub round_deadline: u64,
    /// Amount escrowed for the current round so far.
    pub pot: i128,
    pub created_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reputation {
    pub on_time: u32,
    pub missed: u32,
    pub circles_completed: u32,
    /// 0..=1000. Starts neutral at 500 for a brand-new address.
    pub score: u32,
}

#[contracttype]
enum DataKey {
    CircleCount,
    Circle(u64),
    /// (circle_id, round, member) -> contributed?
    Contributed(u64, u32, Address),
    Reputation(Address),
}

const DAY_LEDGERS: u32 = 17_280; // ~5s ledgers
const TTL_EXTEND: u32 = 90 * DAY_LEDGERS;
const TTL_THRESHOLD: u32 = 30 * DAY_LEDGERS;

fn bump(env: &Env, key: &DataKey) {
    env.storage()
        .persistent()
        .extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND);
}

fn load_circle(env: &Env, id: u64) -> Result<Circle, Error> {
    let key = DataKey::Circle(id);
    let circle: Circle = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(Error::CircleNotFound)?;
    bump(env, &key);
    Ok(circle)
}

fn save_circle(env: &Env, circle: &Circle) {
    let key = DataKey::Circle(circle.id);
    env.storage().persistent().set(&key, circle);
    bump(env, &key);
}

fn load_reputation(env: &Env, who: &Address) -> Reputation {
    env.storage()
        .persistent()
        .get(&DataKey::Reputation(who.clone()))
        .unwrap_or(Reputation {
            on_time: 0,
            missed: 0,
            circles_completed: 0,
            score: 500,
        })
}

fn save_reputation(env: &Env, who: &Address, rep: &Reputation) {
    let key = DataKey::Reputation(who.clone());
    env.storage().persistent().set(&key, rep);
    bump(env, &key);
}

/// Recompute the 0..=1000 score: on-time ratio dominates, completed circles
/// add a small bonus, each miss is expensive.
fn rescore(rep: &mut Reputation) {
    let total = rep.on_time + rep.missed;
    let ratio = if total == 0 {
        500
    } else {
        (rep.on_time as u64 * 900 / total as u64) as u32
    };
    let bonus = core::cmp::min(rep.circles_completed * 25, 100);
    rep.score = core::cmp::min(ratio + bonus, 1000);
}

#[contract]
pub struct OrbitCircle;

#[contractimpl]
impl OrbitCircle {
    /// Create a new circle. The creator is automatically member #1 and
    /// receives the first pot (classic arisan: the host goes first).
    pub fn create_circle(
        env: Env,
        creator: Address,
        name: String,
        token: Address,
        contribution: i128,
        period_secs: u64,
        max_members: u32,
    ) -> Result<u64, Error> {
        creator.require_auth();
        if contribution <= 0 || period_secs == 0 || !(2..=50).contains(&max_members) {
            return Err(Error::InvalidParams);
        }
        let count_key = DataKey::CircleCount;
        let id: u64 = env.storage().persistent().get(&count_key).unwrap_or(0) + 1;
        env.storage().persistent().set(&count_key, &id);
        bump(&env, &count_key);

        let mut members = Vec::new(&env);
        members.push_back(creator.clone());
        let circle = Circle {
            id,
            name,
            creator,
            token,
            contribution,
            period_secs,
            max_members,
            members,
            phase: Phase::Open,
            round: 0,
            round_deadline: 0,
            pot: 0,
            created_at: env.ledger().timestamp(),
        };
        save_circle(&env, &circle);
        env.events()
            .publish((soroban_sdk::symbol_short!("created"), id), circle.contribution);
        Ok(id)
    }

    /// Join an open circle. Join order is the payout order.
    pub fn join(env: Env, circle_id: u64, member: Address) -> Result<u32, Error> {
        member.require_auth();
        let mut circle = load_circle(&env, circle_id)?;
        if circle.phase != Phase::Open {
            return Err(Error::WrongPhase);
        }
        if circle.members.contains(&member) {
            return Err(Error::AlreadyMember);
        }
        if circle.members.len() >= circle.max_members {
            return Err(Error::CircleFull);
        }
        circle.members.push_back(member.clone());
        let slot = circle.members.len();
        save_circle(&env, &circle);
        env.events()
            .publish((soroban_sdk::symbol_short!("joined"), circle_id), member);
        Ok(slot)
    }

    /// Leave before the circle starts (no funds are at risk yet).
    pub fn leave(env: Env, circle_id: u64, member: Address) -> Result<(), Error> {
        member.require_auth();
        let mut circle = load_circle(&env, circle_id)?;
        if circle.phase != Phase::Open {
            return Err(Error::WrongPhase);
        }
        let pos = circle
            .members
            .iter()
            .position(|m| m == member)
            .ok_or(Error::NotMember)?;
        circle.members.remove(pos as u32);
        save_circle(&env, &circle);
        Ok(())
    }

    /// Creator starts round 1. Requires at least 2 members.
    pub fn start(env: Env, circle_id: u64) -> Result<(), Error> {
        let mut circle = load_circle(&env, circle_id)?;
        circle.creator.require_auth();
        if circle.phase != Phase::Open {
            return Err(Error::AlreadyStarted);
        }
        if circle.members.len() < 2 {
            return Err(Error::TooFewMembers);
        }
        circle.phase = Phase::Active;
        circle.round = 1;
        circle.round_deadline = env.ledger().timestamp() + circle.period_secs;
        save_circle(&env, &circle);
        env.events()
            .publish((soroban_sdk::symbol_short!("started"), circle_id), circle.round);
        Ok(())
    }

    /// Creator cancels before start. No contributions exist yet, so there is
    /// nothing to refund.
    pub fn cancel(env: Env, circle_id: u64) -> Result<(), Error> {
        let mut circle = load_circle(&env, circle_id)?;
        circle.creator.require_auth();
        if circle.phase != Phase::Open {
            return Err(Error::WrongPhase);
        }
        circle.phase = Phase::Cancelled;
        save_circle(&env, &circle);
        Ok(())
    }

    /// Contribute this round's fixed amount. When the last member pays, the
    /// pot is paid out to this round's recipient in the same transaction.
    pub fn contribute(env: Env, circle_id: u64, member: Address) -> Result<i128, Error> {
        member.require_auth();
        let mut circle = load_circle(&env, circle_id)?;
        if circle.phase != Phase::Active {
            return Err(Error::WrongPhase);
        }
        if !circle.members.contains(&member) {
            return Err(Error::NotMember);
        }
        let key = DataKey::Contributed(circle_id, circle.round, member.clone());
        if env.storage().persistent().get::<_, bool>(&key).unwrap_or(false) {
            return Err(Error::AlreadyContributed);
        }
        token::Client::new(&env, &circle.token).transfer(
            &member,
            &env.current_contract_address(),
            &circle.contribution,
        );
        env.storage().persistent().set(&key, &true);
        bump(&env, &key);
        circle.pot += circle.contribution;

        let mut rep = load_reputation(&env, &member);
        rep.on_time += 1;
        rescore(&mut rep);
        save_reputation(&env, &member, &rep);

        env.events().publish(
            (soroban_sdk::symbol_short!("paid"), circle_id, circle.round),
            member,
        );

        if circle.pot >= circle.contribution * circle.members.len() as i128 {
            Self::settle_round(&env, &mut circle);
        } else {
            save_circle(&env, &circle);
        }
        Ok(circle.pot)
    }

    /// After the round deadline anyone can force settlement: the collected
    /// pot pays out to the scheduled recipient and every defaulter's
    /// reputation is slashed. The circle can never be held hostage.
    pub fn advance_round(env: Env, circle_id: u64) -> Result<(), Error> {
        let mut circle = load_circle(&env, circle_id)?;
        if circle.phase != Phase::Active {
            return Err(Error::WrongPhase);
        }
        if env.ledger().timestamp() < circle.round_deadline {
            return Err(Error::RoundNotExpired);
        }
        for member in circle.members.iter() {
            let key = DataKey::Contributed(circle_id, circle.round, member.clone());
            let paid = env.storage().persistent().get::<_, bool>(&key).unwrap_or(false);
            if !paid {
                let mut rep = load_reputation(&env, &member);
                rep.missed += 1;
                rescore(&mut rep);
                save_reputation(&env, &member, &rep);
                env.events().publish(
                    (soroban_sdk::symbol_short!("missed"), circle_id, circle.round),
                    member,
                );
            }
        }
        Self::settle_round(&env, &mut circle);
        Ok(())
    }

    fn settle_round(env: &Env, circle: &mut Circle) {
        let recipient = circle.members.get(circle.round - 1).unwrap();
        let amount = circle.pot;
        if amount > 0 {
            token::Client::new(env, &circle.token).transfer(
                &env.current_contract_address(),
                &recipient,
                &amount,
            );
        }
        env.events().publish(
            (soroban_sdk::symbol_short!("payout"), circle.id, circle.round),
            (recipient, amount),
        );
        circle.pot = 0;
        if circle.round >= circle.members.len() {
            circle.phase = Phase::Completed;
            for member in circle.members.iter() {
                let mut rep = load_reputation(env, &member);
                rep.circles_completed += 1;
                rescore(&mut rep);
                save_reputation(env, &member, &rep);
            }
            env.events()
                .publish((soroban_sdk::symbol_short!("done"), circle.id), circle.round);
        } else {
            circle.round += 1;
            circle.round_deadline = env.ledger().timestamp() + circle.period_secs;
        }
        save_circle(env, circle);
    }

    // ---- Views -----------------------------------------------------------

    pub fn get_circle(env: Env, circle_id: u64) -> Result<Circle, Error> {
        load_circle(&env, circle_id)
    }

    pub fn circle_count(env: Env) -> u64 {
        env.storage()
            .persistent()
            .get(&DataKey::CircleCount)
            .unwrap_or(0)
    }

    pub fn has_contributed(env: Env, circle_id: u64, round: u32, member: Address) -> bool {
        env.storage()
            .persistent()
            .get::<_, bool>(&DataKey::Contributed(circle_id, round, member))
            .unwrap_or(false)
    }

    /// Who receives the pot in the current round (None when not active).
    pub fn current_recipient(env: Env, circle_id: u64) -> Option<Address> {
        let circle = load_circle(&env, circle_id).ok()?;
        if circle.phase != Phase::Active {
            return None;
        }
        circle.members.get(circle.round - 1)
    }

    pub fn reputation(env: Env, who: Address) -> Reputation {
        load_reputation(&env, &who)
    }
}

#[cfg(test)]
mod test;
