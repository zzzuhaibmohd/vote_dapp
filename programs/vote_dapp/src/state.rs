use anchor_lang::prelude::*;

#[account] // define the data structure for on chain account and layout
#[derive(InitSpace)]
pub struct TreasuryConfig {
    pub authority: Pubkey,              // who has the authority of the account
    pub x_mint: Pubkey,                 // which token is being used for purchase
    pub treasury_token_account: Pubkey, // this is created to hold the x_mint tokens i.e., TokenAccount
    pub sol_price: u64,                 // to sell the x_mint tokens for sol
    pub tokens_per_purchase: u64,       // how many tokens are being sold for the sol price
    pub bump: u8,                       // storing the bump to create PDA account
}

#[account]
#[derive(InitSpace)]
pub struct Voter {
    pub voter_id: Pubkey,
    pub proposal_voted: u8,
}
