use {
    crate::{FeedId, SdkError},
    atlas_push_oracle_interface::{
        discriminator, program_id,
        state::{Feed, Pod},
        ADDRESS_LEN,
    },
    core::fmt,
};

/// A Feed account with its identity checked: owned by the Atlas Push Oracle
/// program, not closed and holding the expected feed ID.
#[derive(Clone, Copy)]
pub struct FeedAccount<'a> {
    feed: &'a Feed,
}

/// The latest price of a feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedPrice {
    /// Price scaled up by `10^decimals`.
    pub value: i128,
    /// Decimals of `value`.
    pub decimals: u8,
    /// Off-chain aggregation time, Unix seconds.
    pub aggregated_ts: u64,
    /// Clock `unix_timestamp` when the price was written on chain.
    pub onchain_ts: u64,
    /// Slot when the price was written on chain.
    pub onchain_slot: u64,
}

impl FeedPrice {
    /// The price, if aggregated at most `max_age` seconds before `now`, the
    /// Clock `unix_timestamp`. An aggregation time after `now` counts as age 0.
    /// Fails with `PriceTooOld`.
    ///
    /// `now` is not checked to be positive, as the Clock time is never negative
    /// on chain. A negative `now` would count every price as age 0.
    ///
    /// Measures the age from `aggregated_ts` only, which can be later than
    /// `onchain_ts`. If the time since the price was written on chain must also
    /// be bounded, check `onchain_ts` against `now` separately.
    pub fn no_older_than(self, now: i64, max_age: u64) -> Result<Self, SdkError> {
        // A Feed's aggregation time is below 2^48, so the cast is lossless for
        // prices read from a Feed.
        let age = now.saturating_sub(self.aggregated_ts as i64).max(0) as u64;
        if age > max_age {
            return Err(SdkError::PriceTooOld);
        }
        Ok(self)
    }
}

impl<'a> FeedAccount<'a> {
    /// Loads the Feed of `feed_id` from an account's owner and data.
    ///
    /// `account_owner` must be the owner recorded in the account. Passing the
    /// Atlas program ID instead voids the owner check.
    ///
    /// The account address is not checked, as the program creates a Feed only
    /// at the PDA of its feed ID, so owner, discriminator and feed ID already
    /// identify it. This saves deriving the PDA.
    pub fn load(
        account_owner: &[u8; ADDRESS_LEN],
        data: &'a [u8],
        feed_id: FeedId,
    ) -> Result<Self, SdkError> {
        let account = Self::load_unchecked_feed_id(account_owner, data)?;
        if account.feed.feed_id != feed_id.to_bytes() {
            return Err(SdkError::FeedIdMismatch);
        }
        Ok(account)
    }

    /// Loads a Feed of any feed ID from an account's owner and data.
    ///
    /// For off-chain listing only. On chain, use [`Self::load`], which also
    /// checks the feed ID.
    #[cfg(feature = "client")]
    pub fn load_any(account_owner: &[u8; ADDRESS_LEN], data: &'a [u8]) -> Result<Self, SdkError> {
        Self::load_unchecked_feed_id(account_owner, data)
    }

    /// Checks the owner, the closed record, the length and the discriminator,
    /// not the feed ID.
    fn load_unchecked_feed_id(
        account_owner: &[u8; ADDRESS_LEN],
        data: &'a [u8],
    ) -> Result<Self, SdkError> {
        if account_owner != &program_id::ID {
            return Err(SdkError::InvalidOwner);
        }
        // A closed record is 1 byte, so check it before the Feed length.
        if data == [discriminator::CLOSED_FEED] {
            return Err(SdkError::FeedClosed);
        }
        let feed = Feed::from_bytes(data).ok_or(SdkError::InvalidDataLength)?;
        if feed.discriminator != discriminator::FEED {
            return Err(SdkError::InvalidDiscriminator);
        }
        Ok(Self { feed })
    }

    /// The price, if aggregated at most `max_age` seconds before `now`, the
    /// Clock `unix_timestamp`. Fails with `NeverUpdated` or `PriceTooOld`.
    ///
    /// Measures the age from `aggregated_ts` only, which can be later than
    /// `onchain_ts`. If the time since the price was written on chain must also
    /// be bounded, check `onchain_ts` against `now` separately.
    pub fn price_no_older_than(&self, now: i64, max_age: u64) -> Result<FeedPrice, SdkError> {
        self.price_ignoring_age()?.no_older_than(now, max_age)
    }

    /// The price regardless of its age. Fails with `NeverUpdated` for a Feed
    /// never updated.
    pub fn price_ignoring_age(&self) -> Result<FeedPrice, SdkError> {
        let aggregated_ts = self.feed.aggregated_ts();
        if aggregated_ts == 0 {
            return Err(SdkError::NeverUpdated);
        }
        Ok(FeedPrice {
            value: self.feed.price(),
            decimals: self.feed.decimals,
            aggregated_ts,
            onchain_ts: self.feed.onchain_ts(),
            onchain_slot: self.feed.onchain_slot(),
        })
    }

    /// The feed ID held by the Feed.
    pub fn feed_id(&self) -> FeedId {
        FeedId::from(self.feed.feed_id)
    }

    /// The description without its zero padding, `None` if it is not UTF-8.
    pub fn description(&self) -> Option<&'a str> {
        let description = &self.feed.description;
        let len = description
            .iter()
            .rposition(|&byte| byte != 0)
            .map_or(0, |last| last + 1);
        core::str::from_utf8(&description[..len]).ok()
    }
}

/// Shows every Feed field in layout order, numbers and text decoded. A
/// description that is not UTF-8 shows as its raw bytes.
impl fmt::Debug for FeedAccount<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let feed = self.feed;
        let mut debug = f.debug_struct("FeedAccount");
        debug
            .field("discriminator", &feed.discriminator)
            .field("feed_id", &self.feed_id())
            .field("aggregated_ts", &feed.aggregated_ts())
            .field("price", &feed.price())
            .field("decimals", &feed.decimals)
            .field("onchain_ts", &feed.onchain_ts())
            .field("onchain_slot", &feed.onchain_slot());
        match self.description() {
            Some(text) => debug.field("description", &text),
            None => debug.field("description", &feed.description),
        };
        debug.field("reserved", &feed.reserved).finish()
    }
}
