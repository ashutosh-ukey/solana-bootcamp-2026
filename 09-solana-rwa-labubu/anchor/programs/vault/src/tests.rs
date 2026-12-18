#[cfg(test)]
mod tests {
    use litesvm::LiteSVM;
    use solana_sdk::{
        instruction::{AccountMeta, Instruction},
        pubkey,
        pubkey::Pubkey,
        signature::Keypair,
        signer::Signer,
        transaction::Transaction,
    };

    // LiteSVM 0.18 uses newer Solana types than Anchor 0.31, so convert the
    // program's ID into the test's Pubkey type.
    const PROGRAM_ID: Pubkey = Pubkey::new_from_array(crate::ID.to_bytes());

    const SYSTEM_PROGRAM_ID: Pubkey = pubkey!("11111111111111111111111111111111");
    const TOKEN_2022_PROGRAM_ID: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
    const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey =
        pubkey!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
    const RENT_SYSVAR_ID: Pubkey = pubkey!("SysvarRent111111111111111111111111111111111");

    const LAMPORTS_PER_SOL: u64 = 1_000_000_000;
    const RARE_LABUBU_ID: u8 = 11;

    // Anchor discriminators: sha256("global:<instruction_name>")[0..8], as listed in target/idl/vault.json.
    const INITIALIZE_COLLECTION_DISC: [u8; 8] = [112, 62, 53, 139, 173, 152, 98, 93];
    const CREATE_LABUBU_MINT_DISC: [u8; 8] = [195, 254, 82, 252, 212, 228, 251, 148];
    const MINT_RANDOM_DISC: [u8; 8] = [72, 235, 182, 124, 22, 102, 103, 135];

    // ---------------------------------------------------------------------
    // PDA helpers
    // ---------------------------------------------------------------------

    fn collection_pda() -> Pubkey {
        Pubkey::find_program_address(&[b"collection"], &PROGRAM_ID).0
    }

    fn labubu_mint_pda(labubu_id: u8) -> Pubkey {
        Pubkey::find_program_address(&[b"labubu_mint", &[labubu_id]], &PROGRAM_ID).0
    }

    fn user_ata(user: &Pubkey, mint: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[user.as_ref(), TOKEN_2022_PROGRAM_ID.as_ref(), mint.as_ref()],
            &ASSOCIATED_TOKEN_PROGRAM_ID,
        )
        .0
    }

    // ---------------------------------------------------------------------
    // Instruction builders (account order matches the IDL)
    // ---------------------------------------------------------------------

    fn initialize_collection_ix(authority: &Pubkey) -> Instruction {
        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*authority, true),
                AccountMeta::new(collection_pda(), false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            ],
            data: INITIALIZE_COLLECTION_DISC.to_vec(),
        }
    }

    fn create_labubu_mint_ix(authority: &Pubkey, labubu_id: u8) -> Instruction {
        let mut data = CREATE_LABUBU_MINT_DISC.to_vec();
        data.push(labubu_id);
        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*authority, true),
                AccountMeta::new_readonly(collection_pda(), false),
                AccountMeta::new(labubu_mint_pda(labubu_id), false),
                AccountMeta::new_readonly(TOKEN_2022_PROGRAM_ID, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(RENT_SYSVAR_ID, false),
            ],
            data,
        }
    }

    fn mint_random_ix(user: &Pubkey, labubu_id: u8) -> Instruction {
        let mint = labubu_mint_pda(labubu_id);
        let mut data = MINT_RANDOM_DISC.to_vec();
        data.push(labubu_id);
        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*user, true),
                AccountMeta::new(collection_pda(), false),
                AccountMeta::new(mint, false),
                AccountMeta::new(user_ata(user, &mint), false),
                AccountMeta::new_readonly(TOKEN_2022_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            ],
            data,
        }
    }

    // ---------------------------------------------------------------------
    // Test harness
    // ---------------------------------------------------------------------

    fn new_svm() -> LiteSVM {
        let mut svm = LiteSVM::new();
        let program_bytes = include_bytes!("../../../target/deploy/vault.so");
        svm.add_program(PROGRAM_ID, program_bytes).expect("load vault.so");
        svm
    }

    fn funded_keypair(svm: &mut LiteSVM) -> Keypair {
        let kp = Keypair::new();
        svm.airdrop(&kp.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();
        kp
    }

    fn send(svm: &mut LiteSVM, ix: Instruction, signer: &Keypair) -> bool {
        let tx = Transaction::new_signed_with_payer(
            &[ix],
            Some(&signer.pubkey()),
            &[signer],
            svm.latest_blockhash(),
        );
        svm.send_transaction(tx).is_ok()
    }

    /// Loads the program and initializes the collection. Returns the authority.
    fn setup() -> (LiteSVM, Keypair) {
        let mut svm = new_svm();
        let authority = funded_keypair(&mut svm);
        assert!(send(&mut svm, initialize_collection_ix(&authority.pubkey()), &authority));
        (svm, authority)
    }

    // ---------------------------------------------------------------------
    // Account readers
    // ---------------------------------------------------------------------

    struct Collection {
        authority: Pubkey,
        remaining_supply: [u16; 11],
        total_minted: u32,
    }

    /// LabubuCollection layout: 8-byte discriminator, authority (32),
    /// remaining_supply ([u16; 11]), total_minted (u32).
    fn read_collection(svm: &LiteSVM) -> Collection {
        let data = svm.get_account(&collection_pda()).expect("collection exists").data;
        let authority = Pubkey::new_from_array(data[8..40].try_into().unwrap());
        let mut remaining_supply = [0u16; 11];
        for (i, supply) in remaining_supply.iter_mut().enumerate() {
            let at = 40 + i * 2;
            *supply = u16::from_le_bytes(data[at..at + 2].try_into().unwrap());
        }
        let total_minted = u32::from_le_bytes(data[62..66].try_into().unwrap());
        Collection { authority, remaining_supply, total_minted }
    }

    /// Token account `amount` sits at byte offset 64 (after mint and owner).
    fn token_balance(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
        let data = svm.get_account(token_account).expect("token account exists").data;
        u64::from_le_bytes(data[64..72].try_into().unwrap())
    }

    // ---------------------------------------------------------------------
    // initialize_collection
    // ---------------------------------------------------------------------

    #[test]
    fn test_initialize_collection_sets_state() {
        let (svm, authority) = setup();
        let collection = read_collection(&svm);

        assert_eq!(collection.authority, authority.pubkey());
        assert_eq!(collection.remaining_supply[..10], [120u16; 10]);
        assert_eq!(collection.remaining_supply[10], 6, "Labubu #11 is the rare one");
        assert_eq!(collection.total_minted, 0);
    }

    #[test]
    fn test_initialize_collection_twice_fails() {
        let (mut svm, _authority) = setup();
        let other = funded_keypair(&mut svm);
        assert!(
            !send(&mut svm, initialize_collection_ix(&other.pubkey()), &other),
            "The singleton collection PDA can only be created once"
        );
    }

    // ---------------------------------------------------------------------
    // create_labubu_mint
    // ---------------------------------------------------------------------

    #[test]
    fn test_create_labubu_mint() {
        let (mut svm, authority) = setup();
        assert!(send(&mut svm, create_labubu_mint_ix(&authority.pubkey(), 1), &authority));

        let mint = svm.get_account(&labubu_mint_pda(1)).expect("mint exists");
        assert_eq!(mint.owner, TOKEN_2022_PROGRAM_ID);

        // Mint layout: mint_authority COption (4-byte tag + 32), supply (8), decimals (1).
        assert_eq!(&mint.data[0..4], &[1, 0, 0, 0], "mint authority is set");
        assert_eq!(Pubkey::new_from_array(mint.data[4..36].try_into().unwrap()), collection_pda());
        assert_eq!(mint.data[44], 0, "NFT-style mint has 0 decimals");
    }

    #[test]
    fn test_create_labubu_mint_requires_authority() {
        let (mut svm, _authority) = setup();
        let attacker = funded_keypair(&mut svm);
        assert!(
            !send(&mut svm, create_labubu_mint_ix(&attacker.pubkey(), 1), &attacker),
            "has_one = authority rejects other signers"
        );
    }

    #[test]
    fn test_create_labubu_mint_rejects_invalid_id() {
        let (mut svm, authority) = setup();
        assert!(!send(&mut svm, create_labubu_mint_ix(&authority.pubkey(), 0), &authority));
        assert!(!send(&mut svm, create_labubu_mint_ix(&authority.pubkey(), 12), &authority));
    }

    // ---------------------------------------------------------------------
    // mint_random
    // ---------------------------------------------------------------------

    #[test]
    fn test_mint_random() {
        let (mut svm, authority) = setup();
        assert!(send(&mut svm, create_labubu_mint_ix(&authority.pubkey(), 3), &authority));

        let user = funded_keypair(&mut svm);
        assert!(send(&mut svm, mint_random_ix(&user.pubkey(), 3), &user));

        let ata = user_ata(&user.pubkey(), &labubu_mint_pda(3));
        assert_eq!(token_balance(&svm, &ata), 1);

        let collection = read_collection(&svm);
        assert_eq!(collection.remaining_supply[2], 119);
        assert_eq!(collection.total_minted, 1);
    }

    #[test]
    fn test_mint_random_fails_before_mint_created() {
        let (mut svm, _authority) = setup();
        let user = funded_keypair(&mut svm);
        assert!(!send(&mut svm, mint_random_ix(&user.pubkey(), 3), &user));
    }

    #[test]
    fn test_rare_labubu_sells_out() {
        let (mut svm, authority) = setup();
        assert!(send(
            &mut svm,
            create_labubu_mint_ix(&authority.pubkey(), RARE_LABUBU_ID),
            &authority
        ));

        // A fresh user per mint keeps each transaction unique.
        for _ in 0..6 {
            let user = funded_keypair(&mut svm);
            assert!(send(&mut svm, mint_random_ix(&user.pubkey(), RARE_LABUBU_ID), &user));
        }
        assert_eq!(read_collection(&svm).remaining_supply[10], 0);

        let late_user = funded_keypair(&mut svm);
        assert!(
            !send(&mut svm, mint_random_ix(&late_user.pubkey(), RARE_LABUBU_ID), &late_user),
            "7th rare mint fails with SoldOut"
        );
        assert_eq!(read_collection(&svm).total_minted, 6);
    }
}
