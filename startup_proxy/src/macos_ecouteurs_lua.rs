//! L'ordre des écouteurs `LuaEvents` sous macOS : le pendant d'ecouteurs_lua.rs (voir son en-tête
//! pour le défaut et le correctif), avec la même règle (ecouteurs_lua_regle.rs). Correctif POL à bit
//! (`POL_BIT_ECOUTEURS_LUA`), posé seulement avec `macos_essai=on`, ou une fois son bit dans
//! `MAC_SANS_ESSAI` (`poser_essais`, macos.rs), et appliqué seulement avec son bit, en partie réseau
//! (`BgdPartieReseau`).
//!
//! Relevé dans Civ6_Exe_Child arm64 (Civ6 Aspyr 1.4.6), adresses de l'exe (base `0x100000000`), avec
//! leurs pendants dans l'exe Windows DX11 1.0.12.74 (base `0x140000000`). HavokScript y est lié à
//! l'exe, sans table d'imports :
//! - la création d'une liste `0x10090fe40` (`140977660`), inscrite sous le nom
//!   `LuaOnlyEvent::lCreate` (`0x100912630`). Son appel de `hks_obj_objlen` (`0x10094f100`, le
//!   symbole exporté `__Z14hks_obj_objlenP9lua_StatePK9HksObject`) sur la table partagée, sa première
//!   valeur liée : `0x10090fe64` (`140977683`) ;
//! - l'appel de l'événement `0x1009103fc` (`140977850`), la méthode `Call` que la création pose sur
//!   chaque liste, avec la table partagée pour première valeur liée (`lua_upvalueindex(1)`). Il
//!   parcourt cette table avec `next` (`0x1009718f4`, sans symbole) en deux appels : le premier, sur
//!   la clé nil, avant la boucle (`0x100910440`), puis un par pas (`0x1009104a4`). Windows n'en a qu'un
//!   (`1409778ac`). `next` a 31 appelants ; ces deux-là sont les seuls de l'appel de l'événement.
//!
//! Chacun de ces trois `bl` devient un `bl` vers un saut absolu (par `x16`, libre à un appel) au
//! relais : `taille` pour la création, `suivant` pour les deux du parcours. Les quatre fonctions sont
//! vérifiées entières (empreinte FNV-1a) avant toute écriture, et tout est posé au démarrage, avant
//! que le jeu n'exécute ce code. Sans le bit, ou hors réseau, les relais appellent l'original avec
//! les mêmes arguments. En x86_64 (Mac Intel, Rosetta) : pas porté.
//!
//! Journal : `ordre des écouteurs Lua : …`.

#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use super::ecouteurs_lua_regle::{self as regle, Objet, Pas};
use super::journal::log;
use super::{absent, patch, pol, version};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Une fonction de l'exe : adresse, taille, empreinte FNV-1a de ses octets.
struct Fonction {
    nom: &'static str,
    adresse: usize,
    taille: usize,
    empreinte: u64,
}

const CREATION: Fonction = Fonction { nom: "LuaOnlyEvent::lCreate", adresse: 0x1_0090_fe40, taille: 0x27c, empreinte: 0xfa91_468d_8c62_c3c1 };
const APPEL: Fonction = Fonction { nom: "Call", adresse: 0x1_0091_03fc, taille: 0x334, empreinte: 0x8773_0b64_46c5_75c6 };
const OBJLEN: Fonction = Fonction { nom: "hks_obj_objlen", adresse: 0x1_0094_f100, taille: 0xd8, empreinte: 0xba78_30dd_b606_a985 };
const NEXT: Fonction = Fonction { nom: "next", adresse: 0x1_0097_18f4, taille: 0x6c, empreinte: 0x992b_d058_aada_3ad3 };

/// Le `bl objlen` de la création, et les deux `bl next` du parcours.
const INSCRIPTION: usize = 0x1_0090_fe64;
const PARCOURS: [usize; 2] = [0x1_0091_0440, 0x1_0091_04a4];

static SLIDE: AtomicUsize = AtomicUsize::new(0);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 20;

/// `hks_obj_objlen(L, t)` : le compte rendu dans `w0`, que l'appelant lit seul.
type Taille = unsafe extern "C-unwind" fn(usize, *const Objet) -> u32;
/// `next(L, t, clé, valeur)`.
type Suivant = unsafe extern "C-unwind" fn(usize, *const Objet, *mut Objet, *mut Objet);

fn image(a: usize) -> usize {
    (a as isize + SLIDE.load(Ordering::Relaxed) as isize) as usize
}

fn log_limite(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("ordre des écouteurs Lua : {msg}"));
    }
}

fn actif() -> bool {
    pol::BgdPolBits() & version::POL_BIT_ECOUTEURS_LUA != 0 && absent::BgdPartieReseau() != 0
}

unsafe fn originales() -> (Taille, Suivant) {
    (std::mem::transmute::<usize, Taille>(image(OBJLEN.adresse)), std::mem::transmute::<usize, Suivant>(image(NEXT.adresse)))
}

/// Remplace `#t` quand la création range une nouvelle liste (`regle::taille`).
unsafe extern "C-unwind" fn taille(l: usize, t: *const Objet) -> u32 {
    let (objlen, next) = originales();
    let n = objlen(l, t);
    if !actif() {
        return n;
    }
    let (m, ecart) = regle::taille(n as usize, |k, v| next(l, t, k, v));
    if let Some(listes) = ecart {
        log_limite(&format!(
            "la nouvelle liste d'un contexte va à l'indice {}, après la dernière, et non dans un trou en {} ({listes} listes)",
            m + 1,
            n as usize + 1
        ));
    }
    m as u32
}

/// Remplace `next` dans le parcours des listes d'un événement (`regle::suivant`).
unsafe extern "C-unwind" fn suivant(l: usize, t: *const Objet, k: *mut Objet, v: *mut Objet) {
    let (_, next) = originales();
    if actif() {
        if let Pas::Fait { desordre } = regle::suivant(k, v, |a, b| next(l, t, a, b)) {
            if let Some(listes) = desordre {
                log_limite(&format!("les {listes} listes d'un événement appelées dans l'ordre de leur création, et non dans celui de la table"));
            }
            return;
        }
    }
    next(l, t, k, v)
}

fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Les quatre fonctions, entières, dans l'image chargée à `slide`.
unsafe fn verifier(slide: isize) -> Result<(), String> {
    for f in [&CREATION, &APPEL, &OBJLEN, &NEXT] {
        let a = (f.adresse as isize + slide) as usize;
        if fnv(std::slice::from_raw_parts(a as *const u8, f.taille)) != f.empreinte {
            return Err(format!("exe inattendu ({} en {:#x}), rien posé", f.nom, f.adresse));
        }
    }
    Ok(())
}

/// `bl` arm64 de `depuis` vers `vers`, s'il est à portée (±128 Mo).
fn appel(depuis: usize, vers: usize) -> Option<[u8; 4]> {
    patch::branche(depuis, vers).map(|b| (u32::from_le_bytes(b) | 0x8000_0000).to_le_bytes())
}

/// Place de chaque saut dans la page : vers `taille`, puis vers `suivant`.
const PLACE: usize = 0x10;

/// Appelé au démarrage par `poser_essais` (macos.rs), avant que le jeu n'exécute ce code.
#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(slide: isize) -> Result<String, String> {
    verifier(slide)?;
    SLIDE.store(slide as usize, Ordering::Relaxed);
    let mut page = patch::jump(taille as Taille as usize);
    page.resize(PLACE, 0);
    page.extend(patch::jump(suivant as Suivant as usize));
    let p = patch::executable_near(&page, image(INSCRIPTION), 120 << 20)?;
    let hors = || "page hors de portée, rien posé".to_string();
    // Le parcours d'abord : la création seule ne ferait que changer des indices.
    let mut ecritures = Vec::new();
    for site in PARCOURS {
        ecritures.push((site, appel(image(site), p + PLACE).ok_or_else(hors)?));
    }
    ecritures.push((INSCRIPTION, appel(image(INSCRIPTION), p).ok_or_else(hors)?));
    let mut methode = "";
    for (site, mot) in &ecritures {
        methode = patch::write_code(image(*site), mot).map_err(|e| format!("écriture en {site:#x} : {e}"))?;
    }
    Ok(format!(
        "listes appelées dans l'ordre de leur création, correctifs POL actifs en réseau (création {INSCRIPTION:#x}, parcours {:#x} et {:#x}) ({methode})",
        PARCOURS[0], PARCOURS[1]
    ))
}

#[cfg(target_arch = "x86_64")]
pub unsafe fn installer(_slide: isize) -> Result<String, String> {
    Err("pas encore porté en x86_64".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> Option<Vec<u8>> {
        let home = std::env::var_os("HOME")?;
        let p = std::path::Path::new(&home)
            .join("Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS/Civ6_Exe_Child");
        std::fs::read(p).ok()
    }

    fn mot(t: &[u8], a: usize) -> u32 {
        let o = a - 0x1_0000_0000;
        u32::from_le_bytes(t[o..o + 4].try_into().unwrap())
    }

    /// Les fonctions de l'exe 1.4.6, les trois appels redirigés, et `objlen` sous son symbole. Dans la
    /// tranche arm64, une adresse de `__TEXT` moins `0x100000000` est son décalage.
    #[test]
    fn sites_de_l_exe_arm64() {
        let Some(b) = exe() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        unsafe { verifier(t.as_ptr() as isize - 0x1_0000_0000) }.unwrap();
        assert_eq!(patch::cible_branche(INSCRIPTION, mot(t, INSCRIPTION)), Some(OBJLEN.adresse));
        for site in PARCOURS {
            assert_eq!(patch::cible_branche(site, mot(t, site)), Some(NEXT.adresse));
            assert_eq!(mot(t, site) >> 26, 0x25, "bl");
        }
        let nom = b"__Z14hks_obj_objlenP9lua_StatePK9HksObject\0";
        assert!(t.windows(nom.len()).any(|w| w == nom));
        // Le nom inscrit, et la création désignée juste avant lui (`adrp x1 ; add x1, #0xe40`).
        let o = t.windows(23).position(|w| w == b"\0LuaOnlyEvent::lCreate\0").unwrap() + 1;
        assert_eq!(o, 0x195_e259);
        assert_eq!((mot(t, 0x1_0091_2624), mot(t, 0x1_0091_2628)), (0xb0ff_ffe1, 0x9139_0021), "adrp x1, 0x10090f000 ; add x1, x1, #0xe40");
    }

    #[cfg(target_arch = "aarch64")]
    #[test]
    fn page() {
        assert_eq!(patch::jump(0).len(), PLACE);
        assert_eq!(appel(0x1000, 0x2000), Some(0x9400_0400u32.to_le_bytes()));
        assert_eq!(appel(0x1000, 0x1000 + (200 << 20)), None);
    }
}
