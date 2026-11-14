//! Event logging via `sol_log_data`.

// Each event is a single segment, logged as one base64 string after `Program data:`.
const SEGMENT_COUNT: usize = 1;

/// Emits `data` as one event.
#[inline(always)]
pub fn emit(data: &[u8]) {
    // Segments passed to `sol_log_data`, which takes an array of `&[u8]`.
    let segments: [&[u8]; SEGMENT_COUNT] = [data];
    // SAFETY: `segments` and the `data` it borrows outlive this synchronous
    // syscall, and the count matches the array length.
    unsafe {
        pinocchio::syscalls::sol_log_data(segments.as_ptr().cast::<u8>(), SEGMENT_COUNT as u64);
    }
}
