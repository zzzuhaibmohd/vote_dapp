use anchor_lang::prelude::*;

#[error_code]
pub enum VoteError {
    #[msg("Invalid deadline for proposal")]
    InvalidDeadline,

    #[msg("Proposal counter already initialized")]
    ProposalCounterAlreadyInitialized,

    #[msg("Proposal counter overflow")]
    ProposalCounterOverflow,

    #[msg("Minimum proposal token amount not met")]
    MinimumProposalTokenAmountNotMet,

    #[msg("Proposal ended")]
    ProposalEnded,

    #[msg("Proposal vote overflow")]
    ProposalVoteOverflow,

    #[msg("Proposal has no votes")]
    ProposalHasNoVotes,

    #[msg("Voting still ongoing")]
    VotingStillOngoing,

    #[msg("Unauthorized access")]
    UnauthorizedAccess,

    #[msg("Invalid input price")]
    InvalidInputPrice,

    #[msg("Voter already registered")]
    VoterAlreadyRegistered,
}
