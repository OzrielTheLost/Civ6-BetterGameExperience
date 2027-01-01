//! Plans an AI left behind in a human's seat, macOS: see leftover_plans_rules.rs. Windows: leftover_plans.rs.
//!
//! GameCore_XP2 of Civ6 Aspyr 1.4.6 (arm64 / x86_64): the call `0x889888` / `0x86a264` lets a group look
//! for units (`0x881eb0` / `0x861b90`); `0x880d4c` / `0x8606b0` counts the units it has.

use super::version::POL_BIT_LEFTOVER_PLANS;
use super::{patch, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "leftover_plans_rules.rs"]
mod rules;

struct Function {
    at: usize,
    size: usize,
    /// FNV-1a 64 of these bytes.
    hash: u64,
}
struct Places {
    look: Function,
    count: Function,
    call: usize,
}
#[allow(dead_code)]
const ARM: Places = Places {
    look: Function { at: 0x88_1eb0, size: 0x580, hash: 0x61e8_ac92_b1ef_ce94 },
    count: Function { at: 0x88_0d4c, size: 0x1164, hash: 0xdae1_5ad0_547e_758a },
    call: 0x88_9888,
};
#[allow(dead_code)]
const X86: Places = Places {
    look: Function { at: 0x86_1b90, size: 0x620, hash: 0xb1d3_13b6_623c_28a5 },
    count: Function { at: 0x86_06b0, size: 0x14e0, hash: 0x7e37_2164_1399_785a },
    call: 0x86_a264,
};
const PLACES: Places = if cfg!(target_arch = "x86_64") { X86 } else { ARM };

static BASE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn look(group: usize, units: usize, strength: *const i32, target: usize, c: u32, d: u32, e: usize) -> u64 {
    let base = BASE.load(Ordering::Acquire);
    if pol::bit(POL_BIT_LEFTOVER_PLANS) {
        rules::count(group, strength, target, std::mem::transmute(base + PLACES.count.at));
    }
    let game: unsafe extern "C" fn(usize, usize, *const i32, usize, u32, u32, usize) -> u64 = std::mem::transmute(base + PLACES.look.at);
    game(group, units, strength, target, c, d, e)
}

/// The call at `at` leads to `to` instead.
unsafe fn redirect(at: usize, to: usize) -> Result<String, String> {
    let code = patch::jump(to);
    let how = if cfg!(target_arch = "x86_64") {
        let page = patch::executable_near(&code, at, 1 << 30)?;
        patch::write_code(at, &patch::rel32_x86(0xe8, at, page).ok_or("out of reach, not installed")?)?
    } else {
        let page = patch::executable_near(&code, at, 120 << 20)?;
        let mut call = patch::branche(at, page).ok_or("out of reach, not installed")?;
        call[3] |= 0x80; // b -> bl
        patch::write_code(at, &call)?
    };
    Ok(how.to_string())
}

pub unsafe fn install(base: usize) -> Result<String, String> {
    for f in [&PLACES.look, &PLACES.count] {
        if fnv(std::slice::from_raw_parts((base + f.at) as *const u8, f.size)) != f.hash {
            return Err(format!("unexpected GameCore ({:#x}), not installed", f.at));
        }
    }
    BASE.store(base, Ordering::Release);
    redirect(base + PLACES.call, look as *const () as usize)
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_both_slices() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let p = std::path::Path::new(&home).join("Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS/GameCore_XP2.dll");
        let Ok(b) = std::fs::read(p) else { return };
        let arm = super::super::macho::tranche_arm64(&b).expect("arm64");
        let x86 = super::super::spectateurs::tranche_x86_64(&b).expect("x86_64");
        for (slice, p) in [(arm, &ARM), (x86, &X86)] {
            for f in [&p.look, &p.count] {
                assert_eq!(fnv(&slice[f.at..f.at + f.size]), f.hash, "{:#x}", f.at);
            }
        }
        let call = u32::from_le_bytes(arm[ARM.call..ARM.call + 4].try_into().unwrap());
        assert_eq!((call >> 26, patch::cible_branche(ARM.call, call)), (0b100101, Some(ARM.look.at)));
        assert_eq!(x86[X86.call], 0xe8);
        assert_eq!(patch::cible_rel32_x86(X86.call, &x86[X86.call..X86.call + 5]), Some(X86.look.at));
    }
}
