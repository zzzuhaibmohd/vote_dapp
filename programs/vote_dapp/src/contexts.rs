use crate::state::*;
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

#[derive(Accounts)] // defines the struct for anchor instruction context
pub struct InitializeTreasuryConfig<'info> {
    #[account(mut)]
    pub authority: Signer<'info>, // the one who pays for the account creation

    #[account(
        init,
        payer = authority,
        space = 8 + TreasuryConfig::INIT_SPACE,
        seeds = [b"treasury_config"], // seed harcoded when only one PDA is needed, if multiple instances are needed, add user key etc
        bump
    )]
    pub treasury_config_account: Account<'info, TreasuryConfig>,

    #[account(init, payer = authority, mint::authority = mint_authority,
        mint::decimals = 6, seeds = [b"x_mint"], bump)]
    pub x_mint: Account<'info, Mint>,

    #[account(init, payer = authority, associated_token::mint = x_mint,
        associated_token::authority = authority)]
    // only the authority can control the token account i.e., transfer tokens
    pub treasury_token_account: Account<'info, TokenAccount>,

    /// CHECK: This account is created to receive SOL from the user
    #[account(mut, seeds = [b"sol_vault"], bump)]
    pub sol_vault: AccountInfo<'info>,

    /// CHECK: This account is created to control the mint authority of the x_mint token
    #[account(seeds = [b"mint_authority"], bump)]
    pub mint_authority: AccountInfo<'info>, // AccountInfo used only when we need public key of the account

    pub token_program: Program<'info, Token>, // Required for x_mint account operations - has checks and constraints for the account

    pub associated_token_program: Program<'info, AssociatedToken>, // Required for treasury_token_account account operations

    pub system_program: Program<'info, System>, // Required for account creation operations
}
