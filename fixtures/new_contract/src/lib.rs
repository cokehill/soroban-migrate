//! `counter-new` v2.0.0 — the "after" side of the soroban-migrate sample
//! upgrade fixtures. Deliberately mixes additive and breaking changes
//! relative to `counter-old` (v1.0.0) so the diff engine and generators have
//! something real to chew on:
//!
//! - `increment` gained a required `amount` parameter (**breaking**: old
//!   callers passing zero args will fail to encode a call).
//! - `old_get_count` was removed (**breaking**).
//! - `reset` was added (additive).
//! - The persistent counter key was renamed from `COUNT` to `COUNTER`
//!   (**breaking**: needs a migration to move the old value across).
//! - A `CounterConfig` struct, `CounterError` error enum, and
//!   `CounterChanged` event were added (additive).
//!
//! See `fixtures/README.md` for how this relates to the `.wasm` fixtures
//! soroban-migrate is actually tested against in this repo.

#![no_std]

use soroban_sdk::{contract, contracterror, contractevent, contractimpl, contracttype, symbol_short, Address, Env, Symbol};

const COUNTER: Symbol = symbol_short!("COUNTER");
const ADMIN: Symbol = symbol_short!("ADMIN");
const CONFIG: Symbol = symbol_short!("CONFIG");

#[contracttype]
#[derive(Clone)]
pub struct CounterConfig {
    pub max: u32,
    pub step: u32,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum CounterError {
    NotAuthorized = 1,
    Overflow = 2,
}

#[contractevent]
pub struct CounterChanged {
    pub old_value: u32,
    pub new_value: u32,
}

#[contract]
pub struct CounterContract;

#[contractimpl]
impl CounterContract {
    pub fn initialize(env: Env, admin: Address) {
        env.storage().instance().set(&ADMIN, &admin);
        env.storage().persistent().set(&COUNTER, &0u32);
        env.storage().persistent().set(
            &CONFIG,
            &CounterConfig {
                max: u32::MAX,
                step: 1,
            },
        );
    }

    /// Breaking change from v1: now takes an explicit `amount` instead of
    /// always incrementing by 1.
    pub fn increment(env: Env, amount: u32) -> u32 {
        let old_value: u32 = env.storage().persistent().get(&COUNTER).unwrap_or(0);
        let new_value = old_value.saturating_add(amount);
        env.storage().persistent().set(&COUNTER, &new_value);
        CounterChanged {
            old_value,
            new_value,
        }
        .publish(&env);
        new_value
    }

    pub fn get_count(env: Env) -> u32 {
        env.storage().persistent().get(&COUNTER).unwrap_or(0)
    }

    /// New in v2.
    pub fn reset(env: Env) {
        let old_value: u32 = env.storage().persistent().get(&COUNTER).unwrap_or(0);
        env.storage().persistent().set(&COUNTER, &0u32);
        CounterChanged {
            old_value,
            new_value: 0,
        }
        .publish(&env);
    }

    // `old_get_count` intentionally removed in v2 — see fixtures/README.md.
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn increments_by_amount() {
        let env = Env::default();
        let contract_id = env.register(CounterContract, ());
        let client = CounterContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        client.initialize(&admin);
        assert_eq!(client.increment(&5), 5);
        assert_eq!(client.increment(&3), 8);
        assert_eq!(client.get_count(), 8);
    }

    #[test]
    fn reset_zeroes_the_counter() {
        let env = Env::default();
        let contract_id = env.register(CounterContract, ());
        let client = CounterContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        client.initialize(&admin);
        client.increment(&10);
        client.reset();
        assert_eq!(client.get_count(), 0);
    }
}
