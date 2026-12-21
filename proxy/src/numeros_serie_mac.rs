//! `numeros_serie` sous macOS : le pendant de numeros_serie.rs (voir son en-tête), règle commune
//! (numeros_serie_regle.rs). Correctif à bit (`POL_BIT_NUMEROS_SERIE`, version.rs) pas encore essayé
//! avec un PC : posé seulement avec `macos_essai=on`, ou une fois son bit dans `MAC_SANS_ESSAI`
//! (`poser_essais`, macos.rs).
//!
//! Retrouvé dans GameCore_XP2 arm64 (Civ6 Aspyr 1.4.6), adresses relatives à l'image : les quinze
//! prises de place, comme sous Windows, finissent par
//!
//! ```text
//! ldr w8, [x19, #0x28]        ; le compteur du conteneur
//! add w8, w8, #0x10, lsl #12  ; une série de plus
//! str w8, [x19, #0x28]
//! orr w0, w8, w21             ; le numéro rendu : la série et la place
//! ldp x29, x30, [sp, #0x20]   ; épilogue, jusqu'au ret
//! ```
//!
//! (`w9`, et la place dans `w8`, en `0x825b80`). Aucune autre suite de ce genre, et aucun saut du jeu
//! vers la deuxième ou la troisième instruction. Les trois premières deviennent `bl` vers une page
//! proche (puis le relais de ce registre) et deux `nop` : le relais passe le conteneur à `numero`, rend
//! le compteur dans `w8` ou `w9` et garde `x0`-`x17` ; le `orr` reste. `x30`, que le `bl` écrase, est
//! relu par l'épilogue.
//!
//! Le tour est lu comme sous Windows, dans le jeu : la globale `0x1390218` (`__DATA,__common`), lue par
//! celle des deux fonctions Lua `GetCurrentGameTurn` qui lit le jeu (`0x78df04`), champ `+0xc8`
//! (Windows `+0xc0`). L'autre (`0xe5f08`) lit la copie, `+0x34` de l'objet que rend `0x83748`.
//!
//! Pas encore porté en x86_64 (Rosetta, Mac Intel) : le bit n'y est pas (version.rs).

// En x86_64, seuls les tests servent : `numero` n'a pas de relais.
#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use super::journal::log;
use super::numeros_serie_regle as regle;
use super::{absent_reactivation, patch, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Les quatorze prises qui comptent dans `w8` (arm64).
const SITES_W8: [usize; 14] = [
    0x7778, 0x335cf4, 0x3da964, 0x745974, 0x81ea58, 0x8530a8, 0x8b4b90, 0x95c968, 0x984018, 0x98ab90, 0xa6523c, 0xa9d154, 0xa9d390,
    0xb43164,
];
/// La prise qui compte dans `w9`.
const SITE_W9: usize = 0x825b80;

const SUITE_W8: [u32; 5] = [
    0xb940_2a68, // ldr w8, [x19, #0x28]
    0x1140_4108, // add w8, w8, #0x10, lsl #12
    0xb900_2a68, // str w8, [x19, #0x28]
    0x2a15_0100, // orr w0, w8, w21
    0xa942_7bfd, // ldp x29, x30, [sp, #0x20]
];
const SUITE_W9: [u32; 5] = [
    0xb940_2a69, // ldr w9, [x19, #0x28]
    0x1140_4129, // add w9, w9, #0x10, lsl #12
    0xb900_2a69, // str w9, [x19, #0x28]
    0x2a08_0120, // orr w0, w9, w8
    0xa941_7bfd, // ldp x29, x30, [sp, #0x10]
];
/// Les instructions remplacées : `ldr`, `add`, `str`.
const REMPLACEES: usize = 3 * 4;

/// `GetCurrentGameTurn` qui lit le jeu.
const LECTURE: usize = 0x78df04;
const LECTURE_MOTS: [u32; 5] = [
    0xf000_6008, // adrp x8, #0x1390000
    0x9108_6108, // add x8, x8, #0x218
    0xf940_0108, // ldr x8, [x8] : le jeu
    0xf940_2409, // ldr x9, [x0, #0x48]
    0xbd40_c900, // ldr s0, [x8, #0xc8] : le tour
];
/// La globale du jeu, et la place du tour dans le jeu.
const JEU: usize = 0x1390218;
const CHAMP_TOUR: usize = 0xc8;

/// Adresse de la globale du jeu, une fois les prises détournées.
static GLOBALE: AtomicUsize = AtomicUsize::new(0);

/// Le tour du jeu ; rien tant que le jeu n'existe pas.
unsafe fn tour() -> Option<i32> {
    let g = GLOBALE.load(Ordering::Relaxed);
    if g == 0 {
        return None;
    }
    let jeu = std::ptr::read_unaligned(g as *const usize);
    if jeu == 0 {
        return None;
    }
    Some(std::ptr::read_unaligned((jeu + CHAMP_TOUR) as *const i32))
}

/// À la place du `ldr`, de l'`add` et du `str` : le compteur du conteneur après cette prise
/// (numeros_serie_regle.rs).
unsafe extern "C" fn numero(conteneur: usize) -> u32 {
    let t = if pol::bit(super::version::POL_BIT_NUMEROS_SERIE) && absent_reactivation::partie_reseau() { tour() } else { None };
    regle::numero(conteneur, t, log)
}

/// Relais d'un registre : atteint par le `bl` d'une prise (via la page proche, qui ne touche que
/// `x16`), il rend le compteur dans ce registre et revient par `ret` aux deux `nop`.
macro_rules! relais {
    ($nom:ident, $reg:literal) => {
        #[cfg(target_arch = "aarch64")]
        #[unsafe(naked)]
        unsafe extern "C" fn $nom() {
            core::arch::naked_asm!(
                "sub sp, sp, #0xb0",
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
                "bl {numero}",
                "str w0, [sp, #0xa0]",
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
                concat!("ldr ", $reg, ", [sp, #0xa0]"),
                "add sp, sp, #0xb0",
                "ret",
                numero = sym numero,
            );
        }
    };
}
relais!(relais_w8, "w8");
relais!(relais_w9, "w9");

/// Les douze octets écrits en `site` : `bl page`, puis deux `nop`.
fn remplacement(site: usize, page: usize) -> Option<[u8; REMPLACEES]> {
    let bl = u32::from_le_bytes(patch::branche(site, page)?) | 0x8000_0000;
    let mut o = [0u8; REMPLACEES];
    for (k, m) in [bl, 0xd503_201f, 0xd503_201f].into_iter().enumerate() {
        o[4 * k..4 * k + 4].copy_from_slice(&m.to_le_bytes());
    }
    Some(o)
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(base: usize) -> Result<String, String> {
    let mots = |a: usize, n: usize| std::slice::from_raw_parts((base + a) as *const u32, n);
    if mots(LECTURE, LECTURE_MOTS.len()) != LECTURE_MOTS {
        return Err(format!("version inattendue (lecture du tour en {LECTURE:#x}), aucun détour"));
    }
    let suites = SITES_W8.iter().map(|&s| (s, &SUITE_W8)).chain([(SITE_W9, &SUITE_W9)]);
    if let Some((s, _)) = suites.clone().find(|&(s, suite)| mots(s, suite.len()) != suite) {
        return Err(format!("version inattendue (prise de place en {s:#x}), aucun détour"));
    }
    let mut sauts = patch::jump(relais_w8 as *const () as usize);
    let page_w9 = sauts.len();
    sauts.extend(patch::jump(relais_w9 as *const () as usize));
    let page = patch::executable_near(&sauts, base + (SITES_W8[0] + SITES_W8[SITES_W8.len() - 1]) / 2, 120 << 20)?;
    let octets = suites
        .map(|(s, suite)| remplacement(base + s, if std::ptr::eq(suite, &SUITE_W9) { page + page_w9 } else { page }).map(|o| (s, o)))
        .collect::<Option<Vec<_>>>()
        .ok_or("relais hors de portée, aucun détour")?;
    GLOBALE.store(base + JEU, Ordering::Relaxed);
    // Une écriture qui échoue en laisse d'autres posées : le bit est alors refusé, et sans lui
    // `numero` fait comme le jeu d'origine.
    let mut methode = "";
    for (s, o) in &octets {
        methode = patch::write_code(base + s, o).map_err(|e| format!("écriture en {s:#x} : {e}"))?;
    }
    Ok(format!(
        "{} prises de place détournées, série au moins à la base du tour ({} par tour ; tour lu en {JEU:#x}, champ +{CHAMP_TOUR:#x}) (POL, en réseau) ({methode})",
        octets.len(),
        regle::PAR_TOUR
    ))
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
        let o = remplacement(0x10_0000, 0x10_1000).unwrap();
        let m = |k: usize| u32::from_le_bytes(o[4 * k..4 * k + 4].try_into().unwrap());
        assert_eq!((m(0), m(1), m(2)), (0x9400_0400, 0xd503_201f, 0xd503_201f));
        assert!(remplacement(0x10_0000, 0x10_0000 + (200 << 20)).is_none(), "hors de portée");
    }

    /// Les quinze prises, ni plus ni moins (`ldr wN, [xM, #0x28]` puis `add wN, wN, #0x10, lsl #12`,
    /// quels que soient les registres), aucun saut vers leur intérieur, et la lecture du tour.
    #[test]
    fn prises_et_tour_du_jeu_arm64() {
        let Some(b) = gamecore() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        let mot = |a: usize| u32::from_le_bytes(t[a..a + 4].try_into().unwrap());
        const TEXTE: (usize, usize) = (0xcb8, 0xfc93a8);
        let ajout = |m: u32| m & 0xffff_fc00 == 0x1140_4000 && (m >> 5) & 31 == m & 31;
        let lecture = |m: u32, r: u32| m & 0xffff_fc00 == 0xb940_2800 && m & 31 == r;
        let mut trouvees: Vec<usize> =
            (TEXTE.0 / 4 + 1..TEXTE.1 / 4).map(|i| 4 * i).filter(|&a| ajout(mot(a)) && lecture(mot(a - 4), mot(a) & 31)).map(|a| a - 4).collect();
        trouvees.sort();
        let mut attendues: Vec<usize> = SITES_W8.iter().copied().chain([SITE_W9]).collect();
        attendues.sort();
        assert_eq!(trouvees, attendues);
        for &s in &SITES_W8 {
            assert!((0..5).all(|k| mot(s + 4 * k) == SUITE_W8[k]), "{s:#x}");
        }
        assert!((0..5).all(|k| mot(SITE_W9 + 4 * k) == SUITE_W9[k]));
        for a in (TEXTE.0 / 4..TEXTE.1 / 4).map(|i| 4 * i) {
            let m = mot(a);
            let c = patch::cible_branche(a, m).or_else(|| {
                let rel19 = (((m >> 5) & 0x7_ffff) << 13) as i32 >> 13;
                (m & 0xff00_0010 == 0x5400_0000 || m & 0x7e00_0000 == 0x3400_0000).then(|| (a as i64 + rel19 as i64 * 4) as usize)
            });
            if let Some(c) = c {
                assert!(!attendues.iter().any(|&s| s < c && c < s + REMPLACEES), "saut de {a:#x} vers {c:#x}");
            }
        }
        // La lecture du tour : adrp + add donnent la globale, le ldr le champ.
        assert!((0..5).all(|k| mot(LECTURE + 4 * k) == LECTURE_MOTS[k]));
        let adrp = mot(LECTURE);
        let imm = ((((adrp >> 5) & 0x7_ffff) << 2 | (adrp >> 29) & 3) << 11) as i32 >> 11;
        let page = (LECTURE & !0xfff) as i64 + ((imm as i64) << 12);
        assert_eq!(page as usize + ((mot(LECTURE + 4) >> 10) & 0xfff) as usize, JEU);
        assert_eq!(((mot(LECTURE + 16) >> 10) & 0xfff) as usize * 4, CHAMP_TOUR);
    }
}
