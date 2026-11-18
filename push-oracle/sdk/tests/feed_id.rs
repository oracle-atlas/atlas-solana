//! `FeedId` tests.

use atlas_push_oracle_sdk::FeedId;

#[test]
fn feed_id_new_is_big_endian() {
    assert_eq!(FeedId::new(0x0102_0304).to_bytes(), [1, 2, 3, 4]);
    assert_eq!(FeedId::from([1, 2, 3, 4]), FeedId::new(0x0102_0304));
}

#[test]
fn formats_feed_id_as_number() {
    assert_eq!(format!("{}", FeedId::new(42)), "42");
    assert_eq!(format!("{:?}", FeedId::new(42)), "FeedId(42)");
}
