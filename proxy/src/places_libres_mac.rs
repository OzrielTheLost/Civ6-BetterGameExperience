//! `places_libres` sous macOS : le pendant de places_libres.rs (voir son en-tête), règle commune
//! (places_libres_regle.rs). Correctif à bit (`POL_BIT_PLACES_LIBRES`, version.rs) pas encore essayé
//! avec un PC : posé seulement avec `macos_essai=on`, ou une fois son bit dans `MAC_SANS_ESSAI`
//! (`poser_essais`, macos.rs).
//!
//! Retrouvé dans GameCore_XP2 arm64 (Civ6 Aspyr 1.4.6), adresses relatives à l'image : neuf fonctions
//! de libération (Windows en a huit : `0x8b5ea0` et `0xa654b8` sont identiques, et l'éditeur de liens
//! de Windows a dû les fusionner) finissent par les mêmes douze instructions, conteneur `x19`, numéro
//! `w20`, place `x22 + x21 * 0x18`, puis l'épilogue :
//!
//! ```text
//! ldr w8, [x19, #0x2c]      ; la tête
//! mov w9, #0x18
//! madd x9, x21, x9, x22     ; la place
//! str w8, [x9, #8]          ; sa suivante : l'ancienne tête
//! str w20, [x19, #0x2c]     ; elle devient la tête
//! ldr w8, [x19, #0x30]
//! cmn w8, #1
//! b.ne +8
//! str w20, [x19, #0x30]     ; et la queue, si la liste était vide
//! ldr w8, [x19, #0x20]
//! sub w8, w8, #1
//! str w8, [x19, #0x20]      ; un objet de moins
//! ldp x29, x30, [sp, #0x30] ; épilogue, jusqu'au ret
//! ```
//!
//! Aucune autre suite de ce genre dans `__text`, même avec d'autres registres. Seul le `b.ne` de la
//! suite saute dedans ; ni `x8`, ni `x9`, ni les drapeaux ne servent après. Chaque suite commence
//! désormais par `bl` vers une page proche (puis `relais`) et `b` vers l'épilogue : `x30`, que le
//! `bl` écrase, est relu par l'épilogue. Le relais garde `x0`-`x17` (`x0` : la valeur rendue par la
//! fonction) et passe le conteneur, la place et le numéro à `rendre`.
//!
//! Pas encore porté en x86_64 (Rosetta, Mac Intel) : le bit n'y est pas (version.rs).

// En x86_64, seuls les tests servent : `rendre` n'a pas de relais.
#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use super::journal::log;
use super::places_libres_regle as regle;
use super::{absent_reactivation, patch, pol};

/// Début des douze instructions dans chaque fonction de libération (arm64).
const SITES: [usize; 9] = [0x335e5c, 0x3da624, 0x81eb54, 0x825c8c, 0x8531a4, 0x8b5f84, 0x95ce58, 0x98438c, 0xa6559c];

/// Les douze instructions et l'épilogue, les mêmes à chaque site (le `b.ne` est relatif).
const SUITE: [u32; 17] = [
    0xb940_2e68, // ldr w8, [x19, #0x2c]
    0x5280_0309, // mov w9, #0x18
    0x9b09_5aa9, // madd x9, x21, x9, x22
    0xb900_0928, // str w8, [x9, #8]
    0xb900_2e74, // str w20, [x19, #0x2c]
    0xb940_3268, // ldr w8, [x19, #0x30]
    0x3100_051f, // cmn w8, #1
    0x5400_0041, // b.ne +8
    0xb900_3274, // str w20, [x19, #0x30]
    0xb940_2268, // ldr w8, [x19, #0x20]
    0x5100_0508, // sub w8, w8, #1
    0xb900_2268, // str w8, [x19, #0x20]
    0xa943_7bfd, // ldp x29, x30, [sp, #0x30]
    0xa942_4ff4, // ldp x20, x19, [sp, #0x20]
    0xa941_57f6, // ldp x22, x21, [sp, #0x10]
    0xa8c4_5ff8, // ldp x24, x23, [sp], #0x40
    0xd65f_03c0, // ret
];
/// Les douze instructions remplacées, avant l'épilogue.
const REMPLACEES: usize = 12 * 4;

/// La place `p`, de numéro `numero`, redevient libre (places_libres_regle.rs).
unsafe extern "C" fn rendre(conteneur: usize, p: usize, numero: u32) {
    let trie = pol::bit(super::version::POL_BIT_PLACES_LIBRES) && absent_reactivation::partie_reseau();
    regle::rendre(conteneur, p, numero, trie, log);
}

/// Atteint par le `bl` d'un site (via la page proche, qui ne touche que `x16`) : retour par `ret` à
/// l'instruction suivante, le `b` vers l'épilogue.
#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
unsafe extern "C" fn relais() {
    core::arch::naked_asm!(
        "sub sp, sp, #0xa0",
        "stp x0, x1, [sp, #0x00]",
        "stp x2, x3, [sp, #0x10]",
        "stp x4, x5, [sp, #0x20]",
        "stp x6, x7, [sp, #0x30]",
        "stp x8, x9, [sp, #0x40]",
        "stp x10, x11, [sp, #0x50]",
        "stp x12, x13, [sp, #0x60]",
        "stp x14, x15, [sp, #0x70]",
        "stp x16, x17, [sp, #0x80]",
        "stp x29, x30, [sp, #0x90]",
        "add x29, sp, #0x90",
        "mov x0, x19",
        "mov w1, #0x18",
        "madd x1, x21, x1, x22",
        "mov w2, w20",
        "bl {rendre}",
        "ldp x0, x1, [sp, #0x00]",
        "ldp x2, x3, [sp, #0x10]",
        "ldp x4, x5, [sp, #0x20]",
        "ldp x6, x7, [sp, #0x30]",
        "ldp x8, x9, [sp, #0x40]",
        "ldp x10, x11, [sp, #0x50]",
        "ldp x12, x13, [sp, #0x60]",
        "ldp x14, x15, [sp, #0x70]",
        "ldp x16, x17, [sp, #0x80]",
        "ldp x29, x30, [sp, #0x90]",
        "add sp, sp, #0xa0",
        "ret",
        rendre = sym rendre,
    );
}

/// `bl` arm64 de `depuis` vers `vers`, s'il est à portée (±128 Mo).
fn appel(depuis: usize, vers: usize) -> Option<[u8; 4]> {
    patch::branche(depuis, vers).map(|b| (u32::from_le_bytes(b) | 0x8000_0000).to_le_bytes())
}

/// Les huit octets écrits en `site` : `bl page`, puis `b` vers l'épilogue.
fn remplacement(site: usize, page: usize) -> Option<[u8; 8]> {
    let (bl, b) = (appel(site, page)?, patch::branche(site + 4, site + REMPLACEES)?);
    let mut o = [0u8; 8];
    o[..4].copy_from_slice(&bl);
    o[4..].copy_from_slice(&b);
    Some(o)
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(base: usize) -> Result<String, String> {
    for &s in &SITES {
        if std::slice::from_raw_parts((base + s) as *const u32, SUITE.len()) != SUITE {
            return Err(format!("version inattendue (fin de libération en {s:#x}), aucun détour"));
        }
    }
    let milieu = base + (SITES[0] + SITES[SITES.len() - 1]) / 2;
    let page = patch::executable_near(&patch::jump(relais as *const () as usize), milieu, 120 << 20)?;
    let octets = SITES.iter().map(|&s| remplacement(base + s, page)).collect::<Option<Vec<[u8; 8]>>>().ok_or("relais hors de portée, aucun détour")?;
    // Une écriture qui échoue en laisse d'autres posées : le bit est alors refusé, et sans lui
    // `rendre` fait comme le jeu d'origine.
    let mut methode = "";
    for (&s, o) in SITES.iter().zip(&octets) {
        methode = patch::write_code(base + s, o).map_err(|e| format!("écriture en {s:#x} : {e}"))?;
    }
    Ok(format!("{} fins de libération détournées, place rendue à son rang (POL, en réseau) ({methode})", SITES.len()))
}

#[cfg(target_arch = "x86_64")]
pub unsafe fn installer(_base: usize) -> Result<String, String> {
    Err("pas encore porté en x86_64".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gamecore() -> Option<Vec<u8>> {
        let home = std::env::var_os("HOME")?;
        let p = std::path::Path::new(&home)
            .join("Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS/GameCore_XP2.dll");
        std::fs::read(p).ok()
    }

    #[test]
    fn octets_ecrits() {
        // bl +0x1000, puis b +0x2c (de site + 4 à site + 0x30).
        let o = remplacement(0x10_0000, 0x10_1000).unwrap();
        assert_eq!(u32::from_le_bytes(o[..4].try_into().unwrap()), 0x9400_0400);
        assert_eq!(u32::from_le_bytes(o[4..].try_into().unwrap()), 0x1400_000b);
        assert_eq!(patch::cible_branche(0x10_0004, 0x1400_000b), Some(0x10_0000 + REMPLACEES));
        assert!(remplacement(0x10_0000, 0x10_0000 + (200 << 20)).is_none(), "hors de portée");
    }

    /// Les neuf suites, ni plus ni moins dans `__text`, et aucun saut du jeu vers leur intérieur sauf
    /// leur propre `b.ne`.
    #[test]
    fn suites_du_jeu_arm64() {
        let Some(b) = gamecore() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        let mot = |a: usize| u32::from_le_bytes(t[a..a + 4].try_into().unwrap());
        const TEXTE: (usize, usize) = (0xcb8, 0xfc93a8);
        let trouvees: Vec<usize> =
            (TEXTE.0 / 4..TEXTE.1 / 4).map(|i| 4 * i).filter(|&a| (0..12).all(|k| mot(a + 4 * k) == SUITE[k])).collect();
        assert_eq!(trouvees, SITES);
        for &s in &SITES {
            assert!((0..SUITE.len()).all(|k| mot(s + 4 * k) == SUITE[k]), "épilogue en {s:#x}");
        }
        // Cibles des b, bl, b.cond, cbz/cbnz et tbz/tbnz.
        let cible = |a: usize, m: u32| -> Option<usize> {
            let rel = |bits: u32, largeur: u32| ((bits << (32 - largeur)) as i32 >> (32 - largeur)) as i64 * 4;
            if let Some(c) = patch::cible_branche(a, m) {
                Some(c)
            } else if m & 0xff00_0010 == 0x5400_0000 || m & 0x7e00_0000 == 0x3400_0000 {
                Some((a as i64 + rel((m >> 5) & 0x7_ffff, 19)) as usize)
            } else if m & 0x7e00_0000 == 0x3600_0000 {
                Some((a as i64 + rel((m >> 5) & 0x3fff, 14)) as usize)
            } else {
                None
            }
        };
        for a in (TEXTE.0 / 4..TEXTE.1 / 4).map(|i| 4 * i) {
            let Some(c) = cible(a, mot(a)) else { continue };
            for &s in &SITES {
                assert!(!(s < c && c < s + REMPLACEES) || (a, c) == (s + 0x1c, s + 0x24), "saut de {a:#x} vers {c:#x}");
            }
        }
    }
}
