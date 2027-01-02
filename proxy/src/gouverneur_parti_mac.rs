//! Un gouverneur qui change de ville reste un gouverneur, macOS : voir gouverneur_parti_regle.rs.
//! Windows : gouverneur_parti.rs.
//!
//! GameCore_XP2 de Civ6 Aspyr 1.4.6 (arm64 / x86_64) : la fonction `0xda1c90` / `0xdb7310` traite le
//! départ d'un gouverneur. Elle retire ses modificateurs (`0xc6b930` / `0xc856f0`), puis annonce en
//! `0xda1e9c` / `0xdb751b` à tous les abonnés de l'objet (`0xc6c17c` / `0xc85f30`) qu'il n'existe plus.

use super::journal::log;
use super::version::POL_BIT_GOUVERNEUR_PARTI;
use super::{patch, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "gouverneur_parti_regle.rs"]
mod regle;

struct Adresses {
    fonction: usize,
    taille: usize,
    /// FNV-1a 64 de ces octets.
    empreinte: u64,
    appel: usize,
    annoncer: usize,
}
#[allow(dead_code)]
const ARM: Adresses = Adresses { fonction: 0xda_1c90, taille: 0x2ac, empreinte: 0xd218_8288_174a_b7ed, appel: 0xda_1e9c, annoncer: 0xc6_c17c };
#[allow(dead_code)]
const X86: Adresses = Adresses { fonction: 0xdb_7310, taille: 0x2a0, empreinte: 0x275b_e539_3396_fb44, appel: 0xdb_751b, annoncer: 0xc8_5f30 };
const ADRESSES: Adresses = if cfg!(target_arch = "x86_64") { X86 } else { ARM };

static ANNONCER: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C-unwind" fn annoncer(abonnes: usize, objet: usize) {
    let (oui, texte) = regle::annoncer(pol::bit(POL_BIT_GOUVERNEUR_PARTI));
    if let Some(t) = texte {
        log(&t);
    }
    if oui {
        let jeu: unsafe extern "C-unwind" fn(usize, usize) = std::mem::transmute(ANNONCER.load(Ordering::Acquire));
        jeu(abonnes, objet);
    }
}

pub unsafe fn install(base: usize) -> Result<String, String> {
    let a = &ADRESSES;
    if fnv(std::slice::from_raw_parts((base + a.fonction) as *const u8, a.taille)) != a.empreinte {
        return Err(format!("unexpected GameCore ({:#x}), not installed", a.fonction));
    }
    ANNONCER.store(base + a.annoncer, Ordering::Release);
    let appel = base + a.appel;
    let code = patch::jump(annoncer as *const () as usize);
    let how = if cfg!(target_arch = "x86_64") {
        let page = patch::executable_near(&code, appel, 1 << 30)?;
        patch::write_code(appel, &patch::rel32_x86(0xe8, appel, page).ok_or("out of reach, not installed")?)?
    } else {
        let page = patch::executable_near(&code, appel, 120 << 20)?;
        let mut branche = patch::branche(appel, page).ok_or("out of reach, not installed")?;
        branche[3] |= 0x80; // b -> bl
        patch::write_code(appel, &branche)?
    };
    Ok(how.to_string())
}

fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325, |h, &o| (h ^ o as u64).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_dans_les_deux_tranches() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let p = std::path::Path::new(&home).join("Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS/GameCore_XP2.dll");
        let Ok(b) = std::fs::read(p) else { return };
        let arm = super::super::macho::tranche_arm64(&b).expect("arm64");
        let x86 = super::super::spectateurs::tranche_x86_64(&b).expect("x86_64");
        for (tranche, a) in [(arm, &ARM), (x86, &X86)] {
            assert_eq!(fnv(&tranche[a.fonction..a.fonction + a.taille]), a.empreinte, "{:#x}", a.fonction);
            assert!((a.fonction..a.fonction + a.taille).contains(&a.appel));
        }
        let appel = u32::from_le_bytes(arm[ARM.appel..ARM.appel + 4].try_into().unwrap());
        assert_eq!((appel >> 26, patch::cible_branche(ARM.appel, appel)), (0b100101, Some(ARM.annoncer)));
        assert_eq!(x86[X86.appel], 0xe8);
        assert_eq!(patch::cible_rel32_x86(X86.appel, &x86[X86.appel..X86.appel + 5]), Some(X86.annoncer));
    }
}
