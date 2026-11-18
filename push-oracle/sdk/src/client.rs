use {crate::FeedId, atlas_push_oracle_interface::program_id, solana_address::Address};

/// Address of the Feed PDA of `feed_id`.
pub fn feed_address(feed_id: FeedId) -> Address {
    Address::find_program_address(
        &[&feed_id.to_bytes()],
        &Address::new_from_array(program_id::ID),
    )
    .0
}
