use anchor_lang::prelude::*;
use crate::state::{EmployeeAccount, VestingAccount};

pub fn create_employee_account(ctx: Context<CreateEmployeeAccount>, _company_name: String, start_time: i64, cliff_time: i64, end_time: i64, total_amount: u64) -> Result<()> {
    let employee_account = &mut ctx.accounts.employee_account;
    employee_account.beneficiary = ctx.accounts.beneficiary.key();
    employee_account.start_time = start_time;
    employee_account.cliff_time = cliff_time;
    employee_account.end_time = end_time;
    employee_account.vesting_account = ctx.accounts.vesting_account.key();
    employee_account.total_amount = total_amount;
    employee_account.total_withdrawn = 0;
    employee_account.bump = ctx.bumps.employee_account;
    Ok(())
}

#[derive(Accounts)]
#[instruction(company_name: String)]
pub struct CreateEmployeeAccount<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    pub beneficiary: SystemAccount<'info>,

    #[account(
        seeds = [company_name.as_ref()],
        bump,
        has_one = owner
    )]
    pub vesting_account: Account<'info, VestingAccount>,

    #[account(
        init,
        payer = owner,
        seeds = [b"employee", beneficiary.key().as_ref(), vesting_account.key().as_ref()],
        bump,
        space = 8 + EmployeeAccount::INIT_SPACE
    )]
    pub employee_account: Account<'info, EmployeeAccount>,

    pub system_program: Program<'info, System>,
}