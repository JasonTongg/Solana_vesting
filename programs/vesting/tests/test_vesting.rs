#[cfg(test)]
mod tests {
    use vesting::{ID as PROGRAM_ID, EmployeeAccount, VestingAccount};

    use anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::instruction::{AccountMeta, Instruction},
        AccountDeserialize,
    };
    use litesvm::LiteSVM;
    use solana_keypair::Keypair;
    use solana_message::{Message, VersionedMessage};
    use solana_signer::Signer;
    use solana_transaction::versioned::VersionedTransaction;

    const SYSTEM_PROGRAM_ID: Pubkey = anchor_lang::system_program::ID;
    const TOKEN_PROGRAM_ID: Pubkey = anchor_spl::token::ID;
    const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey = anchor_spl::associated_token::ID;

    const LAMPORTS_PER_SOL: u64 = 1_000_000_000;
    const MINT_LEN: usize = 82;
    const COMPANY_NAME: &str = "TestCo";
    const TOTAL_AMOUNT: u64 = 1_000_000; // 1 token at 6 decimals

    // ---- Core helpers ----

    fn send_tx(svm: &mut LiteSVM, user: &Keypair, ix: Instruction) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(&[ix], Some(&user.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[user]).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    fn send_tx_multi(svm: &mut LiteSVM, payer: &Keypair, signers: &[&Keypair], ixs: &[Instruction]) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    // ---- Setup ----

    fn setup() -> (LiteSVM, Keypair, Keypair) {
        let mut svm = LiteSVM::new();
        let program_bytes = include_bytes!("../../../target/deploy/vesting.so");
        svm.add_program(PROGRAM_ID, program_bytes).unwrap();

        let owner = Keypair::new();
        let beneficiary = Keypair::new();
        svm.airdrop(&owner.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();
        svm.airdrop(&beneficiary.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();

        (svm, owner, beneficiary)
    }

    // ---- Clock helper ----

    fn set_clock(svm: &mut LiteSVM, unix_timestamp: i64) {
        svm.set_sysvar(&Clock {
            slot: 0,
            epoch_start_timestamp: 0,
            epoch: 0,
            leader_schedule_epoch: 0,
            unix_timestamp,
        });
    }

    // ---- PDA helpers ----

    fn get_vesting_account_pda(company_name: &str) -> Pubkey {
        Pubkey::find_program_address(&[company_name.as_bytes()], &PROGRAM_ID).0
    }

    fn get_treasury_pda(company_name: &str) -> Pubkey {
        Pubkey::find_program_address(
            &[b"vesting_treasury", company_name.as_bytes()],
            &PROGRAM_ID,
        ).0
    }

    fn get_employee_account_pda(beneficiary: &Pubkey, vesting_account: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[b"employee_vesting", beneficiary.as_ref(), vesting_account.as_ref()],
            &PROGRAM_ID,
        ).0
    }

    fn get_ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint.as_ref()],
            &ASSOCIATED_TOKEN_PROGRAM_ID,
        ).0
    }

    // ---- SPL helpers ----

    fn create_mint(svm: &mut LiteSVM, payer: &Keypair, decimals: u8) -> Keypair {
        let mint = Keypair::new();
        let rent = svm.minimum_balance_for_rent_exemption(MINT_LEN);

        let mut create_data = 0u32.to_le_bytes().to_vec();
        create_data.extend_from_slice(&rent.to_le_bytes());
        create_data.extend_from_slice(&(MINT_LEN as u64).to_le_bytes());
        create_data.extend_from_slice(TOKEN_PROGRAM_ID.as_ref());
        let create_ix = Instruction {
            program_id: SYSTEM_PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(payer.pubkey(), true),
                AccountMeta::new(mint.pubkey(), true),
            ],
            data: create_data,
        };

        let mut init_data = vec![20u8, decimals];
        init_data.extend_from_slice(payer.pubkey().as_ref()); // mint authority = payer
        init_data.extend_from_slice(&0u32.to_le_bytes());     // no freeze authority
        init_data.extend_from_slice(&[0u8; 32]);
        let init_ix = Instruction {
            program_id: TOKEN_PROGRAM_ID,
            accounts: vec![AccountMeta::new(mint.pubkey(), false)],
            data: init_data,
        };

        send_tx_multi(svm, payer, &[payer, &mint], &[create_ix, init_ix]);
        mint
    }

    fn mint_to(svm: &mut LiteSVM, mint_authority: &Keypair, mint: &Pubkey, destination: &Pubkey, amount: u64) {
        let mut data = vec![7u8];
        data.extend_from_slice(&amount.to_le_bytes());
        let ix = Instruction {
            program_id: TOKEN_PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*mint, false),
                AccountMeta::new(*destination, false),
                AccountMeta::new_readonly(mint_authority.pubkey(), true),
            ],
            data,
        };
        send_tx(svm, mint_authority, ix);
    }

    fn get_token_balance(svm: &LiteSVM, account: &Pubkey) -> u64 {
        match svm.get_account(account) {
            Some(acc) if acc.data.len() >= 72 => {
                u64::from_le_bytes(acc.data[64..72].try_into().unwrap())
            }
            _ => 0,
        }
    }

    // ---- Account readers ----

    fn read_vesting_account(svm: &LiteSVM, address: &Pubkey) -> VestingAccount {
        let account = svm.get_account(address).unwrap();
        VestingAccount::try_deserialize(&mut &account.data[..]).unwrap()
    }

    fn read_employee_account(svm: &LiteSVM, address: &Pubkey) -> EmployeeAccount {
        let account = svm.get_account(address).unwrap();
        EmployeeAccount::try_deserialize(&mut &account.data[..]).unwrap()
    }

    // ---- Instruction builders ----

    fn serialize_string(s: &str) -> Vec<u8> {
        let mut out = (s.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(s.as_bytes());
        out
    }

    // discriminator from target/idl/vesting.json
    fn ix_create_vesting_account(signer: &Pubkey, mint: &Pubkey, company_name: &str) -> Instruction {
        let discriminator: [u8; 8] = [186, 196, 129, 92, 145, 85, 206, 253];
        let vesting_account = get_vesting_account_pda(company_name);
        let treasury = get_treasury_pda(company_name);

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&serialize_string(company_name));

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*signer, true),
                AccountMeta::new(vesting_account, false),
                AccountMeta::new_readonly(*mint, false),
                AccountMeta::new(treasury, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
            ],
            data,
        }
    }

    fn ix_create_employee_account(
        owner: &Pubkey,
        beneficiary: &Pubkey,
        vesting_account: &Pubkey,
        company_name: &str,
        start_time: i64,
        end_time: i64,
        total_amount: u64,
        cliff_time: i64,
    ) -> Instruction {
        let discriminator: [u8; 8] = [94, 118, 255, 19, 171, 159, 58, 107];
        let employee_account = get_employee_account_pda(beneficiary, vesting_account);

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&serialize_string(company_name));
        data.extend_from_slice(&start_time.to_le_bytes());
        data.extend_from_slice(&end_time.to_le_bytes());
        data.extend_from_slice(&total_amount.to_le_bytes());
        data.extend_from_slice(&cliff_time.to_le_bytes());

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*owner, true),
                AccountMeta::new_readonly(*beneficiary, false),
                AccountMeta::new_readonly(*vesting_account, false),
                AccountMeta::new(employee_account, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            ],
            data,
        }
    }

    fn ix_claim_tokens(
        beneficiary: &Pubkey,
        vesting_account: &Pubkey,
        mint: &Pubkey,
        treasury: &Pubkey,
        company_name: &str,
    ) -> Instruction {
        let discriminator: [u8; 8] = [108, 216, 210, 231, 0, 212, 42, 64];
        let employee_account = get_employee_account_pda(beneficiary, vesting_account);
        let employee_token_account = get_ata(beneficiary, mint);

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&serialize_string(company_name));

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*beneficiary, true),
                AccountMeta::new(employee_account, false),
                AccountMeta::new(*vesting_account, false),
                AccountMeta::new_readonly(*mint, false),
                AccountMeta::new(*treasury, false),
                AccountMeta::new(employee_token_account, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
            ],
            data,
        }
    }

    // ---- Tests ----

    #[test]
    fn test_create_vesting_account() {
        let (mut svm, owner, _beneficiary) = setup();
        let mint = create_mint(&mut svm, &owner, 6);

        let ix = ix_create_vesting_account(&owner.pubkey(), &mint.pubkey(), COMPANY_NAME);
        assert!(send_tx(&mut svm, &owner, ix), "create_vestng_account failed");

        let vesting_pda = get_vesting_account_pda(COMPANY_NAME);
        let state = read_vesting_account(&svm, &vesting_pda);
        assert_eq!(state.owner, owner.pubkey());
        assert_eq!(state.mint, mint.pubkey());
        assert_eq!(state.company_name, COMPANY_NAME);
        assert_eq!(state.treasury_token_account, get_treasury_pda(COMPANY_NAME));
    }

    #[test]
    fn test_create_employee_account() {
        let (mut svm, owner, beneficiary) = setup();
        let mint = create_mint(&mut svm, &owner, 6);

        let ix = ix_create_vesting_account(&owner.pubkey(), &mint.pubkey(), COMPANY_NAME);
        assert!(send_tx(&mut svm, &owner, ix));

        let vesting_pda = get_vesting_account_pda(COMPANY_NAME);
        let ix = ix_create_employee_account(
            &owner.pubkey(),
            &beneficiary.pubkey(),
            &vesting_pda,
            COMPANY_NAME,
            1_000,
            10_000,
            TOTAL_AMOUNT,
            2_000,
        );
        assert!(send_tx(&mut svm, &owner, ix), "create_employee_account failed");

        let employee_pda = get_employee_account_pda(&beneficiary.pubkey(), &vesting_pda);
        let state = read_employee_account(&svm, &employee_pda);
        assert_eq!(state.beneficiary, beneficiary.pubkey());
        assert_eq!(state.vesting_account, vesting_pda);
        assert_eq!(state.total_amount, TOTAL_AMOUNT);
        assert_eq!(state.total_withdraw, 0);
        assert_eq!(state.start_time, 1_000);
        assert_eq!(state.end_time, 10_000);
        assert_eq!(state.cliff_time, 2_000);
    }

    #[test]
    fn test_claim_tokens_fully_vested() {
        let (mut svm, owner, beneficiary) = setup();
        let mint = create_mint(&mut svm, &owner, 6);
        let vesting_pda = get_vesting_account_pda(COMPANY_NAME);
        let treasury = get_treasury_pda(COMPANY_NAME);

        let ix = ix_create_vesting_account(&owner.pubkey(), &mint.pubkey(), COMPANY_NAME);
        assert!(send_tx(&mut svm, &owner, ix));
        mint_to(&mut svm, &owner, &mint.pubkey(), &treasury, TOTAL_AMOUNT);

        let ix = ix_create_employee_account(
            &owner.pubkey(),
            &beneficiary.pubkey(),
            &vesting_pda,
            COMPANY_NAME,
            1_000,    // start
            10_000,   // end
            TOTAL_AMOUNT,
            2_000,    // cliff
        );
        assert!(send_tx(&mut svm, &owner, ix));

        set_clock(&mut svm, 15_000); // past end_time

        let ix = ix_claim_tokens(
            &beneficiary.pubkey(),
            &vesting_pda,
            &mint.pubkey(),
            &treasury,
            COMPANY_NAME,
        );
        assert!(send_tx(&mut svm, &beneficiary, ix), "claim_tokens failed");

        let employee_ata = get_ata(&beneficiary.pubkey(), &mint.pubkey());
        assert_eq!(get_token_balance(&svm, &employee_ata), TOTAL_AMOUNT);

        let employee_pda = get_employee_account_pda(&beneficiary.pubkey(), &vesting_pda);
        let state = read_employee_account(&svm, &employee_pda);
        assert_eq!(state.total_withdraw, TOTAL_AMOUNT);
    }

    #[test]
    fn test_claim_tokens_partial_vest() {
        let (mut svm, owner, beneficiary) = setup();
        let mint = create_mint(&mut svm, &owner, 6);
        let vesting_pda = get_vesting_account_pda(COMPANY_NAME);
        let treasury = get_treasury_pda(COMPANY_NAME);

        let ix = ix_create_vesting_account(&owner.pubkey(), &mint.pubkey(), COMPANY_NAME);
        assert!(send_tx(&mut svm, &owner, ix));
        mint_to(&mut svm, &owner, &mint.pubkey(), &treasury, TOTAL_AMOUNT);

        // cliff=0, start=0, end=10_000 — 50% vested at t=5_000
        let ix = ix_create_employee_account(
            &owner.pubkey(),
            &beneficiary.pubkey(),
            &vesting_pda,
            COMPANY_NAME,
            0,
            10_000,
            TOTAL_AMOUNT,
            0,
        );
        assert!(send_tx(&mut svm, &owner, ix));

        set_clock(&mut svm, 5_000); // halfway through vesting

        let ix = ix_claim_tokens(
            &beneficiary.pubkey(),
            &vesting_pda,
            &mint.pubkey(),
            &treasury,
            COMPANY_NAME,
        );
        assert!(send_tx(&mut svm, &beneficiary, ix), "partial claim failed");

        let employee_ata = get_ata(&beneficiary.pubkey(), &mint.pubkey());
        // 5_000 / 10_000 * 1_000_000 = 500_000
        assert_eq!(get_token_balance(&svm, &employee_ata), 500_000);
    }

    #[test]
    fn test_claim_tokens_before_cliff() {
        let (mut svm, owner, beneficiary) = setup();
        let mint = create_mint(&mut svm, &owner, 6);
        let vesting_pda = get_vesting_account_pda(COMPANY_NAME);
        let treasury = get_treasury_pda(COMPANY_NAME);

        let ix = ix_create_vesting_account(&owner.pubkey(), &mint.pubkey(), COMPANY_NAME);
        assert!(send_tx(&mut svm, &owner, ix));
        mint_to(&mut svm, &owner, &mint.pubkey(), &treasury, TOTAL_AMOUNT);

        let ix = ix_create_employee_account(
            &owner.pubkey(),
            &beneficiary.pubkey(),
            &vesting_pda,
            COMPANY_NAME,
            1_000,
            10_000,
            TOTAL_AMOUNT,
            5_000, // cliff at 5_000
        );
        assert!(send_tx(&mut svm, &owner, ix));

        set_clock(&mut svm, 2_000); // before cliff

        let ix = ix_claim_tokens(
            &beneficiary.pubkey(),
            &vesting_pda,
            &mint.pubkey(),
            &treasury,
            COMPANY_NAME,
        );
        // expect ClaimNotAvailableYet error
        assert!(!send_tx(&mut svm, &beneficiary, ix), "claim should fail before cliff");
    }
}
