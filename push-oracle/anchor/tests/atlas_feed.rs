//! `AtlasFeed` tests on Feed account data built from the interface layout.

use {
    anchor_lang::prelude::{
        AccountDeserialize, Clock, Discriminator, Error, Owner, ProgramError, Pubkey,
    },
    atlas_push_oracle_anchor::{AtlasFeed, FeedId, FeedPrice, SdkError, PROGRAM_ID},
    atlas_push_oracle_interface::{
        discriminator,
        state::{Feed, Pod},
        TIMESTAMP_LEN,
    },
};

const FEED_ID: FeedId = FeedId::new(42);
const OTHER_FEED_ID: FeedId = FeedId::new(43);
const VALUE: i128 = -123_456_789_000;
const DECIMALS: u8 = 8;
const AGGREGATED_TS: u64 = 1_800_000_000;
const ONCHAIN_TS: u64 = AGGREGATED_TS + 2;
const ONCHAIN_SLOT: u64 = 400_000_000;
const DESCRIPTION: &[u8] = b"BTC/USD";
/// Age of the test price at `NOW`, in seconds.
const AGE: u64 = 30;
const NOW: i64 = (AGGREGATED_TS + AGE) as i64;

#[test]
fn owner_is_the_atlas_program() {
    assert_eq!(AtlasFeed::owner(), Pubkey::new_from_array(PROGRAM_ID));
}

#[test]
fn discriminator_is_the_feed_one() {
    assert_eq!(AtlasFeed::DISCRIMINATOR, [discriminator::FEED]);
}

#[test]
fn deserializes_feed() {
    let feed = deserialize(&feed_data());
    assert_eq!(feed.feed_id(), FEED_ID);
    assert_eq!(feed.description(), Some("BTC/USD"));
    assert_eq!(feed.price_ignoring_age(FEED_ID), Ok(expected_price()));
}

#[test]
fn returns_no_description_for_invalid_utf8() {
    let mut data = feed_data();
    let feed = Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length");
    feed.description[0] = 0xFF;
    let feed = deserialize(&data);
    assert_eq!(feed.description(), None);
    assert_eq!(feed.price_ignoring_age(FEED_ID), Ok(expected_price()));
}

#[test]
fn rejects_closed_record() {
    assert_eq!(
        deserialize_error(&[discriminator::CLOSED_FEED]),
        sdk_error(SdkError::FeedClosed)
    );
}

#[test]
fn rejects_wrong_lengths() {
    let mut data = feed_data();
    for len in [0, 1, Feed::LEN - 1] {
        assert_eq!(
            deserialize_error(&data[..len]),
            sdk_error(SdkError::InvalidDataLength),
            "{len}"
        );
    }
    data.push(0);
    assert_eq!(
        deserialize_error(&data),
        sdk_error(SdkError::InvalidDataLength)
    );
}

#[test]
fn rejects_other_discriminators() {
    for other in [
        discriminator::UNINITIALIZED,
        discriminator::CONFIG,
        discriminator::CLOSED_FEED,
    ] {
        let mut data = feed_data();
        data[0] = other;
        assert_eq!(
            deserialize_error(&data),
            sdk_error(SdkError::InvalidDiscriminator),
            "{other}"
        );
    }
}

#[test]
fn unchecked_rejects_zeroed_data() {
    let data = [0; Feed::LEN];
    match AtlasFeed::try_deserialize_unchecked(&mut &data[..]) {
        Ok(feed) => panic!("Failed to reject zeroed data, deserialized {feed:?}"),
        Err(error) => assert_eq!(error, sdk_error(SdkError::InvalidDiscriminator)),
    }
}

#[test]
fn returns_price_within_max_age() {
    let feed = deserialize(&feed_data());
    assert_eq!(
        feed.price_no_older_than(&clock(NOW), AGE, FEED_ID),
        Ok(expected_price())
    );
}

#[test]
fn rejects_price_older_than_max_age() {
    let feed = deserialize(&feed_data());
    assert_eq!(
        feed.price_no_older_than(&clock(NOW), AGE - 1, FEED_ID),
        Err(sdk_error(SdkError::PriceTooOld))
    );
}

#[test]
fn rejects_never_updated_feed() {
    let mut data = feed_data();
    let feed = Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length");
    feed.aggregated_ts = [0; TIMESTAMP_LEN];
    let feed = deserialize(&data);
    assert_eq!(
        feed.price_no_older_than(&clock(NOW), u64::MAX, FEED_ID),
        Err(sdk_error(SdkError::NeverUpdated))
    );
    assert_eq!(
        feed.price_ignoring_age(FEED_ID),
        Err(sdk_error(SdkError::NeverUpdated))
    );
}

#[test]
fn rejects_reads_of_other_feed_id() {
    let feed = deserialize(&feed_data());
    assert_eq!(
        feed.price_no_older_than(&clock(NOW), u64::MAX, OTHER_FEED_ID),
        Err(sdk_error(SdkError::FeedIdMismatch))
    );
    assert_eq!(
        feed.price_ignoring_age(OTHER_FEED_ID),
        Err(sdk_error(SdkError::FeedIdMismatch))
    );
}

/// Data of a live Feed of `FEED_ID` holding the test price.
fn feed_data() -> Vec<u8> {
    let mut data = vec![0; Feed::LEN];
    let feed = Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length");
    feed.discriminator = discriminator::FEED;
    feed.feed_id = FEED_ID.to_bytes();
    feed.aggregated_ts
        .copy_from_slice(&AGGREGATED_TS.to_le_bytes()[..TIMESTAMP_LEN]);
    feed.price = VALUE.to_le_bytes();
    feed.decimals = DECIMALS;
    feed.onchain_ts
        .copy_from_slice(&ONCHAIN_TS.to_le_bytes()[..TIMESTAMP_LEN]);
    feed.onchain_slot = ONCHAIN_SLOT.to_le_bytes();
    feed.description[..DESCRIPTION.len()].copy_from_slice(DESCRIPTION);
    data
}

fn deserialize(data: &[u8]) -> AtlasFeed {
    AtlasFeed::try_deserialize(&mut &data[..]).expect("Failed to deserialize the Feed")
}

/// The error of deserializing `data`.
fn deserialize_error(data: &[u8]) -> Error {
    match AtlasFeed::try_deserialize(&mut &data[..]) {
        Ok(feed) => panic!("Failed to reject the data, deserialized {feed:?}"),
        Err(error) => error,
    }
}

/// `error` as the Anchor error the adapter returns.
fn sdk_error(error: SdkError) -> Error {
    ProgramError::Custom(error.code()).into()
}

fn clock(unix_timestamp: i64) -> Clock {
    Clock {
        unix_timestamp,
        ..Clock::default()
    }
}

/// The price held by `feed_data`.
fn expected_price() -> FeedPrice {
    FeedPrice {
        value: VALUE,
        decimals: DECIMALS,
        aggregated_ts: AGGREGATED_TS,
        onchain_ts: ONCHAIN_TS,
        onchain_slot: ONCHAIN_SLOT,
    }
}
