use anchor_lang::prelude::*;

declare_id!("3tSg7dX3NRgNsCyFL4fGw6RWzjhWUUeSCvveBVaZ8PB5");

#[program]
pub mod vote_dapp {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        msg!("Greetings from: {:?}", ctx.program_id);
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize {}
