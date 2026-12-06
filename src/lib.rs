#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;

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
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Allocation(u64),
    Payment(u64),
    NextPaymentId,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allocation {
    pub id: u64,
    pub owner: Address,
    pub approver: Address,
    pub token: Address,
    pub balance: i128,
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
    pub token: Address,
}

#[contractevent]
pub struct FundsDeposited {
    #[topic]
    pub allocation_id: u64,
    pub amount: i128,
}

#[contractevent]
pub struct PaymentRequested {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PaymentApproved {
    #[topic]
    pub payment_id: u64,
    pub approver: Address,
}

#[contractevent]
pub struct PaymentExecuted {
    #[topic]
    pub payment_id: u64,
    pub recipient: Address,
    pub amount: i128,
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
        Ok(())
    }

    pub fn create_allocation(
        env: Env,
        id: u64,
        owner: Address,
        approver: Address,
        token: Address,
        per_payment_limit: i128,
        expires_at_ledger: u32,
        allowed_recipients: Vec<Address>,
    ) -> Result<(), Error> {
        Self::require_initialized(&env)?;
        owner.require_auth();
        if env.storage().persistent().has(&DataKey::Allocation(id)) {
            return Err(Error::AllocationAlreadyExists);
        }
        if per_payment_limit <= 0 {
            return Err(Error::InvalidAmount);
        }
        if owner == approver {
            return Err(Error::ApproverMustDifferFromOwner);
        }

        let allocation = Allocation {
            id,
            owner: owner.clone(),
            approver,
            token: token.clone(),
            balance: 0,
            per_payment_limit,
            expires_at_ledger,
            allowed_recipients,
        };
        Self::put_allocation(&env, &allocation);
        AllocationCreated {
            allocation_id: id,
            owner,
            token,
        }
        .publish(&env);
        Ok(())
    }

    pub fn deposit(env: Env, allocation_id: u64, from: Address, amount: i128) -> Result<(), Error> {
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let updated_balance = allocation
            .balance
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)?;
        from.require_auth();
        token::Client::new(&env, &allocation.token).transfer(
            &from,
            &env.current_contract_address(),
            &amount,
        );
        allocation.balance = updated_balance;
        Self::put_allocation(&env, &allocation);
        FundsDeposited {
            allocation_id,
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
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        allocation.owner.require_auth();
        Self::validate_payment(&env, &allocation, &recipient, amount)?;

        let payment_id = env
            .storage()
            .instance()
            .get(&DataKey::NextPaymentId)
            .unwrap_or(1_u64);
        let payment = Payment {
            id: payment_id,
            allocation_id,
            recipient: recipient.clone(),
            amount,
            reference,
            approved: false,
            executed: false,
        };
        Self::put_payment(&env, &payment);
        env.storage()
            .instance()
            .set(&DataKey::NextPaymentId, &(payment_id + 1));
        PaymentRequested {
            payment_id,
            allocation_id,
            recipient,
            amount,
        }
        .publish(&env);
        Ok(payment_id)
    }

    pub fn approve_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.approved {
            return Err(Error::PaymentAlreadyApproved);
        }
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        allocation.approver.require_auth();
        payment.approved = true;
        Self::put_payment(&env, &payment);
        PaymentApproved {
            payment_id,
            approver: allocation.approver,
        }
        .publish(&env);
        Ok(())
    }

    pub fn execute_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        if !payment.approved {
            return Err(Error::PaymentNotApproved);
        }
        let mut allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::validate_payment(&env, &allocation, &payment.recipient, payment.amount)?;

        token::Client::new(&env, &allocation.token).transfer(
            &env.current_contract_address(),
            &payment.recipient,
            &payment.amount,
        );
        allocation.balance -= payment.amount;
        payment.executed = true;
        Self::put_allocation(&env, &allocation);
        Self::put_payment(&env, &payment);
        PaymentExecuted {
            payment_id,
            recipient: payment.recipient,
            amount: payment.amount,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_allocation(env: Env, id: u64) -> Result<Allocation, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Allocation(id))
            .ok_or(Error::AllocationNotFound)
    }

    pub fn get_payment(env: Env, id: u64) -> Result<Payment, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Payment(id))
            .ok_or(Error::PaymentNotFound)
    }

    fn require_initialized(env: &Env) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            Ok(())
        } else {
            Err(Error::NotInitialized)
        }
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
        env.storage()
            .persistent()
            .extend_ttl(&key, DAY_IN_LEDGERS, DAY_IN_LEDGERS * 365);
    }

    fn put_payment(env: &Env, payment: &Payment) {
        let key = DataKey::Payment(payment.id);
        env.storage().persistent().set(&key, payment);
        env.storage()
            .persistent()
            .extend_ttl(&key, DAY_IN_LEDGERS, DAY_IN_LEDGERS * 365);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger as _};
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

        TestContext {
            approver: env.register(TestAccount, ()),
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
        client.create_allocation(
            &id,
            &context.owner,
            &context.approver,
            &context.token,
            &per_payment_limit,
            &expires_at_ledger,
            &recipients,
        );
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
            client.try_create_allocation(
                &1,
                &context.owner,
                &context.approver,
                &context.token,
                &1,
                &100,
                &recipients,
            ),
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
    fn requires_an_independent_approver() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);

        assert_eq!(
            client.try_create_allocation(
                &1,
                &context.owner,
                &context.owner,
                &context.token,
                &100,
                &100,
                &recipients,
            ),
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
        assert_eq!(client.get_payment(&payment_id).approved, false);
        assert_eq!(client.get_payment(&payment_id).executed, false);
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
        assert_eq!(client.get_payment(&payment_id).approved, true);
        assert_eq!(client.get_payment(&payment_id).executed, false);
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
}
