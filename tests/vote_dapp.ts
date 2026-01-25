import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { VoteDapp } from "../target/types/vote_dapp";

import { expect } from "chai";
import { getOrCreateAssociatedTokenAccount, getAccount } from "@solana/spl-token";
import { NodeWallet } from "@project-serum/anchor/dist/cjs/anchor";


const SEEDS = {
  TREASURY_CONFIG: "treasury_config",
  X_MINT: "x_mint",
  TREASURY_TOKEN_ACCOUNT: "treasury_token_account",
  SOL_VAULT: "sol_vault",
  MINT_AUTHORITY: "mint_authority",
  VOTER: "voter",
  PROPOSAL: "proposal",
  PROPOSAL_COUNTER: "proposal_counter",
  WINNER: "winner",
} as const;

const findPda = (progamId: anchor.web3.PublicKey, seeds: (Buffer | Uint8Array)[]): anchor.web3.PublicKey => {
  const [pda, bump] = anchor.web3.PublicKey.findProgramAddressSync(seeds, progamId);
  return pda;
}

const fundAddress = async (
  connection: anchor.web3.Connection,
  address: anchor.web3.PublicKey,
  amount: number = 2 * anchor.web3.LAMPORTS_PER_SOL
): Promise<void> => {
  const airdropSignature = await connection.requestAirdrop(address, amount);
  await connection.confirmTransaction(airdropSignature);
}

const getBlockTime = async (connection: anchor.web3.Connection): Promise<number> => {
  const slot = await connection.getSlot();
  const blockTime = await connection.getBlockTime(slot);
  if (blockTime === null) {
    throw new Error("Failed to get block time");
  }
  return blockTime;
}

// Constants
const PROPOSAL_ID = 1;
const DEFAULT_AIRDROP_AMOUNT = 2 * anchor.web3.LAMPORTS_PER_SOL;
const MIN_PROPOSAL_TOKEN_AMOUNT = 1_000_000;
const INSUFFICIENT_TOKEN_AMOUNT = 999_999;
const TEST_DEADLINE_OFFSET_SECONDS = 2; // 2 seconds to test the deadline
const WITHDRAW_AMOUNT = 100_000_000; // 0.1 SOL
const VOTING_WAIT_TIME_MS = 2000; // 2 seconds to test the voting

// @note -> target/idl/vote_dapp.json & types/vote_dapp.ts acts as the main file when connecting to the program via UI or tests
describe("vote_dapp", () => {
  // Provider & Program Setup
  const provider = anchor.AnchorProvider.env();
  const connection = provider.connection;
  anchor.setProvider(provider);
  const program = anchor.workspace.voteDapp as Program<VoteDapp>;

  // Wallets
  const adminWallet = (provider.wallet as NodeWallet).payer;
  const proposalCreatorWallet = new anchor.web3.Keypair();
  const voterWallet = new anchor.web3.Keypair();

  // Program Derived Addresses (PDAs)
  let treauryConfigPda: anchor.web3.PublicKey;
  let xMintPda: anchor.web3.PublicKey;
  let solVaultPda: anchor.web3.PublicKey;
  let mintAuthorityPda: anchor.web3.PublicKey;
  let voterPda: anchor.web3.PublicKey;
  let proposalPda: anchor.web3.PublicKey;
  let proposalCounterPda: anchor.web3.PublicKey;
  let winnerPda: anchor.web3.PublicKey;

  // Token Accounts
  let treasuryTokenAccount: anchor.web3.PublicKey;
  let proposalCreatorTokenAccount: anchor.web3.PublicKey;
  let voterTokenAccount: anchor.web3.PublicKey;

  // Initialize PDAs
  beforeEach(async () => {
    treauryConfigPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.TREASURY_CONFIG)
    ]);

    xMintPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.X_MINT)
    ]);

    solVaultPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.SOL_VAULT)
    ]);

    mintAuthorityPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.MINT_AUTHORITY)
    ]);

    voterPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.VOTER),
      voterWallet.publicKey.toBuffer()
    ]);

    proposalPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.PROPOSAL),
      Buffer.from([PROPOSAL_ID]) // @note -> 1 is the proposal id
    ]);

    proposalCounterPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.PROPOSAL_COUNTER)
    ]);

    winnerPda = findPda(program.programId, [
      anchor.utils.bytes.utf8.encode(SEEDS.WINNER)
    ]);
  });

  // Create and fund token accounts
  const createTokenAccounts = async () => {
    // Fund wallets with SOL for transaction fees
    await fundAddress(connection, proposalCreatorWallet.publicKey, DEFAULT_AIRDROP_AMOUNT);
    await fundAddress(connection, voterWallet.publicKey, DEFAULT_AIRDROP_AMOUNT);

    // Create token accounts
    treasuryTokenAccount = (
      await getOrCreateAssociatedTokenAccount(
        connection,
        adminWallet,
        xMintPda,
        adminWallet.publicKey
      )
    ).address;

    proposalCreatorTokenAccount = (
      await getOrCreateAssociatedTokenAccount(
        connection,
        proposalCreatorWallet,
        xMintPda,
        proposalCreatorWallet.publicKey
      )
    ).address;

    voterTokenAccount = (
      await getOrCreateAssociatedTokenAccount(
        connection,
        voterWallet,
        xMintPda,
        voterWallet.publicKey
      )
    ).address;
  };

  describe("1. Initialize treasury", () => {
    it("1.1 should FAIL to initialize treasury with invalid input!", async () => {
      const solPrice = new anchor.BN(0);
      const tokensPerPurchase = new anchor.BN(0);

      try {
        await program.methods
          .initialize(solPrice, tokensPerPurchase)
          .accounts({
            authority: adminWallet.publicKey,
          })
          .signers([adminWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("InvalidInputPrice");
      }
    });

    it("1.2 initializes treasury successfully!", async () => {
      const solPrice = new anchor.BN(1000_000_000); // 1 SOL
      const tokensPerPurchase = new anchor.BN(1000_000_000); // 1000 tokens

      await program.methods
        .initialize(solPrice, tokensPerPurchase)
        .accounts({
          authority: adminWallet.publicKey, // @note -> other accounts are automatically passed by Anchor
        })
        .rpc();

      const treasuryAccountData = await program.account.treasuryConfig.fetch(treauryConfigPda);

      expect(treasuryAccountData.authority.equals(adminWallet.publicKey)).to.be.true;
      expect(treasuryAccountData.xMint.toBase58()).to.equal(xMintPda.toBase58());
      expect(treasuryAccountData.solPrice.toNumber()).to.equal(solPrice.toNumber());
      expect(treasuryAccountData.tokensPerPurchase.toNumber()).to.equal(tokensPerPurchase.toNumber());

      await createTokenAccounts();
    });
  });

  describe("2. Buy tokens", () => {
    it("2.1 buys tokens for proposal creator!", async () => {
      const tokenBalanceBefore = (await getAccount(connection, proposalCreatorTokenAccount)).amount;

      await program.methods
        .buyTokens()
        .accounts({
          buyer: proposalCreatorWallet.publicKey,
          buyerTokenAccount: proposalCreatorTokenAccount,
        })
        .signers([proposalCreatorWallet])
        .rpc();

      const tokenBalanceAfter = (await getAccount(connection, proposalCreatorTokenAccount)).amount;
      expect(new anchor.BN(tokenBalanceAfter).gt(new anchor.BN(tokenBalanceBefore))).to.be.true;
    });

    it("2.2 buys tokens for voter!", async () => {
      const tokenBalanceBefore = (await getAccount(connection, voterTokenAccount)).amount;

      await program.methods
        .buyTokens()
        .accounts({
          buyer: voterWallet.publicKey,
          buyerTokenAccount: voterTokenAccount,
        })
        .signers([voterWallet])
        .rpc();

      const tokenBalanceAfter = (await getAccount(connection, voterTokenAccount)).amount;
      expect(new anchor.BN(tokenBalanceAfter).gt(new anchor.BN(tokenBalanceBefore))).to.be.true;
    });
  });

  describe("3. Voting", () => {
    it("3.1 registers voter!", async () => {
      await program.methods
        .registerVoter()
        .accounts({
          authority: voterWallet.publicKey,
        })
        .signers([voterWallet])
        .rpc();

      const voterAccountData = await program.account.voteRecord.fetch(voterPda);
      expect(voterAccountData.voter.equals(voterWallet.publicKey)).to.be.true;
    });
    it("3.2 should FAIL to register voter when already registered!", async () => {
      try {
        await program.methods
          .registerVoter()
          .accounts({
            authority: voterWallet.publicKey,
          })
          .signers([voterWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("VoterAlreadyRegistered");
      }
    });
  });

  describe("4. Register proposal", () => {
    it("4.1 should FAIL to register proposal with invalid deadline!", async () => {
      const currentBlockTime = await getBlockTime(connection);
      const deadlineTime = new anchor.BN(currentBlockTime - 1);
      const proposalInfo = "Lets Get Rusty!";
      const tokenAmount = new anchor.BN(MIN_PROPOSAL_TOKEN_AMOUNT);

      try {
        await program.methods
          .registerProposal(proposalInfo.toString(), deadlineTime, tokenAmount)
          .accounts({
            authority: proposalCreatorWallet.publicKey,
            proposalTokenAccount: proposalCreatorTokenAccount,
            treasuryTokenAccount: treasuryTokenAccount,
            xMint: xMintPda,
          })
          .signers([proposalCreatorWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("InvalidDeadline");
      }
    });

    it("4.2 should FAIL to register proposal with insufficient token amount!", async () => {
      const currentBlockTime = await getBlockTime(connection);
      const oneDayInSeconds = 1000 * 60 * 60 * 24;
      const deadlineTime = new anchor.BN(currentBlockTime + oneDayInSeconds);
      const proposalInfo = "Lets Get Rusty!";
      const tokenAmount = new anchor.BN(INSUFFICIENT_TOKEN_AMOUNT);

      try {
        await program.methods
          .registerProposal(proposalInfo.toString(), deadlineTime, tokenAmount)
          .accounts({
            authority: proposalCreatorWallet.publicKey,
            proposalTokenAccount: proposalCreatorTokenAccount,
            treasuryTokenAccount: treasuryTokenAccount,
            xMint: xMintPda,
          })
          .signers([proposalCreatorWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("MinimumProposalTokenAmountNotMet");
      }
    });
    it("4.3 registers proposal successfully!", async () => {
      const currentBlockTime = await getBlockTime(connection);
      const deadlineTime = new anchor.BN(currentBlockTime + TEST_DEADLINE_OFFSET_SECONDS);
      const proposalInfo = "Lets Get Rusty!";
      const tokenAmount = new anchor.BN(MIN_PROPOSAL_TOKEN_AMOUNT);

      await program.methods
        .registerProposal(proposalInfo.toString(), deadlineTime, tokenAmount)
        .accounts({
          authority: proposalCreatorWallet.publicKey,
          proposalTokenAccount: proposalCreatorTokenAccount,
          treasuryTokenAccount: treasuryTokenAccount,
          xMint: xMintPda,
        })
        .signers([proposalCreatorWallet])
        .rpc();

      const proposalAccountData = await program.account.proposal.fetch(proposalPda);
      const proposalCounterData = await program.account.proposalCounter.fetch(proposalCounterPda);

      expect(proposalCounterData.proposalCount).to.equal(PROPOSAL_ID + 1);
      expect(proposalAccountData.proposalInfo.toString()).to.equal(proposalInfo);
      expect(proposalAccountData.deadline.toNumber()).to.equal(deadlineTime.toNumber());
      expect(proposalAccountData.authority.equals(proposalCreatorWallet.publicKey)).to.be.true;
      expect(proposalAccountData.proposalId).to.equal(PROPOSAL_ID);
    });
  });

  describe("5. Casting a Vote", () => {
    it("5.1 casts a vote successfully!", async () => { //@note: there is no yes/ no, assumption is that if voted then agree to the proposal
      const tokenAmount = new anchor.BN(MIN_PROPOSAL_TOKEN_AMOUNT);

      await program.methods
        .proposalToVote(PROPOSAL_ID, tokenAmount, true)
        .accounts({
          authority: voterWallet.publicKey,
          voterTokenAccount: voterTokenAccount,
          treasuryTokenAccount: treasuryTokenAccount,
          xMint: xMintPda,
        })
        .signers([voterWallet])
        .rpc();
    });

    it("5.2 should FAIL to cast a vote when voted twice for the same proposal!", async () => {
      const tokenAmount = new anchor.BN(MIN_PROPOSAL_TOKEN_AMOUNT);

      try {
        await program.methods
          .proposalToVote(PROPOSAL_ID, tokenAmount, true)
          .accounts({
            authority: voterWallet.publicKey,
            voterTokenAccount: voterTokenAccount,
            treasuryTokenAccount: treasuryTokenAccount,
            xMint: xMintPda,
          })
          .signers([voterWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("AlreadyVotedOnProposal");
      }
    });
  });

  describe("6. Picking a Winner", () => {
    it("6.1 should FAIL to pick a winner when voting is not complete!", async () => {
      try {
        await program.methods
          .pickWinner(PROPOSAL_ID)
          .accounts({
            authority: proposalCreatorWallet.publicKey,
          })
          .signers([proposalCreatorWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("VotingStillOngoing");
      }
    });

    it("6.2 should PASS to pick a winner when voting is complete!", async () => {
      const deadline = (await program.account.proposal.fetch(proposalPda)).deadline.toNumber();
      // wait for the time of deadline to pass
      await new Promise(resolve => setTimeout(resolve, VOTING_WAIT_TIME_MS));

      await program.methods
        .pickWinner(PROPOSAL_ID)
        .accountsPartial({
          authority: adminWallet.publicKey,
        })
        .signers([adminWallet])
        .rpc();

      const winnerAccountData = await program.account.winner.fetch(winnerPda);
      expect(winnerAccountData.winnerProposalId).to.equal(PROPOSAL_ID);
      expect(winnerAccountData.winningVotes).to.equal(1);
    });
  });

  describe("7. Closing a Proposal", () => {
    it("7.1 should PASS to close a proposal when voting is complete!", async () => {
      const accountInfoBefore = await connection.getAccountInfo(proposalPda);
      expect(accountInfoBefore).to.not.be.null;

      await program.methods
        .closeProposal(PROPOSAL_ID)
        .accounts({
          authority: proposalCreatorWallet.publicKey,
          destination: proposalCreatorWallet.publicKey,
        })
        .signers([proposalCreatorWallet])
        .rpc();

      const accountInfoAfter = await connection.getAccountInfo(proposalPda);
      expect(accountInfoAfter).to.be.null;
    });
  });

  describe("8. Closing a Voter", () => {
    it("8.1 should PASS to close a voter!", async () => {
      const accountInfoBefore = await connection.getAccountInfo(voterPda);
      expect(accountInfoBefore).to.not.be.null;

      await program.methods
        .closeVoter()
        .accounts({
          authority: voterWallet.publicKey,
        })
        .signers([voterWallet])
        .rpc();

      const accountInfoAfter = await connection.getAccountInfo(voterPda);
      expect(accountInfoAfter).to.be.null;
    });
  });

  describe("9. Withdrawing SOL", () => {
    it("9.1 should PASS to withdraw SOL!", async () => {
      const amount = new anchor.BN(WITHDRAW_AMOUNT); // 0.1 SOL
      const solBalanceBefore = await connection.getBalance(adminWallet.publicKey);

      await program.methods
        .withdrawSol(amount)
        .accounts({
          authority: adminWallet.publicKey,
        })
        .signers([adminWallet])
        .rpc();

      const solBalanceAfter = await connection.getBalance(adminWallet.publicKey);
      expect(solBalanceAfter).to.be.greaterThan(solBalanceBefore);
    });

    it("9.2 should FAIL to withdraw SOL when not authorized!", async () => {
      const amount = new anchor.BN(WITHDRAW_AMOUNT); // 0.1 SOL

      try {
        await program.methods
          .withdrawSol(amount)
          .accounts({
            authority: voterWallet.publicKey,
          })
          .signers([voterWallet])
          .rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("UnauthorizedAccess");
      }
    });
  });
});