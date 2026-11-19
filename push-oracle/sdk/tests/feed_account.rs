//! `FeedAccount` tests on Feed account data built from the interface layout.

use {
    atlas_push_oracle_interface::{
        discriminator, program_id,
        state::{Feed, Pod},
        ADDRESS_LEN, DESCRIPTION_LEN, TIMESTAMP_LEN,
    },
    atlas_push_oracle_sdk::{FeedAccount, FeedId, FeedPrice, SdkError},
};

const FEED_ID: FeedId = FeedId::new(42);
const VALUE: i128 = -123_456_789_000;
const DECIMALS: u8 = 8;
const AGGREGATED_TS: u64 = 1_800_000_000;
const ONCHAIN_TS: u64 = AGGREGATED_TS + 2;
const ONCHAIN_SLOT: u64 = 400_000_000;
const DESCRIPTION: &[u8] = b"BTC/USD";
/// Clock time 30 seconds after the aggregation.
const NOW: i64 = AGGREGATED_TS as i64 + 30;
const OTHER_OWNER: [u8; ADDRESS_LEN] = [0x11; ADDRESS_LEN];
const OTHER_FEED_ID: FeedId = FeedId::new(43);

#[test]
fn loads_feed() {
    let data = feed_data();
    let feed = load(&data);
    assert_eq!(feed.feed_id(), FEED_ID);
    assert_eq!(feed.price_ignoring_age(), Ok(expected_price()));
}

#[test]
fn rejects_other_owner() {
    let data = feed_data();
    assert_eq!(
        FeedAccount::load(&OTHER_OWNER, &data, FEED_ID).err(),
        Some(SdkError::InvalidOwner)
    );
}

#[test]
fn checks_owner_before_closed_record() {
    assert_eq!(
        FeedAccount::load(&OTHER_OWNER, &[discriminator::CLOSED_FEED], FEED_ID).err(),
        Some(SdkError::InvalidOwner)
    );
}

#[test]
fn rejects_closed_record() {
    assert_eq!(
        load_error(&[discriminator::CLOSED_FEED]),
        Some(SdkError::FeedClosed)
    );
}

#[test]
fn rejects_wrong_lengths() {
    let mut data = feed_data();
    for len in [0, 1, Feed::LEN - 1] {
        assert_eq!(
            load_error(&data[..len]),
            Some(SdkError::InvalidDataLength),
            "{len}"
        );
    }
    data.push(0);
    assert_eq!(load_error(&data), Some(SdkError::InvalidDataLength));
}

#[test]
fn rejects_other_discriminators() {
    for other in [
        discriminator::UNINITIALIZED,
        discriminator::CONFIG,
        discriminator::CLOSED_FEED,
    ] {
        let data = changed_feed_data(|feed| feed.discriminator = other);
        assert_eq!(
            load_error(&data),
            Some(SdkError::InvalidDiscriminator),
            "{other}"
        );
    }
}

#[test]
fn rejects_other_feed_id() {
    let data = feed_data();
    assert_eq!(
        FeedAccount::load(&program_id::ID, &data, OTHER_FEED_ID).err(),
        Some(SdkError::FeedIdMismatch)
    );
}

#[test]
fn returns_price_within_max_age() {
    let data = feed_data();
    assert_eq!(
        load(&data).price_no_older_than(NOW, 60),
        Ok(expected_price())
    );
}

#[test]
fn returns_price_exactly_max_age_old() {
    let data = feed_data();
    assert_eq!(
        load(&data).price_no_older_than(NOW, 30),
        Ok(expected_price())
    );
}

#[test]
fn rejects_price_older_than_max_age() {
    let data = feed_data();
    assert_eq!(
        load(&data).price_no_older_than(NOW, 29),
        Err(SdkError::PriceTooOld)
    );
}

#[test]
fn counts_aggregation_after_now_as_age_0() {
    let data = feed_data();
    let before_aggregation = AGGREGATED_TS as i64 - 10;
    assert_eq!(
        load(&data).price_no_older_than(before_aggregation, 0),
        Ok(expected_price())
    );
}

#[test]
fn counts_negative_now_as_age_0() {
    let data = feed_data();
    assert_eq!(
        load(&data).price_no_older_than(i64::MIN, 0),
        Ok(expected_price())
    );
}

#[test]
fn checks_age_of_feed_price() {
    let price = expected_price();
    assert_eq!(price.no_older_than(NOW, 30), Ok(price));
    assert_eq!(price.no_older_than(NOW, 29), Err(SdkError::PriceTooOld));
    assert_eq!(price.no_older_than(AGGREGATED_TS as i64 - 10, 0), Ok(price));
}

#[test]
fn rejects_never_updated_feed() {
    let data = never_updated_feed_data();
    let feed = load(&data);
    assert_eq!(
        feed.price_no_older_than(NOW, u64::MAX),
        Err(SdkError::NeverUpdated)
    );
    assert_eq!(feed.price_ignoring_age(), Err(SdkError::NeverUpdated));
}

#[test]
fn returns_description_without_padding() {
    let data = feed_data();
    assert_eq!(load(&data).description(), Some("BTC/USD"));
}

#[test]
fn returns_full_and_empty_descriptions() {
    let full = changed_feed_data(|feed| feed.description = *b"ABCDEFGHIJKLMNOP");
    assert_eq!(load(&full).description(), Some("ABCDEFGHIJKLMNOP"));
    let empty = changed_feed_data(|feed| feed.description = [0; DESCRIPTION_LEN]);
    assert_eq!(load(&empty).description(), Some(""));
}

#[test]
fn returns_no_description_for_invalid_utf8() {
    let data = changed_feed_data(|feed| feed.description[0] = 0xFF);
    assert_eq!(load(&data).description(), None);
}

#[test]
fn formats_debug_with_every_field_decoded() {
    let data = feed_data();
    assert_eq!(format!("{:?}", load(&data)), expected_debug("\"BTC/USD\""));
}

#[test]
fn formats_debug_with_raw_invalid_description() {
    let data = changed_feed_data(|feed| feed.description[0] = 0xFF);
    let mut raw = [0; DESCRIPTION_LEN];
    raw[..DESCRIPTION.len()].copy_from_slice(DESCRIPTION);
    raw[0] = 0xFF;
    assert_eq!(
        format!("{:?}", load(&data)),
        expected_debug(&format!("{raw:?}"))
    );
}

#[test]
fn error_codes_are_stable() {
    for error in ERRORS {
        assert_eq!(error.code(), expected_code(error), "{error:?}");
    }
}

#[cfg(feature = "client")]
mod client {
    use {super::*, atlas_push_oracle_sdk::feed_address, solana_address::Address};

    #[test]
    fn loads_feed_of_any_feed_id() {
        let data = feed_data();
        let feed = FeedAccount::load_any(&program_id::ID, &data).expect("Failed to load the Feed");
        assert_eq!(feed.feed_id(), FEED_ID);
    }

    #[test]
    fn derives_feed_address_from_feed_id_seed() {
        let (expected, _) = Address::find_program_address(
            &[&[0, 0, 0, 42]],
            &Address::new_from_array(program_id::ID),
        );
        assert_eq!(feed_address(FEED_ID), expected);
    }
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

/// `feed_data` changed by `change`.
fn changed_feed_data(change: impl FnOnce(&mut Feed)) -> Vec<u8> {
    let mut data = feed_data();
    change(Feed::from_bytes_mut(&mut data).expect("Failed to view Feed data, wrong length"));
    data
}

/// Data of a Feed created but never updated.
fn never_updated_feed_data() -> Vec<u8> {
    changed_feed_data(|feed| {
        feed.aggregated_ts = [0; TIMESTAMP_LEN];
        feed.price = 0i128.to_le_bytes();
        feed.onchain_ts = [0; TIMESTAMP_LEN];
        feed.onchain_slot = 0u64.to_le_bytes();
    })
}

/// The error of loading `data` owned by the program for `FEED_ID`.
fn load_error(data: &[u8]) -> Option<SdkError> {
    FeedAccount::load(&program_id::ID, data, FEED_ID).err()
}

/// Loads `data` owned by the program for `FEED_ID`.
fn load(data: &[u8]) -> FeedAccount<'_> {
    FeedAccount::load(&program_id::ID, data, FEED_ID).expect("Failed to load the Feed")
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

/// `Debug` output of `feed_data`, with `description` already formatted.
fn expected_debug(description: &str) -> String {
    format!(
        "FeedAccount {{ discriminator: {}, feed_id: FeedId(42), aggregated_ts: {AGGREGATED_TS}, \
         price: {VALUE}, decimals: {DECIMALS}, onchain_ts: {ONCHAIN_TS}, \
         onchain_slot: {ONCHAIN_SLOT}, description: {description}, reserved: {:?} }}",
        discriminator::FEED,
        [0u8; 32],
    )
}

/// Every `SdkError`, in code order.
const ERRORS: [SdkError; 7] = [
    SdkError::InvalidOwner,
    SdkError::InvalidDataLength,
    SdkError::InvalidDiscriminator,
    SdkError::FeedClosed,
    SdkError::FeedIdMismatch,
    SdkError::NeverUpdated,
    SdkError::PriceTooOld,
];

/// The published code of `error`. The match has no wildcard, so a new variant
/// fails to compile until it gets a code here and an entry in `ERRORS`.
const fn expected_code(error: SdkError) -> u32 {
    match error {
        SdkError::InvalidOwner => 0x4154_0000,
        SdkError::InvalidDataLength => 0x4154_0001,
        SdkError::InvalidDiscriminator => 0x4154_0002,
        SdkError::FeedClosed => 0x4154_0003,
        SdkError::FeedIdMismatch => 0x4154_0004,
        SdkError::NeverUpdated => 0x4154_0005,
        SdkError::PriceTooOld => 0x4154_0006,
    }
}
