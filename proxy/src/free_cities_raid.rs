//! The raid of the free cities, Windows: see free_cities_raid_rules.rs. macOS: free_cities_raid_mac.rs.
//!
//! 1.0.12.74: `1801acc50` begins the raid with the call `1801accf8` of `1804d0c20`. For barbarians the game
//! tries twice: `1800e6593`, then the list (`1804cddb0`), the wait (`1804a16d0`) and `1800e65e9`.

use crate::version::POL_BIT_FREE_CITIES_RAID;
use crate::{detours, patch, pe, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "free_cities_raid_rules.rs"]
mod rules;

/// The function that begins the raid.
const RAID: &str = "40 53 55 48 83 EC 38 83 79 24 FF 48 8B D9 48 63 EA 0F 85 ?? ?? ?? ?? 83 79 20 FF";
const CALL: u32 = 0xA8;
/// Barbarians, between the two tries: `cmp [rbx+120h], al`, out, the list, the pointer, its jobs, the wait.
const AGAIN: &str = "38 83 20 01 00 00 0F 85 ?? ?? ?? ?? 48 8B CB E8 ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? 48 8B 89 50 02 00 00 E8";
const OFFSETS: rules::Offsets = rules::Offsets { busy: 0x120, jobs: 0x250 };

static START_AT: AtomicUsize = AtomicUsize::new(0);
static TARGETS: AtomicUsize = AtomicUsize::new(0);
static WAIT: AtomicUsize = AtomicUsize::new(0);
static JOBS: AtomicUsize = AtomicUsize::new(0);

/// In the game: the call, the function it calls, the list, the wait, the pointer.
fn places(image: &pe::Image) -> Result<[u32; 5], String> {
    let call = detours::unique(image, "raid of the free cities", RAID)? + CALL;
    let again = detours::unique(image, "second try for barbarians", AGAIN)?;
    if image.at(call, 1) != Some(&[0xE8]) {
        return Err("call not found".into());
    }
    let to = |at| image.rel32_target(at).ok_or("call unreadable");
    // The address in `mov rcx, [rip+...]` counts from the end of it, as that of a call does.
    Ok([call, to(call)?, to(again + 15)?, to(again + 34)?, to(again + 22)?])
}

unsafe extern "system" fn start(operations: usize, kind: i32, place: *const i32, event: u32) -> usize {
    let game: rules::Start = std::mem::transmute(START_AT.load(Ordering::Acquire));
    if !pol::bit(POL_BIT_FREE_CITIES_RAID) {
        return game(operations, kind, place, event);
    }
    let call = |at: &AtomicUsize| std::mem::transmute::<usize, rules::Call>(at.load(Ordering::Acquire));
    rules::start(&OFFSETS, game, call(&TARGETS), call(&WAIT), JOBS.load(Ordering::Acquire), operations, kind, place, event)
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    detours::report("raid of the free cities", install(base));
}

unsafe fn install(base: usize) -> Result<(), String> {
    let [call, game, targets, wait, jobs] = places(&pe::Image::mapped(base).ok_or("GameCore unreadable")?)?;
    for (to, at) in [(&START_AT, game), (&TARGETS, targets), (&WAIT, wait), (&JOBS, jobs)] {
        to.store(base + at as usize, Ordering::Release);
    }
    let page = patch::alloc_near(base).ok_or("no memory near GameCore")?;
    // jmp [rip]; address
    let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
    code.extend((start as *const () as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
    let at = base + call as usize;
    let mut bytes = vec![0xE8];
    bytes.extend(patch::rel32(at, page).ok_or("stub out of reach")?.to_le_bytes());
    detours::replace(at, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_installed_gamecore() {
        let Ok(bytes) = std::fs::read(patch::test_gamecore()) else {
            eprintln!("GameCore missing, test skipped");
            return;
        };
        let image = pe::Image::file(&bytes).unwrap();
        let expected = patch::of_build_for_tests(
            &bytes,
            [0x1a_ccf8, 0x4d_0c20, 0x4c_ddb0, 0x4a_16d0, 0xb8_aa68],
            [0x1a_c638, 0x4d_19e0, 0x4c_eb70, 0x4a_16e0, 0xb8_aa68],
            [0x1a_c958, 0x4c_fbb0, 0x4c_cce0, 0x49_ff40, 0xb8_aa68],
        );
        assert_eq!(places(&image), Ok(expected));
    }
}
