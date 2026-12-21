use {
    anchor_lang::prelude::{
        AccountDeserialize, AccountSerialize, Clock, Discriminator, Error, Owner, ProgramError,
        Pubkey, Result,
    },
    atlas_push_oracle_interface::{
        discriminator,
        state::{Feed, Pod},
        DESCRIPTION_LEN,
    },
    atlas_push_oracle_sdk::{FeedAccount, FeedId, FeedPrice, SdkError, PROGRAM_ID},
    core::fmt,
};

/// A Feed account of the Atlas Push Oracle, for `Account<'info, AtlasFeed>`.
///
/// Anchor checks the owner before deserializing, and deserializing checks that
/// the account is a Feed that has not been closed, then decodes its fields
/// once. Every read takes the expected feed ID and fails with `FeedIdMismatch`
/// on another feed.
#[derive(Clone)]
pub struct AtlasFeed {
    feed_id: FeedId,
    /// `None` if the Feed has never been updated.
    price: Option<FeedPrice>,
    /// The description as stored, zero padded.
    description: [u8; DESCRIPTION_LEN],
}

impl AtlasFeed {
    /// The price of the feed `feed_id`, if aggregated at most `max_age`
    /// seconds before the Clock time. Fails with `FeedIdMismatch` for another
    /// feed, `NeverUpdated` for a Feed never updated and `PriceTooOld` for an
    /// older price.
    ///
    /// Measures the age from `aggregated_ts` only, which can be later than
    /// `onchain_ts`. If the time since the price was written on chain must also
    /// be bounded, check `onchain_ts` against the Clock time separately.
    pub fn price_no_older_than(
        &self,
        clock: &Clock,
        max_age: u64,
        feed_id: FeedId,
    ) -> Result<FeedPrice> {
        self.price_ignoring_age(feed_id)?
            .no_older_than(clock.unix_timestamp, max_age)
            .map_err(sdk_error)
    }

    /// The price of the feed `feed_id` regardless of its age. Fails with
    /// `FeedIdMismatch` for another feed and `NeverUpdated` for a Feed never
    /// updated.
    pub fn price_ignoring_age(&self, feed_id: FeedId) -> Result<FeedPrice> {
        if feed_id != self.feed_id {
            return Err(sdk_error(SdkError::FeedIdMismatch));
        }
        self.price.ok_or_else(|| sdk_error(SdkError::NeverUpdated))
    }

    /// The feed ID held by the Feed.
    pub fn feed_id(&self) -> FeedId {
        self.feed_id
    }

    /// The description without its zero padding, `None` if it is not UTF-8.
    pub fn description(&self) -> Option<&str> {
        let len = self
            .description
            .iter()
            .rposition(|&byte| byte != 0)
            .map_or(0, |last| last + 1);
        core::str::from_utf8(&self.description[..len]).ok()
    }
}

impl Owner for AtlasFeed {
    fn owner() -> Pubkey {
        Pubkey::new_from_array(PROGRAM_ID)
    }
}

/// The Feed's 1-byte discriminator, which Anchor's IDL build requires.
impl Discriminator for AtlasFeed {
    const DISCRIMINATOR: &'static [u8] = &[discriminator::FEED];
}

impl AccountDeserialize for AtlasFeed {
    /// Checks the Feed fully despite the name, as the default `try_deserialize`
    /// calls this. So `AtlasFeed` cannot be used with `init` or `zero`, which is
    /// fine as only the Atlas program creates Feeds.
    fn try_deserialize_unchecked(buf: &mut &[u8]) -> Result<Self> {
        let data: &[u8] = buf;
        // The expected feed ID is checked at read time
        let (feed_id, description) = match Feed::from_bytes(data) {
            Some(feed) => (FeedId::from(feed.feed_id), feed.description),
            // Placeholders: `load` rejects the wrong length before using them
            None => (FeedId::new(0), [0; DESCRIPTION_LEN]),
        };
        // Anchor has checked the owner
        let feed = FeedAccount::load(&PROGRAM_ID, data, feed_id).map_err(sdk_error)?;
        Ok(Self {
            feed_id,
            // NeverUpdated is the only error here, kept as None
            price: feed.price_ignoring_age().ok(),
            description,
        })
    }
}

/// Never writes, as the calling program does not own the Feed.
impl AccountSerialize for AtlasFeed {}

#[cfg(feature = "idl-build")]
impl anchor_lang::IdlBuild for AtlasFeed {}

/// Shows the decoded fields, with the description as text.
impl fmt::Debug for AtlasFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AtlasFeed")
            .field("feed_id", &self.feed_id)
            .field("price", &self.price)
            .field("description", &self.description())
            .finish()
    }
}

/// The SDK error as an Anchor error, with the SDK's code.
fn sdk_error(error: SdkError) -> Error {
    ProgramError::Custom(error.code()).into()
}
