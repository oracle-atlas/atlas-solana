//! End-to-end tests (LiteSVM): signed v1 transactions through the runtime, with
//! the real Clock and Rent sysvar accounts and the v1 transaction limits.

mod setup;

use {
    atlas_push_oracle_interface::{
        discriminator,
        error::PushOracleError,
        event::{
            ADMIN_SET, FEED_CLOSED, FEED_CREATED, INITIALIZED, OWNER_TRANSFERRED, PRICES_UPDATED,
            REPORTER_SET,
        },
        instruction::{
            CLOSE_FEED, CREATE_FEED, INITIALIZE, SET_ADMIN, SET_REPORTER, TRANSFER_OWNER,
            UPDATE_ENTRY_LEN, UPDATE_HEADER_LEN, UPDATE_PRICES,
        },
        state::{Feed, Pod, CLOSED_FEED_LEN},
        DESCRIPTION_LEN, FEED_ID_LEN, ZERO_ADDRESS,
    },
    litesvm::LiteSVM,
    setup::{
        config_address, config_state, decode_program_data, feed_address, feed_state,
        program_data_address, u48_bytes, CLOCK_SLOT, CLOCK_TS, FEED_DECIMALS, FEED_DESCRIPTION,
        PROGRAM_ID,
    },
    solana_account::Account,
    solana_address::Address,
    solana_clock::Clock,
    solana_instruction::{error::InstructionError, AccountMeta, Instruction},
    solana_keypair::Keypair,
    solana_loader_v3_interface::state::UpgradeableLoaderState,
    solana_message::{v1, VersionedMessage},
    solana_sdk_ids::{system_program, sysvar},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
};

/// Largest `update_prices` batch in one v1 transaction: the 64 addresses are
/// the Reporter, Config, Clock, this program and 60 Feeds.
const V1_LARGEST_BATCH: usize = 60;
/// Lamports given to each signer, enough for all fees and rents.
const SIGNER_LAMPORTS: u64 = 100_000_000_000;
/// Compute unit limit of the v1 transactions in these tests: the usual limit
/// of one instruction.
const COMPUTE_UNIT_LIMIT: u32 = 200_000;
/// Loaded accounts data size limit of the v1 transactions in these tests: the
/// largest allowed.
const LOADED_ACCOUNTS_DATA_SIZE_LIMIT: u32 = 64 * 1024 * 1024;
/// Config of the v1 transactions in these tests. An unset compute unit limit
/// or loaded accounts data size limit means 0 in v1, so both are set.
const V1_CONFIG: v1::TransactionConfig = v1::TransactionConfig::empty()
    .with_compute_unit_limit(COMPUTE_UNIT_LIMIT)
    .with_loaded_accounts_data_size_limit(LOADED_ACCOUNTS_DATA_SIZE_LIMIT);
/// Price written by `update_prices` in these tests.
const PRICE: i128 = -123_456_789;
/// Aggregated timestamp written by `update_prices` in these tests.
const AGGREGATED_TS: u64 = CLOCK_TS - 1;
/// Feed ID of the tests with one Feed, the first of `feed_ids`.
const FEED_ID: [u8; FEED_ID_LEN] = 1u32.to_be_bytes();

/// Keypairs of the program's roles.
struct Roles {
    /// Upgrade authority, which `initialize` makes the Owner.
    owner: Keypair,
    admin: Keypair,
    reporter: Keypair,
}

/// Creates, updates and closes a Feed through the runtime, then checks that the
/// closed Feed can be neither updated nor created again.
#[test]
fn runs_full_lifecycle() {
    let (mut svm, roles) = initialized_program();
    create_feeds(&mut svm, &roles.admin, &[FEED_ID]);

    let events = send_v1(
        &mut svm,
        &roles.reporter,
        update_prices(&roles.reporter.pubkey(), &[FEED_ID]),
    )
    .expect("Failed to update the price");
    assert_eq!(events, vec![expected_prices_updated_event(&[FEED_ID])]);
    assert_feed_updated(&svm, FEED_ID);

    let recipient = Address::new_unique();
    let recipient_lamports = svm.minimum_balance_for_rent_exemption(0);
    svm.airdrop(&recipient, recipient_lamports)
        .expect("Failed to fund the recipient");
    let feed_lamports = feed(&svm, FEED_ID).lamports;
    let closed_record_minimum = svm.minimum_balance_for_rent_exemption(CLOSED_FEED_LEN);
    let events = send_v1(
        &mut svm,
        &roles.owner,
        close_feed(&roles.owner.pubkey(), FEED_ID, &recipient),
    )
    .expect("Failed to close the Feed");
    let closed = feed(&svm, FEED_ID);
    assert_eq!(closed.data, vec![discriminator::CLOSED_FEED]);
    assert_eq!(closed.lamports, closed_record_minimum);
    let refunded_lamports = svm
        .get_account(&recipient)
        .expect("Failed to find the recipient account")
        .lamports
        - recipient_lamports;
    assert_eq!(refunded_lamports, feed_lamports - closed_record_minimum);
    assert_eq!(
        events,
        vec![expected_feed_closed_event(
            FEED_ID,
            &recipient,
            refunded_lamports
        )]
    );

    assert_eq!(
        send_v1(
            &mut svm,
            &roles.reporter,
            update_prices(&roles.reporter.pubkey(), &[FEED_ID]),
        ),
        Err(program_error(PushOracleError::FeedClosed))
    );
    assert_eq!(
        send_v1(
            &mut svm,
            &roles.admin,
            create_feed(&roles.admin.pubkey(), FEED_ID),
        ),
        Err(program_error(PushOracleError::FeedClosed))
    );
}

/// Sets up the program in one transaction as at launch: `initialize`, the
/// Admins and the Reporters, then the Owner role handed to the multisig.
#[test]
fn sets_up_and_hands_over_to_multisig_in_one_transaction() {
    let (mut svm, roles) = deployed_program();
    let authority = roles.owner.pubkey();
    let admins = [Address::new_unique(), Address::new_unique()];
    let reporters = [
        Address::new_unique(),
        Address::new_unique(),
        Address::new_unique(),
    ];
    // Stands for the multisig vault, which only needs to be an address here.
    let multisig = Address::new_unique();

    let mut instructions = vec![initialize(&authority)];
    instructions.extend(
        admins
            .iter()
            .map(|admin| set_role(SET_ADMIN, &authority, admin)),
    );
    instructions.extend(
        reporters
            .iter()
            .map(|reporter| set_role(SET_REPORTER, &authority, reporter)),
    );
    instructions.push(transfer_owner(&authority, &multisig));
    let transaction = v1_transaction(&svm, &roles.owner, &instructions, V1_CONFIG);
    let events = send(&mut svm, transaction).expect("Failed to set up in one transaction");

    let mut expected_events = vec![expected_initialized_event(&authority)];
    expected_events.extend(
        admins
            .iter()
            .map(|admin| expected_role_set_event(ADMIN_SET, admin)),
    );
    expected_events.extend(
        reporters
            .iter()
            .map(|reporter| expected_role_set_event(REPORTER_SET, reporter)),
    );
    expected_events.push(expected_owner_transferred_event(&authority, &multisig));
    assert_eq!(events, expected_events);

    let config = svm
        .get_account(&config_address())
        .expect("Failed to find the Config account");
    let state = config_state(&config);
    assert_eq!(state.owner, multisig.to_bytes());
    assert_eq!(state.admin_count as usize, admins.len());
    let (assigned_admins, empty_admins) = state.admins.split_at(admins.len());
    assert_eq!(assigned_admins, admins.map(|admin| admin.to_bytes()));
    assert!(empty_admins.iter().all(|slot| *slot == ZERO_ADDRESS));
    assert_eq!(state.reporter_count as usize, reporters.len());
    let (assigned_reporters, empty_reporters) = state.reporters.split_at(reporters.len());
    assert_eq!(
        assigned_reporters,
        reporters.map(|reporter| reporter.to_bytes())
    );
    assert!(empty_reporters.iter().all(|slot| *slot == ZERO_ADDRESS));

    // The upgrade authority is no longer the Owner.
    assert_eq!(
        send_v1(
            &mut svm,
            &roles.owner,
            set_role(SET_ADMIN, &authority, &Address::new_unique()),
        ),
        Err(program_error(PushOracleError::NotOwner))
    );
}

/// 60 entries fill the 64 addresses of a v1 transaction, the most one
/// transaction can update.
#[test]
fn updates_largest_batch_in_v1_transaction() {
    let (mut svm, roles) = initialized_program();
    let feed_ids = feed_ids(V1_LARGEST_BATCH);
    create_feeds(&mut svm, &roles.admin, &feed_ids);

    let transaction = v1_transaction(
        &svm,
        &roles.reporter,
        &[update_prices(&roles.reporter.pubkey(), &feed_ids)],
        V1_CONFIG,
    );
    assert!(wire_size(&transaction) <= v1::MAX_TRANSACTION_SIZE);
    let events = send(&mut svm, transaction).expect("Failed to update the largest v1 batch");
    assert_eq!(events, vec![expected_prices_updated_event(&feed_ids)]);
    for feed_id in feed_ids {
        assert_feed_updated(&svm, feed_id);
    }
}

/// 61 entries need 65 addresses, beyond the 64 of a v1 transaction, so the
/// message fails validation and the runtime rejects it before loading any
/// account.
#[test]
fn rejects_v1_batch_beyond_address_limit() {
    let (mut svm, roles) = initialized_program();
    let feed_ids = feed_ids(V1_LARGEST_BATCH + 1);
    create_feeds(&mut svm, &roles.admin, &feed_ids);

    let transaction = v1_transaction(
        &svm,
        &roles.reporter,
        &[update_prices(&roles.reporter.pubkey(), &feed_ids)],
        V1_CONFIG,
    );
    let VersionedMessage::V1(message) = &transaction.message else {
        panic!("Failed to build a v1 message");
    };
    assert_eq!(message.validate(), Err(v1::MessageError::TooManyAddresses));
    assert_eq!(
        send(&mut svm, transaction),
        Err(TransactionError::SanitizeFailure)
    );
}

/// An unset loaded accounts data size limit means 0 in v1, so loading the
/// program and the accounts exceeds it, and the runtime rejects the transaction
/// before running the program.
#[test]
fn rejects_v1_transaction_without_loaded_accounts_data_size_limit() {
    let (mut svm, roles) = initialized_program();
    create_feeds(&mut svm, &roles.admin, &[FEED_ID]);

    let transaction = v1_transaction(
        &svm,
        &roles.reporter,
        &[update_prices(&roles.reporter.pubkey(), &[FEED_ID])],
        v1::TransactionConfig::empty().with_compute_unit_limit(COMPUTE_UNIT_LIMIT),
    );
    assert_eq!(
        send(&mut svm, transaction),
        Err(TransactionError::MaxLoadedAccountsDataSizeExceeded)
    );
}

/// An unset compute unit limit means 0 in v1, so the program runs out of
/// compute units as soon as it starts and fails to complete.
#[test]
fn rejects_v1_transaction_without_compute_unit_limit() {
    let (mut svm, roles) = initialized_program();
    create_feeds(&mut svm, &roles.admin, &[FEED_ID]);

    let transaction = v1_transaction(
        &svm,
        &roles.reporter,
        &[update_prices(&roles.reporter.pubkey(), &[FEED_ID])],
        v1::TransactionConfig::empty()
            .with_loaded_accounts_data_size_limit(LOADED_ACCOUNTS_DATA_SIZE_LIMIT),
    );
    assert_eq!(
        send(&mut svm, transaction),
        Err(TransactionError::InstructionError(
            0,
            InstructionError::ProgramFailedToComplete
        ))
    );
}

/// A refund to a new account must make it rent exempt. The runtime rejects a
/// transaction that leaves a new account holding lamports below the rent-exempt
/// minimum, so `close_feed` fails as a whole when the refund is too small. The
/// program does not check this, the runtime does after it runs.
#[test]
fn rejects_refund_to_new_account_below_rent_exempt_minimum() {
    let (mut svm, roles) = initialized_program();
    create_feeds(&mut svm, &roles.admin, &[FEED_ID]);

    let recipient = Address::new_unique();
    let refund =
        feed(&svm, FEED_ID).lamports - svm.minimum_balance_for_rent_exemption(CLOSED_FEED_LEN);
    assert!(refund < svm.minimum_balance_for_rent_exemption(0));
    let transaction = v1_transaction(
        &svm,
        &roles.owner,
        &[close_feed(&roles.owner.pubkey(), FEED_ID, &recipient)],
        V1_CONFIG,
    );
    let recipient_index = transaction
        .message
        .static_account_keys()
        .iter()
        .position(|address| address == &recipient)
        .expect("Failed to find the recipient in the transaction") as u8;
    assert_eq!(
        send(&mut svm, transaction),
        Err(TransactionError::InsufficientFundsForRent {
            account_index: recipient_index
        })
    );
}

/// LiteSVM with the program deployed, its upgrade authority set to
/// `roles.owner`, the Clock at `CLOCK_TS` and `CLOCK_SLOT`, and every role funded.
fn deployed_program() -> (LiteSVM, Roles) {
    let mut svm = LiteSVM::new();
    let so_path =
        std::path::PathBuf::from(std::env::var("SBF_OUT_DIR").expect("Failed to read SBF_OUT_DIR"))
            .join("atlas_push_oracle.so");
    svm.add_program_from_file(PROGRAM_ID, so_path)
        .expect("Failed to deploy the program");
    let roles = Roles {
        owner: Keypair::new(),
        admin: Keypair::new(),
        reporter: Keypair::new(),
    };
    set_upgrade_authority(&mut svm, roles.owner.pubkey());
    svm.set_sysvar(&Clock {
        slot: CLOCK_SLOT,
        unix_timestamp: CLOCK_TS as i64,
        ..Clock::default()
    });
    for signer in [&roles.owner, &roles.admin, &roles.reporter] {
        svm.airdrop(&signer.pubkey(), SIGNER_LAMPORTS)
            .expect("Failed to fund a signer");
    }
    (svm, roles)
}

/// Writes `authority` as the upgrade authority into the ProgramData header,
/// which LiteSVM deploys without one.
fn set_upgrade_authority(svm: &mut LiteSVM, authority: Address) {
    let mut program_data = svm
        .get_account(&program_data_address())
        .expect("Failed to find the ProgramData account");
    let state = UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: Some(authority),
    };
    bincode::serialize_into(&mut program_data.data[..], &state)
        .expect("Failed to serialize the ProgramData state");
    svm.set_account(program_data_address(), program_data)
        .expect("Failed to set the ProgramData account");
}

/// Initializes the program and assigns the Admin and the Reporter, checking
/// the event of each step.
fn initialized_program() -> (LiteSVM, Roles) {
    let (mut svm, roles) = deployed_program();
    let owner = roles.owner.pubkey();
    let events = send_v1(&mut svm, &roles.owner, initialize(&owner)).expect("Failed to initialize");
    assert_eq!(events, vec![expected_initialized_event(&owner)]);
    let events = send_v1(
        &mut svm,
        &roles.owner,
        set_role(SET_ADMIN, &owner, &roles.admin.pubkey()),
    )
    .expect("Failed to set the Admin");
    assert_eq!(
        events,
        vec![expected_role_set_event(ADMIN_SET, &roles.admin.pubkey())]
    );
    let events = send_v1(
        &mut svm,
        &roles.owner,
        set_role(SET_REPORTER, &owner, &roles.reporter.pubkey()),
    )
    .expect("Failed to set the Reporter");
    assert_eq!(
        events,
        vec![expected_role_set_event(
            REPORTER_SET,
            &roles.reporter.pubkey()
        )]
    );
    (svm, roles)
}

/// `initialize` by the upgrade `authority`, which becomes the Owner.
fn initialize(authority: &Address) -> Instruction {
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &[INITIALIZE],
        vec![
            AccountMeta::new(*authority, true),
            AccountMeta::new(config_address(), false),
            AccountMeta::new_readonly(PROGRAM_ID, false),
            AccountMeta::new_readonly(program_data_address(), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}

/// `set_admin` or `set_reporter` adding `target`.
fn set_role(tag: u8, owner: &Address, target: &Address) -> Instruction {
    let mut data = vec![tag];
    data.extend_from_slice(target.as_ref());
    data.push(1);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new_readonly(*owner, true),
            AccountMeta::new(config_address(), false),
        ],
    )
}

/// `transfer_owner` from `owner` to `new_owner`.
fn transfer_owner(owner: &Address, new_owner: &Address) -> Instruction {
    let mut data = vec![TRANSFER_OWNER];
    data.extend_from_slice(new_owner.as_ref());
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new_readonly(*owner, true),
            AccountMeta::new(config_address(), false),
        ],
    )
}

/// `create_feed` of `feed_id` with `FEED_DECIMALS` and `FEED_DESCRIPTION`, paid
/// by `admin`.
fn create_feed(admin: &Address, feed_id: [u8; FEED_ID_LEN]) -> Instruction {
    let mut data = vec![CREATE_FEED];
    data.extend_from_slice(&feed_id);
    data.push(FEED_DECIMALS);
    data.push(FEED_DESCRIPTION.len() as u8);
    data.extend_from_slice(FEED_DESCRIPTION);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new(*admin, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new(feed_address(feed_id), false),
            AccountMeta::new_readonly(system_program::id(), false),
        ],
    )
}

/// `update_prices` writing `PRICE` at `AGGREGATED_TS` to each of `feed_ids`.
fn update_prices(reporter: &Address, feed_ids: &[[u8; FEED_ID_LEN]]) -> Instruction {
    let mut data = Vec::with_capacity(UPDATE_HEADER_LEN + feed_ids.len() * UPDATE_ENTRY_LEN);
    data.extend_from_slice(&[UPDATE_PRICES, feed_ids.len() as u8]);
    let mut metas = vec![
        AccountMeta::new_readonly(*reporter, true),
        AccountMeta::new_readonly(config_address(), false),
        AccountMeta::new_readonly(sysvar::clock::id(), false),
    ];
    for feed_id in feed_ids {
        data.extend_from_slice(feed_id);
        data.extend_from_slice(&u48_bytes(AGGREGATED_TS));
        data.extend_from_slice(&PRICE.to_le_bytes());
        metas.push(AccountMeta::new(feed_address(*feed_id), false));
    }
    Instruction::new_with_bytes(PROGRAM_ID, &data, metas)
}

/// `close_feed` of `feed_id` by `owner`, refunding `recipient`.
fn close_feed(owner: &Address, feed_id: [u8; FEED_ID_LEN], recipient: &Address) -> Instruction {
    let mut data = vec![CLOSE_FEED];
    data.extend_from_slice(&feed_id);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new_readonly(*owner, true),
            AccountMeta::new_readonly(config_address(), false),
            AccountMeta::new_readonly(sysvar::rent::id(), false),
            AccountMeta::new(feed_address(feed_id), false),
            AccountMeta::new(*recipient, false),
        ],
    )
}

/// Feed IDs `1..=count`.
fn feed_ids(count: usize) -> Vec<[u8; FEED_ID_LEN]> {
    (1..=count as u32).map(u32::to_be_bytes).collect()
}

/// Creates a Feed for each of `feed_ids`, checking each event and new Feed.
fn create_feeds(svm: &mut LiteSVM, admin: &Keypair, feed_ids: &[[u8; FEED_ID_LEN]]) {
    for feed_id in feed_ids {
        let events = send_v1(svm, admin, create_feed(&admin.pubkey(), *feed_id))
            .expect("Failed to create a Feed");
        assert_eq!(events, vec![expected_feed_created_event(*feed_id)]);
        assert_feed_created(svm, *feed_id);
    }
}

/// v1 transaction of `instructions` with `config`, paid and signed by `payer`.
fn v1_transaction(
    svm: &LiteSVM,
    payer: &Keypair,
    instructions: &[Instruction],
    config: v1::TransactionConfig,
) -> VersionedTransaction {
    let message = v1::Message::try_compile_with_config(
        &payer.pubkey(),
        instructions,
        svm.latest_blockhash(),
        config,
    )
    .expect("Failed to compile the v1 message");
    VersionedTransaction::try_new(VersionedMessage::V1(message), &[payer])
        .expect("Failed to sign the v1 transaction")
}

/// Size of `transaction` on the wire.
fn wire_size(transaction: &VersionedTransaction) -> usize {
    wincode::serialize(transaction)
        .expect("Failed to serialize the transaction")
        .len()
}

/// Sends `transaction` and returns its decoded `Program data:` entries, then
/// expires the blockhash so an identical later one gets a new signature.
fn send(
    svm: &mut LiteSVM,
    transaction: VersionedTransaction,
) -> Result<Vec<Vec<u8>>, TransactionError> {
    let result = svm
        .send_transaction(transaction)
        .map(|meta| decode_program_data(&meta.logs))
        .map_err(|failed| failed.err);
    svm.expire_blockhash();
    result
}

/// Sends `instruction` in a v1 transaction with `V1_CONFIG`, paid by `payer`,
/// and returns its decoded `Program data:` entries.
fn send_v1(
    svm: &mut LiteSVM,
    payer: &Keypair,
    instruction: Instruction,
) -> Result<Vec<Vec<u8>>, TransactionError> {
    let transaction = v1_transaction(svm, payer, &[instruction], V1_CONFIG);
    send(svm, transaction)
}

/// Transaction error of the program failing with `error` in instruction 0.
fn program_error(error: PushOracleError) -> TransactionError {
    TransactionError::InstructionError(0, InstructionError::Custom(error.code()))
}

/// Expected `INITIALIZED` event.
fn expected_initialized_event(owner: &Address) -> Vec<u8> {
    let mut event = vec![INITIALIZED];
    event.extend_from_slice(owner.as_ref());
    event
}

/// Expected `ADMIN_SET` or `REPORTER_SET` event adding `target`.
fn expected_role_set_event(tag: u8, target: &Address) -> Vec<u8> {
    let mut event = vec![tag];
    event.extend_from_slice(target.as_ref());
    event.push(1);
    event
}

/// Expected `OWNER_TRANSFERRED` event.
fn expected_owner_transferred_event(old_owner: &Address, new_owner: &Address) -> Vec<u8> {
    let mut event = vec![OWNER_TRANSFERRED];
    event.extend_from_slice(old_owner.as_ref());
    event.extend_from_slice(new_owner.as_ref());
    event
}

/// Expected `FEED_CREATED` event.
fn expected_feed_created_event(feed_id: [u8; FEED_ID_LEN]) -> Vec<u8> {
    let mut event = vec![FEED_CREATED];
    event.extend_from_slice(&feed_id);
    event.push(FEED_DECIMALS);
    event.push(FEED_DESCRIPTION.len() as u8);
    event.extend_from_slice(FEED_DESCRIPTION);
    event
}

/// Expected `PRICES_UPDATED` event of the `update_prices` built for `feed_ids`.
fn expected_prices_updated_event(feed_ids: &[[u8; FEED_ID_LEN]]) -> Vec<u8> {
    let mut event = vec![PRICES_UPDATED, feed_ids.len() as u8];
    for feed_id in feed_ids {
        event.extend_from_slice(feed_id);
        event.extend_from_slice(&u48_bytes(AGGREGATED_TS));
        event.extend_from_slice(&PRICE.to_le_bytes());
    }
    event
}

/// Expected `FEED_CLOSED` event.
fn expected_feed_closed_event(
    feed_id: [u8; FEED_ID_LEN],
    recipient: &Address,
    refunded_lamports: u64,
) -> Vec<u8> {
    let mut event = vec![FEED_CLOSED];
    event.extend_from_slice(&feed_id);
    event.extend_from_slice(recipient.as_ref());
    event.extend_from_slice(&refunded_lamports.to_le_bytes());
    event
}

/// Current account of the Feed of `feed_id`.
fn feed(svm: &LiteSVM, feed_id: [u8; FEED_ID_LEN]) -> Account {
    svm.get_account(&feed_address(feed_id))
        .expect("Failed to find the Feed account")
}

/// Asserts the Feed of `feed_id` is new: rent exempt at its length, holding its
/// metadata, and with every price field still 0.
fn assert_feed_created(svm: &LiteSVM, feed_id: [u8; FEED_ID_LEN]) {
    let account = feed(svm, feed_id);
    assert_eq!(account.owner, PROGRAM_ID);
    assert_eq!(account.data.len(), Feed::LEN);
    assert_eq!(
        account.lamports,
        svm.minimum_balance_for_rent_exemption(Feed::LEN)
    );
    let state = feed_state(&account);
    assert_eq!(state.discriminator, discriminator::FEED);
    assert_eq!(state.feed_id, feed_id);
    assert_eq!(state.decimals, FEED_DECIMALS);
    assert_eq!(state.description, stored_description());
    assert_eq!(state.aggregated_ts(), 0);
    assert_eq!(state.price(), 0);
    assert_eq!(state.onchain_ts(), 0);
    assert_eq!(state.onchain_slot(), 0);
    assert_eq!(state.reserved, [0; 32]);
}

/// Asserts the Feed holds `PRICE` at `AGGREGATED_TS`, written at the Clock's
/// time and slot, with its metadata unchanged.
fn assert_feed_updated(svm: &LiteSVM, feed_id: [u8; FEED_ID_LEN]) {
    let account = feed(svm, feed_id);
    assert_eq!(account.data.len(), Feed::LEN);
    let state = feed_state(&account);
    assert_eq!(state.discriminator, discriminator::FEED);
    assert_eq!(state.feed_id, feed_id);
    assert_eq!(state.decimals, FEED_DECIMALS);
    assert_eq!(state.description, stored_description());
    assert_eq!(state.aggregated_ts, u48_bytes(AGGREGATED_TS));
    assert_eq!(state.price, PRICE.to_le_bytes());
    assert_eq!(state.onchain_ts, u48_bytes(CLOCK_TS));
    assert_eq!(state.onchain_slot, CLOCK_SLOT.to_le_bytes());
    assert_eq!(state.reserved, [0; 32]);
}

/// `FEED_DESCRIPTION` as stored in a Feed, zero padded.
fn stored_description() -> [u8; DESCRIPTION_LEN] {
    let mut description = [0u8; DESCRIPTION_LEN];
    description[..FEED_DESCRIPTION.len()].copy_from_slice(FEED_DESCRIPTION);
    description
}
