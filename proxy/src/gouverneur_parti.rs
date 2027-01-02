//! Un gouverneur qui change de ville reste un gouverneur, Windows : voir gouverneur_parti_regle.rs.
//! macOS : gouverneur_parti_mac.rs.
//!
//! 1.0.12.74 : la fonction `180966d30` traite le départ d'un gouverneur (« Governor Removed From
//! City »). Elle retire ses modificateurs (`18094b140`), puis annonce en `180966f9d` à tous les abonnés
//! de l'objet (`18094d0f0`) qu'il n'existe plus.

use crate::version::POL_BIT_GOUVERNEUR_PARTI;
use crate::{detours, log, patch, pe, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "gouverneur_parti_regle.rs"]
mod regle;

/// Le journal de la fonction : une autre, pour un autre objet, a le même code.
const TEXTE: &[u8] = b"Governor Removed From City - Detaching modifiers from <";
/// `if (objet) { retirer(effets, &objet); annoncer(objet->parti(), &objet); }`, et la libération de
/// l'objet.
const ANNONCE: &str = "48 83 7C 24 30 00 74 28 48 8D 54 24 30 48 8B CE E8 ?? ?? ?? ?? \
     48 8B 4C 24 30 48 8B 01 FF 90 C0 00 00 00 48 8B C8 48 8D 54 24 30 E8 ?? ?? ?? ?? 48 8B 5C 24 38 48 85 DB";
const APPEL: u32 = 43;

static ANNONCER: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system-unwind" fn annoncer(abonnes: usize, objet: usize) {
    let (oui, texte) = regle::annoncer(pol::bit(POL_BIT_GOUVERNEUR_PARTI));
    if let Some(t) = texte {
        log(&t);
    }
    if oui {
        let jeu: unsafe extern "system-unwind" fn(usize, usize) = std::mem::transmute(ANNONCER.load(Ordering::Acquire));
        jeu(abonnes, objet);
    }
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    detours::report("governor", install(base));
}

/// L'appel qui annonce, et ce qu'il appelle.
fn trouver(image: &pe::Image) -> Result<(u32, u32), String> {
    let fonction = image.function_of_string(TEXTE)?;
    let text = image.section(".text").ok_or("no .text")?;
    let sites: Vec<u32> = pe::find_pattern(image.data(&text), &pe::pattern(ANNONCE))
        .into_iter()
        .map(|i| text.rva + i as u32)
        .filter(|&s| image.function_start(s) == Some(fonction))
        .collect();
    let [site] = sites[..] else {
        return Err(format!("departure of a governor: found {} time(s) instead of once", sites.len()));
    };
    Ok((site + APPEL, image.rel32_target(site + APPEL).ok_or("call unreadable")?))
}

unsafe fn install(base: usize) -> Result<(), String> {
    let image = pe::Image::mapped(base).ok_or("GameCore unreadable")?;
    let (appel, jeu) = trouver(&image)?;
    ANNONCER.store(base + jeu as usize, Ordering::Release);
    let page = patch::alloc_near(base).ok_or("no memory near GameCore")?;
    // jmp [rip] ; adresse
    let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
    code.extend((annoncer as *const () as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
    let site = base + appel as usize;
    let mut octets = vec![0xE8];
    octets.extend(patch::rel32(site, page).ok_or("stub out of reach")?.to_le_bytes());
    detours::replace(site, &octets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_dans_le_gamecore_installe() {
        let Ok(octets) = std::fs::read(patch::test_gamecore()) else {
            eprintln!("GameCore absent, test sauté");
            return;
        };
        let image = pe::Image::file(&octets).unwrap();
        // 1.0.12.74, 1.0.12.58, 1.0.12.54 (Epic).
        let connus = [(0x96_6f9d, 0x94_d0f0), (0x96_6f5d, 0x94_d0b0), (0x96_605d, 0x13_1320)];
        let site = trouver(&image).unwrap();
        assert!(connus.contains(&site), "{site:x?}");
    }
}
