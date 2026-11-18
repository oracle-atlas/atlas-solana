//! Clusters the program is deployed on, with their program address from the
//! interface crate and their settings from the environment.

use {
    crate::PROGRAM_ID,
    anyhow::{bail, Result},
    clap::ValueEnum,
    solana_address::Address,
    std::fmt::Display,
};

/// A cluster the program is deployed on.
#[derive(Clone, Copy, ValueEnum)]
pub enum Cluster {
    Devnet,
    MainnetBeta,
}

impl Cluster {
    /// The program address, or an error if the program is not deployed on this cluster.
    pub fn program_id(self) -> Result<Address> {
        match self {
            Self::Devnet => Ok(PROGRAM_ID),
            Self::MainnetBeta => bail!("The program is not deployed on mainnet-beta yet"),
        }
    }

    /// The `<prefix>_RPC_URL` variable, or the public RPC URL if it is unset.
    pub fn rpc_url(self) -> String {
        env_var(&format!("{}_RPC_URL", self.env_prefix())).unwrap_or_else(|| {
            match self {
                Self::Devnet => "https://api.devnet.solana.com",
                Self::MainnetBeta => "https://api.mainnet-beta.solana.com",
            }
            .to_string()
        })
    }

    /// Name of the variable holding the path of the default keypair.
    pub fn keypair_path_variable(self) -> String {
        format!("{}_KEYPAIR_PATH", self.env_prefix())
    }

    /// Solana Explorer page of the transaction `signature` on this cluster.
    pub fn explorer_transaction_url(self, signature: impl Display) -> String {
        let query = match self {
            Self::Devnet => "?cluster=devnet",
            Self::MainnetBeta => "",
        };
        format!("https://explorer.solana.com/tx/{signature}{query}")
    }

    /// Prefix of this cluster's environment variables.
    fn env_prefix(self) -> &'static str {
        match self {
            Self::Devnet => "ATLAS_DEVNET",
            Self::MainnetBeta => "ATLAS_MAINNET",
        }
    }
}

/// Value of the environment variable `name`, `None` if unset or empty, as in
/// a `.env` copied from `.env.example`.
pub fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use {super::*, atlas_push_oracle_interface::program_id, std::str::FromStr};

    #[test]
    fn program_id_matches_its_address() {
        let address = Address::from_str("J8u7gVafu4yji2d4WJHSzsgAg2yP1FKMiaY8mLXzHqYC")
            .expect("Failed to parse the program address");
        assert_eq!(address.to_bytes(), program_id::ID);
    }
}
