//! Effects for a unit that stands on an improvement, Windows: see on_improvement_rules.rs. macOS: on_improvement_mac.rs.
//!
//! 1.0.12.74: the test `18089f390` asks at `18089f473` whether the civilization can build it (`18025a210`).

use crate::version::POL_BIT_ON_IMPROVEMENT;
use crate::{detours, log, patch, pe, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "on_improvement_rules.rs"]
mod rules;

/// `mov edx, [rdi+0ECh]` (player), `mov ecx, [rdi+0E8h]` (improvement), the call, then 3 ("never") if it says no.
const ASKS: &str = "8B 97 EC 00 00 00 8B 8F E8 00 00 00 E8 ?? ?? ?? ?? 84 C0 B9 03 00 00 00 0F 44 D9";
const CALL: usize = 12;

static CAN_BUILD: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn can_build(improvement: i32, player: i32) -> u8 {
    let game: unsafe extern "system" fn(i32, i32) -> u8 = std::mem::transmute(CAN_BUILD.load(Ordering::Acquire));
    let (answer, text) = rules::answer(pol::bit(POL_BIT_ON_IMPROVEMENT), game(improvement, player) != 0, improvement, player);
    if let Some(t) = text {
        log(&t);
    }
    answer as u8
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    detours::report("on improvement", install(base));
}

unsafe fn install(base: usize) -> Result<(), String> {
    let image = pe::Image::mapped(base).ok_or("GameCore unreadable")?;
    let call = detours::unique(&image, "can the civilization build the improvement", ASKS)? + CALL as u32;
    let game = image.rel32_target(call).ok_or("call unreadable")?;
    CAN_BUILD.store(base + game as usize, Ordering::Release);
    let page = patch::alloc_near(base).ok_or("no memory near GameCore")?;
    // jmp [rip]; address
    let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
    code.extend((can_build as *const () as u64).to_le_bytes());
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
    fn place_in_installed_gamecore() {
        let Ok(bytes) = std::fs::read(patch::test_gamecore()) else {
            eprintln!("GameCore missing, test skipped");
            return;
        };
        let image = pe::Image::file(&bytes).unwrap();
        let at = detours::unique(&image, "can the civilization build the improvement", ASKS).unwrap();
        assert_eq!((at, image.rel32_target(at + CALL as u32)), patch::of_build_for_tests(&bytes, (0x89_f467, Some(0x25_a210)), (0x89_f427, Some(0x25_a230)), (0x89_c277, Some(0x25_af90))));
    }
}
