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
        require!(
            sol_price > 0 && tokens_per_purchase > 0,
            VoteError::InvalidInputPrice
        );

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

        emit!(TreasuryConfigInitialized {
            authority: ctx.accounts.authority.key(),
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn buy_tokens(ctx: Context<BuyTokens>) -> Result<()> {
        let treasury_config_account = &mut ctx.accounts.treasury_config_account;
        let sol = treasury_config_account.sol_price; // the amount of SOL to pay
        let token_amount = treasury_config_account.tokens_per_purchase; // the amount of x_mint tokens to mint

        let transfer_ix = anchor_lang::system_program::Transfer {
            from: ctx.accounts.buyer.to_account_info(),
            to: ctx.accounts.sol_vault.to_account_info(),
        }; // create an instruction to transfer SOL from the buyer to the sol_vault

        let transfer_ix_result = system_program::transfer(
            CpiContext::new(ctx.accounts.system_program.to_account_info(), transfer_ix),
            sol,
        )?; // @note -> invoke the CPI instruction to transfer SOL from the buyer to the sol_vault

        let mint_authority_seeds = &[b"mint_authority".as_ref(), &[ctx.bumps.mint_authority]];
        let signer_seeds = &[&mint_authority_seeds[..]];

        let cpi_accounts = MintTo {
            mint: ctx.accounts.x_mint.to_account_info(),
            to: ctx.accounts.buyer_token_account.to_account_info(),
            authority: ctx.accounts.mint_authority.to_account_info(),
        }; // create pre-requisites for the CPI instruction to mint the x_mint tokens to the buyer_token_account

        let mint_to_ix = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            cpi_accounts,
            signer_seeds,
        ); //@note -> create a CPI context and later invoke it

        mint_to(mint_to_ix, token_amount)?;

        emit!(TokensPurchased {
            buyer: ctx.accounts.buyer.key(),
            tokens_purchased: token_amount,
            sol_spent: sol,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn register_voter(ctx: Context<RegisterVoter>) -> Result<()> {
        let voter_account = &mut ctx.accounts.voter_account;
        let clock = Clock::get()?;

        require!(
            voter_account.voter == Pubkey::default(),
            VoteError::VoterAlreadyRegistered
        );

        voter_account.voter = ctx.accounts.authority.key();
        voter_account.registered_at = clock.unix_timestamp;
        emit!(VoterRegistered {
            voter: ctx.accounts.authority.key(),
            timestamp: clock.unix_timestamp,
        });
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
        transfer(transfer_ctx, token_amount)?; // @note -> invoke CPI to transfer x_mint tokens

        let proposal_account = &mut ctx.accounts.proposal_account;
        proposal_account.authority = ctx.accounts.authority.key();
        proposal_account.proposal_info = proposal_info;
        proposal_account.deadline = deadline;
        proposal_account.yes_votes = 0;
        proposal_account.no_votes = 0;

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

    pub fn proposal_to_vote(
        ctx: Context<Vote>,
        proposal_id: u8,
        token_amount: u64,
        vote_choice: bool, // true = Yes, false = No
    ) -> Result<()> {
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

        require!(
            proposal_account.proposal_id == proposal_id,
            VoteError::ProposalIdMismatch
        );

        // Verify voter is registered
        require!(
            ctx.accounts.voter_account.voter != Pubkey::default(),
            VoteError::VoterNotRegistered
        );

        // Check if voter has already voted on this proposal
        let vote_record = &mut ctx.accounts.vote_record;
        require!(
            vote_record.voter == Pubkey::default(),
            VoteError::AlreadyVotedOnProposal
        );

        let cpi_accounts = Transfer {
            from: ctx.accounts.voter_token_account.to_account_info(),
            to: ctx.accounts.treasury_token_account.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };

        let transfer_ctx =
            CpiContext::new(ctx.accounts.token_program.to_account_info(), cpi_accounts);
        transfer(transfer_ctx, token_amount)?; // @note -> invoke CPI to transfer x_mint tokens to the proposal

        // Record the vote
        vote_record.voter = ctx.accounts.authority.key();
        vote_record.proposal_id = proposal_id;
        vote_record.token_amount = token_amount;
        vote_record.voted_at = clock.unix_timestamp;
        vote_record.vote_choice = vote_choice;

        // Update proposal vote counts
        if vote_choice {
            proposal_account.yes_votes = proposal_account
                .yes_votes
                .checked_add(1)
                .ok_or(VoteError::ProposalVoteOverflow)?;
        } else {
            proposal_account.no_votes = proposal_account
                .no_votes
                .checked_add(1)
                .ok_or(VoteError::ProposalVoteOverflow)?;
        }
        //@audit-issue -> currently looks like once the x_mint tokens are transferred they are not refunded back

        emit!(VoteRegistered {
            voter: ctx.accounts.authority.key(),
            proposal_id: proposal_id,
            timestamp: clock.unix_timestamp,
        });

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

        // Only consider proposals with more yes votes than no votes, and compare by yes_votes
        if proposal_account.yes_votes > proposal_account.no_votes
            && proposal_account.yes_votes > winner_account.winning_votes
        {
            winner_account.winner_proposal_id = proposal_id;
            winner_account.winning_votes = proposal_account.yes_votes;
            winner_account.proposal_info = proposal_account.proposal_info.clone();
            winner_account.declared_at = clock.unix_timestamp;
        }
        emit!(WinnerDeclared {
            proposal_id: proposal_id,
            timestamp: Clock::get()?.unix_timestamp,
        });
        Ok(())
    }

    pub fn close_proposal(ctx: Context<CloseProposal>, proposal_id: u8) -> Result<()> {
        let clock = Clock::get()?;
        let proposal_account = &mut ctx.accounts.proposal_account;

        require!(
            clock.unix_timestamp >= proposal_account.deadline,
            VoteError::VotingStillOngoing
        );

        emit!(ProposalClosed {
            proposal_id: proposal_id,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn close_voter(ctx: Context<CloseVoter>) -> Result<()> {
        emit!(VoterAccountClosed {
            voter: ctx.accounts.voter_account.voter,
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
        }; //@note -> signer seeds are used since PDA is involved in transfer

        system_program::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.system_program.to_account_info(),
                transfer_ix,
                signer_seeds,
            ),
            amount,
        )?;

        emit!(SolWithdrawnFromVault {
            authority: ctx.accounts.authority.key(),
            amount: amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }
}
