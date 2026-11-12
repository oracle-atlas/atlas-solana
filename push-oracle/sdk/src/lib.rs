//! Consumer SDK for Atlas Push Oracle price feeds.
//!
//! The SDK only reads raw account bytes. Callers pass the account data, the
//! account owner and the expected Atlas Push Oracle program ID, so the crate
//! does not depend on any particular Solana framework.
#![no_std]
#![deny(missing_docs)]

pub use atlas_push_oracle_interface as interface;
use atlas_push_oracle_interface::{discriminator, feed, DESCRIPTION_LEN, FEED_ID_LEN};

/// Errors returned when reading a feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedError {
    /// The account is not owned by the expected program.
    InvalidOwner,
    /// The account is a permanently closed feed record.
    Closed,
    /// The account is not an active feed account.
    InvalidAccount,
    /// The account's feed ID does not match the requested one.
    FeedIdMismatch,
    /// The feed has never been updated.
    NotReported,
    /// The latest price is older than the requested maximum age.
    PriceTooOld,
}

/// A decoded snapshot of a feed account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedSnapshot {
    /// Raw 4-byte feed ID.
    pub feed_id: [u8; FEED_ID_LEN],
    /// Reporter-supplied aggregation timestamp (seconds); 0 means never updated.
    pub aggregated_ts: u64,
    /// Price as a signed integer; real price = `price / 10^decimals`.
    pub price: i128,
    /// Number of decimals of `price`.
    pub decimals: u8,
    /// On-chain timestamp of the latest update (seconds).
    pub onchain_ts: u64,
    /// Slot of the latest update.
    pub onchain_slot: u64,
    /// Raw description bytes (UTF-8, zero padded).
    pub description: [u8; DESCRIPTION_LEN],
}

fn read_u48(data: &[u8], offset: usize) -> u64 {
    let mut buf = [0u8; 8];
    buf[..6].copy_from_slice(&data[offset..offset + 6]);
    u64::from_le_bytes(buf)
}

fn array<const N: usize>(data: &[u8], offset: usize) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(&data[offset..offset + N]);
    out
}

/// Decodes and validates a feed account.
///
/// Checks that `owner == program_id`, the account is an active feed of the
/// expected length, and its feed ID equals `expected_feed_id`.
pub fn read_feed(
    data: &[u8],
    owner: &[u8; 32],
    program_id: &[u8; 32],
    expected_feed_id: &[u8; FEED_ID_LEN],
) -> Result<FeedSnapshot, FeedError> {
    if owner != program_id {
        return Err(FeedError::InvalidOwner);
    }
    match data.first() {
        Some(&discriminator::CLOSED_FEED) if data.len() == feed::CLOSED_LEN => {
            return Err(FeedError::Closed)
        }
        Some(&discriminator::FEED) if data.len() == feed::LEN => {}
        _ => return Err(FeedError::InvalidAccount),
    }
    let feed_id = array::<FEED_ID_LEN>(data, feed::FEED_ID);
    if &feed_id != expected_feed_id {
        return Err(FeedError::FeedIdMismatch);
    }
    Ok(FeedSnapshot {
        feed_id,
        aggregated_ts: read_u48(data, feed::AGGREGATED_TS),
        price: i128::from_le_bytes(array::<16>(data, feed::PRICE)),
        decimals: data[feed::DECIMALS],
        onchain_ts: read_u48(data, feed::ONCHAIN_TS),
        onchain_slot: u64::from_le_bytes(array::<8>(data, feed::ONCHAIN_SLOT)),
        description: array::<DESCRIPTION_LEN>(data, feed::DESCRIPTION),
    })
}

impl FeedSnapshot {
    /// Returns `(price, decimals)` if the feed has been updated and
    /// `aggregated_ts + maximum_age >= now`. Future timestamps are accepted.
    pub fn price_no_older_than(&self, now: i64, maximum_age: u64) -> Result<(i128, u8), FeedError> {
        if self.aggregated_ts == 0 {
            return Err(FeedError::NotReported);
        }
        // aggregated_ts < 2^48 and maximum_age is u64, so i128 cannot overflow.
        if (self.aggregated_ts as i128) + (maximum_age as i128) < now as i128 {
            return Err(FeedError::PriceTooOld);
        }
        Ok((self.price, self.decimals))
    }

    /// The description with trailing zero bytes removed, if it is valid UTF-8.
    pub fn description_str(&self) -> Option<&str> {
        let end = self
            .description
            .iter()
            .rposition(|&b| b != 0)
            .map_or(0, |i| i + 1);
        core::str::from_utf8(&self.description[..end]).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PID: [u8; 32] = [7; 32];
    const ID: [u8; 4] = [1, 2, 3, 4];

    fn sample() -> [u8; feed::LEN] {
        let mut d = [0u8; feed::LEN];
        d[0] = discriminator::FEED;
        d[feed::FEED_ID..feed::FEED_ID + 4].copy_from_slice(&ID);
        d[feed::AGGREGATED_TS..feed::AGGREGATED_TS + 6].copy_from_slice(&1_000u64.to_le_bytes()[..6]);
        d[feed::PRICE..feed::PRICE + 16].copy_from_slice(&(-5i128).to_le_bytes());
        d[feed::DECIMALS] = 18;
        d[feed::DESCRIPTION..feed::DESCRIPTION + 7].copy_from_slice(b"BTC/USD");
        d
    }

    #[test]
    fn reads_and_checks_age() {
        let d = sample();
        let f = read_feed(&d, &PID, &PID, &ID).unwrap();
        assert_eq!(f.description_str(), Some("BTC/USD"));
        assert_eq!(f.price_no_older_than(1_010, 10), Ok((-5, 18)));
        assert_eq!(f.price_no_older_than(1_011, 10), Err(FeedError::PriceTooOld));
        assert_eq!(f.price_no_older_than(900, 0), Ok((-5, 18)));
    }

    #[test]
    fn rejects_invalid() {
        let d = sample();
        assert_eq!(read_feed(&d, &[0; 32], &PID, &ID), Err(FeedError::InvalidOwner));
        assert_eq!(read_feed(&d, &PID, &PID, &[9; 4]), Err(FeedError::FeedIdMismatch));
        assert_eq!(read_feed(&[3], &PID, &PID, &ID), Err(FeedError::Closed));
        assert_eq!(read_feed(&d[..89], &PID, &PID, &ID), Err(FeedError::InvalidAccount));
        let mut empty = sample();
        empty[feed::AGGREGATED_TS..feed::AGGREGATED_TS + 6].fill(0);
        let f = read_feed(&empty, &PID, &PID, &ID).unwrap();
        assert_eq!(f.price_no_older_than(0, 100), Err(FeedError::NotReported));
    }
}
