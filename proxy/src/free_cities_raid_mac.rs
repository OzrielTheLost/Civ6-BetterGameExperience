//! The raid of the free cities, macOS: see free_cities_raid_rules.rs. Windows: free_cities_raid.rs.
//!
//! GameCore_XP2 of Civ6 Aspyr 1.4.6 (arm64 / x86_64): `0x5611e8` / `0x55a060` begins the raid with a call
//! at `0x56129c` / `0x55a106`. For barbarians the game tries twice: `0x1bb44` to `0x1bb98` / `0x1ccc2` to `0x1cd1a`.

use super::version::POL_BIT_FREE_CITIES_RAID;
use super::{patch, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "free_cities_raid_rules.rs"]
mod rules;

struct Function {
    at: usize,
    size: usize,
    /// FNV-1a 64 of these bytes.
    hash: u64,
}
struct Places {
    raid: Function,
    start: Function,
    targets: Function,
    wait: Function,
    call: usize,
    /// The game's pointer to the object with the jobs.
    jobs: usize,
}
#[allow(dead_code)]
const ARM: Places = Places {
    raid: Function { at: 0x56_11e8, size: 0x12c, hash: 0x00fe_616d_f1e7_8978 },
    start: Function { at: 0x85_2b84, size: 0x398, hash: 0xe2fe_75bd_7598_81ad },
    targets: Function { at: 0x85_4124, size: 0x100, hash: 0xfe89_b963_8030_757a },
    wait: Function { at: 0x6f_21ec, size: 0x20, hash: 0xdac3_a9c4_a87d_7c89 },
    call: 0x56_129c,
    jobs: 0x139_0218,
};
#[allow(dead_code)]
const X86: Places = Places {
    raid: Function { at: 0x55_a060, size: 0x130, hash: 0x862c_e925_ee45_9fcb },
    start: Function { at: 0x83_1a60, size: 0x200, hash: 0x41aa_0ad5_0822_bc74 },
    targets: Function { at: 0x83_3120, size: 0x100, hash: 0x1604_8046_846e_7f65 },
    wait: Function { at: 0x6f_c870, size: 0x20, hash: 0x7d14_0457_289c_bffc },
    call: 0x55_a106,
    jobs: 0x13d_c0b0,
};
const PLACES: Places = if cfg!(target_arch = "x86_64") { X86 } else { ARM };
const OFFSETS: rules::Offsets = rules::Offsets { busy: 0x128, jobs: 0x258 };

static BASE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn start(operations: usize, kind: i32, place: *const i32, event: u32) -> usize {
    let base = BASE.load(Ordering::Acquire);
    let game: rules::Start = std::mem::transmute(base + PLACES.start.at);
    if !pol::bit(POL_BIT_FREE_CITIES_RAID) {
        return game(operations, kind, place, event);
    }
    let (targets, wait) = (std::mem::transmute::<usize, rules::Call>(base + PLACES.targets.at), std::mem::transmute::<usize, rules::Call>(base + PLACES.wait.at));
    rules::start(&OFFSETS, game, targets, wait, base + PLACES.jobs, operations, kind, place, event)
}

pub unsafe fn install(base: usize) -> Result<String, String> {
    for f in [&PLACES.raid, &PLACES.start, &PLACES.targets, &PLACES.wait] {
        if fnv(std::slice::from_raw_parts((base + f.at) as *const u8, f.size)) != f.hash {
            return Err(format!("unexpected GameCore ({:#x}), not installed", f.at));
        }
    }
    BASE.store(base, Ordering::Release);
    let (at, code) = (base + PLACES.call, patch::jump(start as *const () as usize));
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
            for f in [&p.raid, &p.start, &p.targets, &p.wait] {
                assert_eq!(fnv(&slice[f.at..f.at + f.size]), f.hash, "{:#x}", f.at);
            }
        }
        // The raid, and the barbarians' two tries with the list made in between.
        for (at, to) in [(ARM.call, ARM.start.at), (0x1_bb44, ARM.start.at), (0x1_bb68, ARM.targets.at), (0x1_bb7c, ARM.wait.at), (0x1_bb98, ARM.start.at)] {
            let call = u32::from_le_bytes(arm[at..at + 4].try_into().unwrap());
            assert_eq!((call >> 26, patch::cible_branche(at, call)), (0b100101, Some(to)), "{at:#x}");
        }
        for (at, to) in [(X86.call, X86.start.at), (0x1_ccc2, X86.start.at), (0x1_cce5, X86.targets.at), (0x1_ccfb, X86.wait.at), (0x1_cd1a, X86.start.at)] {
            assert_eq!((x86[at], patch::cible_rel32_x86(at, &x86[at..at + 5])), (0xe8, Some(to)), "{at:#x}");
        }
    }
}
