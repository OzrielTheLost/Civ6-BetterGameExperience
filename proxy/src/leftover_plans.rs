//! Plans an AI left behind in a human's seat, Windows: see leftover_plans_rules.rs. macOS: leftover_plans_mac.rs.
//!
//! 1.0.12.74: the call `1804db3bf` lets a group look for units (`1804db630`); `1804e1bf0` counts the
//! units it has.

use crate::version::POL_BIT_LEFTOVER_PLANS;
use crate::{detours, patch, pe, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "leftover_plans_rules.rs"]
mod rules;

/// The arguments of the call with which a group looks for units.
const LOOKS: &str = "4C 8D 45 6F C1 E0 08 48 8D 55 F7 48 89 4C 24 30 4D 8B CF 89 45 6F 49 8B CD 8B 45 7F 89 44 24 28 0F B6 45 77 88 44 24 20 E8";
const CALL: usize = 0x28;
const COUNT: &str = "4C 89 4C 24 20 4C 89 44 24 18 89 54 24 10 48 89 4C 24 08 55 48 8D AC 24 20 FF FF FF 48 81 EC E0 01 00 00 48 83 39 00";

static LOOK: AtomicUsize = AtomicUsize::new(0);
static COUNTS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn look(group: usize, units: usize, strength: *const i32, target: usize, c: u32, d: u32, e: usize) -> u64 {
    if pol::bit(POL_BIT_LEFTOVER_PLANS) {
        rules::count(group, strength, target, std::mem::transmute(COUNTS.load(Ordering::Acquire)));
    }
    let game: unsafe extern "system" fn(usize, usize, *const i32, usize, u32, u32, usize) -> u64 = std::mem::transmute(LOOK.load(Ordering::Acquire));
    game(group, units, strength, target, c, d, e)
}

/// The call (`E8`) at `at` leads to `to` instead.
unsafe fn redirect(base: usize, at: u32, to: usize) -> Result<(), String> {
    let page = patch::alloc_near(base).ok_or("no memory near GameCore")?;
    // jmp [rip]; address
    let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
    code.extend((to as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
    let at = base + at as usize;
    let mut bytes = vec![0xE8];
    bytes.extend(patch::rel32(at, page).ok_or("stub out of reach")?.to_le_bytes());
    detours::replace(at, &bytes)
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    detours::report("leftover plans", install(base));
}

unsafe fn install(base: usize) -> Result<(), String> {
    let image = pe::Image::mapped(base).ok_or("GameCore unreadable")?;
    let call = detours::unique(&image, "a group looks for units", LOOKS)? + CALL as u32;
    LOOK.store(base + image.rel32_target(call).ok_or("call unreadable")? as usize, Ordering::Release);
    COUNTS.store(base + detours::unique(&image, "units of a group", COUNT)? as usize, Ordering::Release);
    redirect(base, call, look as *const () as usize)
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
        let looks = detours::unique(&image, "a group looks for units", LOOKS).unwrap();
        let (at, to, count) = patch::of_build_for_tests(&bytes, (0x4d_b397, 0x4d_b630, 0x4e_1bf0), (0x4d_c157, 0x4d_c3f0, 0x4e_29b0), (0x4d_b187, 0x4d_b420, 0x4e_19e0));
        assert_eq!((looks, image.rel32_target(looks + CALL as u32)), (at, Some(to)));
        assert_eq!(detours::unique(&image, "units of a group", COUNT), Ok(count));
    }
}
