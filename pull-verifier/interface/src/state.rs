//! Zero-copy account layouts.
//!
//! Fields are only `u8`, byte arrays or structs of these, so each struct has
//! alignment 1, no padding and no invalid bit patterns. Account data is used
//! in place.

use crate::{ADDRESS_LEN, EVM_ADDRESS_LEN, MAX_SIGNERS};

/// Layout struct that can be read and written in place over raw account bytes.
///
/// # Safety
///
/// Implementors must be `#[repr(C)]` with only `u8` or byte-array fields, or
/// structs and arrays of these, and `LEN` must equal `size_of::<Self>()`.
pub unsafe trait Pod: Sized {
    /// Length in bytes. For an account, also the space allocated for the PDA.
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

/// One signer slot of [`Config`].
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SignerEntry {
    /// EVM address of the signer.
    pub signer: [u8; EVM_ADDRESS_LEN],
    /// Clock time from which the signer is active, i64 LE seconds: the time it
    /// was added plus the delay.
    pub active_at: [u8; 8],
}

/// Config account. No reserved space.
#[repr(C)]
pub struct Config {
    /// Account discriminator, [`crate::discriminator::CONFIG`].
    pub discriminator: u8,
    /// 1 disables all verification, 0 allows it.
    pub paused: u8,
    /// Minimum number of signatures per payload.
    pub threshold: u8,
    /// Number of signers, stored at the start of `signers`. Includes signers
    /// that are not yet active.
    pub signer_count: u8,
    /// Signer slots.
    pub signers: [SignerEntry; MAX_SIGNERS],
    /// Business owner.
    pub owner: [u8; ADDRESS_LEN],
}

// SAFETY: `#[repr(C)]` with only `u8`, byte-array and `SignerEntry` fields.
unsafe impl Pod for Config {
    const LEN: usize = 596;
}

// Compile-time layout checks, evaluated by the compiler with no runtime code.
// `size_of` also covers `LEN`, offsets match the design doc.
const _: () = {
    use core::mem::{align_of, offset_of, size_of};

    assert!(size_of::<SignerEntry>() == 28);
    assert!(offset_of!(SignerEntry, active_at) == 20);

    assert!(size_of::<Config>() == Config::LEN);
    assert!(align_of::<Config>() == 1);
    assert!(offset_of!(Config, paused) == 1);
    assert!(offset_of!(Config, threshold) == 2);
    assert!(offset_of!(Config, signer_count) == 3);
    assert!(offset_of!(Config, signers) == 4);
    assert!(offset_of!(Config, owner) == 564);
};
