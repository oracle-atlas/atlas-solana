use {atlas_push_oracle_interface::FEED_ID_LEN, core::fmt};

/// Feed ID, the 4 raw bytes stored in a Feed and seeding its PDA.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeedId([u8; FEED_ID_LEN]);

impl FeedId {
    /// Feed ID `id`, stored as its 4 big-endian bytes.
    #[inline(always)]
    pub const fn new(id: u32) -> Self {
        Self(id.to_be_bytes())
    }

    #[inline(always)]
    pub const fn to_bytes(self) -> [u8; FEED_ID_LEN] {
        self.0
    }
}

impl From<[u8; FEED_ID_LEN]> for FeedId {
    #[inline(always)]
    fn from(bytes: [u8; FEED_ID_LEN]) -> Self {
        Self(bytes)
    }
}

/// Shows the number, as `FeedId(1)`.
impl fmt::Debug for FeedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FeedId({self})")
    }
}

/// Shows the number, as `1`.
impl fmt::Display for FeedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", u32::from_be_bytes(self.0))
    }
}
