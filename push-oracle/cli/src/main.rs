//! Command-line tool to administer the Atlas Push Oracle program.
//!
//! Commands that change state are simulated first and sent only with `--send`.

mod cluster;
mod instruction;
mod transaction;

use {
    anyhow::{bail, Context, Result},
    atlas_push_oracle_interface::{
        discriminator,
        instruction::{SET_ADMIN, SET_REPORTER},
        state::{Config, Pod},
        DESCRIPTION_LEN,
    },
    clap::{Args, Parser, Subcommand},
    cluster::{env_var, Cluster},
    solana_address::Address,
    solana_commitment_config::CommitmentConfig,
    solana_keypair::{read_keypair_file, Keypair},
    solana_rpc_client::rpc_client::RpcClient,
    solana_signer::Signer,
    std::path::PathBuf,
};

#[derive(Parser)]
#[command(
    name = "atlas-push-oracle",
    about = "Administer the Atlas Push Oracle program"
)]
struct Cli {
    /// Cluster of the program, whose address is taken from the interface crate.
    #[arg(short = 'c', long)]
    cluster: Cluster,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the Config, making the upgrade authority (the signer) the Owner.
    Init(SignerArgs),
    /// Add or remove Admins. Signed by the Owner.
    SetAdmin(SetRoleArgs),
    /// Add or remove Reporters. Signed by the Owner.
    SetReporter(SetRoleArgs),
    /// Create Feeds sharing one decimals. Signed by an Admin, which pays the rent.
    CreateFeed(CreateFeedArgs),
    /// Show the Owner, Admins and Reporters held by the Config.
    Config,
    /// Print the program address of the cluster.
    ProgramId,
}

#[derive(Args)]
struct SignerArgs {
    /// Keypair file of the signer, which also pays the fee. Defaults to
    /// `ATLAS_DEVNET_KEYPAIR_PATH` or `ATLAS_MAINNET_KEYPAIR_PATH` by `--cluster`.
    #[arg(short = 'k', long)]
    keypair: Option<PathBuf>,
    /// Send the transaction. Without it, the transaction is only simulated.
    #[arg(long)]
    send: bool,
}

#[derive(Args)]
struct SetRoleArgs {
    /// Comma-separated addresses to add or remove, one instruction each in one
    /// transaction.
    #[arg(num_args = 1, value_delimiter = ',', required = true)]
    targets: Vec<Address>,
    /// Comma-separated `true` to add or `false` to remove, one per target in
    /// the same order.
    #[arg(num_args = 1, value_delimiter = ',', required = true)]
    enabled: Vec<bool>,
    #[command(flatten)]
    signer: SignerArgs,
}

#[derive(Args)]
struct CreateFeedArgs {
    /// Comma-separated feed IDs as decimal u32, stored as 4 big-endian bytes,
    /// one instruction each in one transaction.
    #[arg(num_args = 1, value_delimiter = ',', required = true)]
    feed_ids: Vec<u32>,
    /// Comma-separated descriptions of at most 16 bytes, one per feed ID in the
    /// same order.
    #[arg(num_args = 1, value_delimiter = ',', required = true)]
    descriptions: Vec<String>,
    /// Decimals of every Feed created.
    #[arg(long)]
    decimals: u8,
    #[command(flatten)]
    signer: SignerArgs,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cluster = cli.cluster;
    let program_id = cluster.program_id()?;
    let rpc = RpcClient::new_with_commitment(cluster.rpc_url(), CommitmentConfig::confirmed());
    match cli.command {
        Command::Init(signer) => {
            let keypair = read_keypair(&signer, cluster)?;
            let instruction = instruction::initialize(&program_id, &keypair.pubkey());
            transaction::run(&rpc, cluster, &keypair, &[instruction], signer.send)
        }
        Command::SetAdmin(args) => set_role(&rpc, cluster, &program_id, SET_ADMIN, args),
        Command::SetReporter(args) => set_role(&rpc, cluster, &program_id, SET_REPORTER, args),
        Command::CreateFeed(args) => create_feed(&rpc, cluster, &program_id, args),
        Command::Config => show_config(&rpc, &program_id),
        Command::ProgramId => {
            println!("{program_id}");
            Ok(())
        }
    }
}

fn set_role(
    rpc: &RpcClient,
    cluster: Cluster,
    program_id: &Address,
    tag: u8,
    args: SetRoleArgs,
) -> Result<()> {
    if args.enabled.len() != args.targets.len() {
        bail!(
            "Got {} targets but {} enabled flags, pass one flag per target",
            args.targets.len(),
            args.enabled.len()
        );
    }
    // A repeated target would fail the whole transaction on its second instruction.
    for (index, target) in args.targets.iter().enumerate() {
        if args.targets[..index].contains(target) {
            bail!("{target} is passed more than once");
        }
    }
    let keypair = read_keypair(&args.signer, cluster)?;
    let instructions: Vec<_> = args
        .targets
        .iter()
        .zip(&args.enabled)
        .map(|(target, enabled)| {
            instruction::set_role(program_id, tag, &keypair.pubkey(), target, *enabled)
        })
        .collect();
    transaction::run(rpc, cluster, &keypair, &instructions, args.signer.send)
}

fn create_feed(
    rpc: &RpcClient,
    cluster: Cluster,
    program_id: &Address,
    args: CreateFeedArgs,
) -> Result<()> {
    if args.descriptions.len() != args.feed_ids.len() {
        bail!(
            "Got {} feed IDs but {} descriptions, pass one description per feed ID",
            args.feed_ids.len(),
            args.descriptions.len()
        );
    }
    // A repeated feed ID would fail the whole transaction on its second instruction.
    for (index, feed_id) in args.feed_ids.iter().enumerate() {
        if args.feed_ids[..index].contains(feed_id) {
            bail!("Feed ID {feed_id} is passed more than once");
        }
    }
    for description in &args.descriptions {
        if description.len() > DESCRIPTION_LEN {
            bail!("The description {description:?} is longer than {DESCRIPTION_LEN} bytes");
        }
    }
    let keypair = read_keypair(&args.signer, cluster)?;
    let instructions: Vec<_> = args
        .feed_ids
        .iter()
        .zip(&args.descriptions)
        .map(|(feed_id, description)| {
            instruction::create_feed(
                program_id,
                &keypair.pubkey(),
                feed_id.to_be_bytes(),
                args.decimals,
                description.as_bytes(),
            )
        })
        .collect();
    transaction::run(rpc, cluster, &keypair, &instructions, args.signer.send)
}

fn show_config(rpc: &RpcClient, program_id: &Address) -> Result<()> {
    let address = instruction::config_address(program_id);
    let account = rpc
        .get_account(&address)
        .with_context(|| format!("Failed to read the Config account {address}"))?;
    if account.owner != *program_id {
        bail!("The Config account {address} is not owned by the program");
    }
    let Some(config) = Config::from_bytes(&account.data) else {
        bail!("The Config account {address} has an unexpected length");
    };
    if config.discriminator != discriminator::CONFIG {
        bail!("The Config account {address} has the wrong discriminator");
    }
    let admins = &config.admins[..config.admin_count as usize];
    let reporters = &config.reporters[..config.reporter_count as usize];
    println!("Config     {address}");
    println!("Owner      {}", Address::new_from_array(config.owner));
    print_addresses("Admins", admins);
    print_addresses("Reporters", reporters);
    Ok(())
}

/// Prints `label (count)` followed by one address per line.
fn print_addresses(label: &str, addresses: &[[u8; 32]]) {
    println!("{label} ({})", addresses.len());
    for address in addresses {
        println!("           {}", Address::new_from_array(*address));
    }
}

/// Reads the `--keypair` file, or the one named by the cluster's
/// `<prefix>_KEYPAIR_PATH` variable.
fn read_keypair(signer: &SignerArgs, cluster: Cluster) -> Result<Keypair> {
    let path = match &signer.keypair {
        Some(path) => path.clone(),
        None => {
            let variable = cluster.keypair_path_variable();
            PathBuf::from(
                env_var(&variable).with_context(|| format!("Pass --keypair or set {variable}"))?,
            )
        }
    };
    read_keypair_file(&path)
        .map_err(|error| anyhow::anyhow!("Failed to read the keypair {}: {error}", path.display()))
}
