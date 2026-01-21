use anchor_lang::prelude::*;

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
}
