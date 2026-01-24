use anchor_lang::prelude::*;

#[event]
pub struct TreasuryConfigInitialized {
    pub authority: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct TokensPurchased {
    pub buyer: Pubkey,
    pub tokens_purchased: u64,
    pub sol_spent: u64,
    pub timestamp: i64,
}

#[event]
pub struct VoterRegistered {
    pub voter: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct ProposalRegistered {
    pub proposal_id: u8,
    pub creator: Pubkey,
    pub proposal_info: String,
    pub deadline: i64,
    pub timestamp: i64,
}

#[event]
pub struct VoteRegistered {
    pub voter: Pubkey,
    pub proposal_id: u8,
    pub timestamp: i64,
}

#[event]
pub struct WinnerDeclared {
    pub proposal_id: u8,
    pub timestamp: i64,
}

#[event]
pub struct VoterAccountClosed {
    pub voter: Pubkey,
    pub rent_recovered_to: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct ProposalClosed {
    pub proposal_id: u8,
    pub timestamp: i64,
}

#[event]
pub struct SolWithdrawnFromVault {
    pub authority: Pubkey,
    pub amount: u64,
    pub timestamp: i64,
}
