#![no_std]
//! Treasury Multi-sig — Stella Polymarket
//!
//! M-of-N approval scheme for treasury withdrawals.
//!
//! - propose_withdrawal(recipient, amount, memo) → proposal_id
//! - approve_withdrawal(proposal_id)   — signer records approval
//! - execute_withdrawal(proposal_id)   — transfers funds when threshold met
//! - cancel_withdrawal(proposal_id)    — any signer can cancel
//!
//! Zero-float: amounts are i128 with 7-decimal precision.
//! Auth enforcement: every state-changing fn calls address.require_auth().
//! Storage rent: every write calls extend_ttl.

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, token, Address, Bytes, Env, Vec,
};

// ── Constants ─────────────────────────────────────────────────────────────────
const TTL_MIN: u32 = 100;
const TTL_MAX: u32 = 1_000_000;

// ── Storage keys ──────────────────────────────────────────────────────────────
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// List of authorized signers — Instance
    Signers,
    /// Approval threshold M — Instance
    Threshold,
    /// Treasury token address — Instance
    Token,
    /// Next proposal id counter — Instance
    NextId,
    /// Withdrawal proposal — Persistent per id
    Proposal(u64),
    /// Approval by a signer on a proposal — Persistent
    Approval(u64, Address),
}

// ── Types ─────────────────────────────────────────────────────────────────────
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProposalStatus {
    Pending,
    Executed,
    Cancelled,
}

#[contracttype]
#[derive(Clone)]
pub struct WithdrawalProposal {
    pub id: u64,
    pub recipient: Address,
    /// i128 with 7-decimal precision
    pub amount: i128,
    pub memo: Bytes,
    pub approval_count: u32,
    pub status: ProposalStatus,
}

// ── Contract ──────────────────────────────────────────────────────────────────
#[contract]
pub struct TreasuryMultisig;

#[contractimpl]
impl TreasuryMultisig {
    // ── Init ──────────────────────────────────────────────────────────────────

    /// One-time setup. `signers` must have at least `threshold` entries.
    pub fn initialize(env: Env, signers: Vec<Address>, threshold: u32, token: Address) {
        assert!(
            !env.storage().instance().has(&DataKey::Signers),
            "already initialized"
        );
        assert!(!signers.is_empty(), "signers list empty");
        assert!(
            threshold > 0 && threshold <= signers.len(),
            "invalid threshold"
        );
        env.storage().instance().set(&DataKey::Signers, &signers);
        env.storage().instance().set(&DataKey::Threshold, &threshold);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::NextId, &0u64);
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);
    }

    // ── Proposal lifecycle ────────────────────────────────────────────────────

    /// Any signer may propose a withdrawal.
    pub fn propose_withdrawal(
        env: Env,
        caller: Address,
        recipient: Address,
        amount: i128,
        memo: Bytes,
    ) -> u64 {
        caller.require_auth();
        Self::require_signer(&env, &caller);
        assert!(amount > 0, "amount must be positive");

        let id: u64 = env.storage().instance().get(&DataKey::NextId).unwrap_or(0);
        let proposal = WithdrawalProposal {
            id,
            recipient,
            amount,
            memo,
            approval_count: 0,
            status: ProposalStatus::Pending,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Proposal(id), &proposal);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Proposal(id), TTL_MIN, TTL_MAX);

        env.storage().instance().set(&DataKey::NextId, &(id + 1));
        env.storage().instance().extend_ttl(TTL_MIN, TTL_MAX);

        env.events()
            .publish((symbol_short!("Proposed"), id), (caller, amount));
        id
    }

    /// Record the caller's approval. Each signer may approve once.
    pub fn approve_withdrawal(env: Env, caller: Address, proposal_id: u64) {
        caller.require_auth();
        Self::require_signer(&env, &caller);

        let mut proposal: WithdrawalProposal = env
            .storage()
            .persistent()
            .get(&DataKey::Proposal(proposal_id))
            .expect("proposal not found");
        assert!(
            proposal.status == ProposalStatus::Pending,
            "proposal not pending"
        );
        assert!(
            !env.storage()
                .persistent()
                .has(&DataKey::Approval(proposal_id, caller.clone())),
            "already approved"
        );

        env.storage()
            .persistent()
            .set(&DataKey::Approval(proposal_id, caller.clone()), &true);
        env.storage().persistent().extend_ttl(
            &DataKey::Approval(proposal_id, caller.clone()),
            TTL_MIN,
            TTL_MAX,
        );

        proposal.approval_count += 1;
        env.storage()
            .persistent()
            .set(&DataKey::Proposal(proposal_id), &proposal);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Proposal(proposal_id), TTL_MIN, TTL_MAX);

        env.events()
            .publish((symbol_short!("Approved"), proposal_id), caller);
    }

    /// Execute the withdrawal if approval count meets threshold.
    pub fn execute_withdrawal(env: Env, caller: Address, proposal_id: u64) {
        caller.require_auth();
        Self::require_signer(&env, &caller);

        let mut proposal: WithdrawalProposal = env
            .storage()
            .persistent()
            .get(&DataKey::Proposal(proposal_id))
            .expect("proposal not found");
        assert!(
            proposal.status == ProposalStatus::Pending,
            "proposal not pending"
        );

        let threshold: u32 = env.storage().instance().get(&DataKey::Threshold).unwrap();
        assert!(
            proposal.approval_count >= threshold,
            "below approval threshold"
        );

        proposal.status = ProposalStatus::Executed;
        env.storage()
            .persistent()
            .set(&DataKey::Proposal(proposal_id), &proposal);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Proposal(proposal_id), TTL_MIN, TTL_MAX);

        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(&env, &token).transfer(
            &env.current_contract_address(),
            &proposal.recipient,
            &proposal.amount,
        );

        env.events().publish(
            (symbol_short!("Executed"), proposal_id),
            (proposal.recipient, proposal.amount),
        );
    }

    /// Any signer can cancel a pending proposal.
    pub fn cancel_withdrawal(env: Env, caller: Address, proposal_id: u64) {
        caller.require_auth();
        Self::require_signer(&env, &caller);

        let mut proposal: WithdrawalProposal = env
            .storage()
            .persistent()
            .get(&DataKey::Proposal(proposal_id))
            .expect("proposal not found");
        assert!(
            proposal.status == ProposalStatus::Pending,
            "proposal not pending"
        );

        proposal.status = ProposalStatus::Cancelled;
        env.storage()
            .persistent()
            .set(&DataKey::Proposal(proposal_id), &proposal);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Proposal(proposal_id), TTL_MIN, TTL_MAX);

        env.events()
            .publish((symbol_short!("Cancelled"), proposal_id), caller);
    }

    // ── Read helpers ──────────────────────────────────────────────────────────

    pub fn get_proposal(env: Env, proposal_id: u64) -> WithdrawalProposal {
        env.storage()
            .persistent()
            .get(&DataKey::Proposal(proposal_id))
            .expect("proposal not found")
    }

    // ── Internal helpers ──────────────────────────────────────────────────────

    fn require_signer(env: &Env, caller: &Address) {
        let signers: Vec<Address> = env.storage().instance().get(&DataKey::Signers).unwrap();
        assert!(signers.contains(caller), "not a signer");
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Bytes, Env};

    fn make_token(env: &Env, contract_addr: &Address, balance: i128) -> Address {
        let issuer = Address::generate(env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let sac_client = token::StellarAssetClient::new(env, &sac.address());
        sac_client.mint(contract_addr, &balance);
        sac.address()
    }

    /// Build a 2-of-3 setup. Returns (env, client, [s0,s1,s2], token).
    fn setup_2of3() -> (Env, TreasuryMultisigClient<'static>, [Address; 3], Address) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(TreasuryMultisig, ());
        let client = TreasuryMultisigClient::new(&env, &contract_id);
        let s = [
            Address::generate(&env),
            Address::generate(&env),
            Address::generate(&env),
        ];
        let token = make_token(&env, &contract_id, 1_000_000_0000000);
        let mut signers = Vec::new(&env);
        for signer in &s {
            signers.push_back(signer.clone());
        }
        client.initialize(&signers, &2, &token);
        (env, client, s, token)
    }

    fn memo(env: &Env) -> Bytes {
        Bytes::from_slice(env, b"test")
    }

    // ── initialize ────────────────────────────────────────────────────────────

    #[test]
    fn test_initialize_ok() {
        setup_2of3();
    }

    #[test]
    #[should_panic(expected = "already initialized")]
    fn test_double_initialize_panics() {
        let (env, client, s, token) = setup_2of3();
        let mut signers = Vec::new(&env);
        signers.push_back(s[0].clone());
        client.initialize(&signers, &1, &token);
    }

    #[test]
    #[should_panic(expected = "invalid threshold")]
    fn test_threshold_exceeds_signers_panics() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(TreasuryMultisig, ());
        let client = TreasuryMultisigClient::new(&env, &contract_id);
        let token = make_token(&env, &contract_id, 0);
        let mut signers = Vec::new(&env);
        signers.push_back(Address::generate(&env));
        client.initialize(&signers, &2, &token); // threshold 2 > 1 signer
    }

    // ── propose ───────────────────────────────────────────────────────────────

    #[test]
    fn test_propose_returns_incrementing_ids() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id0 = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        let id1 = client.propose_withdrawal(&s[0], &recipient, &200_0000000, &memo(&env));
        assert_eq!(id0, 0);
        assert_eq!(id1, 1);
    }

    #[test]
    #[should_panic(expected = "not a signer")]
    fn test_propose_non_signer_panics() {
        let (env, client, _, _) = setup_2of3();
        let rando = Address::generate(&env);
        client.propose_withdrawal(&rando, &rando, &100_0000000, &memo(&env));
    }

    // ── approve ───────────────────────────────────────────────────────────────

    #[test]
    fn test_approve_increments_count() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        assert_eq!(client.get_proposal(&id).approval_count, 1);
        client.approve_withdrawal(&s[1], &id);
        assert_eq!(client.get_proposal(&id).approval_count, 2);
    }

    #[test]
    #[should_panic(expected = "already approved")]
    fn test_double_approve_panics() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        client.approve_withdrawal(&s[0], &id);
    }

    #[test]
    #[should_panic(expected = "not a signer")]
    fn test_approve_non_signer_panics() {
        let (env, client, s, _) = setup_2of3();
        let rando = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &rando, &100_0000000, &memo(&env));
        client.approve_withdrawal(&rando, &id);
    }

    // ── execute ───────────────────────────────────────────────────────────────

    #[test]
    #[should_panic(expected = "below approval threshold")]
    fn test_execute_below_threshold_panics() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id); // only 1 of 2 required
        client.execute_withdrawal(&s[0], &id);
    }

    #[test]
    fn test_execute_2of3_succeeds() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        client.approve_withdrawal(&s[1], &id);
        client.execute_withdrawal(&s[0], &id);
        assert_eq!(client.get_proposal(&id).status, ProposalStatus::Executed);
    }

    #[test]
    fn test_execute_3of5_succeeds() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(TreasuryMultisig, ());
        let client = TreasuryMultisigClient::new(&env, &contract_id);
        let token = make_token(&env, &contract_id, 1_000_000_0000000);
        let mut signers = Vec::new(&env);
        let s: [Address; 5] = core::array::from_fn(|_| Address::generate(&env));
        for signer in &s {
            signers.push_back(signer.clone());
        }
        client.initialize(&signers, &3, &token);

        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &50_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        client.approve_withdrawal(&s[1], &id);
        client.approve_withdrawal(&s[2], &id);
        client.execute_withdrawal(&s[0], &id);
        assert_eq!(client.get_proposal(&id).status, ProposalStatus::Executed);
    }

    #[test]
    #[should_panic(expected = "proposal not pending")]
    fn test_execute_already_executed_panics() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        client.approve_withdrawal(&s[1], &id);
        client.execute_withdrawal(&s[0], &id);
        client.execute_withdrawal(&s[0], &id); // must panic
    }

    // ── cancel ────────────────────────────────────────────────────────────────

    #[test]
    fn test_cancel_by_signer_succeeds() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.cancel_withdrawal(&s[1], &id);
        assert_eq!(client.get_proposal(&id).status, ProposalStatus::Cancelled);
    }

    #[test]
    #[should_panic(expected = "not a signer")]
    fn test_cancel_non_signer_panics() {
        let (env, client, s, _) = setup_2of3();
        let rando = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &rando, &100_0000000, &memo(&env));
        client.cancel_withdrawal(&rando, &id);
    }

    #[test]
    #[should_panic(expected = "proposal not pending")]
    fn test_cancel_after_execute_panics() {
        let (env, client, s, _) = setup_2of3();
        let recipient = Address::generate(&env);
        let id = client.propose_withdrawal(&s[0], &recipient, &100_0000000, &memo(&env));
        client.approve_withdrawal(&s[0], &id);
        client.approve_withdrawal(&s[1], &id);
        client.execute_withdrawal(&s[0], &id);
        client.cancel_withdrawal(&s[0], &id); // must panic
    }
}
