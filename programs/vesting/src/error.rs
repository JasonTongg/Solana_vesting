use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("The cliff period has not been reached yet.")]
    CliffNotReached,
    #[msg("No vested tokens available for claim.")]
    NoVestedTokens,
    #[msg("Invalid vesting schedule.")]
    InvalidVestingSchedule,
    #[msg("Calculation overflow occurred.")]
    CalculationOverflow,
}