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
} as const;

const findPda = (progamId: anchor.web3.PublicKey, seeds: (Buffer | Uint8Array)[]): anchor.web3.PublicKey => {
  const [pda, bump] = anchor.web3.PublicKey.findProgramAddressSync(seeds, progamId);
  return pda;
}

// @note -> target/idl/vote_dapp.json & types/vote_dapp.ts acts as the main file when connecting to the program via UI or tests
describe("vote_dapp", () => {

  let provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.voteDapp as Program<VoteDapp>;

  const adminWallet = (provider.wallet as NodeWallet).payer;
  let treauryConfigPda: anchor.web3.PublicKey;
  let xMintPda: anchor.web3.PublicKey;
  let solVaultPda: anchor.web3.PublicKey;
  let mintAuthorityPda: anchor.web3.PublicKey;

  beforeEach(async () => {
    treauryConfigPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.TREASURY_CONFIG)]);
    xMintPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.X_MINT)]);
    solVaultPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.SOL_VAULT)]);
    mintAuthorityPda = findPda(program.programId, [anchor.utils.bytes.utf8.encode(SEEDS.MINT_AUTHORITY)]);
  });

  it("initializes treasury!", async () => {
    const solPrice = new anchor.BN(1000_000_000);
    const tokensPerPurchase = new anchor.BN(1000_000_000);

    console.log("Treasury Config PDA:", treauryConfigPda);

    const tx = await program.methods.initialize(solPrice, tokensPerPurchase).accounts({
      authority: adminWallet.publicKey, // @note -> other accounts are automatically passed by Anchor
    }).rpc();

    const treasuryAccountData = await program.account.treasuryConfig.fetch(treauryConfigPda);
    console.log("Treasury Account Data:", treasuryAccountData);

    expect(treasuryAccountData.authority.equals(adminWallet.publicKey)).to.be.true;
    expect(treasuryAccountData.xMint.toBase58()).to.equal(xMintPda.toBase58());
    expect(treasuryAccountData.solPrice.toNumber()).to.equal(solPrice.toNumber());
    expect(treasuryAccountData.tokensPerPurchase.toNumber()).to.equal(tokensPerPurchase.toNumber());
  });
});
