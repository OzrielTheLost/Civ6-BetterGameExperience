//! L'analyse des villes sous macOS : le pendant d'analyse_villes.rs (voir son en-tête pour le défaut et
//! le correctif), avec la même règle (analyse_villes_regle.rs). Correctif POL à bit
//! (`POL_BIT_ANALYSE_VILLES`), posé seulement avec `macos_essai=on`, ou une fois son bit dans
//! `MAC_SANS_ESSAI` (`poser_essais`, macos.rs), et appliqué seulement avec son bit, en partie réseau.
//!
//! Retrouvé dans GameCore_XP2 arm64 (Civ6 Aspyr 1.4.6), adresses relatives à l'image, avec leurs
//! pendants Windows 1.0.12.74 :
//! - remise à zéro du gestionnaire `0x335218` (`1803d91b0`) : sa liste en `+0x98`, nœud suivant
//!   `+0x10`, puis pour chaque IA de ville la tâche commencée (`+0x1b8`) et finie (`+0x4c8`) à zéro ;
//!   le passage qui lance les tâches (`0x335308`) lit les mêmes ;
//! - travail d'une tâche `0x339eec` (`1803e2300`) : ses fiches par `+0x28`, la mise à jour de chacune
//!   (`0x339f48`), puis la tâche finie en `+0x30`. La tâche est en `+0x498` de l'IA de ville : le
//!   lancement (`0x342e08`) la passe au système des tâches avec le nom « City Analysis », et teste la
//!   tâche commencée en `+0x1b8` ;
//! - note des charges `0x6a3dc0` (`180481450`) : les villes du joueur (`+0x6d8`, liste en `+0xd8`), l'IA
//!   de la ville (`+0x1958`), l'aménagement visé (`+0x258`), meilleure case `0x348398` (`1803e5010`),
//!   score de la case `0x348598` (`1803e78c0`, qui écrit le score en `[x8]`), maximum par `csel` ;
//! - sept contrôles de réservation de l'analyse, le même code que Windows : joueur de la ville
//!   (`0x3bbebc`, `180044f00`), son IA de contrôle (`+0x6b8`), l'identifiant du contrat lu dans
//!   l'emplacement (un registre propre au site), recherche du contrat `0x3dab38` (`1804019d0`), test
//!   de zéro. Les fonctions qui les tiennent : `0x343304`, `0x347f48`, la meilleure case, le score,
//!   `0x3486d8`, `0x34a99c`, la meilleure case pour un quartier. L'écriture d'une réservation
//!   (`0x34b628`, `1803e9900` : elle compare l'identifiant de la ville, `+0xb0`) n'est pas touchée ;
//! - meilleure case pour un quartier `0x34ac70` (`1803e4e10`) et case à une caractéristique
//!   `0x34b070` (`1803e5d40`), appelées par l'évaluation de l'effet des quartiers `0x6a77c8`. Elles ne
//!   lisent de l'IA de ville que la ville (`+0x98`), les fiches (`+0x4d0`) et leur nombre (`+0x4e0`) ;
//!   la première lit la vue des notes des quartiers de chaque fiche (`+0x20`), la seconde l'octet
//!   `+0x51` ;
//! - les deux écritures de la fiche d'une case d'une autre ville `0x33a14c` (`1803e25f4`), dans la mise
//!   à jour de la fiche, après la comparaison du joueur (`+0xe0`) et de l'identifiant (`+0xb0`) de la
//!   ville ; les autres chemins écrivent `+0x51` (`0x33a26c`, `0x33a280`).
//!
//! Décalages : ceux de Windows plus 8 dans l'IA de ville (ville `+0x98`, fiches `+0x4d0`, notes des
//! quartiers `+0x510`, données `+0x520`, nombre `+0x530`), dans la ville (joueur `+0xe0`, identifiant
//! `+0xb0`) et dans le joueur (IA de contrôle `+0x6b8`) ; l'IA de la ville en `+0x1958` (Windows
//! `+0x1948`). Fiche : 0x78 octets, emplacement en `+0x48`, comme Windows.
//!
//! Ce qui est écrit dans le code du jeu, chaque mot vérifié avant :
//! - les quatre fonctions détournées : leur premier mot devient un `b` vers un saut absolu au détour.
//!   Le trampoline refait ce mot (aucun n'est relatif à son adresse), puis saute au deuxième ;
//! - le corps de la boucle de la note des charges : `mov x0, x24 ; mov w1, w23 ; bl relais ;
//!   mov w23, w0 ; b tête de boucle`, le reste en `brk`. `x21`, `x22` et `x8`, que le corps
//!   écrivait, ne sont plus lus après lui ;
//! - le `bl` de chaque contrôle : un `bl` vers un saut propre au site, qui copie l'emplacement dans
//!   `x2`, puis saute au relais. Le site ne teste que `x0` ;
//! - les deux écritures de la fiche : un `b` vers un saut qui les refait, écrit `+0x51` à zéro si le
//!   drapeau le dit, et revient après elles par `x8`, que l'instruction suivante recharge.
//!
//! Tout le code ajouté est dans une page à moins de 120 Mo du milieu des sites (chaque branche vers
//! elle est vérifiée à portée, ±128 Mo, avant la première écriture), et ne passe que par `x8` (la
//! fiche), `x16` (entrées de fonction et appels) et `x2` (le saut d'un contrôle, juste avant un
//! appel), que l'ABI laisse libres à ces endroits. La remise à zéro d'une
//! nouvelle partie passe par le détour de `DllCreateGameContext` (drop_slot_mac.rs) : sans lui, rien
//! n'est posé. Une écriture qui échoue en laisse d'autres posées : le bit est alors refusé, et sans
//! lui les relais font ce que fait le jeu (mêmes fonctions, mêmes arguments, même ordre).
//! En x86_64 (Mac Intel, Rosetta) : pas porté.

#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use super::analyse_villes_regle::{self as regle, Disposition, Jeu};
use super::journal::log;
use super::{absent_reactivation, patch, pol};
use std::sync::atomic::{AtomicUsize, Ordering};

const DISPOSITION: Disposition = Disposition {
    liste: 0x98,
    suivant: 0x10,
    tache: 0x498,
    ville: 0x98,
    amelioration: 0x258,
    fiches: 0x4d0,
    nb_fiches: 0x4e0,
    quartiers: 0x520,
    nb_quartiers: 0x530,
    ia_ville: 0x1958,
    joueur: 0xe0,
    id: 0xb0,
    controle: 0x6b8,
    fiche: 0x78,
    emplacement: 0x48,
    vue_quartiers: 0x20,
    fausse_ia: 0x4e8,
};
static JEU: Jeu = Jeu { d: &DISPOSITION, valeur, joueur_de, contrat, actif };

/// Fonctions appelées : meilleure case (IA de ville, aménagement, -1, 0), score de la case (IA de
/// ville, aménagement, case ; score en `[x8]`), joueur d'un identifiant, recherche d'un contrat (IA
/// de contrôle, identifiant). Leurs deux premiers mots, vérifiés.
const MEILLEURE_CASE: (usize, [u32; 2]) = (0x348398, [0x3100_043f, 0x5400_0360]);
const SCORE: (usize, [u32; 2]) = (0x348598, [0xa9bb_67fa, 0xa901_5ff8]);
const JOUEUR_DE: (usize, [u32; 2]) = (0x3bbebc, [0xaa00_03e1, 0xb000_7ea8]);
const CONTRAT: (usize, [u32; 2]) = (0x3dab38, [0x3100_043f, 0x5400_02e0]);

/// Fonctions détournées et leurs deux premiers mots (le premier est recopié dans le trampoline).
const RAZ: (usize, [u32; 2]) = (0x335218, [0xa9bb_67fa, 0xa901_5ff8]); // stp x26, x25, [sp, #-0x50]! ; stp x24, x23, [sp, #0x10]
const TRAVAIL: (usize, [u32; 2]) = (0x339eec, [0xa9bd_57f6, 0xa901_4ff4]); // stp x22, x21, [sp, #-0x30]! ; stp x20, x19, [sp, #0x10]
const QUARTIER: (usize, [u32; 2]) = (0x34ac70, [0xd101_c3ff, 0xa901_6ffc]); // sub sp, sp, #0x70 ; stp x28, x27, [sp, #0x10]
const CARACTERISTIQUE: (usize, [u32; 2]) = (0x34b070, [0xb944_e009, 0xf100_013f]); // ldr w9, [x0, #0x4e0] ; cmp x9, #0

/// Corps de la boucle de la note des charges (nœud `x24`, meilleur score `w23`), et sa tête.
const BOUCLE: usize = 0x6a3e1c;
const BOUCLE_TETE: usize = 0x6a3e14;
const BOUCLE_MOTS: [u32; 20] = [
    0xf940_0308, // ldr x8, [x24]
    0xf94c_ad15, // ldr x21, [x8, #0x1958]
    0xb942_5ab6, // ldr w22, [x21, #0x258]
    0xaa15_03e0, // mov x0, x21
    0xaa16_03e1, // mov x1, x22
    0x1280_0002, // mov w2, #-1
    0x5280_0003, // mov w3, #0
    0x97f2_9158, // bl meilleure case
    0x3100_06df, // cmn w22, #1
    0xfa40_1804, // ccmp x0, #0, #4, ne
    0x54ff_fe80, // b.eq tête
    0xaa00_03e2, // mov x2, x0
    0x9100_63e8, // add x8, sp, #0x18
    0xaa15_03e0, // mov x0, x21
    0xaa16_03e1, // mov x1, x22
    0x97f2_91d0, // bl score
    0xb940_1be8, // ldr w8, [sp, #0x18]
    0x6b08_02ff, // cmp w23, w8
    0x1a88_c2f7, // csel w23, w23, w8, gt
    0x17ff_ffeb, // b tête
];
/// La tête : nœud suivant (`ldr x24, [x24, #0x10] ; cbz x24`).
const BOUCLE_TETE_MOTS: [u32; 2] = [0xf940_0b18, 0xb400_02d8];

/// Les sept contrôles de réservation : le `bl` de la recherche du contrat, et le registre de
/// l'emplacement (`ldr w1, [xN]` juste avant).
const RESERVATIONS: [(usize, u32); 7] =
    [(0x34351c, 20), (0x34800c, 20), (0x348470, 26), (0x3486b0, 26), (0x34887c, 24), (0x34ab80, 22), (0x34ae18, 28)];
/// `ldr x0, [x0, #0x6b8]` : l'IA de contrôle du joueur, deux mots avant le `bl`.
const LECTURE_CONTROLE: u32 = 0xf943_5c00;

/// Les deux écritures de la fiche d'une case d'une autre ville, et l'instruction suivante.
const AUTRE_VILLE: usize = 0x33a14c;
const AUTRE_VILLE_MOTS: [u32; 3] = [
    0x3901_5e7f, // strb wzr, [x19, #0x57]
    0x3901_567f, // strb wzr, [x19, #0x55]
    0xa940_2329, // ldp x9, x8, [x25] : recharge x8
];

const NOP: u32 = 0xd503_201f;
const BRK: u32 = 0xd420_0000;

static BASE: AtomicUsize = AtomicUsize::new(0);
static T_RAZ: AtomicUsize = AtomicUsize::new(0);
static T_TRAVAIL: AtomicUsize = AtomicUsize::new(0);
static T_QUARTIER: AtomicUsize = AtomicUsize::new(0);
static T_CARACTERISTIQUE: AtomicUsize = AtomicUsize::new(0);

fn gc(a: usize) -> usize {
    BASE.load(Ordering::Relaxed) + a
}

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

fn actif() -> bool {
    pol::bit(super::version::POL_BIT_ANALYSE_VILLES) && absent_reactivation::partie_reseau()
}

/// Appelle `f(ia, amelioration, case)` avec `sortie` en `x8`, où le score de la case écrit son
/// résultat (un entier de 4 octets).
#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
unsafe extern "C" fn appel_x8(_ia: usize, _amelioration: i32, _case: usize, _sortie: *mut i32, _f: usize) {
    core::arch::naked_asm!("mov x8, x3", "br x4");
}

/// Meilleur score d'aménagement de la ville, par les fonctions du jeu, comme dans sa boucle.
#[cfg(target_arch = "aarch64")]
unsafe fn valeur(ia: usize) -> Option<i32> {
    let case: unsafe extern "C" fn(usize, i32, i32, i32) -> usize = std::mem::transmute(gc(MEILLEURE_CASE.0));
    let amelioration = rd::<i32>(ia + DISPOSITION.amelioration);
    let c = case(ia, amelioration, -1, 0);
    if amelioration == -1 || c == 0 {
        return None;
    }
    let mut sortie = [0i32; 2];
    appel_x8(ia, amelioration, c, sortie.as_mut_ptr(), gc(SCORE.0));
    Some(sortie[0])
}

#[cfg(target_arch = "x86_64")]
unsafe fn valeur(_ia: usize) -> Option<i32> {
    None
}

unsafe fn joueur_de(joueur: i32) -> usize {
    let f: unsafe extern "C" fn(i32) -> usize = std::mem::transmute(gc(JOUEUR_DE.0));
    f(joueur)
}

unsafe fn contrat(controle: usize, id: i32) -> usize {
    let f: unsafe extern "C" fn(usize, i32) -> usize = std::mem::transmute(gc(CONTRAT.0));
    f(controle, id)
}

/// Relais du corps de la boucle (nœud, meilleur score ; `regle::ville`).
unsafe extern "C" fn ville(noeud: usize, meilleur: i32) -> i32 {
    regle::ville(&JEU, noeud, meilleur)
}

/// Relais d'un contrôle de réservation (IA de contrôle, identifiant du contrat, emplacement copié
/// dans `x2` par le saut du site ; `regle::reservation`).
unsafe extern "C" fn reservation(controle: usize, id: i32, e: usize) -> usize {
    regle::reservation(&JEU, controle, id, e)
}

type Originale = unsafe extern "C" fn(usize, usize, usize, usize) -> usize;

unsafe fn originale(t: &AtomicUsize) -> Originale {
    std::mem::transmute(t.load(Ordering::Acquire))
}

/// Détour de la meilleure case pour un quartier (IA de ville, quartier, drapeau).
unsafe extern "C" fn quartier(ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f = originale(&T_QUARTIER);
    regle::lire_fiches(&JEU, ia, |ia| f(ia, a2, a3, a4))
}

/// Détour de la case à une caractéristique (IA de ville, caractéristique, deux drapeaux).
unsafe extern "C" fn caracteristique(ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f = originale(&T_CARACTERISTIQUE);
    regle::lire_fiches(&JEU, ia, |ia| f(ia, a2, a3, a4))
}

/// Détour de la remise à zéro du gestionnaire, au début du tour (`regle::relever`), puis celle du jeu.
unsafe extern "C" fn raz(g: usize, a2: usize, a3: usize, a4: usize) -> usize {
    if let Some(d) = regle::relever(&JEU, g) {
        log(&format!(
            "analyse des villes : début de tour {} : {} villes relevées, {} cases réservées, {} vues des quartiers \
             copiées, {} hors du tableau",
            d.remises, d.villes, d.reservees, d.vues, d.hors
        ));
    }
    originale(&T_RAZ)(g, a2, a3, a4)
}

/// Détour du travail d'une tâche (`regle::travail`).
unsafe extern "C" fn travail(tache: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f = originale(&T_TRAVAIL);
    let journal = |b: &regle::Bilan| {
        log(&format!(
            "analyse des villes : {} tâches ont lu un relevé ; {} relevés faits, {} valeurs de ville lues dans les \
             tâches, {} hors des tâches, {} réservations lues dans les tâches, {} fiches d'autres villes lues dans les copies",
            b.taches, b.remises, b.lues, b.hors, b.reservations, b.copies
        ))
    };
    regle::travail(&JEU, tache, journal, || f(tache, a2, a3, a4))
}

/// Nouvelle partie (`regle::reset`), depuis le détour de `DllCreateGameContext` (drop_slot_mac.rs).
pub fn reset() {
    regle::reset();
}

fn octets(mots: &[u32]) -> Vec<u8> {
    mots.iter().flat_map(|m| m.to_le_bytes()).collect()
}

/// `bl` arm64 de `depuis` vers `vers`, s'il est à portée (±128 Mo).
fn appel(depuis: usize, vers: usize) -> Option<u32> {
    patch::branche(depuis, vers).map(|b| u32::from_le_bytes(b) | 0x8000_0000)
}

/// `b` arm64 de `depuis` vers `vers`, s'il est à portée.
fn saut(depuis: usize, vers: usize) -> Option<u32> {
    patch::branche(depuis, vers).map(u32::from_le_bytes)
}

/// `mov x2, xN`.
fn copie_x2(n: u32) -> u32 {
    0xaa00_03e2 | n << 16
}

/// Le saut de la fiche d'une autre ville : les deux écritures du jeu, `+0x51` à zéro si l'octet en
/// `drapeau` ne l'est pas, puis retour à `retour` par `x8`.
fn code_autre_ville(drapeau: usize, retour: usize) -> Vec<u8> {
    let mut c = octets(&[
        AUTRE_VILLE_MOTS[0],
        AUTRE_VILLE_MOTS[1],
        0x5800_00c8, // ldr x8, drapeau (+0x18)
        0x3940_0108, // ldrb w8, [x8]
        0x3400_0048, // cbz w8, +8
        0x3901_467f, // strb wzr, [x19, #0x51]
        0x5800_0088, // ldr x8, retour (+0x10)
        0xd61f_0100, // br x8
    ]);
    c.extend_from_slice(&(drapeau as u64).to_le_bytes());
    c.extend_from_slice(&(retour as u64).to_le_bytes());
    c
}

/// Le corps de la boucle, posé en `site` : appel du relais en `relais`, retour à la tête.
fn code_boucle(site: usize, relais: usize) -> Option<Vec<u8>> {
    let mut m = vec![
        0xaa18_03e0, // mov x0, x24
        0x2a17_03e1, // mov w1, w23
        appel(site + 8, relais)?,
        0x2a00_03f7, // mov w23, w0
        saut(site + 16, site - (BOUCLE - BOUCLE_TETE))?,
    ];
    m.resize(BOUCLE_MOTS.len(), BRK);
    Some(octets(&m))
}

/// Place de chaque morceau dans la page du code ajouté.
const PLACE: usize = 0x40;
/// Sauts vers les quatre détours, puis leurs trampolines, le relais de la boucle, les sept contrôles,
/// la fiche d'une autre ville.
const P_DETOURS: usize = 0;
const P_TRAMPOLINES: usize = 4;
const P_BOUCLE: usize = 8;
const P_RESERVATIONS: usize = 9;
const P_AUTRE_VILLE: usize = P_RESERVATIONS + RESERVATIONS.len();
const PLACES: usize = P_AUTRE_VILLE + 1;

/// Chaque mot que le portage lit ou remplace, à sa place dans l'image chargée en `base`.
unsafe fn verifier(base: usize) -> Result<(), String> {
    let mots = |a: usize, n: usize| (0..n).map(|k| rd::<u32>(base + a + 4 * k)).collect::<Vec<u32>>();
    for (a, attendus, nom) in [
        (MEILLEURE_CASE.0, &MEILLEURE_CASE.1, "meilleure case"),
        (SCORE.0, &SCORE.1, "score d'une case"),
        (JOUEUR_DE.0, &JOUEUR_DE.1, "joueur"),
        (CONTRAT.0, &CONTRAT.1, "recherche d'un contrat"),
        (RAZ.0, &RAZ.1, "remise à zéro du gestionnaire"),
        (TRAVAIL.0, &TRAVAIL.1, "travail d'une tâche"),
        (QUARTIER.0, &QUARTIER.1, "meilleure case d'un quartier"),
        (CARACTERISTIQUE.0, &CARACTERISTIQUE.1, "case à une caractéristique"),
    ] {
        if mots(a, 2) != attendus {
            return Err(format!("version inattendue ({nom} en {a:#x}), rien posé"));
        }
    }
    if mots(BOUCLE, BOUCLE_MOTS.len()) != BOUCLE_MOTS || mots(BOUCLE_TETE, 2) != BOUCLE_TETE_MOTS {
        return Err(format!("version inattendue (boucle de la note des charges en {BOUCLE:#x}), rien posé"));
    }
    for &(site, r) in &RESERVATIONS {
        let m = mots(site - 8, 3);
        if m[0] != LECTURE_CONTROLE || m[1] != 0xb940_0001 | r << 5 || patch::cible_branche(base + site, m[2]) != Some(base + CONTRAT.0) {
            return Err(format!("version inattendue (contrôle de réservation en {site:#x}), rien posé"));
        }
    }
    if mots(AUTRE_VILLE, 3) != AUTRE_VILLE_MOTS {
        return Err(format!("version inattendue (fiche d'une autre ville en {AUTRE_VILLE:#x}), rien posé"));
    }
    Ok(())
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(base: usize) -> Result<String, String> {
    if !super::drop_slot::nouvelle_partie_suivie() {
        return Err("détour de DllCreateGameContext absent (relevés jamais remis à zéro), rien posé".into());
    }
    verifier(base)?;
    BASE.store(base, Ordering::Relaxed);
    let detours: [(usize, u32, &AtomicUsize, usize); 4] = [
        (RAZ.0, RAZ.1[0], &T_RAZ, raz as *const () as usize),
        (TRAVAIL.0, TRAVAIL.1[0], &T_TRAVAIL, travail as *const () as usize),
        (QUARTIER.0, QUARTIER.1[0], &T_QUARTIER, quartier as *const () as usize),
        (CARACTERISTIQUE.0, CARACTERISTIQUE.1[0], &T_CARACTERISTIQUE, caracteristique as *const () as usize),
    ];
    // La page : rien n'y dépend de sa place (sauts absolus), elle est remplie avant d'être posée.
    let mut page = vec![0u8; PLACES * PLACE];
    let mut placer = |k: usize, code: &[u8]| page[k * PLACE..k * PLACE + code.len()].copy_from_slice(code);
    for (k, &(a, premier, _, detour)) in detours.iter().enumerate() {
        placer(P_DETOURS + k, &patch::jump(detour));
        placer(P_TRAMPOLINES + k, &patch::relais(&[premier], base + a + 4));
    }
    placer(P_BOUCLE, &patch::jump(ville as *const () as usize));
    for (k, &(_, r)) in RESERVATIONS.iter().enumerate() {
        let mut c = octets(&[copie_x2(r)]);
        c.extend(patch::jump(reservation as *const () as usize));
        placer(P_RESERVATIONS + k, &c);
    }
    placer(P_AUTRE_VILLE, &code_autre_ville(regle::ECRIRE_51.as_ptr() as usize, base + AUTRE_VILLE + 8));
    let p = patch::executable_near(&page, base + (RAZ.0 + BOUCLE) / 2, 120 << 20)?;
    let a = |k: usize| p + k * PLACE;
    // Ce qui est écrit dans le jeu, calculé en entier avant la première écriture.
    let hors = || "page hors de portée, rien posé".to_string();
    let mut ecritures: Vec<(usize, Vec<u8>)> = Vec::new();
    for (k, &(site, _)) in RESERVATIONS.iter().enumerate() {
        ecritures.push((site, octets(&[appel(base + site, a(P_RESERVATIONS + k)).ok_or_else(hors)?])));
    }
    ecritures.push((BOUCLE, code_boucle(base + BOUCLE, a(P_BOUCLE)).ok_or_else(hors)?));
    ecritures.push((AUTRE_VILLE, octets(&[saut(base + AUTRE_VILLE, a(P_AUTRE_VILLE)).ok_or_else(hors)?, NOP])));
    for (k, &(f, _, _, _)) in detours.iter().enumerate() {
        ecritures.push((f, octets(&[saut(base + f, a(P_DETOURS + k)).ok_or_else(hors)?])));
    }
    // Les trampolines sont publiés avant que les entrées ne soient détournées.
    for (k, &(_, _, t, _)) in detours.iter().enumerate() {
        t.store(a(P_TRAMPOLINES + k), Ordering::Release);
    }
    let mut methode = "";
    for (site, o) in &ecritures {
        methode = patch::write_code(base + site, o).map_err(|e| format!("écriture en {site:#x} : {e}"))?;
    }
    Ok(format!(
        "boucle de la note des charges, {} contrôles de réservation, quatre détours, fiche d'une autre ville ; \
         relevé du début de tour (POL, en réseau) ({methode})",
        RESERVATIONS.len()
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

    fn mot(o: &[u8], k: usize) -> u32 {
        u32::from_le_bytes(o[4 * k..4 * k + 4].try_into().unwrap())
    }

    #[test]
    fn code_ecrit() {
        // Boucle : bl +0x1000 depuis le troisième mot, b vers la tête depuis le cinquième.
        let c = code_boucle(0x10_0000, 0x10_1008).unwrap();
        assert_eq!(c.len(), 4 * BOUCLE_MOTS.len());
        assert_eq!(mot(&c, 2), 0x9400_0400);
        assert_eq!(patch::cible_branche(0x10_0010, mot(&c, 4)), Some(0x10_0000 - (BOUCLE - BOUCLE_TETE)));
        assert!((5..BOUCLE_MOTS.len()).all(|k| mot(&c, k) == BRK));
        assert!(code_boucle(0x10_0000, 0x10_0000 + (200 << 20)).is_none(), "hors de portée");
        // Contrôle : mov x2, x26.
        assert_eq!(copie_x2(26), 0xaa1a_03e2);
        // Fiche : les deux écritures, le drapeau et le retour aux places que lisent les ldr.
        let f = code_autre_ville(0x1122_3344_5566_7788, 0x99aa_bbcc_ddee_ff00);
        assert_eq!((mot(&f, 0), mot(&f, 1)), (AUTRE_VILLE_MOTS[0], AUTRE_VILLE_MOTS[1]));
        let litteral = |k: usize| 4 * k + (((mot(&f, k) >> 5) & 0x7_ffff) as usize) * 4;
        assert_eq!(&f[litteral(2)..][..8], &0x1122_3344_5566_7788u64.to_le_bytes());
        assert_eq!(&f[litteral(6)..][..8], &0x99aa_bbcc_ddee_ff00u64.to_le_bytes());
        assert_eq!(litteral(4), 4 * 6, "cbz saute l'écriture de +0x51");
        assert!(f.len() <= PLACE);
        assert!(4 + patch::jump(0).len() <= PLACE, "saut d'un contrôle");
        assert!(patch::relais(&[0], 0).len() <= PLACE, "trampoline");
    }

    /// Les mots attendus dans le GameCore 1.4.6, et aucun saut du jeu vers ce qui est remplacé
    /// (l'intérieur du corps de la boucle, le deuxième mot des quatre fonctions et de la fiche).
    #[test]
    fn sites_du_jeu_arm64() {
        let Some(b) = gamecore() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        unsafe { verifier(t.as_ptr() as usize) }.unwrap();
        let m = |a: usize| u32::from_le_bytes(t[a..a + 4].try_into().unwrap());
        const TEXTE: (usize, usize) = (0xcb8, 0xfc93a8);
        let cible = |a: usize, w: u32| -> Option<usize> {
            let rel = |bits: u32, largeur: u32| ((bits << (32 - largeur)) as i32 >> (32 - largeur)) as i64 * 4;
            if let Some(c) = patch::cible_branche(a, w) {
                Some(c)
            } else if w & 0xff00_0010 == 0x5400_0000 || w & 0x7e00_0000 == 0x3400_0000 {
                Some((a as i64 + rel((w >> 5) & 0x7_ffff, 19)) as usize)
            } else if w & 0x7e00_0000 == 0x3600_0000 {
                Some((a as i64 + rel((w >> 5) & 0x3fff, 14)) as usize)
            } else {
                None
            }
        };
        let interdits: Vec<(usize, usize)> = [RAZ.0, TRAVAIL.0, QUARTIER.0, CARACTERISTIQUE.0, AUTRE_VILLE]
            .iter()
            .map(|&f| (f + 4, f + 8))
            .chain([(BOUCLE + 4, BOUCLE + 4 * BOUCLE_MOTS.len())])
            .collect();
        for a in (TEXTE.0 / 4..TEXTE.1 / 4).map(|i| 4 * i) {
            let Some(c) = cible(a, m(a)) else { continue };
            let dedans = (BOUCLE..BOUCLE + 4 * BOUCLE_MOTS.len()).contains(&a);
            for &(d, f) in &interdits {
                assert!(!(d <= c && c < f) || dedans, "saut de {a:#x} vers {c:#x}");
            }
        }
        // Les sept contrôles de l'analyse et l'écriture d'une réservation, autour de l'IA de ville ;
        // les autres appels de la recherche sont ailleurs.
        let appels: Vec<usize> = (TEXTE.0 / 4..TEXTE.1 / 4)
            .map(|i| 4 * i)
            .filter(|&a| m(a) & 0xfc00_0000 == 0x9400_0000 && patch::cible_branche(a, m(a)) == Some(CONTRAT.0))
            .filter(|&a| (0x34_0000..0x35_0000).contains(&a))
            .collect();
        let mut attendus: Vec<usize> = RESERVATIONS.iter().map(|&(s, _)| s).collect();
        attendus.push(0x34b708);
        attendus.sort();
        assert_eq!(appels, attendus);
        // L'écriture d'une réservation compare l'identifiant de la ville (`ldr w9, [x0, #0xb0]`).
        assert_eq!(m(0x34b688), 0xb940_b009);
    }
}
