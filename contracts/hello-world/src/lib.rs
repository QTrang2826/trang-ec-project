
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype,
    Address, Env, String,
};

// Cấu trúc lưu thông tin quỹ lớp.
#[contracttype]
#[derive(Clone)]
pub struct Fund {
    pub name: String,
    pub target: i128,
    pub total_received: i128,
    pub total_spent: i128,
    pub balance: i128,
    pub admin: Address,
    pub created_at: u64,
    pub record_count: u64,
}

// Cấu trúc lưu từng khoản đóng góp hoặc khoản chi.
#[contracttype]
#[derive(Clone)]
pub struct Record {
    pub number: u64,
    pub actor: Address,
    pub amount: i128,
    pub is_expense: bool,
    pub reason: String,
    pub timestamp: u64,
}

// Các khóa dùng để lưu dữ liệu trên blockchain.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Fund,
    Member(Address),
    Record(u64),
}

// Các mã lỗi của smart contract.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    FundAlreadyExists = 3,
    FundNotFound = 4,
    InvalidAmount = 5,
    NotAdmin = 6,
    InsufficientBalance = 7,
    InvalidName = 8,
    InvalidReason = 9,
    Overflow = 10,
    RecordNotFound = 11,
}

#[contract]
pub struct ClassFund;

// Đọc thông tin quỹ từ bộ nhớ persistent.
fn load_fund(env: &Env) -> Result<Fund, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Fund)
        .ok_or(Error::FundNotFound)
}

#[contractimpl]
impl ClassFund {
    // Khởi tạo địa chỉ lớp trưởng, chỉ được gọi một lần.
    pub fn init(env: Env, admin: Address) -> Result<(), Error> {
        let storage = env.storage().persistent();

        if storage.has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }

        admin.require_auth();

        storage.set(&DataKey::Admin, &admin);

        Ok(())
    }

    // Lớp trưởng tạo quỹ với tên và số tiền mục tiêu.
    pub fn create_fund(
        env: Env,
        admin: Address,
        name: String,
        target: i128,
    ) -> Result<(), Error> {
        let storage = env.storage().persistent();

        let saved_admin: Address = storage
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)?;

        if admin != saved_admin {
            return Err(Error::NotAdmin);
        }

        admin.require_auth();

        if storage.has(&DataKey::Fund) {
            return Err(Error::FundAlreadyExists);
        }

        if target <= 0 {
            return Err(Error::InvalidAmount);
        }

        if name.is_empty() {
            return Err(Error::InvalidName);
        }

        let fund = Fund {
            name,
            target,
            total_received: 0,
            total_spent: 0,
            balance: 0,
            admin,
            created_at: env.ledger().timestamp(),
            record_count: 0,
        };

        storage.set(&DataKey::Fund, &fund);

        Ok(())
    }

    // Ghi nhận khoản đóng góp của một thành viên.
    pub fn contribute(
        env: Env,
        member: Address,
        amount: i128,
    ) -> Result<(), Error> {
        member.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let mut fund = load_fund(&env)?;
        let storage = env.storage().persistent();
        let key = DataKey::Member(member.clone());

        let previous: i128 = match storage.get(&key) {
            Some(value) => value,
            None => 0,
        };

        let new_total = previous
            .checked_add(amount)
            .ok_or(Error::Overflow)?;

        fund.total_received = fund.total_received
            .checked_add(amount)
            .ok_or(Error::Overflow)?;

        fund.balance = fund.balance
            .checked_add(amount)
            .ok_or(Error::Overflow)?;

        fund.record_count = fund.record_count
            .checked_add(1)
            .ok_or(Error::Overflow)?;

        let record = Record {
            number: fund.record_count,
            actor: member,
            amount,
            is_expense: false,
            reason: String::from_str(&env, "Contribution"),
            timestamp: env.ledger().timestamp(),
        };

        storage.set(&key, &new_total);
        storage.set(&DataKey::Fund, &fund);
        storage.set(&DataKey::Record(record.number), &record);

        Ok(())
    }

    // Lớp trưởng ghi nhận khoản chi và lý do chi.
    pub fn record_expense(
        env: Env,
        admin: Address,
        amount: i128,
        reason: String,
    ) -> Result<(), Error> {
        let mut fund = load_fund(&env)?;

        if admin != fund.admin {
            return Err(Error::NotAdmin);
        }

        admin.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        if reason.is_empty() {
            return Err(Error::InvalidReason);
        }

        if amount > fund.balance {
            return Err(Error::InsufficientBalance);
        }

        fund.total_spent = fund.total_spent
            .checked_add(amount)
            .ok_or(Error::Overflow)?;

        fund.balance = fund.balance
            .checked_sub(amount)
            .ok_or(Error::Overflow)?;

        fund.record_count = fund.record_count
            .checked_add(1)
            .ok_or(Error::Overflow)?;

        let record = Record {
            number: fund.record_count,
            actor: admin,
            amount,
            is_expense: true,
            reason,
            timestamp: env.ledger().timestamp(),
        };

        let storage = env.storage().persistent();

        storage.set(&DataKey::Fund, &fund);
        storage.set(&DataKey::Record(record.number), &record);

        Ok(())
    }

    // Xem thông tin quỹ, tổng thu, tổng chi và số dư.
    pub fn get_fund(env: Env) -> Result<Fund, Error> {
        load_fund(&env)
    }

    // Xem tổng số tiền một thành viên đã đóng góp.
    pub fn get_contribution(
        env: Env,
        member: Address,
    ) -> Result<i128, Error> {
        load_fund(&env)?;

        let amount: i128 = match env.storage()
            .persistent()
            .get(&DataKey::Member(member))
        {
            Some(value) => value,
            None => 0,
        };

        Ok(amount)
    }

    // Xem chi tiết một khoản thu hoặc chi theo số thứ tự.
    pub fn get_record(
        env: Env,
        number: u64,
    ) -> Result<Record, Error> {
        load_fund(&env)?;

        env.storage()
            .persistent()
            .get(&DataKey::Record(number))
            .ok_or(Error::RecordNotFound)
    }
}
