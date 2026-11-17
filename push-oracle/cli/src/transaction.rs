//! Building, simulating and sending v1 transactions.

use {
    crate::cluster::Cluster,
    anyhow::{bail, Context, Result},
    solana_instruction::Instruction,
    solana_keypair::Keypair,
    solana_message::{v1, Hash, VersionedMessage},
    solana_rpc_client::rpc_client::RpcClient,
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

/// Compute unit limit of the simulation, the most a transaction may request.
const SIMULATION_COMPUTE_UNIT_LIMIT: u32 = 1_400_000;
/// Loaded accounts data size limit of the simulation, the most a transaction
/// may request.
const SIMULATION_LOADED_ACCOUNTS_DATA_SIZE_LIMIT: u32 = 64 * 1024 * 1024;

/// Simulates `instructions` in one v1 transaction paid and signed by `payer`,
/// then, if `send`, sends it with limits set to the simulated usage plus a
/// margin. An unset limit means 0 in v1, so both limits are always set.
pub fn run(
    rpc: &RpcClient,
    cluster: Cluster,
    payer: &Keypair,
    instructions: &[Instruction],
    send: bool,
) -> Result<()> {
    let blockhash = rpc
        .get_latest_blockhash()
        .context("Failed to get the latest blockhash")?;
    let simulated = v1_transaction(
        payer,
        instructions,
        blockhash,
        SIMULATION_COMPUTE_UNIT_LIMIT,
        SIMULATION_LOADED_ACCOUNTS_DATA_SIZE_LIMIT,
    )?;
    let simulation = rpc
        .simulate_transaction(&simulated)
        .context("Failed to simulate the transaction")?
        .value;
    for log in simulation.logs.iter().flatten() {
        println!("  {log}");
    }
    if let Some(error) = simulation.err {
        bail!("Simulation failed: {error}");
    }
    let units = simulation
        .units_consumed
        .context("The simulation did not report the compute units consumed")?;
    let loaded_data_size = simulation
        .loaded_accounts_data_size
        .context("The simulation did not report the loaded accounts data size")?;
    let compute_unit_limit = with_margin(units as u32);
    let loaded_data_size_limit = with_margin(loaded_data_size);
    println!("Compute units: {units}, limit {compute_unit_limit}");
    println!("Loaded accounts data size: {loaded_data_size} bytes, limit {loaded_data_size_limit}");
    if !send {
        println!("Simulation succeeded. Add --send to send the transaction.");
        return Ok(());
    }

    let transaction = v1_transaction(
        payer,
        instructions,
        blockhash,
        compute_unit_limit,
        loaded_data_size_limit,
    )?;
    let signature = rpc
        .send_and_confirm_transaction(&transaction)
        .context("Failed to send the transaction")?;
    println!("Signature: {signature}");
    println!("{}", cluster.explorer_transaction_url(signature));
    Ok(())
}

/// Signed v1 transaction of `instructions` paid by `payer`, with the given
/// compute unit and loaded accounts data size limits.
fn v1_transaction(
    payer: &Keypair,
    instructions: &[Instruction],
    blockhash: Hash,
    compute_unit_limit: u32,
    loaded_data_size_limit: u32,
) -> Result<VersionedTransaction> {
    let config = v1::TransactionConfig::empty()
        .with_compute_unit_limit(compute_unit_limit)
        .with_loaded_accounts_data_size_limit(loaded_data_size_limit);
    let message =
        v1::Message::try_compile_with_config(&payer.pubkey(), instructions, blockhash, config)
            .context("Failed to compile the v1 message")?;
    VersionedTransaction::try_new(VersionedMessage::V1(message), &[payer])
        .context("Failed to sign the transaction")
}

/// `value` plus a 10% margin, rounded up, for state changing between the
/// simulation and the transaction landing.
fn with_margin(value: u32) -> u32 {
    value + value.div_ceil(10)
}
