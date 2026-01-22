use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_spl::token::{mint_to, MintTo, Token};

mod contexts;
mod state;

use contexts::*;
declare_id!("3tSg7dX3NRgNsCyFL4fGw6RWzjhWUUeSCvveBVaZ8PB5");

#[program]
pub mod vote_dapp {
    use super::*;

    pub fn initialize(
        ctx: Context<InitializeTreasuryConfig>,
        sol_price: u64,
        tokens_per_purchase: u64,
    ) -> Result<()> {
        let treasury_config_account = &mut ctx.accounts.treasury_config_account;
        treasury_config_account.authority = ctx.accounts.authority.key();
        treasury_config_account.bump = ctx.bumps.sol_vault;
        treasury_config_account.x_mint = ctx.accounts.x_mint.key();
        treasury_config_account.sol_price = sol_price;
        treasury_config_account.tokens_per_purchase = tokens_per_purchase;
        Ok(())
    }

    pub fn buy_tokens(ctx: Context<BuyTokens>) -> Result<()> {
        // 1. user will transfer SOL to the sol_vault
        // 2. X_mint token will be minted to the user's account
        // 3. we need treasury_config account to get the sol_price and tokens_per_purchase

        let treasury_config_account = &mut ctx.accounts.treasury_config_account;
        let sol = treasury_config_account.sol_price; // the amount of SOL to pay
        let token_amount = treasury_config_account.tokens_per_purchase; // the amount of x_mint tokens to mint

        let transfer_ix = anchor_lang::system_program::Transfer {
            from: ctx.accounts.buyer.to_account_info(),
            to: ctx.accounts.sol_vault.to_account_info(),
        }; // create an instruction

        let transfer_ix_result = system_program::transfer(
            CpiContext::new(ctx.accounts.system_program.to_account_info(), transfer_ix),
            sol,
        )?; // invoke the CPI instruction to transfer SOL from the buyer to the sol_vault

        let mint_authority_seeds = &[b"mint_authority".as_ref(), &[ctx.bumps.mint_authority]];
        let signer_seeds = &[&mint_authority_seeds[..]];

        let cpi_accounts = MintTo {
            mint: ctx.accounts.x_mint.to_account_info(),
            to: ctx.accounts.buyer_token_account.to_account_info(),
            authority: ctx.accounts.mint_authority.to_account_info(),
        }; //

        let mint_to_ix = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            cpi_accounts,
            signer_seeds,
        );

        mint_to(mint_to_ix, token_amount)?;

        Ok(())
    }

    pub fn register_voter(ctx: Context<RegisterVoter>) -> Result<()> {
        let voter_account = &mut ctx.accounts.voter_account;
        voter_account.voter_id = ctx.accounts.authority.key();
        voter_account.proposal_voted = 0;
        Ok(())
    }
}
