//! Command-line tool to administer the Atlas Push Oracle program.
//!
//! Commands that change state are simulated first and sent only with `--send`.

mod cluster;
mod instruction;
mod query;
mod transaction;

use {
    anyhow::{bail, Context, Result},
    atlas_push_oracle_interface::{
        instruction::{SET_ADMIN, SET_REPORTER},
        DESCRIPTION_LEN,
    },
    atlas_push_oracle_sdk::FeedId,
    clap::{Args, Parser, Subcommand},
    cluster::{env_var, Cluster},
    solana_address::Address,
    solana_commitment_config::CommitmentConfig,
    solana_keypair::{read_keypair_file, Keypair},
    solana_rpc_client::rpc_client::RpcClient,
    solana_signer::Signer,
    std::path::PathBuf,
};

/// Program address, the same on every cluster.
const PROGRAM_ID: Address = Address::new_from_array(atlas_push_oracle_sdk::PROGRAM_ID);

#[derive(Parser)]
#[command(
    name = "atlas-push-oracle",
    about = "Administer the Atlas Push Oracle program"
)]
struct Cli {
    /// Cluster to use.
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
    /// Show a Feed's price, timestamps and description.
    Feed {
        /// Feed ID as decimal u32.
        feed_id: u32,
    },
    /// Print the program address, the same on every cluster.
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
    let rpc = RpcClient::new_with_commitment(cluster.rpc_url(), CommitmentConfig::confirmed());
    match cli.command {
        Command::Init(signer) => {
            let keypair = read_keypair(&signer, cluster)?;
            let instruction = instruction::initialize(&keypair.pubkey());
            transaction::run(&rpc, cluster, &keypair, &[instruction], signer.send)
        }
        Command::SetAdmin(args) => set_role(&rpc, cluster, SET_ADMIN, args),
        Command::SetReporter(args) => set_role(&rpc, cluster, SET_REPORTER, args),
        Command::CreateFeed(args) => create_feed(&rpc, cluster, args),
        Command::Config => query::show_config(&rpc),
        Command::Feed { feed_id } => query::show_feed(&rpc, FeedId::new(feed_id)),
        Command::ProgramId => {
            println!("{PROGRAM_ID}");
            Ok(())
        }
    }
}

fn set_role(rpc: &RpcClient, cluster: Cluster, tag: u8, args: SetRoleArgs) -> Result<()> {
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
        .map(|(target, enabled)| instruction::set_role(tag, &keypair.pubkey(), target, *enabled))
        .collect();
    transaction::run(rpc, cluster, &keypair, &instructions, args.signer.send)
}

fn create_feed(rpc: &RpcClient, cluster: Cluster, args: CreateFeedArgs) -> Result<()> {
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
                &keypair.pubkey(),
                FeedId::new(*feed_id),
                args.decimals,
                description.as_bytes(),
            )
        })
        .collect();
    transaction::run(rpc, cluster, &keypair, &instructions, args.signer.send)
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

#[cfg(test)]
mod tests {
    use {super::*, std::str::FromStr};

    #[test]
    fn program_id_matches_its_address() {
        let address = Address::from_str("At1asKartCeRPxYX2yYJCaxdvByLYUAomW8ij2K2NU7")
            .expect("Failed to parse the program address");
        assert_eq!(address, PROGRAM_ID);
    }
}
