#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_RENEWAL_THRESHOLD: u32 = DAY_IN_LEDGERS * 30;
const TTL_RENEWAL_TARGET: u32 = DAY_IN_LEDGERS * 365;
const MAX_ALLOWED_RECIPIENTS: u32 = 50;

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
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Allocation(u64),
    Payment(u64),
    NextPaymentId,
    AllowedToken(Address),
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

    pub fn set_token_allowed(env: Env, token: Address, allowed: bool) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let admin = Self::require_initialized(&env)?;
        admin.require_auth();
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
            admin,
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
        Ok(())
    }

    pub fn deposit(env: Env, allocation_id: u64, from: Address, amount: i128) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let updated_balance = allocation
            .balance
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)?;
        from.require_auth();
        allocation.balance = updated_balance;
        Self::put_allocation(&env, &allocation);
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
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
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

        let amount = allocation.balance;
        allocation.balance = 0;
        Self::put_allocation(&env, &allocation);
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
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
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
        Address as _, Ledger as _,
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
        client.initialize(&owner);
        let token = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        client.set_token_allowed(&token, &true);

        TestContext {
            approver: env.register(TestAccount, ()),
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

        client.set_token_allowed(&unapproved_token, &true);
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
}
