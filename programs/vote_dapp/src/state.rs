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
    pub proposal_voted: u8, //@note -> current each voter can vote only once across all proposals? Need to fix it at end!
                            // not sure how much code changes are needed to fix this!
}

#[account]
#[derive(InitSpace)]
pub struct Proposal {
    pub proposal_id: u8,
    pub number_of_votes: u8,
    pub deadline: i64,
    #[max_len(64)]
    //@note -> String does not have a fixed size, so we need to specify the max length
    pub proposal_info: String,
    pub authority: Pubkey, // the one who created the proposal
}

#[account]
#[derive(InitSpace)]
pub struct ProposalCounter {
    pub authority: Pubkey,
    pub proposal_count: u8, // used to store the proposal id, only one instance is needed
}

#[account]
#[derive(InitSpace)]
pub struct Winner {
    pub winner_proposal_id: u8,
    pub winning_votes: u8, // number of min votes to win the proposal
    #[max_len(64)]
    pub proposal_info: String,
    pub declared_at: i64,
}
