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
        env.storage().instance().set(&DataKey::NextPaymentId, &1_u64);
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
        AllocationCreated { id, owner, token }.publish(&env);
        Ok(())
    }

    pub fn deposit(env: Env, allocation_id: u64, from: Address, amount: i128) -> Result<(), Error> {
        let mut allocation = Self::get_allocation(&env, allocation_id)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        from.require_auth();
        token::Client::new(&env, &allocation.token).transfer(
            &from,
            &env.current_contract_address(),
            &amount,
        );
        allocation.balance += amount;
        Self::put_allocation(&env, &allocation);
        FundsDeposited { allocation_id, amount }.publish(&env);
        Ok(())
    }

    pub fn request_payment(
        env: Env,
        allocation_id: u64,
        recipient: Address,
        amount: i128,
        reference: soroban_sdk::BytesN<32>,
    ) -> Result<u64, Error> {
        let allocation = Self::get_allocation(&env, allocation_id)?;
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
        PaymentRequested { payment_id, allocation_id, recipient, amount }.publish(&env);
        Ok(payment_id)
    }

    pub fn approve_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        let mut payment = Self::get_payment(&env, payment_id)?;
        if payment.approved {
            return Err(Error::PaymentAlreadyApproved);
        }
        let allocation = Self::get_allocation(&env, payment.allocation_id)?;
        allocation.approver.require_auth();
        payment.approved = true;
        Self::put_payment(&env, &payment);
        PaymentApproved { payment_id, approver: allocation.approver }.publish(&env);
        Ok(())
    }

    pub fn execute_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        let mut payment = Self::get_payment(&env, payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        if !payment.approved {
            return Err(Error::PaymentNotApproved);
        }
        let mut allocation = Self::get_allocation(&env, payment.allocation_id)?;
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
        PaymentExecuted { payment_id, recipient: payment.recipient, amount: payment.amount }.publish(&env);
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
