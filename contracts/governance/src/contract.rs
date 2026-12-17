use crate::admin::{
    get_security_council, read_administrator, read_config, set_security_council,
    write_administrator, write_config,
};
use crate::proposal::{
    cancel_proposal, create_proposal, execute_proposal, queue_proposal, read_proposal,
    start_voting, veto_proposal,
};
use crate::storage_types::{GovernanceConfig, Proposal, ProposalAction, ProposalState};
use crate::voting::{
    delegate_voting_power, get_effective_voting_power, read_voting_power, vote,
    write_voting_power,
};
use soroban_sdk::{contract, contractimpl, contracttype, symbol_short, Address, Env, String, Vec};

/// Documented governance error codes (range 1000-1099).
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum GovernanceError {
    /// 1000 - Caller is not authorized to perform this action.
    Unauthorized = 1000,
    /// 1001 - Caller is not the configured security council.
    NotSecurityCouncil = 1001,
    /// 1002 - Invalid configuration supplied.
    InvalidConfig = 1002,
    /// 1003 - Proposal is not in the required state for this action.
    InvalidProposalState = 1003,
    /// 1004 - Proposal does not exist.
    ProposalNotFound = 1004,
}

/// Documented governance event topics/payloads.
/// - `init`: (admin, voting_period, timelock_delay, quorum_percentage)
/// - `admin_set`: (old_admin, new_admin)
/// - `voting_power_set`: (user, power)
/// - `council_set`: (security_council)
/// - `proposal_created`: (proposal_id, proposer)
/// - `voting_started`: (proposal_id)
/// - `vote_cast`: (proposal_id, voter, support)
/// - `proposal_queued`: (proposal_id)
/// - `proposal_executed`: (proposal_id)
/// - `proposal_vetoed`: (proposal_id, security_council)
/// - `proposal_cancelled`: (proposal_id)
/// - `delegated`: (delegator, delegate)
pub const EVENT_INIT: soroban_sdk::Symbol = symbol_short!("init");
pub const EVENT_ADMIN_SET: soroban_sdk::Symbol = symbol_short!("admin_set");
pub const EVENT_VOTING_POWER_SET: soroban_sdk::Symbol = symbol_short!("vp_set");
pub const EVENT_COUNCIL_SET: soroban_sdk::Symbol = symbol_short!("council");
pub const EVENT_PROPOSAL_CREATED: soroban_sdk::Symbol = symbol_short!("prop_new");
pub const EVENT_VOTING_STARTED: soroban_sdk::Symbol = symbol_short!("vote_start");
pub const EVENT_VOTE_CAST: soroban_sdk::Symbol = symbol_short!("vote_cast");
pub const EVENT_PROPOSAL_QUEUED: soroban_sdk::Symbol = symbol_short!("prop_queue");
pub const EVENT_PROPOSAL_EXECUTED: soroban_sdk::Symbol = symbol_short!("prop_exec");
pub const EVENT_PROPOSAL_VETOED: soroban_sdk::Symbol = symbol_short!("prop_veto");
pub const EVENT_PROPOSAL_CANCELLED: soroban_sdk::Symbol = symbol_short!("prop_cancel");
pub const EVENT_DELEGATED: soroban_sdk::Symbol = symbol_short!("delegated");

fn require_admin(e: &Env) -> Address {
    let admin = read_administrator(e);
    admin.require_auth();
    admin
}

pub trait GovernanceTrait {
    // Initialization
    fn initialize(e: Env, admin: Address, voting_period: u64, timelock_delay: u64, quorum_percentage: u32);

    // Admin functions
    fn set_admin(e: Env, new_admin: Address);
    fn set_voting_power(e: Env, user: Address, power: i128);
    fn cancel_proposal_admin(e: Env, proposal_id: u32);
    fn set_security_council(e: Env, security_council: Address);

    // Proposal lifecycle
    fn create_proposal(e: Env, title: String, description: String, actions: Vec<ProposalAction>) -> u32;
    fn start_voting(e: Env, proposal_id: u32);
    fn cast_vote(e: Env, proposal_id: u32, support: bool);
    fn queue_proposal(e: Env, proposal_id: u32);
    fn execute_proposal(e: Env, proposal_id: u32);
    fn veto_proposal(e: Env, proposal_id: u32);

    // Delegation
    fn delegate(e: Env, delegate: Address);

    // Queries
    fn get_proposal(e: Env, proposal_id: u32) -> Proposal;
    fn get_voting_power(e: Env, user: Address) -> i128;
    fn get_effective_voting_power(e: Env, user: Address) -> i128;
    fn get_config(e: Env) -> GovernanceConfig;
    fn get_security_council(e: Env) -> Option<Address>;
}

#[contract]
pub struct Governance;

#[contractimpl]
impl GovernanceTrait for Governance {
    fn initialize(e: Env, admin: Address, voting_period: u64, timelock_delay: u64, quorum_percentage: u32) {
        if voting_period == 0 || quorum_percentage > 100 {
            panic!("{:?}", GovernanceError::InvalidConfig);
        }
        admin.require_auth();
        let config = GovernanceConfig {
            admin: admin.clone(),
            voting_period,
            timelock_delay,
            quorum_percentage,
            proposal_count: 0,
        };
        write_config(&e, &config);
        e.events().publish(
            (EVENT_INIT,),
            (admin, voting_period, timelock_delay, quorum_percentage),
        );
    }

    fn set_admin(e: Env, new_admin: Address) {
        let admin = require_admin(&e);
        write_administrator(&e, &new_admin);
        e.events().publish((EVENT_ADMIN_SET,), (admin, new_admin));
    }

    fn set_voting_power(e: Env, user: Address, power: i128) {
        require_admin(&e);
        write_voting_power(&e, &user, power);
        e.events().publish((EVENT_VOTING_POWER_SET,), (user, power));
    }

    fn cancel_proposal_admin(e: Env, proposal_id: u32) {
        require_admin(&e);
        cancel_proposal(&e, proposal_id);
        e.events().publish((EVENT_PROPOSAL_CANCELLED,), proposal_id);
    }

    fn set_security_council(e: Env, security_council: Address) {
        require_admin(&e);
        set_security_council(&e, &security_council);
        e.events().publish((EVENT_COUNCIL_SET,), security_council);
    }

    fn create_proposal(e: Env, title: String, description: String, actions: Vec<ProposalAction>) -> u32 {
        let proposer = e.invoker();
        proposer.require_auth();
        let proposal_id = create_proposal(&e, proposer.clone(), title, description, actions);
        e.events().publish((EVENT_PROPOSAL_CREATED,), (proposal_id, proposer));
        proposal_id
    }

    fn start_voting(e: Env, proposal_id: u32) {
        require_admin(&e);
        start_voting(&e, proposal_id);
        e.events().publish((EVENT_VOTING_STARTED,), proposal_id);
    }

    fn cast_vote(e: Env, proposal_id: u32, support: bool) {
        let voter = e.invoker();
        voter.require_auth();
        vote(&e, proposal_id, voter.clone(), support);
        e.events().publish((EVENT_VOTE_CAST,), (proposal_id, voter, support));
    }

    fn queue_proposal(e: Env, proposal_id: u32) {
        queue_proposal(&e, proposal_id);
        e.events().publish((EVENT_PROPOSAL_QUEUED,), proposal_id);
    }

    fn execute_proposal(e: Env, proposal_id: u32) {
        execute_proposal(&e, proposal_id);
        e.events().publish((EVENT_PROPOSAL_EXECUTED,), proposal_id);
    }

    fn veto_proposal(e: Env, proposal_id: u32) {
        let security_council = e.invoker();
        security_council.require_auth();
        match get_security_council(&e) {
            Some(council) if council == security_council => {}
            _ => panic!("{:?}", GovernanceError::NotSecurityCouncil),
        }
        veto_proposal(&e, security_council.clone(), proposal_id);
        e.events()
            .publish((EVENT_PROPOSAL_VETOED,), (proposal_id, security_council));
    }

    fn delegate(e: Env, delegate: Address) {
        let delegator = e.invoker();
        delegator.require_auth();
        delegate_voting_power(&e, delegator.clone(), delegate.clone());
        e.events().publish((EVENT_DELEGATED,), (delegator, delegate));
    }

    fn get_proposal(e: Env, proposal_id: u32) -> Proposal {
        read_proposal(&e, proposal_id)
    }

    fn get_voting_power(e: Env, user: Address) -> i128 {
        read_voting_power(&e, &user)
    }

    fn get_effective_voting_power(e: Env, user: Address) -> i128 {
        get_effective_voting_power(&e, &user)
    }

    fn get_config(e: Env) -> GovernanceConfig {
        read_config(&e)
    }

    fn get_security_council(e: Env) -> Option<Address> {
        get_security_council(&e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;
    use crate::storage_types::ProposalAction;
    use soroban_sdk::String;
    use soroban_sdk::Vec;

    #[test]
    fn test_double_voting_prevention() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let voter_a = Address::generate(&env);
        let voter_b = Address::generate(&env);

        client.initialize(&admin, &100, &3600, &10);

        client.set_voting_power(&admin, &voter_a, &100);
        client.set_voting_power(&admin, &voter_b, &0);

        let title = String::from_str(&env, "Title");
        let description = String::from_str(&env, "Description");
        let actions: Vec<ProposalAction> = Vec::new(&env);
        let proposal_id = client.create_proposal(&title, &description, &actions);

        client.start_voting(&admin, &proposal_id);
        client.cast_vote(&proposal_id, &voter_a, &true);

        // Simulate token transfer after proposal creation
        client.set_voting_power(&admin, &voter_a, &0);
        client.set_voting_power(&admin, &voter_b, &100);

        // B tries to vote, should panic because snapshot power is 0
        let result = std::panic::catch_unwind(|| client.cast_vote(&proposal_id, &voter_b, &true));
        assert!(result.is_err());
    }

    #[test]
    #[should_panic]
    fn test_unauthorized_set_admin() {
        let env = Env::default();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let attacker = Address::generate(&env);
        client.initialize(&admin, &100, &3600, &10);

        // No auth mocked for attacker -> must fail.
        client.set_admin(&attacker);
    }

    #[test]
    #[should_panic]
    fn test_unauthorized_set_voting_power() {
        let env = Env::default();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let user = Address::generate(&env);
        client.initialize(&admin, &100, &3600, &10);

        client.set_voting_power(&user, &user, &100);
    }

    #[test]
    #[should_panic]
    fn test_unauthorized_start_voting() {
        let env = Env::default();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let attacker = Address::generate(&env);
        client.initialize(&admin, &100, &3600, &10);

        client.start_voting(&attacker, &0);
    }

    #[test]
    #[should_panic]
    fn test_unauthorized_veto() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let council = Address::generate(&env);
        let attacker = Address::generate(&env);
        client.initialize(&admin, &100, &3600, &10);
        client.set_security_council(&admin, &council);

        client.veto_proposal(&attacker, &0);
    }

    #[test]
    fn test_events_emitted_on_init_and_admin_transfer() {
        use soroban_sdk::testutils::Events as _;
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, Governance);
        let client = GovernanceClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let new_admin = Address::generate(&env);
        client.initialize(&admin, &100, &3600, &10);
        client.set_admin(&new_admin);

        let events = env.events().all();
        assert!(events.len() >= 2);
    }
}