use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_spl::token::{mint_to, transfer, MintTo, Token, Transfer};

mod contexts;
mod errors;
mod events;
mod state;

use contexts::*;
use errors::*;
use events::*;
declare_id!("3tSg7dX3NRgNsCyFL4fGw6RWzjhWUUeSCvveBVaZ8PB5");

#[program]
pub mod vote_dapp {
    use super::*;

    const MIN_PROPOSAL_TOKEN_AMOUNT: u64 = 1_000_000;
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

        let proposal_counter_account = &mut ctx.accounts.proposal_counter_account;
        require!(
            proposal_counter_account.proposal_count == 0,
            VoteError::ProposalCounterAlreadyInitialized
        );
        proposal_counter_account.authority = ctx.accounts.authority.key();
        proposal_counter_account.proposal_count = 1;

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

    pub fn register_proposal(
        ctx: Context<RegisterProposal>,
        proposal_info: String,
        deadline: i64,
        token_amount: u64,
    ) -> Result<()> {
        let clock = Clock::get()?;

        require!(clock.unix_timestamp < deadline, VoteError::InvalidDeadline);

        require!(
            token_amount >= MIN_PROPOSAL_TOKEN_AMOUNT,
            VoteError::MinimumProposalTokenAmountNotMet
        );

        let cpi_accounts = Transfer {
            from: ctx.accounts.proposal_token_account.to_account_info(),
            to: ctx.accounts.treasury_token_account.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };

        let transfer_ctx =
            CpiContext::new(ctx.accounts.token_program.to_account_info(), cpi_accounts);
        transfer(transfer_ctx, token_amount)?; // Make the CPI via the Token Program

        let proposal_account = &mut ctx.accounts.proposal_account;
        proposal_account.authority = ctx.accounts.authority.key();
        proposal_account.proposal_info = proposal_info;
        proposal_account.deadline = deadline;

        let proposal_counter_account = &mut ctx.accounts.proposal_counter_account;
        proposal_account.proposal_id = proposal_counter_account.proposal_count;

        proposal_counter_account.proposal_count = proposal_counter_account
            .proposal_count
            .checked_add(1)
            .ok_or(VoteError::ProposalCounterOverflow)?;

        emit!(ProposalRegistered {
            proposal_id: proposal_account.proposal_id,
            creator: proposal_account.authority,
            proposal_info: proposal_account.proposal_info.clone(),
            deadline: proposal_account.deadline,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn proposal_to_vote(ctx: Context<Vote>, proposal_id: u8, token_amount: u64) -> Result<()> {
        let clock = Clock::get()?;

        let proposal_account = &mut ctx.accounts.proposal_account;

        require!(
            proposal_account.deadline > clock.unix_timestamp,
            VoteError::ProposalEnded
        );

        require!(
            token_amount >= MIN_PROPOSAL_TOKEN_AMOUNT,
            VoteError::MinimumProposalTokenAmountNotMet
        );

        let cpi_accounts = Transfer {
            from: ctx.accounts.voter_token_account.to_account_info(),
            to: ctx.accounts.treasury_token_account.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };

        let transfer_ctx =
            CpiContext::new(ctx.accounts.token_program.to_account_info(), cpi_accounts);
        transfer(transfer_ctx, token_amount)?; // Make the CPI via the Token Program

        let voter_account = &mut ctx.accounts.voter_account;
        voter_account.proposal_voted = proposal_id;
        proposal_account.number_of_votes = proposal_account
            .number_of_votes
            .checked_add(1)
            .ok_or(VoteError::ProposalVoteOverflow)?;

        Ok(())
    }

    pub fn pick_winner(ctx: Context<PickWinner>, proposal_id: u8) -> Result<()> {
        let clock = Clock::get()?;
        let proposal_account = &mut ctx.accounts.proposal_account;
        let winner_account = &mut ctx.accounts.winner_account;

        require!(
            clock.unix_timestamp >= proposal_account.deadline,
            VoteError::VotingStillOngoing
        );

        require!(
            proposal_account.number_of_votes > 0,
            VoteError::ProposalHasNoVotes
        );

        if proposal_account.number_of_votes > winner_account.winning_votes {
            winner_account.winner_proposal_id = proposal_id;
            winner_account.winning_votes = proposal_account.number_of_votes;
            winner_account.proposal_info = proposal_account.proposal_info.clone();
            winner_account.declared_at = clock.unix_timestamp;
        }
        Ok(())
    }

    pub fn close_proposal(ctx: Context<CloseProposal>, proposal_id: u8) -> Result<()> {
        let clock = Clock::get()?;
        let proposal_account = &mut ctx.accounts.proposal_account;

        require!(
            clock.unix_timestamp >= proposal_account.deadline,
            VoteError::VotingStillOngoing
        );

        Ok(())
    }

    pub fn close_voter(ctx: Context<CloseVoter>) -> Result<()> {
        emit!(VoterAccountClosed {
            voter: ctx.accounts.voter_account.voter_id,
            rent_recovered_to: ctx.accounts.authority.key(),
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn withdraw_sol(ctx: Context<WithdrawSol>, amount: u64) -> Result<()> {
        let treasury_config_account = &mut ctx.accounts.treasury_config_account;

        let sol_vault_seeds = &[b"sol_vault".as_ref(), &[treasury_config_account.bump]];
        let signer_seeds = &[&sol_vault_seeds[..]];

        let transfer_ix = anchor_lang::system_program::Transfer {
            from: ctx.accounts.sol_vault.to_account_info(),
            to: ctx.accounts.authority.to_account_info(),
        };

        system_program::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.system_program.to_account_info(),
                transfer_ix,
                signer_seeds,
            ),
            amount,
        )?;

        Ok(())
    }
}
