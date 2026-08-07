//! `counter-old` v1.0.0 — the "before" side of the soroban-migrate sample
//! upgrade fixtures. See `fixtures/README.md` for how this relates to
//! `old_contract.wasm` / `new_contract.wasm` in the parent directory.

#![no_std]

use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env, Symbol};

const COUNT: Symbol = symbol_short!("COUNT");
const ADMIN: Symbol = symbol_short!("ADMIN");

#[contract]
pub struct CounterContract;

#[contractimpl]
impl CounterContract {
    pub fn initialize(env: Env, admin: Address) {
        env.storage().instance().set(&ADMIN, &admin);
        env.storage().persistent().set(&COUNT, &0u32);
    }

    pub fn increment(env: Env) -> u32 {
        let mut count: u32 = env.storage().persistent().get(&COUNT).unwrap_or(0);
        count += 1;
        env.storage().persistent().set(&COUNT, &count);
        count
    }

    pub fn get_count(env: Env) -> u32 {
        env.storage().persistent().get(&COUNT).unwrap_or(0)
    }

    /// Legacy alias kept around from an earlier refactor — removed in v2.
    pub fn old_get_count(env: Env) -> u32 {
        env.storage().persistent().get(&COUNT).unwrap_or(0)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn increments() {
        let env = Env::default();
        let contract_id = env.register(CounterContract, ());
        let client = CounterContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        client.initialize(&admin);
        assert_eq!(client.increment(), 1);
        assert_eq!(client.increment(), 2);
        assert_eq!(client.get_count(), 2);
    }
}
