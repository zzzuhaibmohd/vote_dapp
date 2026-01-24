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

const PROPOSAL_ID = 1;

// @note -> target/idl/vote_dapp.json & types/vote_dapp.ts acts as the main file when connecting to the program via UI or tests
describe("vote_dapp", () => {

  let provider = anchor.AnchorProvider.env();
  let connection = provider.connection;
  anchor.setProvider(provider);

  const program = anchor.workspace.voteDapp as Program<VoteDapp>;

  const adminWallet = (provider.wallet as NodeWallet).payer;

  let proposalCreatorWallet = new anchor.web3.Keypair();
  let voterWallet = new anchor.web3.Keypair();
  let treauryConfigPda: anchor.web3.PublicKey;
  let xMintPda: anchor.web3.PublicKey;
  let solVaultPda: anchor.web3.PublicKey;
  let mintAuthorityPda: anchor.web3.PublicKey;
  let treasuryTokenAccount: anchor.web3.PublicKey;
  let proposalCreatorTokenAccount: anchor.web3.PublicKey;
  let voterAccount: anchor.web3.PublicKey;
  let voterPda: anchor.web3.PublicKey;
  let proposalPda: anchor.web3.PublicKey;
  let proposalCounterPda: anchor.web3.PublicKey;
  let voterTokenAccount: anchor.web3.PublicKey;
  let winnerPda: anchor.web3.PublicKey;

  beforeEach(async () => {
    treauryConfigPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.TREASURY_CONFIG)]);
    xMintPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.X_MINT)]);
    solVaultPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.SOL_VAULT)]);
    mintAuthorityPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.MINT_AUTHORITY)]);
    voterPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.VOTER), voterWallet.publicKey.toBuffer()]);
    proposalPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.PROPOSAL), Buffer.from([PROPOSAL_ID])]); // @note -> 1 is the proposal id
    proposalCounterPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.PROPOSAL_COUNTER)]);
    winnerPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.WINNER)]);
  });

  const createTokenAccounts = async () => {
    treasuryTokenAccount = (await getOrCreateAssociatedTokenAccount(
      provider.connection,
      adminWallet,
      xMintPda,
      adminWallet.publicKey,
    )).address;

    // Fund addresses with SOL so they can pay for transaction fees
    await fundAddress(provider.connection, proposalCreatorWallet.publicKey);
    await fundAddress(provider.connection, voterWallet.publicKey);

    proposalCreatorTokenAccount = (await getOrCreateAssociatedTokenAccount(
      provider.connection,
      proposalCreatorWallet,
      xMintPda,
      proposalCreatorWallet.publicKey,
    )).address;

    voterTokenAccount = (await getOrCreateAssociatedTokenAccount(
      provider.connection,
      voterWallet,
      xMintPda,
      voterWallet.publicKey,
    )).address;
  }

  describe("1. Initialize treasury", () => {
    it("1.1 initializes treasury!", async () => {
      const solPrice = new anchor.BN(1000_000_000);
      const tokensPerPurchase = new anchor.BN(1000_000_000);

      const tx = await program.methods.initialize(solPrice, tokensPerPurchase).accounts({
        authority: adminWallet.publicKey, // @note -> other accounts are automatically passed by Anchor
      }).rpc();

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
      await program.methods.buyTokens().accounts({
        buyer: proposalCreatorWallet.publicKey,
        // treasuryTokenAccount: treasuryTokenAccount, // Not needed - tokens are minted directly to buyer_token_account
        buyerTokenAccount: proposalCreatorTokenAccount,
        //xMint: xMintPda,
      }).signers([proposalCreatorWallet]).rpc();

      const tokenBalanceAfter = (await getAccount(connection, proposalCreatorTokenAccount)).amount;
      expect(new anchor.BN(tokenBalanceAfter).gt(new anchor.BN(tokenBalanceBefore))).to.be.true;
    });

    it("2.2 buys tokens for voter!", async () => {
      const tokenBalanceBefore = (await getAccount(connection, voterTokenAccount)).amount;
      await program.methods.buyTokens().accounts({
        buyer: voterWallet.publicKey,
        buyerTokenAccount: voterTokenAccount,
      }).signers([voterWallet]).rpc();
      const tokenBalanceAfter = (await getAccount(connection, voterTokenAccount)).amount;
      expect(new anchor.BN(tokenBalanceAfter).gt(new anchor.BN(tokenBalanceBefore))).to.be.true;
    });

  });

  describe("3. Voting", () => {
    it("3.1 registers voter!", async () => {
      const tx = await program.methods.registerVoter().accounts({
        authority: voterWallet.publicKey,
      }).signers([voterWallet]).rpc();

      const voterAccountData = await program.account.voter.fetch(voterPda);
      expect(voterAccountData.voterId.equals(voterWallet.publicKey)).to.be.true;
    });
  });

  describe("4. Register proposal", () => {
    it("4.1 registers proposal!", async () => {
      const currentBlockTime = await getBlockTime(connection);
      const deadlineTime = new anchor.BN(currentBlockTime + 10); // 10 seconds
      const proposalInfo = "Lets Get Rusty!";
      const tokenAmount = new anchor.BN(1_000_000);

      const tx = await program.methods.registerProposal(proposalInfo.toString(), deadlineTime, tokenAmount).accounts({
        authority: proposalCreatorWallet.publicKey,
        proposalTokenAccount: proposalCreatorTokenAccount,
        proposalCounterAccount: proposalCounterPda,
        treasuryTokenAccount: treasuryTokenAccount,
        xMint: xMintPda,
      }).signers([proposalCreatorWallet]).rpc();

      let proposalAccountData = await program.account.proposal.fetch(proposalPda);
      let proposalCounterData = await program.account.proposalCounter.fetch(proposalCounterPda);

      expect(proposalCounterData.proposalCount).to.equal(PROPOSAL_ID + 1);

      expect(proposalAccountData.proposalInfo.toString()).to.equal(proposalInfo);
      expect(proposalAccountData.deadline.toNumber()).to.equal(deadlineTime.toNumber());
      expect(proposalAccountData.authority.equals(proposalCreatorWallet.publicKey)).to.be.true;
      expect(proposalAccountData.proposalId).to.equal(PROPOSAL_ID);
    });

    it("4.2 fails to register proposal with insufficient token amount!", async () => {
      const currentBlockTime = await getBlockTime(connection);
      const deadlineTime = new anchor.BN(currentBlockTime + 1000 * 60 * 60 * 24); // 1 day
      const proposalInfo = "Lets Get Rusty!";
      const tokenAmount = new anchor.BN(999_999);

      try {
        await program.methods.registerProposal(proposalInfo.toString(), deadlineTime, tokenAmount).accounts({
          authority: proposalCreatorWallet.publicKey,
          proposalTokenAccount: proposalCreatorTokenAccount,
          proposalCounterAccount: proposalCounterPda,
          treasuryTokenAccount: treasuryTokenAccount,
          xMint: xMintPda,
        }).signers([proposalCreatorWallet]).rpc();

      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("MinimumProposalTokenAmountNotMet");
      }
    });
  });

  describe("5. Casting a Vote", () => {
    it("5.1 casts a vote!", async () => {
      const tokenAmount = new anchor.BN(1_000_000);

      const tx = await program.methods.proposalToVote(PROPOSAL_ID, tokenAmount).accounts({
        authority: voterWallet.publicKey,
        voterTokenAccount: voterTokenAccount,
        treasuryTokenAccount: treasuryTokenAccount,
        xMint: xMintPda,
      }).signers([voterWallet]).rpc();

    });
  });

  describe("6. Picking a Winner", () => {
    it("6.1 should FAIL to pick a winner when voting is still ongoing!", async () => {
      try {
        await program.methods.pickWinner(PROPOSAL_ID).accounts({
          authority: proposalCreatorWallet.publicKey,
        }).signers([proposalCreatorWallet]).rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("VotingStillOngoing");
      }
    });

    it("6.2 shoudl PASS to pick a winner when voting is complete!", async () => {

      const deadline = (await program.account.proposal.fetch(proposalPda)).deadline.toNumber();
      await new Promise(resolve => setTimeout(resolve, 10000));
      const tx = await program.methods.pickWinner(PROPOSAL_ID).accountsPartial({
        authority: adminWallet.publicKey,
      }).signers([adminWallet]).rpc();

      const winnerAccountData = await program.account.winner.fetch(winnerPda);
      expect(winnerAccountData.winnerProposalId).to.equal(PROPOSAL_ID);
      expect(winnerAccountData.winningVotes).to.equal(1);
    });
  });

  describe("7. Closing a Proposal", () => {
    it("7.1 should PASS to close a proposal when voting is complete!", async () => {
      const accountInfoBefore = await connection.getAccountInfo(proposalPda);
      expect(accountInfoBefore).to.not.be.null;
      await program.methods.closeProposal(PROPOSAL_ID).accounts({
        authority: proposalCreatorWallet.publicKey,
        destination: proposalCreatorWallet.publicKey,
      }).signers([proposalCreatorWallet]).rpc();
      const accountInfoAfter = await connection.getAccountInfo(proposalPda);
      expect(accountInfoAfter).to.be.null;
    });
  });

  describe("8. Closing a Voter", () => {
    it("8.1 should PASS to close a voter!", async () => {
      const accountInfoBefore = await connection.getAccountInfo(voterPda);
      expect(accountInfoBefore).to.not.be.null;
      await program.methods.closeVoter().accounts({
        authority: voterWallet.publicKey,
      }).signers([voterWallet]).rpc();
      const accountInfoAfter = await connection.getAccountInfo(voterPda);
      expect(accountInfoAfter).to.be.null;
    });
  });

  describe("9. Withdrawing SOL", () => {
    it("9.1 should PASS to withdraw SOL!", async () => {
      const amount = new anchor.BN(100_000_000); // 0.1 SOL
      const solBalanceBefore = await connection.getBalance(adminWallet.publicKey);


      await program.methods.withdrawSol(amount).accounts({
        authority: adminWallet.publicKey,
      }).signers([adminWallet]).rpc();

      const solBalanceAfter = await connection.getBalance(adminWallet.publicKey);
      expect(solBalanceAfter).to.be.greaterThan(solBalanceBefore);
    });
    it("9.2 should FAIL to withdraw SOL when not authorized!", async () => {
      const amount = new anchor.BN(100_000_000); // 0.1 SOL
      try {
        await program.methods.withdrawSol(amount).accounts({
          authority: voterWallet.publicKey,
        }).signers([voterWallet]).rpc();
      } catch (err) {
        expect(err).to.be.instanceOf(Error);
        const anchorError = err as anchor.AnchorError;
        expect(anchorError.error.errorCode.code).to.equal("UnauthorizedAccess");
      }
    });
  });
});