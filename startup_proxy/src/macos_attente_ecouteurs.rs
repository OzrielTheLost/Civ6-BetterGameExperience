//! L'attente des écouteurs sous macOS, côté exe : le pendant d'attente_ecouteurs.rs (voir son en-tête
//! pour le défaut et le correctif), avec la même règle (attente_ecouteurs_regle.rs). Le proxy de
//! GameCore (proxy/src/messages_retenus_mac.rs) retient ses messages d'après l'export
//! `BgdEvenementsEnAttente` de ce chargeur, et lui annonce chaque nouvelle partie
//! (`BgdEvenementsNouvellePartie`). Correctif POL à bit (`POL_BIT_ATTENTE_ECOUTEURS`), posé seulement
//! avec `macos_essai=on`, ou une fois son bit dans `MAC_SANS_ESSAI` (`poser_essais`, macos.rs), et
//! appliqué seulement avec son bit, en partie réseau (`BgdPartieReseau`).
//!
//! Relevé dans Civ6_Exe_Child arm64 (Civ6 Aspyr 1.4.6), adresses de l'exe (base `0x100000000`), avec
//! leurs pendants dans l'exe Windows DX11 1.0.12.74 (base `0x140000000`) :
//! - les puits, inscrits sous la clé de leur événement comme sous Windows (la clé chargée avant la
//!   recherche du nœud, le puits rangé dans ce nœud après) : production `0x1012db5ec` (`141950`),
//!   amélioration `0x1012de128` (`148de0`), fin de tour `0x1012d55c0` (`14c030`). Chacun lit
//!   l'écouteur immédiat de la fiche de son événement (types `0x5f`, `0x8f` et `0x10`, les mêmes que
//!   sous Windows), range l'événement dans la file, puis rend le verrou de la file (`0x1008c5d28`,
//!   `b 0x100270eac`, le pendant de `LeaveCriticalSection`) : `bl` en `0x1012db694`, `0x1012de1f4` et
//!   `0x1012d5684` ;
//! - le relais que l'application appelle pour chaque événement de la file (fiche `+0x20`, avec
//!   l'événement et la fiche), que l'exe y inscrit au démarrage : un saut seul (`0x1012339f4`,
//!   `0x1012267bc`, `0x101210a80`, chacun inscrit une seule fois) vers un corps qui appelle lui-même
//!   les écouteurs (`0x101233a68`, `0x101226830`, `0x101210af4`, mêmes octets ; Windows passe par une
//!   fonction commune, `db800`) ;
//! - le lancement des tâches de GameCore, dans `Civ6App::UpdateFrame` (`0x1011e42dc`, `76998`) :
//!   l'appel de la condition qui le saute (`0x101312824`, `169530`, une simple lecture) en
//!   `0x1011e4cb8` (`76ac3`), suivi du lancement (`0x10137d93c` puis `0x10137fa74`, `f66c0` puis
//!   `f3df0`) ;
//! - l'appel qui vide la file (`0x1011ed270`, `6d420`) en `0x1011e40dc` (`6d762`), une fois par image,
//!   juste après l'écriture de l'attente des événements en cours (`0x1011e40d8`, `+48h` de la file),
//!   que lit la mise en cours de chaque événement (`0x1011f3704`, `6d850`). Gestionnaire des files
//!   `0x10d41b740` (`12c7800`), même disposition.
//!
//! Les trois `bl` de sortie, l'appel de la condition et celui qui vide la file deviennent des `bl` vers
//! un saut absolu (par `x16`, libre à un appel) aux relais `sortie`, `sans_tache` et `vider` ; le saut de chaque relais d'événement
//! va, par un saut absolu de même, au relais `distribution`, qui appelle le corps puis compte
//! l'événement distribué. Les fonctions sont vérifiées entières (empreinte FNV-1a) et les sauts mot à
//! mot avant toute écriture, et tout est posé au démarrage, avant que le jeu n'exécute ce code. En
//! x86_64 (Mac Intel, Rosetta) : pas porté.
//!
//! Journal : `attente des écouteurs : …`.

#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use super::attente_ecouteurs_regle::{Attente, Bilan, Issue, Note, Passage, ABANDON_MS, DELAI_MS, N};
use super::journal::log;
use super::{absent, patch, pol, version};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Une fonction de l'exe : adresse, taille, empreinte FNV-1a de ses octets.
struct Fonction {
    nom: &'static str,
    adresse: usize,
    taille: usize,
    empreinte: u64,
}

/// Les puits et les corps des relais, dans l'ordre des événements (production, amélioration, fin de tour).
const PUITS: [Fonction; N] = [
    Fonction { nom: "puits de la production", adresse: 0x1_012d_b5ec, taille: 0xc0, empreinte: 0x704e_101b_18dc_b01d },
    Fonction { nom: "puits des améliorations", adresse: 0x1_012d_e128, taille: 0xe4, empreinte: 0x31f4_3026_abff_c9df },
    Fonction { nom: "puits de la fin de tour", adresse: 0x1_012d_55c0, taille: 0xdc, empreinte: 0x6d8f_f757_5f9a_29cd },
];
const CORPS: [Fonction; N] = [
    Fonction { nom: "relais de la production", adresse: 0x1_0123_3a68, taille: 0x1d4, empreinte: 0x261e_1cf8_cdc0_90aa },
    Fonction { nom: "relais des améliorations", adresse: 0x1_0122_6830, taille: 0x1d4, empreinte: 0x261e_1cf8_cdc0_90aa },
    Fonction { nom: "relais de la fin de tour", adresse: 0x1_0121_0af4, taille: 0x1d4, empreinte: 0x261e_1cf8_cdc0_90aa },
];
const MISE_A_JOUR: Fonction = Fonction { nom: "Civ6App::UpdateFrame", adresse: 0x1_011e_42dc, taille: 0xa8c, empreinte: 0xae2e_2569_1c11_592f };
const CONDITION: Fonction = Fonction { nom: "condition du lancement", adresse: 0x1_0131_2824, taille: 0x14, empreinte: 0xdf82_720e_3d88_d60e };
const PUBLIER: Fonction = Fonction { nom: "publication des événements", adresse: 0x1_011e_4054, taille: 0x288, empreinte: 0xbebf_dea9_254a_5dcc };
const VIDER: Fonction = Fonction { nom: "vidage de la file", adresse: 0x1_011e_d270, taille: 0x2dc, empreinte: 0x8ecf_c8de_92a9_3d10 };
const MISE_EN_COURS: Fonction = Fonction { nom: "mise en cours des événements", adresse: 0x1_011f_3704, taille: 0x1c0, empreinte: 0x8f38_2b77_3242_31da };

/// Par événement : le `bl` qui rend le verrou de la file dans le puits, et le saut seul du relais.
const SORTIES: [usize; N] = [0x1_012d_b694, 0x1_012d_e1f4, 0x1_012d_5684];
const RELAIS: [usize; N] = [0x1_0123_39f4, 0x1_0122_67bc, 0x1_0121_0a80];
/// Le déverrouillage d'une file, un saut seul (`b 0x100270eac`).
const DEVERROUILLER: usize = 0x1_008c_5d28;
const DEVERROUILLER_MOT: u32 = 0x17e6_ac61;
/// L'appel de la condition dans `Civ6App::UpdateFrame`.
const PORTE: usize = 0x1_011e_4cb8;
/// L'appel qui vide la file des événements.
const VIDAGE: usize = 0x1_011e_40dc;

static ATTENTE: Attente = Attente::new(Duration::from_millis(DELAI_MS));
static BILAN: Mutex<Bilan> = Mutex::new(Bilan::NEUF);
static INSTALLE: AtomicBool = AtomicBool::new(false);
static SLIDE: AtomicUsize = AtomicUsize::new(0);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 40;

fn image(a: usize) -> usize {
    (a as isize + SLIDE.load(Ordering::Relaxed) as isize) as usize
}

fn log_limite(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("attente des écouteurs : {msg}"));
    }
}

fn noter(issue: &Issue) {
    let note = BILAN.lock().unwrap_or_else(|p| p.into_inner()).noter(issue);
    match note {
        Some(Note::Bilan { retenues, moyenne_ms, max_ms, passages, delais }) => log_limite(&format!(
            "{retenues} retenues, {moyenne_ms:.1} ms en moyenne, {max_ms:.0} ms au plus, {passages} files gardées vidées, {delais} abandons"
        )),
        Some(Note::Delai) => log_limite(&format!(
            "événements non distribués par le jeu après {ABANDON_MS} ms, GameCore repart sans attendre jusqu'à la distribution suivante"
        )),
        None => {}
    }
}

fn actif() -> bool {
    pol::BgdPolBits() & version::POL_BIT_ATTENTE_ECOUTEURS != 0 && absent::BgdPartieReseau() != 0
}

/// Lu par le proxy de GameCore (messages_retenus_mac.rs) avant chaque message : 1 s'il doit arrêter
/// de vider sa file, des événements suivis attendant leurs écouteurs.
#[no_mangle]
pub extern "C" fn BgdEvenementsEnAttente() -> u32 {
    if !INSTALLE.load(Ordering::Relaxed) {
        return 0;
    }
    let issue = ATTENTE.retenir(actif(), Instant::now());
    noter(&issue);
    (issue == Issue::Retenue) as u32
}

/// Appelé par le proxy de GameCore à chaque nouvelle partie (le détour de `DllCreateGameContext`) :
/// les comptes repartent de zéro.
#[no_mangle]
pub extern "C" fn BgdEvenementsNouvellePartie() {
    ATTENTE.remettre();
}

/// Le déverrouillage : la file, rend ce que rend l'original.
type Sortie = unsafe extern "C" fn(usize) -> usize;
/// Le corps d'un relais : l'événement et sa fiche.
type Relais = unsafe extern "C-unwind" fn(usize, usize) -> usize;
type Condition = unsafe extern "C" fn() -> u32;
/// Le gestionnaire des files.
type Vidage = unsafe extern "C-unwind" fn(usize);

/// Remplace le déverrouillage de la file dans le puits de l'événement `E`.
unsafe extern "C" fn sortie<const E: usize>(file: usize) -> usize {
    // Compté avant de rendre la file : l'application ne peut pas distribuer l'événement avant.
    ATTENTE.range(E);
    let origine: Sortie = std::mem::transmute::<usize, Sortie>(image(DEVERROUILLER));
    origine(file)
}

/// Remplace le relais de l'événement `E` : ses écouteurs, puis le compte.
unsafe extern "C-unwind" fn distribution<const E: usize>(evenement: usize, fiche: usize) -> usize {
    let corps: Relais = std::mem::transmute::<usize, Relais>(image(CORPS[E].adresse));
    let r = corps(evenement, fiche);
    ATTENTE.distribue(E, Instant::now());
    r
}

/// Remplace, sur le fil de l'application, la condition qui saute le lancement d'une tâche de
/// GameCore : pas de nouvelle tâche tant que des événements attendent leurs écouteurs.
unsafe extern "C" fn sans_tache() -> u32 {
    if BgdEvenementsEnAttente() == 1 {
        return 1;
    }
    let origine: Condition = std::mem::transmute::<usize, Condition>(image(CONDITION.adresse));
    origine()
}

/// Remplace, sur le fil de l'application, l'appel qui vide la file des événements.
unsafe extern "C-unwind" fn vider(gestionnaire: usize) {
    if ATTENTE.avant_de_vider(gestionnaire, Instant::now()) == Passage::Debut {
        BILAN.lock().unwrap_or_else(|p| p.into_inner()).passage();
        log_limite(&format!("événements encore gardés par une animation ou une fenêtre après {DELAI_MS} ms, la file se vide sans l'attendre"));
    }
    let origine: Vidage = std::mem::transmute::<usize, Vidage>(image(VIDER.adresse));
    origine(gestionnaire);
}

fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

unsafe fn mot(a: usize) -> u32 {
    std::ptr::read_unaligned(a as *const u32)
}

/// Les fonctions, entières, et les sauts, dans l'image chargée à `slide`.
unsafe fn verifier(slide: isize) -> Result<(), String> {
    let at = |a: usize| (a as isize + slide) as usize;
    for f in PUITS.iter().chain(&CORPS).chain([&MISE_A_JOUR, &CONDITION, &PUBLIER, &VIDER, &MISE_EN_COURS]) {
        if fnv(std::slice::from_raw_parts(at(f.adresse) as *const u8, f.taille)) != f.empreinte {
            return Err(format!("exe inattendu ({} en {:#x}), rien posé", f.nom, f.adresse));
        }
    }
    let inattendu = |site: usize| Err(format!("exe inattendu (saut en {site:#x}), rien posé"));
    for e in 0..N {
        if patch::cible_branche(RELAIS[e], mot(at(RELAIS[e]))) != Some(CORPS[e].adresse) || mot(at(RELAIS[e])) >> 26 != 0x05 {
            return inattendu(RELAIS[e]);
        }
    }
    if mot(at(DEVERROUILLER)) != DEVERROUILLER_MOT {
        return inattendu(DEVERROUILLER);
    }
    Ok(())
}

/// `bl` arm64 de `depuis` vers `vers`, s'il est à portée (±128 Mo).
fn appel(depuis: usize, vers: usize) -> Option<[u8; 4]> {
    patch::branche(depuis, vers).map(|b| (u32::from_le_bytes(b) | 0x8000_0000).to_le_bytes())
}

/// Place de chaque saut dans la page : les `N` sorties, les `N` relais, la condition, puis le vidage.
const PLACE: usize = 0x10;

/// Appelé au démarrage par `poser_essais` (macos.rs), avant que le jeu n'exécute ce code.
#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(slide: isize) -> Result<String, String> {
    verifier(slide)?;
    SLIDE.store(slide as usize, Ordering::Relaxed);
    let accroches: [usize; 2 * N + 2] = [
        sortie::<0> as Sortie as usize,
        sortie::<1> as Sortie as usize,
        sortie::<2> as Sortie as usize,
        distribution::<0> as Relais as usize,
        distribution::<1> as Relais as usize,
        distribution::<2> as Relais as usize,
        sans_tache as Condition as usize,
        vider as Vidage as usize,
    ];
    let mut page = Vec::new();
    for a in accroches {
        let mut saut = patch::jump(a);
        saut.resize(PLACE, 0);
        page.extend(saut);
    }
    let p = patch::executable_near(&page, image(PORTE), 120 << 20)?;
    let hors = || "page hors de portée, rien posé".to_string();
    // Tous les mots d'abord, pour ne rien écrire si l'un est hors de portée. Les relais avant les
    // sorties : un événement distribué sans avoir été compté rangé ne compte pas (`distribue`). La
    // condition et le vidage en dernier.
    let mut ecritures = Vec::new();
    for e in 0..N {
        ecritures.push((RELAIS[e], patch::branche(image(RELAIS[e]), p + (N + e) * PLACE).ok_or_else(hors)?));
    }
    for e in 0..N {
        ecritures.push((SORTIES[e], appel(image(SORTIES[e]), p + e * PLACE).ok_or_else(hors)?));
    }
    ecritures.push((PORTE, appel(image(PORTE), p + 2 * N * PLACE).ok_or_else(hors)?));
    ecritures.push((VIDAGE, appel(image(VIDAGE), p + (2 * N + 1) * PLACE).ok_or_else(hors)?));
    let mut methode = "";
    for (site, mot) in &ecritures {
        methode = patch::write_code(image(*site), mot).map_err(|e| format!("écriture en {site:#x} : {e}"))?;
    }
    INSTALLE.store(true, Ordering::Relaxed);
    Ok(format!(
        "événements suivis comptés, et GameCore prié de retenir ses messages jusqu'à ce que leurs écouteurs aient tourné, correctifs POL actifs en réseau, {DELAI_MS} ms au plus derrière une animation ou une fenêtre (sorties {:#x}, {:#x}, {:#x} ; relais {:#x}, {:#x}, {:#x} ; lancement {PORTE:#x} ; vidage {VIDAGE:#x}) ({methode})",
        SORTIES[0], SORTIES[1], SORTIES[2], RELAIS[0], RELAIS[1], RELAIS[2]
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

    /// Les clés des événements (`cle`, attente_ecouteurs.rs) : CITY_PRODUCTION_CHANGED,
    /// IMPROVEMENT_ADDED_TO_MAP, PLAYER_TURN_DEACTIVATED.
    const CLES: [u32; N] = [0x2842_ce14, 0xe5b2_0b82, 0x6c4d_c5c4];
    /// Le chargement de chaque clé avant la recherche de son nœud, dans l'inscription des puits.
    const RECHERCHES: [usize; N] = [0x1_012c_cd1c, 0x1_012c_e144, 0x1_012c_a724];
    /// L'insertion d'un nœud.
    const INSERER: usize = 0x1_012e_dbe4;
    /// Le gestionnaire des files, et où chaque puits le charge.
    const GESTIONNAIRE: usize = 0x1_0d41_b740;
    const SECTIONS: [usize; N] = [0x1_012d_b634, 0x1_012d_e194, 0x1_012d_5620];
    /// Les types des événements (leur fiche : `0x10d41b740 + 0xb0 + type × 0x30`, par banque de `0x4800`).
    const TYPES: [usize; N] = [0x5f, 0x8f, 0x10];
    /// La lecture de l'écouteur immédiat dans chaque puits, et l'inscription de chaque relais.
    const LECTURES: [usize; N] = [0x1_012d_b648, 0x1_012d_e1a8, 0x1_012d_5634];
    const INSCRIPTIONS: [usize; N] = [0x1_0120_8198, 0x1_0120_5dc0, 0x1_0120_222c];

    /// Le mot en `a`, une adresse de `__TEXT` (son décalage dans la tranche arm64 : `a - 0x100000000`).
    fn mot_de(t: &[u8], a: usize) -> u32 {
        let o = a - 0x1_0000_0000;
        u32::from_le_bytes(t[o..o + 4].try_into().unwrap())
    }

    /// La cible de `adrp xN ; add xN, xN, #lo` en `a`, et `N`.
    fn adresse(t: &[u8], a: usize) -> (usize, u32) {
        let (p, s) = (mot_de(t, a), mot_de(t, a + 4));
        assert_eq!(p & 0x9f00_0000, 0x9000_0000, "adrp en {a:#x}");
        assert_eq!(s & 0xffc0_0000, 0x9100_0000, "add en {:#x}", a + 4);
        assert_eq!((s & 31, (s >> 5) & 31), (p & 31, p & 31));
        let imm = ((((p >> 5) & 0x7_ffff) << 2 | (p >> 29) & 3) as i64) << 43 >> 31;
        (((a as i64 & !0xfff) + imm) as usize + ((s >> 10) & 0xfff) as usize, p & 31)
    }

    /// `ldr`/`str` 64 bits `x9, [x8, #off]`.
    fn x9_x8(base: u32, off: usize) -> u32 {
        base | ((off / 8) as u32) << 10 | 8 << 5 | 9
    }

    /// Les fonctions et sauts vérifiés à l'installation, les appels redirigés, et le lien entre chaque
    /// événement, son puits, sa fiche et son relais.
    #[test]
    fn sites_de_l_exe_arm64() {
        let Some(b) = exe() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        unsafe { verifier(t.as_ptr() as isize - 0x1_0000_0000) }.unwrap();
        let bl = |a: usize| {
            let m = mot_de(t, a);
            assert_eq!(m >> 26, 0x25, "bl en {a:#x}");
            patch::cible_branche(a, m)
        };
        assert_eq!(bl(PORTE), Some(CONDITION.adresse));
        // Le vidage de la file : l'attente des événements en cours écrite juste avant, dans la file active.
        assert_eq!(bl(VIDAGE), Some(VIDER.adresse));
        assert_eq!(adresse(t, VIDAGE - 0x18), (GESTIONNAIRE, 0));
        assert_eq!(mot_de(t, VIDAGE - 0x10), 0xb940_0409, "ldr w9, [x0, #4]");
        assert_eq!(mot_de(t, VIDAGE - 4), 0x3901_a128, "strb w8, [x9, #0x68]");
        for (e, s) in SECTIONS.iter().enumerate() {
            assert_eq!(adresse(t, *s), (GESTIONNAIRE, 19), "{}", PUITS[e].nom);
        }
        for e in 0..N {
            assert_eq!(bl(SORTIES[e]), Some(DEVERROUILLER), "{}", PUITS[e].nom);
            let s = SORTIES[e] - PUITS[e].adresse;
            assert!(s < PUITS[e].taille);
            // La clé, sa recherche, l'insertion faute de nœud, puis le puits rangé dans le nœud.
            let k = RECHERCHES[e];
            assert_eq!(mot_de(t, k), 0x5280_0009 | (CLES[e] & 0xffff) << 5, "{}", PUITS[e].nom);
            assert_eq!(mot_de(t, k + 4), 0x72a0_0009 | (CLES[e] >> 16) << 5);
            assert_eq!(bl(k + 0x70), Some(INSERER));
            assert_eq!(adresse(t, k + 0x80), (PUITS[e].adresse, 10));
            assert_eq!(mot_de(t, k + 0x88), 0xf900_150a, "str x10, [x8, #0x28]");
            // Le puits lit l'écouteur immédiat de sa fiche, où l'exe inscrit le relais.
            assert_eq!(mot_de(t, LECTURES[e]), x9_x8(0xf940_0000, 0xb0 + TYPES[e] * 0x30 + 0x10));
            assert!((PUITS[e].adresse..SORTIES[e]).contains(&LECTURES[e]));
            assert_eq!(adresse(t, INSCRIPTIONS[e]), (RELAIS[e], 9));
            assert_eq!(mot_de(t, INSCRIPTIONS[e] + 8), x9_x8(0xf900_0000, TYPES[e] * 0x30 + 0x20));
        }
    }

    #[cfg(target_arch = "aarch64")]
    #[test]
    fn page() {
        assert_eq!(patch::jump(0).len(), PLACE);
        assert_eq!(appel(0x1000, 0x2000), Some(0x9400_0400u32.to_le_bytes()));
        assert_eq!(patch::branche(0x1000, 0x2000), Some(0x1400_0400u32.to_le_bytes()));
        assert_eq!(appel(0x1000, 0x1000 + (200 << 20)), None);
    }
}
