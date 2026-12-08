#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_RENEWAL_THRESHOLD: u32 = DAY_IN_LEDGERS * 30;
const TTL_RENEWAL_TARGET: u32 = DAY_IN_LEDGERS * 365;
const MAX_ALLOWED_RECIPIENTS: u32 = 50;
const MAX_GOVERNANCE_SIGNERS: u32 = 10;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    AllocationAlreadyExists = 3,
    AllocationNotFound = 4,
    PaymentNotFound = 5,
    InvalidAmount = 6,
    InsufficientAllocationBalance = 7,
    RecipientNotAllowed = 8,
    PaymentLimitExceeded = 9,
    AllocationExpired = 10,
    PaymentAlreadyApproved = 11,
    PaymentNotApproved = 12,
    PaymentAlreadyExecuted = 13,
    ApproverMustDifferFromOwner = 14,
    TokenNotAllowed = 15,
    AllocationNotExpired = 16,
    NoFundsToReclaim = 17,
    PaymentIdOverflow = 18,
    NoAllowedRecipients = 19,
    ExpiryNotInFuture = 20,
    TooManyAllowedRecipients = 21,
    GovernanceNotConfigured = 22,
    GovernanceAlreadyConfigured = 23,
    InvalidGovernance = 24,
    InsufficientGovernanceApprovals = 25,
    UnauthorizedGovernanceSigner = 26,
    InvalidStateTransition = 27,
    AllocationPaused = 28,
    AllocationClosed = 29,
    PaymentRevoked = 30,
    RoleRotationInvalid = 31,
    EpochOverflow = 32,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Allocation(u64),
    Payment(u64),
    NextPaymentId,
    AllowedToken(Address),
    Governance,
    AllocationState(u64),
    RoleEpoch(u64),
    PaymentEpoch(u64),
}


#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Governance {
    pub signers: Vec<Address>,
    pub threshold: u32,
    pub version: u64,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AllocationState {
    Created,
    Configured,
    Funded,
    Active,
    Paused,
    Expired,
    Closed,
    Refunded,
}

#[contractevent]
pub struct GovernanceChanged {
    #[topic]
    pub version: u64,
    pub signers: Vec<Address>,
    pub threshold: u32,
}

#[contractevent]
pub struct AllocationStateChanged {
    #[topic]
    pub allocation_id: u64,
    pub previous: AllocationState,
    pub current: AllocationState,
}

#[contractevent]
pub struct AllocationRolesRotated {
    #[topic]
    pub allocation_id: u64,
    pub previous_owner: Address,
    pub previous_approver: Address,
    pub new_owner: Address,
    pub new_approver: Address,
    pub epoch: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allocation {
    pub id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub balance: i128,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationPolicy {
    pub id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payment {
    pub id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub amount: i128,
    pub reference: soroban_sdk::BytesN<32>,
    pub approved: bool,
    pub executed: bool,
}

#[contractevent]
pub struct AllocationCreated {
    #[topic]
    pub allocation_id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contractevent]
pub struct FundsDeposited {
    #[topic]
    pub allocation_id: u64,
    pub from: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PaymentRequested {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub amount: i128,
    pub reference: soroban_sdk::BytesN<32>,
}

#[contractevent]
pub struct PaymentApproved {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub approver: Address,
}

#[contractevent]
pub struct PaymentExecuted {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct FundsReclaimed {
    #[topic]
    pub allocation_id: u64,
    pub refund_address: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct TokenPolicyChanged {
    #[topic]
    pub token: Address,
    pub allowed: bool,
    pub admin: Address,
}

#[contract]
pub struct StellocVault;

#[contractimpl]
impl StellocVault {
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::NextPaymentId, &1_u64);
        Self::bump_instance_ttl(&env);
        Ok(())
    }


    /// Bootstrap cannot change token policy; a second independent signer must
    /// participate before privileged operations become possible.
    pub fn configure_governance(env: Env, signers: Vec<Address>, threshold: u32) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let bootstrap = Self::require_initialized(&env)?;
        if env.storage().instance().has(&DataKey::Governance) {
            return Err(Error::GovernanceAlreadyConfigured);
        }
        Self::validate_governance(&signers, threshold)?;
        if !signers.contains(&bootstrap) {
            return Err(Error::InvalidGovernance);
        }
        // Bootstrap is in the signer set, so the loop below authenticates it.
        for signer in signers.iter() {
            signer.require_auth();
        }
        env.storage().instance().set(&DataKey::Governance,
            &Governance { signers: signers.clone(), threshold, version: 1 });
        GovernanceChanged { version: 1, signers, threshold }.publish(&env);
        Ok(())
    }

    pub fn get_governance(env: Env) -> Result<Governance, Error> {
        Self::bump_instance_ttl(&env);
        Self::load_governance(&env)
    }

    pub fn rotate_governance(
        env: Env, signers: Vec<Address>, threshold: u32, approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let previous = Self::authorize_quorum(&env, &approvals)?;
        Self::validate_governance(&signers, threshold)?;
        let version = previous.version.checked_add(1).ok_or(Error::EpochOverflow)?;
        for signer in signers.iter() {
            if !approvals.contains(&signer) {
                signer.require_auth();
            }
        }
        env.storage().instance().set(&DataKey::Governance,
            &Governance { signers: signers.clone(), threshold, version });
        GovernanceChanged { version, signers, threshold }.publish(&env);
        Ok(())
    }

    /// Both replacement actors consent. The previous actors cannot veto a
    /// quorum-authorized emergency rotation of compromised credentials.
    pub fn rotate_allocation_roles(
        env: Env, allocation_id: u64, new_owner: Address,
        new_approver: Address, approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if new_owner == new_approver
            || (allocation.owner == new_owner && allocation.approver == new_approver) {
            return Err(Error::RoleRotationInvalid);
        }
        let state = Self::allocation_state(&env, &allocation)?;
        if state == AllocationState::Closed || state == AllocationState::Refunded {
            return Err(Error::AllocationClosed);
        }
        new_owner.require_auth();
        new_approver.require_auth();
        let epoch = Self::role_epoch(&env, allocation_id)
            .checked_add(1).ok_or(Error::EpochOverflow)?;
        let previous_owner = allocation.owner.clone();
        let previous_approver = allocation.approver.clone();
        allocation.owner = new_owner.clone();
        allocation.approver = new_approver.clone();
        let key = DataKey::RoleEpoch(allocation_id);
        env.storage().persistent().set(&key, &epoch);
        Self::bump_persistent_ttl(&env, &key);
        Self::put_allocation(&env, &allocation);
        AllocationRolesRotated {
            allocation_id, previous_owner, previous_approver,
            new_owner, new_approver, epoch,
        }.publish(&env);
        Ok(())
    }

    pub fn pause_allocation(env: Env, allocation_id: u64, approvals: Vec<Address>) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        Self::transition_state(&env, allocation_id, current, AllocationState::Paused)
    }

    pub fn resume_allocation(env: Env, allocation_id: u64, approvals: Vec<Address>) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        let next = if allocation.balance > 0 { AllocationState::Active }
            else { AllocationState::Configured };
        Self::transition_state(&env, allocation_id, current, next)
    }

    pub fn get_allocation_state(env: Env, allocation_id: u64) -> Result<AllocationState, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        Self::allocation_state(&env, &allocation)
    }

    /// Anyone can materialize a time-triggered transition into contract events.
    pub fn sync_allocation_state(env: Env, allocation_id: u64) -> Result<AllocationState, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let stored = Self::stored_state(&env, allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        if stored != current {
            Self::transition_state(&env, allocation_id, stored, current)?;
        }
        Ok(current)
    }

    pub fn close_allocation(env: Env, allocation_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if allocation.balance != 0 {
            return Err(Error::InsufficientAllocationBalance);
        }
        allocation.owner.require_auth();
        let stored = Self::stored_state(&env, allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        if stored != current {
            Self::transition_state(&env, allocation_id, stored, current)?;
        }
        Self::transition_state(&env, allocation_id, current, AllocationState::Closed)
    }

    pub fn set_token_allowed(env: Env, token: Address, allowed: bool, approvals: Vec<Address>) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let key = DataKey::AllowedToken(token.clone());
        if allowed {
            env.storage().persistent().set(&key, &true);
            Self::bump_persistent_ttl(&env, &key);
        } else {
            env.storage().persistent().remove(&key);
        }
        TokenPolicyChanged {
            token,
            allowed,
            admin: approvals.get(0).ok_or(Error::InvalidGovernance)?,
        }
        .publish(&env);
        Ok(())
    }

    pub fn is_token_allowed(env: Env, token: Address) -> bool {
        Self::bump_instance_ttl(&env);
        Self::token_is_allowed(&env, &token)
    }

    pub fn create_allocation(env: Env, policy: AllocationPolicy) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::require_initialized(&env)?;
        policy.owner.require_auth();
        if env
            .storage()
            .persistent()
            .has(&DataKey::Allocation(policy.id))
        {
            return Err(Error::AllocationAlreadyExists);
        }
        if policy.per_payment_limit <= 0 {
            return Err(Error::InvalidAmount);
        }
        if policy.expires_at_ledger <= env.ledger().sequence() {
            return Err(Error::ExpiryNotInFuture);
        }
        if policy.allowed_recipients.is_empty() {
            return Err(Error::NoAllowedRecipients);
        }
        if policy.allowed_recipients.len() > MAX_ALLOWED_RECIPIENTS {
            return Err(Error::TooManyAllowedRecipients);
        }
        if policy.owner == policy.approver {
            return Err(Error::ApproverMustDifferFromOwner);
        }
        if !Self::token_is_allowed(&env, &policy.token) {
            return Err(Error::TokenNotAllowed);
        }

        let allocation = Allocation {
            id: policy.id,
            owner: policy.owner.clone(),
            approver: policy.approver.clone(),
            refund_address: policy.refund_address.clone(),
            token: policy.token.clone(),
            balance: 0,
            per_payment_limit: policy.per_payment_limit,
            expires_at_ledger: policy.expires_at_ledger,
            allowed_recipients: policy.allowed_recipients.clone(),
        };
        Self::put_allocation(&env, &allocation);
        let epoch_key = DataKey::RoleEpoch(policy.id);
        env.storage().persistent().set(&epoch_key, &0_u64);
        Self::bump_persistent_ttl(&env, &epoch_key);
        let state_key = DataKey::AllocationState(policy.id);
        env.storage().persistent().set(&state_key, &AllocationState::Created);
        Self::bump_persistent_ttl(&env, &state_key);
        AllocationCreated {
            allocation_id: policy.id,
            owner: policy.owner,
            approver: policy.approver,
            refund_address: policy.refund_address,
            token: policy.token,
            per_payment_limit: policy.per_payment_limit,
            expires_at_ledger: policy.expires_at_ledger,
            allowed_recipients: policy.allowed_recipients,
        }
        .publish(&env);
        Self::transition_state(&env, policy.id, AllocationState::Created, AllocationState::Configured)?;
        Ok(())
    }

    pub fn deposit(env: Env, allocation_id: u64, from: Address, amount: i128) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        Self::ensure_live(&env, &allocation)?;
        let updated_balance = allocation
            .balance
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)?;
        from.require_auth();
        allocation.balance = updated_balance;
        Self::put_allocation(&env, &allocation);
        let current = Self::allocation_state(&env, &allocation)?;
        if current == AllocationState::Configured {
            Self::transition_state(&env, allocation_id, current, AllocationState::Funded)?;
            Self::transition_state(&env, allocation_id, AllocationState::Funded, AllocationState::Active)?;
        }
        let contract_address = env.current_contract_address();
        token::Client::new(&env, &allocation.token).transfer(&from, &contract_address, &amount);
        FundsDeposited {
            allocation_id,
            from,
            token: allocation.token,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    pub fn request_payment(
        env: Env,
        allocation_id: u64,
        recipient: Address,
        amount: i128,
        reference: soroban_sdk::BytesN<32>,
    ) -> Result<u64, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        allocation.owner.require_auth();
        Self::validate_payment(&env, &allocation, &recipient, amount)?;

        let payment_id = env
            .storage()
            .instance()
            .get(&DataKey::NextPaymentId)
            .unwrap_or(1_u64);
        let next_payment_id = payment_id.checked_add(1).ok_or(Error::PaymentIdOverflow)?;
        let payment = Payment {
            id: payment_id,
            allocation_id,
            recipient: recipient.clone(),
            amount,
            reference: reference.clone(),
            approved: false,
            executed: false,
        };
        Self::put_payment(&env, &payment);
        let epoch_key = DataKey::PaymentEpoch(payment_id);
        env.storage().persistent().set(&epoch_key, &Self::role_epoch(&env, allocation_id));
        Self::bump_persistent_ttl(&env, &epoch_key);
        env.storage()
            .instance()
            .set(&DataKey::NextPaymentId, &next_payment_id);
        PaymentRequested {
            payment_id,
            allocation_id,
            recipient,
            amount,
            reference,
        }
        .publish(&env);
        Ok(payment_id)
    }

    pub fn approve_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.approved {
            return Err(Error::PaymentAlreadyApproved);
        }
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::ensure_live(&env, &allocation)?;
        Self::check_payment_epoch(&env, &payment)?;
        allocation.approver.require_auth();
        payment.approved = true;
        Self::put_payment(&env, &payment);
        PaymentApproved {
            payment_id,
            allocation_id: payment.allocation_id,
            approver: allocation.approver,
        }
        .publish(&env);
        Ok(())
    }

    pub fn execute_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        if !payment.approved {
            return Err(Error::PaymentNotApproved);
        }
        let mut allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::check_payment_epoch(&env, &payment)?;
        Self::validate_payment(&env, &allocation, &payment.recipient, payment.amount)?;

        allocation.balance = allocation
            .balance
            .checked_sub(payment.amount)
            .ok_or(Error::InsufficientAllocationBalance)?;
        payment.executed = true;
        Self::put_allocation(&env, &allocation);
        Self::put_payment(&env, &payment);
        let contract_address = env.current_contract_address();
        token::Client::new(&env, &allocation.token).transfer(
            &contract_address,
            &payment.recipient,
            &payment.amount,
        );
        PaymentExecuted {
            payment_id,
            allocation_id: payment.allocation_id,
            recipient: payment.recipient,
            token: allocation.token,
            amount: payment.amount,
        }
        .publish(&env);
        Ok(())
    }

    pub fn reclaim_expired(env: Env, allocation_id: u64) -> Result<i128, Error> {
        Self::bump_instance_ttl(&env);
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if env.ledger().sequence() <= allocation.expires_at_ledger {
            return Err(Error::AllocationNotExpired);
        }
        if allocation.balance <= 0 {
            return Err(Error::NoFundsToReclaim);
        }

        let stored = Self::stored_state(&env, allocation_id)?;
        if stored != AllocationState::Expired {
            Self::transition_state(&env, allocation_id, stored, AllocationState::Expired)?;
        }
        let amount = allocation.balance;
        allocation.balance = 0;
        Self::put_allocation(&env, &allocation);
        Self::transition_state(&env, allocation_id, AllocationState::Expired, AllocationState::Refunded)?;
        let contract_address = env.current_contract_address();
        token::Client::new(&env, &allocation.token).transfer(
            &contract_address,
            &allocation.refund_address,
            &amount,
        );
        FundsReclaimed {
            allocation_id,
            refund_address: allocation.refund_address,
            token: allocation.token,
            amount,
        }
        .publish(&env);
        Ok(amount)
    }

    pub fn get_allocation(env: Env, id: u64) -> Result<Allocation, Error> {
        Self::bump_instance_ttl(&env);
        let key = DataKey::Allocation(id);
        let allocation = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::AllocationNotFound)?;
        Self::bump_persistent_ttl(&env, &key);
        Ok(allocation)
    }

    pub fn get_payment(env: Env, id: u64) -> Result<Payment, Error> {
        Self::bump_instance_ttl(&env);
        let key = DataKey::Payment(id);
        let payment = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::PaymentNotFound)?;
        Self::bump_persistent_ttl(&env, &key);
        Ok(payment)
    }


    fn validate_governance(signers: &Vec<Address>, threshold: u32) -> Result<(), Error> {
        if signers.len() < 2 || signers.len() > MAX_GOVERNANCE_SIGNERS
            || threshold < 2 || threshold > signers.len() {
            return Err(Error::InvalidGovernance);
        }
        for i in 0..signers.len() {
            let signer = signers.get(i).ok_or(Error::InvalidGovernance)?;
            for j in (i + 1)..signers.len() {
                if signers.get(j) == Some(signer.clone()) {
                    return Err(Error::InvalidGovernance);
                }
            }
        }
        Ok(())
    }

    fn load_governance(env: &Env) -> Result<Governance, Error> {
        env.storage().instance().get(&DataKey::Governance)
            .ok_or(Error::GovernanceNotConfigured)
    }

    fn authorize_quorum(env: &Env, approvals: &Vec<Address>) -> Result<Governance, Error> {
        let governance = Self::load_governance(env)?;
        if approvals.len() < governance.threshold || approvals.len() > governance.signers.len() {
            return Err(Error::InsufficientGovernanceApprovals);
        }
        for i in 0..approvals.len() {
            let signer = approvals.get(i).ok_or(Error::InvalidGovernance)?;
            if !governance.signers.contains(&signer) {
                return Err(Error::UnauthorizedGovernanceSigner);
            }
            for j in (i + 1)..approvals.len() {
                if approvals.get(j) == Some(signer.clone()) {
                    return Err(Error::InvalidGovernance);
                }
            }
            signer.require_auth();
        }
        Ok(governance)
    }

    fn stored_state(env: &Env, allocation_id: u64) -> Result<AllocationState, Error> {
        let key = DataKey::AllocationState(allocation_id);
        let state = env.storage().persistent().get(&key).ok_or(Error::AllocationNotFound)?;
        Self::bump_persistent_ttl(env, &key);
        Ok(state)
    }

    fn allocation_state(env: &Env, allocation: &Allocation) -> Result<AllocationState, Error> {
        let state = Self::stored_state(env, allocation.id)?;
        if env.ledger().sequence() > allocation.expires_at_ledger
            && state != AllocationState::Closed && state != AllocationState::Refunded {
            Ok(AllocationState::Expired)
        } else {
            Ok(state)
        }
    }

    fn can_transition(from: AllocationState, to: AllocationState) -> bool {
        matches!((from, to),
            (AllocationState::Created, AllocationState::Configured) |
            (AllocationState::Configured, AllocationState::Funded) |
            (AllocationState::Funded, AllocationState::Active) |
            (AllocationState::Configured, AllocationState::Paused) |
            (AllocationState::Funded, AllocationState::Paused) |
            (AllocationState::Active, AllocationState::Paused) |
            (AllocationState::Paused, AllocationState::Configured) |
            (AllocationState::Paused, AllocationState::Active) |
            (AllocationState::Configured, AllocationState::Expired) |
            (AllocationState::Funded, AllocationState::Expired) |
            (AllocationState::Active, AllocationState::Expired) |
            (AllocationState::Paused, AllocationState::Expired) |
            (AllocationState::Expired, AllocationState::Refunded) |
            (AllocationState::Configured, AllocationState::Closed) |
            (AllocationState::Active, AllocationState::Closed) |
            (AllocationState::Expired, AllocationState::Closed))
    }

    fn transition_state(env: &Env, id: u64, previous: AllocationState, current: AllocationState) -> Result<(), Error> {
        if !Self::can_transition(previous, current) || Self::stored_state(env, id)? != previous {
            return Err(Error::InvalidStateTransition);
        }
        let key = DataKey::AllocationState(id);
        env.storage().persistent().set(&key, &current);
        Self::bump_persistent_ttl(env, &key);
        AllocationStateChanged { allocation_id: id, previous, current }.publish(env);
        Ok(())
    }

    fn ensure_live(env: &Env, allocation: &Allocation) -> Result<(), Error> {
        match Self::allocation_state(env, allocation)? {
            AllocationState::Configured | AllocationState::Funded | AllocationState::Active => Ok(()),
            AllocationState::Paused => Err(Error::AllocationPaused),
            AllocationState::Expired => Err(Error::AllocationExpired),
            _ => Err(Error::AllocationClosed),
        }
    }

    fn role_epoch(env: &Env, id: u64) -> u64 {
        let key = DataKey::RoleEpoch(id);
        let epoch = env.storage().persistent().get(&key).unwrap_or(0_u64);
        if env.storage().persistent().has(&key) {
            Self::bump_persistent_ttl(env, &key);
        }
        epoch
    }

    fn check_payment_epoch(env: &Env, payment: &Payment) -> Result<(), Error> {
        let key = DataKey::PaymentEpoch(payment.id);
        let assigned_epoch = env.storage().persistent().get::<_, u64>(&key)
            .ok_or(Error::PaymentRevoked)?;
        Self::bump_persistent_ttl(env, &key);
        if assigned_epoch != Self::role_epoch(env, payment.allocation_id) {
            return Err(Error::PaymentRevoked);
        }
        Ok(())
    }

    fn require_initialized(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)
    }

    fn validate_payment(
        env: &Env,
        allocation: &Allocation,
        recipient: &Address,
        amount: i128,
    ) -> Result<(), Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        Self::ensure_live(env, allocation)?;
        if amount > allocation.per_payment_limit {
            return Err(Error::PaymentLimitExceeded);
        }
        if amount > allocation.balance {
            return Err(Error::InsufficientAllocationBalance);
        }
        if !allocation.allowed_recipients.contains(recipient) {
            return Err(Error::RecipientNotAllowed);
        }
        Ok(())
    }

    fn put_allocation(env: &Env, allocation: &Allocation) {
        let key = DataKey::Allocation(allocation.id);
        env.storage().persistent().set(&key, allocation);
        Self::bump_persistent_ttl(env, &key);
    }

    fn put_payment(env: &Env, payment: &Payment) {
        let key = DataKey::Payment(payment.id);
        env.storage().persistent().set(&key, payment);
        Self::bump_persistent_ttl(env, &key);
    }

    fn token_is_allowed(env: &Env, token: &Address) -> bool {
        let key = DataKey::AllowedToken(token.clone());
        let allowed = env
            .storage()
            .persistent()
            .get::<_, bool>(&key)
            .unwrap_or(false);
        if allowed {
            Self::bump_persistent_ttl(env, &key);
        }
        allowed
    }

    fn bump_instance_ttl(env: &Env) {
        env.storage()
            .instance()
            .extend_ttl(TTL_RENEWAL_THRESHOLD, TTL_RENEWAL_TARGET);
    }

    fn bump_persistent_ttl(env: &Env, key: &DataKey) {
        env.storage()
            .persistent()
            .extend_ttl(key, TTL_RENEWAL_THRESHOLD, TTL_RENEWAL_TARGET);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{
        storage::{Instance as _, Persistent as _},
        Address as _, Events as _, Ledger as _,
    };
    use soroban_sdk::{token::StellarAssetClient, BytesN};

    #[contract]
    struct TestAccount;

    #[contractimpl]
    impl TestAccount {
        pub fn noop() {}
    }

    struct TestContext {
        env: Env,
        contract_id: Address,
        owner: Address,
        approver: Address,
        refund_address: Address,
        token: Address,
        recipient: Address,
    }

    fn setup() -> TestContext {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(StellocVault, ());
        let client = StellocVaultClient::new(&env, &contract_id);
        let owner = env.register(TestAccount, ());
        let approver = env.register(TestAccount, ());
        client.initialize(&owner);
        let signers = Vec::from_array(&env, [owner.clone(), approver.clone()]);
        client.configure_governance(&signers, &2);
        let token = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        client.set_token_allowed(&token, &true, &signers);

        TestContext {
            approver,
            refund_address: env.register(TestAccount, ()),
            token,
            recipient: env.register(TestAccount, ()),
            env,
            contract_id,
            owner,
        }
    }

    fn create_allocation(context: &TestContext, per_payment_limit: i128) {
        create_allocation_with_expiry(context, 1, per_payment_limit, 100);
    }

    fn create_allocation_with_expiry(
        context: &TestContext,
        id: u64,
        per_payment_limit: i128,
        expires_at_ledger: u32,
    ) {
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        client.create_allocation(&AllocationPolicy {
            id,
            owner: context.owner.clone(),
            approver: context.approver.clone(),
            refund_address: context.refund_address.clone(),
            token: context.token.clone(),
            per_payment_limit,
            expires_at_ledger,
            allowed_recipients: recipients,
        });
    }

    fn deposit_into_allocation(context: &TestContext, allocation_id: u64, amount: i128) {
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        asset.mint(&context.owner, &amount);
        client.deposit(&allocation_id, &context.owner, &amount);
    }

    #[test]
    fn creates_and_persists_an_allocation() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        create_allocation(&context, 5_000);

        assert_eq!(
            client.get_allocation(&1),
            Allocation {
                id: 1,
                owner: context.owner,
                approver: context.approver,
                refund_address: context.refund_address,
                token: context.token,
                balance: 0,
                per_payment_limit: 5_000,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }
        );
    }

    #[test]
    fn rejects_duplicate_allocation_ids() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        create_allocation(&context, 1);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 1,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::AllocationAlreadyExists))
        );
    }

    #[test]
    fn rejects_a_second_initialization() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);

        assert_eq!(
            client.try_initialize(&context.owner),
            Err(Ok(Error::AlreadyInitialized))
        );
    }

    #[test]
    fn only_allowlisted_tokens_can_back_new_allocations() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let unapproved_token = context
            .env
            .register_stellar_asset_contract_v2(Address::generate(&context.env))
            .address();
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);

        assert!(!client.is_token_allowed(&unapproved_token));
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 2,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: unapproved_token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: recipients.clone(),
            }),
            Err(Ok(Error::TokenNotAllowed))
        );

        client.set_token_allowed(
            &unapproved_token, &true,
            &Vec::from_array(&context.env, [context.owner.clone(), context.approver.clone()]),
        );
        assert_eq!(context.env.auths()[0].0, context.owner);
        assert!(client.is_token_allowed(&unapproved_token));
        client.create_allocation(&AllocationPolicy {
            id: 2,
            owner: context.owner.clone(),
            approver: context.approver.clone(),
            refund_address: context.refund_address.clone(),
            token: unapproved_token,
            per_payment_limit: 100,
            expires_at_ledger: 100,
            allowed_recipients: recipients,
        });
    }

    #[test]
    fn allocation_policy_rejects_empty_recipients_and_nonfuture_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: Vec::new(&context.env),
            }),
            Err(Ok(Error::NoAllowedRecipients))
        );

        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: context.env.ledger().sequence(),
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::ExpiryNotInFuture))
        );

        let mut excessive_recipients = Vec::new(&context.env);
        for _ in 0..=MAX_ALLOWED_RECIPIENTS {
            excessive_recipients.push_back(Address::generate(&context.env));
        }
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: excessive_recipients,
            }),
            Err(Ok(Error::TooManyAllowedRecipients))
        );
    }

    #[test]
    fn requires_an_independent_approver() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.owner.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::ApproverMustDifferFromOwner))
        );
    }

    #[test]
    fn rejects_payment_requests_above_the_allocation_limit() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 50);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &51,
                &BytesN::from_array(&context.env, &[0; 32]),
            ),
            Err(Ok(Error::PaymentLimitExceeded))
        );
    }

    #[test]
    fn rejects_payment_requests_to_recipients_outside_the_policy() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let unapproved_recipient = Address::generate(&context.env);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_request_payment(
                &1,
                &unapproved_recipient,
                &50,
                &BytesN::from_array(&context.env, &[1; 32]),
            ),
            Err(Ok(Error::RecipientNotAllowed))
        );
    }

    #[test]
    fn rejects_payment_requests_after_an_allocation_expires() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        context.env.ledger().set_sequence_number(101);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &50,
                &BytesN::from_array(&context.env, &[2; 32]),
            ),
            Err(Ok(Error::AllocationExpired))
        );
    }

    #[test]
    fn rejects_deposits_and_approvals_after_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[9; 32]),
        );
        asset.mint(&context.owner, &25);
        context.env.ledger().set_sequence_number(11);

        assert_eq!(
            client.try_deposit(&1, &context.owner, &25),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(
            client.try_approve_payment(&payment_id),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(!client.get_payment(&payment_id).approved);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.owner), 25);
    }

    #[test]
    fn expired_balance_is_reclaimed_only_to_the_precommitted_address() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_reclaim_expired(&1),
            Err(Ok(Error::AllocationNotExpired))
        );
        context.env.ledger().set_sequence_number(11);
        assert_eq!(client.reclaim_expired(&1), 100);
        assert!(context.env.auths().is_empty());
        assert_eq!(client.get_allocation(&1).balance, 0);
        assert_eq!(token_client.balance(&context.contract_id), 0);
        assert_eq!(token_client.balance(&context.refund_address), 100);
        assert_eq!(token_client.balance(&context.owner), 0);
        assert_eq!(
            client.try_reclaim_expired(&1),
            Err(Ok(Error::NoFundsToReclaim))
        );
    }

    #[test]
    fn rejects_payment_requests_that_exceed_the_funded_balance() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 25);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &26,
                &BytesN::from_array(&context.env, &[3; 32]),
            ),
            Err(Ok(Error::InsufficientAllocationBalance))
        );
    }

    #[test]
    fn an_unapproved_payment_cannot_settle() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[4; 32]),
        );

        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentNotApproved))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(!client.get_payment(&payment_id).approved);
        assert!(!client.get_payment(&payment_id).executed);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.recipient), 0);
    }

    #[test]
    fn approved_payment_moves_the_exact_amount_from_its_allocation_only() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation(&context, 100);
        create_allocation_with_expiry(&context, 2, 100, 100);
        deposit_into_allocation(&context, 1, 100);
        deposit_into_allocation(&context, 2, 70);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[5; 32]),
        );

        client.approve_payment(&payment_id);
        client.execute_payment(&payment_id);

        assert_eq!(client.get_allocation(&1).balance, 60);
        assert_eq!(client.get_allocation(&2).balance, 70);
        assert_eq!(token_client.balance(&context.contract_id), 130);
        assert_eq!(token_client.balance(&context.recipient), 40);
        assert_eq!(
            client.get_payment(&payment_id),
            Payment {
                id: payment_id,
                allocation_id: 1,
                recipient: context.recipient.clone(),
                amount: 40,
                reference: BytesN::from_array(&context.env, &[5; 32]),
                approved: true,
                executed: true,
            }
        );
        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentAlreadyExecuted))
        );
    }

    #[test]
    fn an_approved_payment_cannot_settle_after_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[6; 32]),
        );
        client.approve_payment(&payment_id);
        context.env.ledger().set_sequence_number(11);

        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(client.get_payment(&payment_id).approved);
        assert!(!client.get_payment(&payment_id).executed);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.recipient), 0);
    }

    #[test]
    fn rejected_requests_never_change_allocation_or_create_payment_state() {
        struct RejectedCase {
            limit: i128,
            funded: i128,
            amount: i128,
            recipient_allowed: bool,
            expired: bool,
            expected: Error,
        }

        let cases = [
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 0,
                recipient_allowed: true,
                expired: false,
                expected: Error::InvalidAmount,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: -1,
                recipient_allowed: true,
                expired: false,
                expected: Error::InvalidAmount,
            },
            RejectedCase {
                limit: 50,
                funded: 100,
                amount: 51,
                recipient_allowed: true,
                expired: false,
                expected: Error::PaymentLimitExceeded,
            },
            RejectedCase {
                limit: 100,
                funded: 25,
                amount: 26,
                recipient_allowed: true,
                expired: false,
                expected: Error::InsufficientAllocationBalance,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 50,
                recipient_allowed: false,
                expired: false,
                expected: Error::RecipientNotAllowed,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 50,
                recipient_allowed: true,
                expired: true,
                expected: Error::AllocationExpired,
            },
        ];

        for (index, case) in cases.iter().enumerate() {
            let context = setup();
            let client = StellocVaultClient::new(&context.env, &context.contract_id);
            let token_client = token::Client::new(&context.env, &context.token);
            create_allocation_with_expiry(&context, 1, case.limit, 10);
            deposit_into_allocation(&context, 1, case.funded);
            let original = client.get_allocation(&1);
            let recipient = if case.recipient_allowed {
                context.recipient.clone()
            } else {
                Address::generate(&context.env)
            };
            if case.expired {
                context.env.ledger().set_sequence_number(11);
            }

            assert_eq!(
                client.try_request_payment(
                    &1,
                    &recipient,
                    &case.amount,
                    &BytesN::from_array(&context.env, &[index as u8; 32]),
                ),
                Err(Ok(case.expected)),
                "rejection case {index} returned the wrong policy error"
            );
            assert_eq!(
                client.get_allocation(&1),
                original,
                "rejection case {index} changed allocation state"
            );
            assert_eq!(
                token_client.balance(&context.contract_id),
                case.funded,
                "rejection case {index} changed vault tokens"
            );
            assert_eq!(
                token_client.balance(&recipient),
                0,
                "rejection case {index} paid a recipient"
            );
            assert_eq!(
                client.try_get_payment(&1),
                Err(Ok(Error::PaymentNotFound)),
                "rejection case {index} created payment state"
            );
        }
    }

    #[test]
    fn deterministic_amount_matrix_enforces_balance_and_limit_boundaries() {
        let limits = [1_i128, 2, 50, 99, 100, 200];
        let amounts = [1_i128, 2, 50, 99, 100, 101];

        for limit in limits {
            for amount in amounts {
                let context = setup();
                let client = StellocVaultClient::new(&context.env, &context.contract_id);
                create_allocation(&context, limit);
                deposit_into_allocation(&context, 1, 100);
                let result = client.try_request_payment(
                    &1,
                    &context.recipient,
                    &amount,
                    &BytesN::from_array(&context.env, &[7; 32]),
                );

                if amount <= limit && amount <= 100 {
                    assert!(
                        result.is_ok(),
                        "amount {amount} within limit {limit} was rejected"
                    );
                } else if amount > limit {
                    assert_eq!(result, Err(Ok(Error::PaymentLimitExceeded)));
                } else {
                    assert_eq!(result, Err(Ok(Error::InsufficientAllocationBalance)));
                }
            }
        }
    }

    #[test]
    fn authorization_is_required_from_the_role_that_advances_each_state() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        assert_eq!(context.env.auths()[0].0, context.owner);

        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[8; 32]),
        );
        assert_eq!(context.env.auths()[0].0, context.owner);

        client.approve_payment(&payment_id);
        assert_eq!(context.env.auths()[0].0, context.approver);
    }

    #[test]
    fn allocation_balance_cannot_overflow_on_deposit() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        let token_client = token::Client::new(&context.env, &context.token);
        let second_funder = Address::generate(&context.env);
        create_allocation(&context, i128::MAX);
        asset.mint(&context.owner, &i128::MAX);
        client.deposit(&1, &context.owner, &i128::MAX);
        asset.mint(&second_funder, &1);

        assert_eq!(
            client.try_deposit(&1, &second_funder, &1),
            Err(Ok(Error::InvalidAmount))
        );
        assert_eq!(client.get_allocation(&1).balance, i128::MAX);
        assert_eq!(token_client.balance(&context.contract_id), i128::MAX);
        assert_eq!(token_client.balance(&second_funder), 1);
    }

    #[test]
    fn payment_identifier_cannot_wrap_or_create_partial_state() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        context.env.as_contract(&context.contract_id, || {
            context
                .env
                .storage()
                .instance()
                .set(&DataKey::NextPaymentId, &u64::MAX);
        });

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &10,
                &BytesN::from_array(&context.env, &[10; 32]),
            ),
            Err(Ok(Error::PaymentIdOverflow))
        );
        assert_eq!(
            client.try_get_payment(&u64::MAX),
            Err(Ok(Error::PaymentNotFound))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
    }

    #[test]
    fn active_contract_and_allocation_state_receive_long_ttl() {
        let context = setup();
        create_allocation(&context, 100);

        context.env.as_contract(&context.contract_id, || {
            let instance_ttl = context.env.storage().instance().get_ttl();
            let allocation_ttl = context
                .env
                .storage()
                .persistent()
                .get_ttl(&DataKey::Allocation(1));
            assert!(instance_ttl >= TTL_RENEWAL_TARGET);
            assert!(allocation_ttl >= TTL_RENEWAL_TARGET);
        });
    }

    fn quorum(context: &TestContext) -> Vec<Address> {
        Vec::from_array(&context.env, [context.owner.clone(), context.approver.clone()])
    }

    #[test]
    fn governance_requires_independent_threshold_signers_and_consent() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        assert_eq!(client.get_governance().threshold, 2);
        assert_eq!(client.get_governance().version, 1);
        assert_eq!(
            client.try_set_token_allowed(
                &context.token, &false,
                &Vec::from_array(&context.env, [context.owner.clone()])),
            Err(Ok(Error::InsufficientGovernanceApprovals))
        );
        assert_eq!(
            client.try_set_token_allowed(
                &context.token, &false,
                &Vec::from_array(&context.env, [context.owner.clone(), context.owner.clone()])),
            Err(Ok(Error::InvalidGovernance))
        );
        assert_eq!(
            client.try_set_token_allowed(
                &context.token, &false,
                &Vec::from_array(&context.env, [
                    context.owner.clone(), Address::generate(&context.env)])),
            Err(Ok(Error::UnauthorizedGovernanceSigner))
        );
        assert!(client.is_token_allowed(&context.token));
        client.set_token_allowed(&context.token, &false, &quorum(&context));
        assert!(!client.is_token_allowed(&context.token));
        assert_eq!(context.env.auths().len(), 2);
    }

    #[test]
    fn bootstrap_rejects_duplicate_signers_and_single_key_quorums() {
        let env = Env::default();
        env.mock_all_auths();
        let id = env.register(StellocVault, ());
        let client = StellocVaultClient::new(&env, &id);
        let admin = Address::generate(&env);
        let second = Address::generate(&env);
        client.initialize(&admin);
        assert_eq!(
            client.try_set_token_allowed(&second, &true, &Vec::from_array(&env, [admin.clone()])),
            Err(Ok(Error::GovernanceNotConfigured))
        );
        assert_eq!(
            client.try_configure_governance(&Vec::from_array(&env, [admin.clone(), admin.clone()]), &2),
            Err(Ok(Error::InvalidGovernance))
        );
        assert_eq!(
            client.try_configure_governance(&Vec::from_array(&env, [admin.clone(), second.clone()]), &1),
            Err(Ok(Error::InvalidGovernance))
        );
        client.configure_governance(&Vec::from_array(&env, [admin.clone(), second.clone()]), &2);
        assert_eq!(
            client.try_configure_governance(&Vec::from_array(&env, [admin, second]), &2),
            Err(Ok(Error::GovernanceAlreadyConfigured))
        );
    }

    #[test]
    fn governance_rotation_removes_the_old_signer_without_relying_on_it_again() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let replacement = Address::generate(&context.env);
        let next = Vec::from_array(
            &context.env, [replacement.clone(), context.approver.clone()]);
        client.rotate_governance(&next, &2, &quorum(&context));
        assert_eq!(client.get_governance().version, 2);
        assert_eq!(
            client.try_set_token_allowed(&context.token, &false, &quorum(&context)),
            Err(Ok(Error::UnauthorizedGovernanceSigner))
        );
        client.set_token_allowed(&context.token, &false, &next);
        assert!(!client.is_token_allowed(&context.token));
    }

    #[test]
    fn roles_rotate_with_pending_requests_invalidated_and_refund_destination_unchanged() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment = client.request_payment(
            &1, &context.recipient, &30, &BytesN::from_array(&context.env, &[13; 32]));
        client.approve_payment(&payment);
        let pending = client.request_payment(
            &1, &context.recipient, &20, &BytesN::from_array(&context.env, &[15; 32]));
        let new_owner = Address::generate(&context.env);
        let new_approver = Address::generate(&context.env);
        client.rotate_allocation_roles(&1, &new_owner, &new_approver, &quorum(&context));
        let allocation = client.get_allocation(&1);
        assert_eq!(allocation.owner, new_owner);
        assert_eq!(allocation.approver, new_approver);
        assert_eq!(allocation.refund_address, context.refund_address);
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert_eq!(client.try_approve_payment(&payment), Err(Ok(Error::PaymentAlreadyApproved)));
        assert_eq!(client.try_approve_payment(&pending), Err(Ok(Error::PaymentRevoked)));
        assert_eq!(client.try_execute_payment(&payment), Err(Ok(Error::PaymentRevoked)));
        assert_eq!(
            client.try_rotate_allocation_roles(&1, &new_owner, &new_owner, &quorum(&context)),
            Err(Ok(Error::RoleRotationInvalid))
        );
        let replacement = client.request_payment(
            &1, &context.recipient, &30, &BytesN::from_array(&context.env, &[14; 32]));
        assert_eq!(context.env.auths()[0].0, new_owner);
        client.approve_payment(&replacement);
        assert_eq!(context.env.auths()[0].0, new_approver);
        client.execute_payment(&replacement);
        assert_eq!(client.get_allocation(&1).balance, 70);
    }

    #[test]
    fn state_machine_rejects_every_transition_not_in_the_matrix() {
        let states = [
            AllocationState::Created, AllocationState::Configured, AllocationState::Funded,
            AllocationState::Active, AllocationState::Paused, AllocationState::Expired,
            AllocationState::Closed, AllocationState::Refunded,
        ];
        let permitted = [
            (0, 1), (1, 2), (2, 3), (1, 4), (2, 4), (3, 4),
            (4, 1), (4, 3), (1, 5), (2, 5), (3, 5), (4, 5),
            (5, 7), (1, 6), (3, 6), (5, 6),
        ];
        for (i, from) in states.iter().enumerate() {
            for (j, to) in states.iter().enumerate() {
                let valid = permitted.contains(&(i, j));
                assert_eq!(
                    StellocVault::can_transition(*from, *to), valid,
                    "transition {i} -> {j} accepted incorrectly"
                );
            }
        }
    }

    #[test]
    fn pause_resume_expiry_and_reclaim_follow_the_lifecycle() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation_with_expiry(&context, 1, 100, 10);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Configured);
        let prior_events = context.env.events().all().len();
        client.pause_allocation(&1, &quorum(&context));
        assert!(context.env.events().all().len() > prior_events);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Paused);
        assert_eq!(
            client.try_deposit(&1, &context.owner, &1),
            Err(Ok(Error::AllocationPaused))
        );
        client.resume_allocation(&1, &quorum(&context));
        assert_eq!(client.get_allocation_state(&1), AllocationState::Configured);
        deposit_into_allocation(&context, 1, 50);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Active);
        client.pause_allocation(&1, &quorum(&context));
        assert_eq!(client.get_allocation_state(&1), AllocationState::Paused);
        assert_eq!(
            client.try_close_allocation(&1),
            Err(Ok(Error::InsufficientAllocationBalance))
        );
        context.env.ledger().set_sequence_number(11);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Expired);
        assert_eq!(client.sync_allocation_state(&1), AllocationState::Expired);
        assert_eq!(client.reclaim_expired(&1), 50);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Refunded);
        assert_eq!(client.get_allocation(&1).balance, 0);
        assert_eq!(client.try_resume_allocation(&1, &quorum(&context)), Err(Ok(Error::InvalidStateTransition)));
        assert_eq!(client.try_deposit(&1, &context.owner, &1), Err(Ok(Error::AllocationClosed)));
    }

    #[test]
    fn zero_balance_allocation_can_close_without_locking_any_funds() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        client.close_allocation(&1);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Closed);
        assert_eq!(client.try_close_allocation(&1), Err(Ok(Error::InvalidStateTransition)));
        assert_eq!(client.try_request_payment(
            &1, &context.recipient, &1, &BytesN::from_array(&context.env, &[12; 32])),
            Err(Ok(Error::AllocationClosed))
        );
    }
}
