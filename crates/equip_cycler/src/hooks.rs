//! Call-site patching helpers.

use core::sync::atomic::{AtomicUsize, Ordering};

use libskyrim::relocation;
use libskyrim::skse_error;

/// Installs a 5-byte `call` hook only when the patch site really is an
/// `E8 rel32`, so an unknown runtime is logged instead of corrupting code.
pub fn write_thunk_call(name: &str, src: usize, thunk: usize, slot: &AtomicUsize) -> bool {
    if src == 0 {
        skse_error!("{name}: address could not be resolved");
        return false;
    }
    let opcode = unsafe { core::ptr::read_unaligned(src as *const u8) };
    if opcode != 0xE8 {
        skse_error!("{name}: expected a call (E8) at {src:#X}, found {opcode:#04X}; hook skipped");
        return false;
    }
    let original = relocation::write_call(src, thunk, 5);
    slot.store(original, Ordering::Release);
    true
}
