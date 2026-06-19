use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

use crate::error::ErrorCode;
use crate::state::{EmployeeAccount, VestingAccount};

pub fn claim_vested_tokens(ctx: Context<ClaimVestedTokens>) -> Result<()> {
    let employee_account = &mut ctx.accounts.employee_account;
    let now = Clock::get()?.unix_timestamp;

    if now < employee_account.cliff_time {
        return Err(ErrorCode::CliffNotReached.into());
    }

    let passed_time = (now - employee_account.start_time).max(0);
    let total_vesting_time = employee_account.end_time - employee_account.start_time;

    if total_vesting_time <= 0 {
        return Err(ErrorCode::InvalidVestingSchedule.into());
    }

    let vesting_amount = if now >= employee_account.end_time {
        employee_account.total_amount
    } else {
        match employee_account.total_amount.checked_mul(passed_time as u64) {
            Some(product) => product / total_vesting_time as u64,
            None => return Err(ErrorCode::CalculationOverflow.into()),
        }
    };

    let claimable_amount = vesting_amount.saturating_sub(employee_account.total_withdrawn);

    if claimable_amount == 0 {
        return Err(ErrorCode::NoVestedTokens.into());
    }

    let transfer_cpi_accounts = TransferChecked {
        from: ctx.accounts.treasury_token_account.to_account_info(),
        to: ctx.accounts.beneficiary_token_account.to_account_info(),
        authority: ctx.accounts.treasury_token_account.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
    };

    let binding = ctx.accounts.vesting_account.key();
    let signer_seeds: &[&[&[u8]]] = &[&[
        b"treasury".as_ref(),
        ctx.accounts.vesting_account.company_name.as_bytes(),
        binding.as_ref(),
        &[ctx.accounts.vesting_account.treasury_bump]
    ]];

    let cpi_context = CpiContext::new_with_signer(
        ctx.accounts.token_program.key(),
        transfer_cpi_accounts,
        signer_seeds,
    );

    transfer_checked(cpi_context, claimable_amount, ctx.accounts.mint.decimals)?;
    employee_account.total_withdrawn = employee_account.total_withdrawn.saturating_add(claimable_amount);
    Ok(())
}

#[derive(Accounts)]
pub struct ClaimVestedTokens<'info> {
    #[account(mut)]
    pub beneficiary: Signer<'info>,

    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        seeds = [vesting_account.company_name.as_ref()],
        bump,
        has_one = mint,
        has_one = treasury_token_account
    )]
    pub vesting_account: Account<'info, VestingAccount>,

    #[account(
        mut,
        seeds = [b"employee", beneficiary.key().as_ref(), vesting_account.key().as_ref()],
        bump,
        has_one = beneficiary,
        has_one = vesting_account
    )]
    pub employee_account: Account<'info, EmployeeAccount>,

    #[account(
        mut,
        token::mint = mint,
        token::authority = treasury_token_account,
        seeds = [b"treasury", vesting_account.company_name.as_bytes(), vesting_account.key().as_ref()],
        bump
    )]
    pub treasury_token_account: InterfaceAccount<'info, TokenAccount>,

    #[account(
        init_if_needed,
        payer = beneficiary,
        associated_token::mint = mint,
        associated_token::authority = beneficiary,
        associated_token::token_program = token_program
    )]
    pub beneficiary_token_account: InterfaceAccount<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}