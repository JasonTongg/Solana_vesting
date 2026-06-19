use anchor_lang::prelude::*;

pub mod instructions;
mod state;
mod error;

#[allow(ambiguous_glob_reexports)]
pub use instructions::create_vesting::*;
#[allow(ambiguous_glob_reexports)]
pub use instructions::create_employee::*;
#[allow(ambiguous_glob_reexports)]
pub use instructions::claim_vested_tokens::*;
pub use state::*;

declare_id!("FeVLBUCw2nFdxcirwmkukoHVH18ZT95nbcinE7SoAqrv");

#[program]
pub mod vesting {
    use super::*;

    pub fn create_vesting_account(ctx: Context<CreateVestingAccount>, company_name: String) -> Result<()> {
        instructions::create_vesting::create_vesting_account(ctx, company_name)
    }

    pub fn create_employee_account(ctx: Context<CreateEmployeeAccount>, company_name: String, start_time: i64, cliff_time: i64, end_time: i64, total_amount: u64) -> Result<()> {
        instructions::create_employee::create_employee_account(ctx, company_name, start_time, cliff_time, end_time, total_amount)
    }

    pub fn claim_vested_tokens(ctx: Context<ClaimVestedTokens>) -> Result<()> {
        instructions::claim_vested_tokens::claim_vested_tokens(ctx)
    }
}
