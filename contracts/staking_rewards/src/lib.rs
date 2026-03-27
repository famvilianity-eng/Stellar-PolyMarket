#![no_std]
//! Staking Rewards Distributor — Stella Polymarket
//!
//! - stake(amount)          Lock STELLA tokens; records stake + timestamp.
//! - unstake(amount)        Subject to 7-day unbonding (~100,800 ledgers).
//! - distribute_rewards()   Resolver role splits accumulated fee revenue
//!                          proportionally across all stakers.
//! - claim_rewards()        Transfer caller's accumulated rewards.
//!
//! Zero-float: all amounts are i128 with 7-decimal precision.
//! Auth enforcement: every state-changing fn calls address.require_auth().
//! Storage rent: every write calls extend_ttl.

use soroban_sdk::{contract, contractimpl, contracttype, symbol_short, token, Address, Env};

// ── Constants ─────────────────────────────────────────────────────────────────
const TTL_MIN: u32 = 100;
const TTL_MAX: u32 = 1_000_000;
/// ~7 days at 6-second ledger close time: 7 * 24 * 3600 / 6 = 100_800
const UNBONDING_LEDGERS: u32 = 100_800;

// ── Storage keys ──────────────────────────────────────────────────────────────
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// Admin address — Instance
    Admin,
    /// Resolver address (may call distribute_rewards) — Instance
    Resolver,
    /// STELLA token contract address — Instance
    Token,
    /// Total STELLA staked across all stakers — Instance
    TotalStaked,
    /// Accumulated undistributed fee revenue held by this contract — Instance
    RewardPool,
    /// Per-staker: amount staked — Persistent
    Stake(Address),
    /// Per-staker: ledger sequence at which they staked (for unbonding) — Persistent
    StakeLedger(Address),
    /// Per-staker: claimable reward balance — Persistent
    Reward(Address),
}

// ── Contract ──────────────────────────────────────────────────────────────────
#[contract]
pub struct StakingRewards;

#[contractimpl]
impl StakingRewards {
    // ── Init ──────────────────────────────────────────────────────────────────

    pub fn initialize(env: Env, admin: Address, resolver: Address, token: Address) {
        admin.require_auth();
        assert!(
            !env.storage().instance().has(&DataKey::Admin),
            "already initialized"
        );
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Resolver, &resolver);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::TotalStaked, &0i128);
        env.storage().instance().set(&DataKey::RewardPool, &0i128);
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);
    }

    // ── Staking ───────────────────────────────────────────────────────────────

    /// Lock `amount` STELLA tokens into the contract.
    pub fn stake(env: Env, staker: Address, amount: i128) {
        staker.require_auth();
        assert!(amount > 0, "amount must be positive");

        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(&env, &token).transfer(&staker, &env.current_contract_address(), &amount);

        let prev: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::Stake(staker.clone()))
            .unwrap_or(0);
        let new_stake = prev.checked_add(amount).expect("stake overflow");

        env.storage()
            .persistent()
            .set(&DataKey::Stake(staker.clone()), &new_stake);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Stake(staker.clone()), TTL_MIN, TTL_MAX);

        // Record ledger for unbonding clock (reset on each stake call)
        let ledger = env.ledger().sequence();
        env.storage()
            .persistent()
            .set(&DataKey::StakeLedger(staker.clone()), &ledger);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::StakeLedger(staker.clone()), TTL_MIN, TTL_MAX);

        let total: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::TotalStaked, &(total.checked_add(amount).expect("total overflow")));
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);

        env.events()
            .publish((symbol_short!("Staked"),), (staker, amount));
    }

    /// Unlock `amount` STELLA tokens. Enforces 7-day unbonding period.
    pub fn unstake(env: Env, staker: Address, amount: i128) {
        staker.require_auth();
        assert!(amount > 0, "amount must be positive");

        let staked: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::Stake(staker.clone()))
            .unwrap_or(0);
        assert!(staked >= amount, "insufficient stake");

        // Unbonding check
        let stake_ledger: u32 = env
            .storage()
            .persistent()
            .get(&DataKey::StakeLedger(staker.clone()))
            .unwrap_or(0);
        assert!(
            env.ledger().sequence() >= stake_ledger + UNBONDING_LEDGERS,
            "unbonding period active"
        );

        let new_stake = staked - amount;
        env.storage()
            .persistent()
            .set(&DataKey::Stake(staker.clone()), &new_stake);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Stake(staker.clone()), TTL_MIN, TTL_MAX);

        let total: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::TotalStaked, &total.saturating_sub(amount));
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);

        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(&env, &token).transfer(&env.current_contract_address(), &staker, &amount);

        env.events()
            .publish((symbol_short!("Unstaked"),), (staker, amount));
    }

    // ── Rewards ───────────────────────────────────────────────────────────────

    /// Called by the Resolver to deposit `reward_amount` fee revenue and
    /// distribute it proportionally to all current stakers.
    /// Stakers with zero stake receive nothing.
    /// The reward is credited to each staker's claimable balance.
    pub fn distribute_rewards(env: Env, caller: Address, stakers: soroban_sdk::Vec<Address>, reward_amount: i128) {
        caller.require_auth();
        let resolver: Address = env.storage().instance().get(&DataKey::Resolver).unwrap();
        assert!(caller == resolver, "resolver only");
        assert!(reward_amount > 0, "reward must be positive");

        let total_staked: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        assert!(total_staked > 0, "no stakers");

        // Pull reward tokens into contract
        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(&env, &token).transfer(
            &caller,
            &env.current_contract_address(),
            &reward_amount,
        );

        // Distribute proportionally: reward_i = reward_amount * stake_i / total_staked
        let mut distributed: i128 = 0;
        for staker in stakers.iter() {
            let stake: i128 = env
                .storage()
                .persistent()
                .get(&DataKey::Stake(staker.clone()))
                .unwrap_or(0);
            if stake == 0 {
                continue;
            }
            // i128 mul then div — no floats
            let share = reward_amount
                .checked_mul(stake)
                .expect("share overflow")
                / total_staked;

            let prev_reward: i128 = env
                .storage()
                .persistent()
                .get(&DataKey::Reward(staker.clone()))
                .unwrap_or(0);
            let new_reward = prev_reward.checked_add(share).expect("reward overflow");
            env.storage()
                .persistent()
                .set(&DataKey::Reward(staker.clone()), &new_reward);
            env.storage()
                .persistent()
                .extend_ttl(&DataKey::Reward(staker.clone()), TTL_MIN, TTL_MAX);

            distributed += share;
        }

        // Any dust from integer division stays in the contract as future reward pool
        let pool: i128 = env
            .storage()
            .instance()
            .get(&DataKey::RewardPool)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::RewardPool, &(pool + reward_amount - distributed));
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);

        env.events()
            .publish((symbol_short!("Distribut"),), (caller, reward_amount));
    }

    /// Transfer the caller's accumulated rewards to their wallet.
    pub fn claim_rewards(env: Env, staker: Address) {
        staker.require_auth();

        let reward: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::Reward(staker.clone()))
            .unwrap_or(0);
        assert!(reward > 0, "no rewards to claim");

        env.storage()
            .persistent()
            .set(&DataKey::Reward(staker.clone()), &0i128);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Reward(staker.clone()), TTL_MIN, TTL_MAX);

        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(&env, &token).transfer(&env.current_contract_address(), &staker, &reward);

        env.events()
            .publish((symbol_short!("Claimed"),), (staker, reward));
    }

    // ── Read helpers ──────────────────────────────────────────────────────────

    pub fn get_stake(env: Env, staker: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Stake(staker))
            .unwrap_or(0)
    }

    pub fn get_reward(env: Env, staker: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Reward(staker))
            .unwrap_or(0)
    }

    pub fn get_total_staked(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0)
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Ledger as _},
        Env,
    };

    fn make_token(env: &Env, recipients: &[(&Address, i128)]) -> Address {
        let issuer = Address::generate(env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let sac_client = token::StellarAssetClient::new(env, &sac.address());
        for (addr, amt) in recipients {
            sac_client.mint(addr, amt);
        }
        sac.address()
    }

    fn setup_with(
        staker_balances: &[i128],
    ) -> (Env, StakingRewardsClient<'static>, Address, Address, soroban_sdk::Vec<Address>) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let resolver = Address::generate(&env);

        let mut stakers = soroban_sdk::Vec::new(&env);
        let mut pairs: Vec<(Address, i128)> = Vec::new();
        for &bal in staker_balances {
            let a = Address::generate(&env);
            stakers.push_back(a.clone());
            pairs.push((a, bal));
        }
        // also give resolver tokens for distribute_rewards
        let resolver_bal = 1_000_000_0000000i128;
        let mut all_pairs: Vec<(&Address, i128)> = pairs.iter().map(|(a, b)| (a, *b)).collect();
        all_pairs.push((&resolver, resolver_bal));

        let token = make_token(&env, &all_pairs);
        let contract_id = env.register(StakingRewards, ());
        let client = StakingRewardsClient::new(&env, &contract_id);
        client.initialize(&admin, &resolver, &token);
        (env, client, resolver, token, stakers)
    }

    // ── stake ─────────────────────────────────────────────────────────────────

    #[test]
    fn test_stake_records_balance() {
        let (_, client, _, _, stakers) = setup_with(&[500_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &500_0000000);
        assert_eq!(client.get_stake(&staker), 500_0000000);
        assert_eq!(client.get_total_staked(), 500_0000000);
    }

    #[test]
    #[should_panic(expected = "amount must be positive")]
    fn test_stake_zero_panics() {
        let (_, client, _, _, stakers) = setup_with(&[100_0000000]);
        client.stake(&stakers.get(0).unwrap(), &0);
    }

    // ── unstake ───────────────────────────────────────────────────────────────

    #[test]
    #[should_panic(expected = "unbonding period active")]
    fn test_unstake_before_unbonding_panics() {
        let (_, client, _, _, stakers) = setup_with(&[200_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &200_0000000);
        client.unstake(&staker, &200_0000000); // immediately — must panic
    }

    #[test]
    fn test_unstake_after_unbonding_succeeds() {
        let (env, client, _, _, stakers) = setup_with(&[200_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &200_0000000);
        env.ledger().with_mut(|l| l.sequence_number += UNBONDING_LEDGERS);
        client.unstake(&staker, &200_0000000);
        assert_eq!(client.get_stake(&staker), 0);
        assert_eq!(client.get_total_staked(), 0);
    }

    #[test]
    #[should_panic(expected = "insufficient stake")]
    fn test_unstake_more_than_staked_panics() {
        let (env, client, _, _, stakers) = setup_with(&[100_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &100_0000000);
        env.ledger().with_mut(|l| l.sequence_number += UNBONDING_LEDGERS);
        client.unstake(&staker, &200_0000000);
    }

    // ── distribute_rewards ────────────────────────────────────────────────────

    #[test]
    fn test_rewards_proportional_to_stake() {
        let (_, client, resolver, _, stakers) = setup_with(&[300_0000000, 700_0000000]);
        let s0 = stakers.get(0).unwrap();
        let s1 = stakers.get(1).unwrap();
        client.stake(&s0, &300_0000000);
        client.stake(&s1, &700_0000000);

        client.distribute_rewards(&resolver, &stakers, &100_0000000);

        // s0 gets 30%, s1 gets 70%
        assert_eq!(client.get_reward(&s0), 30_0000000);
        assert_eq!(client.get_reward(&s1), 70_0000000);
    }

    #[test]
    #[should_panic(expected = "resolver only")]
    fn test_distribute_non_resolver_panics() {
        let (env, client, _, _, stakers) = setup_with(&[100_0000000]);
        let rando = Address::generate(&env);
        client.stake(&stakers.get(0).unwrap(), &100_0000000);
        client.distribute_rewards(&rando, &stakers, &10_0000000);
    }

    #[test]
    #[should_panic(expected = "no stakers")]
    fn test_distribute_with_no_stakers_panics() {
        let (_, client, resolver, _, stakers) = setup_with(&[]);
        client.distribute_rewards(&resolver, &stakers, &10_0000000);
    }

    // ── claim_rewards ─────────────────────────────────────────────────────────

    #[test]
    fn test_claim_rewards_clears_balance() {
        let (_, client, resolver, _, stakers) = setup_with(&[1000_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &1000_0000000);
        client.distribute_rewards(&resolver, &stakers, &50_0000000);
        assert_eq!(client.get_reward(&staker), 50_0000000);
        client.claim_rewards(&staker);
        assert_eq!(client.get_reward(&staker), 0);
    }

    #[test]
    #[should_panic(expected = "no rewards to claim")]
    fn test_double_claim_panics() {
        let (_, client, resolver, _, stakers) = setup_with(&[1000_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &1000_0000000);
        client.distribute_rewards(&resolver, &stakers, &50_0000000);
        client.claim_rewards(&staker);
        client.claim_rewards(&staker); // must panic
    }

    #[test]
    #[should_panic(expected = "no rewards to claim")]
    fn test_claim_with_no_rewards_panics() {
        let (_, client, _, _, stakers) = setup_with(&[100_0000000]);
        let staker = stakers.get(0).unwrap();
        client.stake(&staker, &100_0000000);
        client.claim_rewards(&staker);
    }
}
