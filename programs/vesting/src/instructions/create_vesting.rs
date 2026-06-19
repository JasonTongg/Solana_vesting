use anchor_lang::prelude::*;
use anchor_spl::{
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use crate::state::{VestingAccount};

pub fn create_vesting_account(ctx: Context<CreateVestingAccount>, company_name: String) -> Result<()> {
    let vesting_account = &mut ctx.accounts.vesting_account;
    vesting_account.owner = ctx.accounts.signer.key();
    vesting_account.mint = ctx.accounts.mint.key();
    vesting_account.treasury_token_account = ctx.accounts.treasury_token_account.key();
    vesting_account.company_name = company_name;
    vesting_account.treasury_bump = ctx.bumps.treasury_token_account;
    vesting_account.bump = ctx.bumps.vesting_account;
    Ok(())
}

#[derive(Accounts)]
#[instruction(company_name: String)]
pub struct CreateVestingAccount<'info> {
    #[account(mut)]
    pub signer: Signer<'info>,

    #[account(
        init,
        payer = signer,
        seeds = [company_name.as_ref()],
        bump,
        space = 8 + VestingAccount::INIT_SPACE
    )]
    pub vesting_account: Account<'info, VestingAccount>,

    #[account(
        mint::token_program = token_program,
    )]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        init,
        payer = signer,
        token::mint = mint,
        token::authority = treasury_token_account,
        seeds = [b"treasury", company_name.as_bytes(), vesting_account.key().as_ref()],
        bump
    )]
    pub treasury_token_account: InterfaceAccount<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
}