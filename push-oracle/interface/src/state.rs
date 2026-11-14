//! Zero-copy account layouts.
//!
//! Fields are only `u8` or byte arrays, so each struct has alignment 1, no
//! padding and no invalid bit patterns. Account data is used in place.

use crate::{ADDRESS_LEN, DESCRIPTION_LEN, FEED_ID_LEN, MAX_ADMINS, MAX_REPORTERS, TIMESTAMP_LEN};

/// Layout struct that can be read and written in place over raw account bytes.
///
/// # Safety
///
/// Implementors must be `#[repr(C)]` with only `u8` or byte-array fields, and
/// `LEN` must equal `size_of::<Self>()`.
pub unsafe trait Pod: Sized {
    /// Account data length in bytes, also the space allocated for the PDA.
    const LEN: usize;

    /// Views `data` as `&Self`. Returns `None` unless `data.len() == LEN`.
    #[inline(always)]
    fn from_bytes(data: &[u8]) -> Option<&Self> {
        if data.len() == Self::LEN {
            // SAFETY: length checked. Alignment is 1 and any bit pattern is valid.
            Some(unsafe { &*(data.as_ptr() as *const Self) })
        } else {
            None
        }
    }

    /// Views `data` as `&mut Self`. Returns `None` unless `data.len() == LEN`.
    #[inline(always)]
    fn from_bytes_mut(data: &mut [u8]) -> Option<&mut Self> {
        if data.len() == Self::LEN {
            // SAFETY: length checked. Alignment is 1 and any bit pattern is valid.
            Some(unsafe { &mut *(data.as_mut_ptr() as *mut Self) })
        } else {
            None
        }
    }

    /// Views `data` as `&Self` without the length check.
    ///
    /// # Safety
    ///
    /// `data.len()` must be at least `LEN`.
    #[inline(always)]
    unsafe fn from_bytes_unchecked(data: &[u8]) -> &Self {
        &*(data.as_ptr() as *const Self)
    }

    /// Views `data` as `&mut Self` without the length check.
    ///
    /// # Safety
    ///
    /// `data.len()` must be at least `LEN`.
    #[inline(always)]
    unsafe fn from_bytes_mut_unchecked(data: &mut [u8]) -> &mut Self {
        &mut *(data.as_mut_ptr() as *mut Self)
    }
}

/// Config account. No reserved space.
#[repr(C)]
pub struct Config {
    /// Account discriminator, [`crate::discriminator::CONFIG`].
    pub discriminator: u8,
    /// Number of reporters, stored at the start of `reporters`.
    pub reporter_count: u8,
    /// Reporter address slots.
    pub reporters: [[u8; ADDRESS_LEN]; MAX_REPORTERS],
    /// Business owner.
    pub owner: [u8; ADDRESS_LEN],
    /// Number of admins, stored at the start of `admins`.
    pub admin_count: u8,
    /// Admin address slots.
    pub admins: [[u8; ADDRESS_LEN]; MAX_ADMINS],
}

// SAFETY: `#[repr(C)]` with only `u8` and byte-array fields.
unsafe impl Pod for Config {
    const LEN: usize = 803;
}

/// Feed account.
#[repr(C)]
pub struct Feed {
    /// Account discriminator, [`crate::discriminator::FEED`].
    pub discriminator: u8,
    /// Feed ID, raw 4 bytes.
    pub feed_id: [u8; FEED_ID_LEN],
    /// Aggregation timestamp from the reporter, u48 LE seconds. 0 means never updated.
    pub aggregated_ts: [u8; TIMESTAMP_LEN],
    /// Price, i128 LE. Real value is `price / 10^decimals`.
    pub price: [u8; 16],
    /// Number of decimals of `price`.
    pub decimals: u8,
    /// Clock timestamp of the latest update, u48 LE seconds.
    pub onchain_ts: [u8; TIMESTAMP_LEN],
    /// Clock slot of the latest update, u64 LE.
    pub onchain_slot: [u8; 8],
    /// Description, zero padded. UTF-8 by convention, not validated on chain.
    pub description: [u8; DESCRIPTION_LEN],
    /// Reserved, always zero.
    pub reserved: [u8; 32],
}

// SAFETY: `#[repr(C)]` with only `u8` and byte-array fields.
unsafe impl Pod for Feed {
    const LEN: usize = 90;
}

/// Decodes a u48 little-endian value.
#[inline(always)]
pub fn read_u48(bytes: &[u8; TIMESTAMP_LEN]) -> u64 {
    let mut buf = [0u8; 8];
    buf[..TIMESTAMP_LEN].copy_from_slice(bytes);
    u64::from_le_bytes(buf)
}

impl Feed {
    /// `aggregated_ts` in seconds.
    #[inline(always)]
    pub fn aggregated_ts(&self) -> u64 {
        read_u48(&self.aggregated_ts)
    }

    /// `price` as `i128`.
    #[inline(always)]
    pub fn price(&self) -> i128 {
        i128::from_le_bytes(self.price)
    }

    /// `onchain_ts` in seconds.
    #[inline(always)]
    pub fn onchain_ts(&self) -> u64 {
        read_u48(&self.onchain_ts)
    }

    /// `onchain_slot` as `u64`.
    #[inline(always)]
    pub fn onchain_slot(&self) -> u64 {
        u64::from_le_bytes(self.onchain_slot)
    }
}

/// Account data length of a closed feed (the discriminator byte only).
pub const CLOSED_FEED_LEN: usize = 1;

// Compile-time layout checks, evaluated by the compiler with no runtime code.
// `size_of` also covers `LEN`, offsets match the design doc.
const _: () = {
    use core::mem::{align_of, offset_of, size_of};

    assert!(size_of::<Config>() == Config::LEN);
    assert!(align_of::<Config>() == 1);
    assert!(offset_of!(Config, reporter_count) == 1);
    assert!(offset_of!(Config, reporters) == 2);
    assert!(offset_of!(Config, owner) == 642);
    assert!(offset_of!(Config, admin_count) == 674);
    assert!(offset_of!(Config, admins) == 675);

    assert!(size_of::<Feed>() == Feed::LEN);
    assert!(align_of::<Feed>() == 1);
    assert!(offset_of!(Feed, feed_id) == 1);
    assert!(offset_of!(Feed, aggregated_ts) == 5);
    assert!(offset_of!(Feed, price) == 11);
    assert!(offset_of!(Feed, decimals) == 27);
    assert!(offset_of!(Feed, onchain_ts) == 28);
    assert!(offset_of!(Feed, onchain_slot) == 34);
    assert!(offset_of!(Feed, description) == 42);
    assert!(offset_of!(Feed, reserved) == 58);
};
