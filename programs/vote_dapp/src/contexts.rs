use crate::errors::*;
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
        seeds = [b"treasury_config"], // @note ->seed harcoded when only one PDA is needed, if multiple instances are needed, add user key etc
        bump
    )]
    pub treasury_config_account: Account<'info, TreasuryConfig>,

    #[account(init, payer = authority, mint::authority = mint_authority,
        mint::decimals = 9, seeds = [b"x_mint"], bump)]
    pub x_mint: Account<'info, Mint>,

    #[account(init, payer = authority, associated_token::mint = x_mint,
        associated_token::authority = authority)]
    // only the authority can control the token account i.e., transfer tokens
    pub treasury_token_account: Account<'info, TokenAccount>, // to hold the x_mint tokens

    #[account(
        init,
        payer = authority,
        space = 8 + ProposalCounter::INIT_SPACE,
        seeds = [b"proposal_counter"],
        bump
    )] // init during treasury initialization and owner is the treasury authority
    pub proposal_counter_account: Account<'info, ProposalCounter>,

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

#[derive(Accounts)]
pub struct BuyTokens<'info> {
    #[account( // reusing the treasury_config_account to get the stored bump value instead of computing it again
        seeds = [b"treasury_config"], 
        bump,
        constraint=treasury_config_account.x_mint == x_mint.key(), // @note -> constraint is used to check if the x_mint token is the same as the one in the treasury_config_account
    )]
    pub treasury_config_account: Account<'info, TreasuryConfig>, // it holds the values of sol_price and tokens_per_purchase which are being used later

    /// CHECK: This account is created to receive SOL from the user
    #[account(mut, seeds = [b"sol_vault"], bump = treasury_config_account.bump)]
    pub sol_vault: AccountInfo<'info>,

    #[account(mut, seeds = [b"x_mint"], bump)]
    pub x_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint=buyer_token_account.owner == buyer.key(), // only the buyer can control the token account i.e., transfer tokens
        constraint=buyer_token_account.mint == x_mint.key(), // the account will hold the x_mint tokens only
    )]
    pub buyer_token_account: Account<'info, TokenAccount>, // the buyer account to recieve the x_mint tokens

    /// CHECK: This account is created to control the mint authority of the x_mint token
    #[account(seeds = [b"mint_authority"], bump)]
    pub mint_authority: AccountInfo<'info>, // need it to mint the x_mint tokens to the buyer_token_account

    #[account(mut)]
    pub buyer: Signer<'info>, // the one who is buying the x_mint tokens

    pub token_program: Program<'info, Token>, // Required for x_mint account operations - has checks and constraints for the account

    pub system_program: Program<'info, System>, // Required for transfer operations
}

#[derive(Accounts)]
pub struct RegisterVoter<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init_if_needed,
        payer = authority,
        space = 8 + Voter::INIT_SPACE,
        seeds = [b"voter", authority.key().as_ref()], // add voter id to the seed to create a unique PDA for each voter
        bump
    )]
    pub voter_account: Account<'info, Voter>,

    pub system_program: Program<'info, System>, // Required for account creation operations
}

#[derive(Accounts)]

pub struct RegisterProposal<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = 8 + Proposal::INIT_SPACE,
        seeds = [b"proposal", proposal_counter_account.proposal_count.to_le_bytes().as_ref()],
        bump
    )]
    pub proposal_account: Account<'info, Proposal>,

    #[account(
        mut,
        seeds = [b"proposal_counter"],
        bump,
    )]
    pub proposal_counter_account: Account<'info, ProposalCounter>,

    pub x_mint: Account<'info, Mint>,

    #[account(mut, constraint=proposal_token_account.owner == authority.key(), constraint=proposal_token_account.mint == x_mint.key())]
    pub proposal_token_account: Account<'info, TokenAccount>,

    #[account(mut, constraint=treasury_token_account.mint == x_mint.key())]
    pub treasury_token_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(proposal_id: u8)]
pub struct Vote<'info> {
    #[account(
        mut,
        seeds = [b"voter", authority.key().as_ref()], 
        bump,
        constraint = voter_account.voter != Pubkey::default() @ VoteError::VoterNotRegistered
    )]
    pub voter_account: Account<'info, Voter>,

    #[account(
        init_if_needed,
        payer = authority,
        space = 8 + VoteRecord::INIT_SPACE,
        seeds = [b"vote", authority.key().as_ref(), proposal_id.to_le_bytes().as_ref()],
        bump
    )]
    pub vote_record: Account<'info, VoteRecord>,

    pub x_mint: Account<'info, Mint>,

    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        constraint=voter_token_account.owner == authority.key(),
        constraint=voter_token_account.mint == x_mint.key(), // @note -> constraint is used to check if the x_mint token is the same as the one in the voter_token_account
    )]
    // @note -> constraint is used to check if the x_mint token is the same as the one in the voter_token_account
    pub voter_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        //constraint=treasury_token_account.owner == token_program.key(),
        constraint=treasury_token_account.mint == x_mint.key()
    )]
    pub treasury_token_account: Account<'info, TokenAccount>,

    #[account(mut, seeds = [b"proposal", proposal_id.to_le_bytes().as_ref()], bump)]
    pub proposal_account: Account<'info, Proposal>,

    pub token_program: Program<'info, Token>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(proposal_id: u8)]
pub struct PickWinner<'info> {
    #[account(init_if_needed, payer = authority, space = 8 + Winner::INIT_SPACE, seeds = [b"winner"], bump)]
    pub winner_account: Account<'info, Winner>, //@note -> init_if_needed is used to init only once and use same account for each proposal winner

    #[account(mut, seeds = [b"proposal", proposal_id.to_le_bytes().as_ref()], bump)]
    pub proposal_account: Account<'info, Proposal>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(proposal_id: u8)]
pub struct CloseProposal<'info> {
    #[account(mut, seeds = [b"proposal", proposal_id.to_le_bytes().as_ref()], bump, close = destination, constraint=proposal_account.authority == authority.key() @ VoteError::UnauthorizedAccess)]
    pub proposal_account: Account<'info, Proposal>, // close is used to send the rent to the destination account

    /// CHECK: This account will recieve the rent
    #[account(mut)]
    pub destination: AccountInfo<'info>, // close = destination

    #[account(mut)]
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
pub struct CloseVoter<'info> {
    #[account(mut, seeds = [b"voter", authority.key().as_ref()], bump, close = authority)]
    pub voter_account: Account<'info, Voter>, //@note -> once the account is closed, the voter might have to register once again as a voter

    #[account(mut)]
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
pub struct WithdrawSol<'info> {
    #[account(mut, seeds = [b"treasury_config"], bump, constraint=treasury_config_account.authority == authority.key() @ VoteError::UnauthorizedAccess)]
    pub treasury_config_account: Account<'info, TreasuryConfig>,

    #[account(mut, seeds = [b"sol_vault"], bump = treasury_config_account.bump)]
    /// CHECK: This PDA holds the SOL tokens
    pub sol_vault: AccountInfo<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}
