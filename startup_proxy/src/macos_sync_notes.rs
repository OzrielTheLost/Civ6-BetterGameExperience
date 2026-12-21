//! Notes de synchro de l'hôte sous macOS, le pendant de sync_notes.rs (voir son en-tête) : même
//! logique (sync_notes_texte.rs), même réglage (`sync_notes=off`), mêmes lignes de journal. Rien
//! de ce que l'hôte envoie ne change ; les notes ne servent qu'au message du chat de `partie.lua`
//! (`Civ6Proxy_SyncNotes`, posée par macos_reload.rs).
//!
//! Relevé dans Civ6_Exe_Child (Civ6 Aspyr 1.4.6), adresses de l'exe (base `0x100000000`). Le
//! gestionnaire de l'hôte (chaîne « Remote client tried to process a NetGameSyncCheck message »)
//! a deux appelants, deux boucles sur les vérifications reçues : il est détourné à l'entrée
//! (trampoline). Ses trois appels, reconnus par leurs arguments et ce qui suit, sont redirigés par
//! un relais proche (l'insertion dans une table et l'ajout d'une création ont d'autres appelants) :
//!
//! | | arm64 | x86_64 |
//! |---|---|---|
//! | gestionnaire | `0x100bdbbbc` (`0x1350` octets) | `0x100c88270` (`0x1780`) |
//! | ajout d'une archive à la réparation (6 arguments) | `0x100bdc5a8` → `0x100bdcf0c` | `0x100c88ea6` → `0x100c899f0` |
//! | insertion dans la liste à supprimer (suivie de `+0x10 = 0`) | `0x100bdc284` → `0x100bdd3a4` | `0x100c88aac` → `0x100c89fb0` |
//! | ajout d'une création (5 arguments) | `0x100bdcc60` → `0x100bdd1b0` | `0x100c89588` → `0x100c89d90` |
//!
//! Champs relus dans le code du Mac (et non repris de Windows) : joueur du message en `+0x28`
//! (Windows `+0x24`), drapeau de test en `+0x39` (`+0x38`), nom de l'archive de `+0x68` à `+0x70`
//! (`+0x60`/`+0x68`, l'archive étant `[entrée + 8]`), taille du sérialiseur à l'entrée `+0x18` de sa
//! table virtuelle (`+0x10` : ABI Itanium, deux destructeurs en tête ; le rembobinage y est en
//! `+0x20`). Empreinte FNV-1a des quatre fonctions vérifiée avant de rien poser.
//!
//! Le volume d'une vérification (archives réparées, octets) part à macos_resynchro_volume.rs, qui
//! peut faire recharger tout le monde ; `sync_notes=debug` le note aussi au journal.

use super::journal::log;
use super::options::lire;
use super::salon_texte::actif_off;
use super::sync_notes_texte::{enabled, Notes};
use super::{macho, patch};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

const EST_X86: bool = cfg!(target_arch = "x86_64");

#[derive(Clone, Copy)]
struct Fonction {
    adresse: usize,
    taille: usize,
    empreinte: u64,
}

struct Exe {
    gestionnaire: Fonction,
    prologue: usize,
    /// (appel, fonction) : réparation, liste à supprimer, création.
    appels: [(usize, Fonction); 3],
}

const fn f(adresse: usize, taille: usize, empreinte: u64) -> Fonction {
    Fonction { adresse, taille, empreinte }
}

const ARM: Exe = Exe {
    gestionnaire: f(0x1_00bd_bbbc, 0x1350, 0x8c10_8a41_97c5_f1e1),
    prologue: 16,
    appels: [
        (0x1_00bd_c5a8, f(0x1_00bd_cf0c, 0x2a4, 0x31fc_588b_96c7_04c1)),
        (0x1_00bd_c284, f(0x1_00bd_d3a4, 0xb8, 0xb2ed_ffdd_ee17_86c0)),
        (0x1_00bd_cc60, f(0x1_00bd_d1b0, 0x1c0, 0x7edf_f021_c137_a6b4)),
    ],
};

const X86: Exe = Exe {
    gestionnaire: f(0x1_00c8_8270, 0x1780, 0x1c9c_88ef_cc8b_eca5),
    prologue: 20,
    appels: [
        (0x1_00c8_8ea6, f(0x1_00c8_99f0, 0x3a0, 0xffb2_a001_fb16_3919)),
        (0x1_00c8_8aac, f(0x1_00c8_9fb0, 0xd0, 0x5466_7223_d1ce_c926)),
        (0x1_00c8_9588, f(0x1_00c8_9d90, 0x220, 0xb8fb_80e7_a489_f826)),
    ],
};

const EXE: Exe = if EST_X86 { X86 } else { ARM };

const MSG_JOUEUR: usize = 0x28;
const MSG_TEST: usize = 0x39;
const NOM_DEBUT: usize = 0x68;
const NOM_FIN: usize = 0x70;
const TAILLE_SERIALISEUR: usize = 0x18;

static GESTIONNAIRE: AtomicUsize = AtomicUsize::new(0);
static REPARATION: AtomicUsize = AtomicUsize::new(0);
static INSERTION: AtomicUsize = AtomicUsize::new(0);
static CREATION: AtomicUsize = AtomicUsize::new(0);
static POSE: AtomicBool = AtomicBool::new(false);
static DEBUG: AtomicBool = AtomicBool::new(false);
/// `sync_notes` demandé (sinon les crochets ne servent qu'à `reparation_synchro`).
static NOTES_ACTIVES: AtomicBool = AtomicBool::new(false);
static NOTES: Mutex<Option<Notes>> = Mutex::new(None);

fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

unsafe fn rd<T: Copy>(a: usize) -> T {
    std::ptr::read_unaligned(a as *const T)
}

fn avec_notes<R>(f: impl FnOnce(&mut Notes) -> R) -> R {
    let mut g = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Notes::default))
}

/// Les crochets sont-ils posés ?
#[allow(dead_code)]
pub fn installed() -> bool {
    POSE.load(Ordering::Relaxed)
}

/// Nouvelle partie (l'interface de la partie se charge).
pub fn new_game() {
    *NOTES.lock().unwrap_or_else(|e| e.into_inner()) = None;
    super::resynchro_volume::nouvelle_partie();
}

/// Les notes depuis le dernier appel, séparées par « ; » (vide sans elles), pour
/// `Civ6Proxy_SyncNotes`.
pub fn prendre() -> String {
    avec_notes(Notes::take)
}

/// Le nom du type de l'archive, « Control::Contract » par exemple.
unsafe fn nom_du_type(archive: usize) -> Option<String> {
    if archive == 0 {
        return None;
    }
    let (debut, fin) = (rd::<usize>(archive + NOM_DEBUT), rd::<usize>(archive + NOM_FIN));
    if debut == 0 || fin < debut || fin - debut > 128 {
        return None;
    }
    Some(String::from_utf8_lossy(std::slice::from_raw_parts(debut as *const u8, fin - debut)).into_owned())
}

unsafe extern "C" fn sur_controle(sync: usize, message: usize) -> u64 {
    let orig: unsafe extern "C" fn(usize, usize) -> u64 = std::mem::transmute(GESTIONNAIRE.load(Ordering::Relaxed));
    if message == 0 {
        return orig(sync, message);
    }
    let (joueur, test) = (rd::<i32>(message + MSG_JOUEUR), rd::<u8>(message + MSG_TEST) != 0);
    let notes = NOTES_ACTIVES.load(Ordering::Relaxed) && !test;
    super::reparation_synchro::debut(joueur, test);
    if notes {
        avec_notes(|n| n.begin(joueur));
    }
    let r = orig(sync, message);
    super::reparation_synchro::fin(r as u8 != 0);
    // Hors du verrou des notes : un rechargement de tout le monde peut partir d'ici.
    if let Some((joueur, archives, octets)) = notes.then(|| avec_notes(|n| n.end(r as u8 != 0))).flatten() {
        if DEBUG.load(Ordering::Relaxed) {
            log(&format!("sync notes: check of player {joueur}: {archives} archives repaired, {octets} bytes"));
        }
        super::resynchro_volume::apres_controle(joueur, archives, octets);
    }
    r
}

unsafe extern "C" fn sur_reparation(sync: usize, reparation: usize, serialiseur: usize, entree: usize, cle: u64, archive: usize) {
    let orig: super::reparation_synchro::DeltaFn = std::mem::transmute(REPARATION.load(Ordering::Relaxed));
    let creation: super::reparation_synchro::CreateFn = std::mem::transmute(CREATION.load(Ordering::Relaxed));
    let nom = nom_du_type(archive);
    if let Some(nom) = &nom {
        avec_notes(|n| n.differs(nom));
    }
    // La réparation convergente choisit ce qui part (delta complet, ou celui d'origine).
    super::reparation_synchro::delta(orig, Some(creation), sync, reparation, serialiseur, entree as *const _, cle, archive);
    let octets = if serialiseur == 0 {
        0
    } else {
        let taille: unsafe extern "C" fn(usize) -> u64 = std::mem::transmute(rd::<usize>(rd::<usize>(serialiseur) + TAILLE_SERIALISEUR));
        u64::from(taille(serialiseur) as u32)
    };
    avec_notes(|n| n.repaired(nom.as_deref(), octets));
}

unsafe extern "C" fn sur_insertion(table: usize, cle: usize) -> usize {
    let orig: unsafe extern "C" fn(usize, usize) -> usize = std::mem::transmute(INSERTION.load(Ordering::Relaxed));
    avec_notes(|n| n.one_sided(false));
    orig(table, cle)
}

unsafe extern "C" fn sur_creation(sync: usize, reparation: usize, serialiseur: usize, cle: u64, archive: usize) {
    let orig: unsafe extern "C" fn(usize, usize, usize, u64, usize) = std::mem::transmute(CREATION.load(Ordering::Relaxed));
    avec_notes(|n| n.one_sided(true));
    orig(sync, reparation, serialiseur, cle, archive)
}

/// L'appel réécrit : `bl` (arm64) ou `call rel32` (x86_64) de `at` vers `vers`, s'il est à portée.
fn appel(at: usize, vers: usize) -> Option<Vec<u8>> {
    if EST_X86 {
        patch::rel32_x86(0xe8, at, vers).map(|b| b.to_vec())
    } else {
        patch::branche(at, vers).map(|b| (u32::from_le_bytes(b) | 0x8000_0000).to_le_bytes().to_vec())
    }
}

/// L'appel d'origine en `at` vise-t-il `cible` ?
unsafe fn vise(at: usize, cible: usize) -> bool {
    if EST_X86 {
        patch::cible_rel32_x86(at, std::slice::from_raw_parts(at as *const u8, 5)) == Some(cible)
    } else {
        let mot = rd::<u32>(at);
        mot & 0xfc00_0000 == 0x9400_0000 && patch::cible_branche(at, mot) == Some(cible)
    }
}

/// Le code d'origine : à vérifier avant que `cache_synchro` ne réécrive son appel au hachage, dans
/// ce même gestionnaire (macos.rs l'appelle avant de poser l'un ou l'autre).
pub unsafe fn verifier(slide: isize) -> Result<(), String> {
    let image = |a: usize| (a as isize + slide) as usize;
    let e = &EXE;
    for g in std::iter::once(&e.gestionnaire).chain(e.appels.iter().map(|(_, g)| g)) {
        if fnv(std::slice::from_raw_parts(image(g.adresse) as *const u8, g.taille)) != g.empreinte {
            return Err(format!("unknown exe (function at {:#x}), not installed", g.adresse));
        }
    }
    for (site, g) in &e.appels {
        if !vise(image(*site), image(g.adresse)) {
            return Err(format!("unexpected call at {site:#x}, not installed"));
        }
    }
    Ok(())
}

/// `verifie` : ce que `verifier` a rendu sur le code d'origine.
pub unsafe fn installer(_mh: *const macho::MachHeader64, slide: isize, verifie: Result<(), String>) -> Result<(), String> {
    let cfg = lire().unwrap_or_default();
    let reparation = super::reparation_synchro::active();
    if actif_off(&cfg) || (!enabled(&cfg) && !reparation) {
        log("sync notes: not installed (actif=off, or sync_notes=off and reparation_synchro=off)");
        return Ok(());
    }
    NOTES_ACTIVES.store(enabled(&cfg), Ordering::Relaxed);
    DEBUG.store(cfg.lines().filter_map(|l| l.trim().strip_prefix("sync_notes=")).last().map(str::trim) == Some("debug"), Ordering::Relaxed);
    verifie?;
    let image = |a: usize| (a as isize + slide) as usize;
    let e = &EXE;
    // Les relais d'abord : rien n'est écrit tant que l'un d'eux manque.
    let portee = if EST_X86 { 1 << 30 } else { 120 << 20 };
    let crochets = [sur_reparation as *const () as usize, sur_insertion as *const () as usize, sur_creation as *const () as usize];
    let mut codes = Vec::new();
    for ((site, _), crochet) in e.appels.iter().zip(crochets) {
        let page = patch::executable_near(&patch::jump(crochet), image(*site), portee)?;
        codes.push(appel(image(*site), page).ok_or("relay out of range, not installed")?);
    }
    for (stat, (_, g)) in [&REPARATION, &INSERTION, &CREATION].into_iter().zip(&e.appels) {
        stat.store(image(g.adresse), Ordering::Relaxed);
    }
    let methode = patch::hook_with_trampoline_publie(image(e.gestionnaire.adresse), e.prologue, sur_controle as *const () as usize, &GESTIONNAIRE)?;
    for ((site, _), code) in e.appels.iter().zip(codes) {
        patch::write_code(image(*site), &code)?;
    }
    POSE.store(true, Ordering::Relaxed);
    log(&format!("sync notes: installed (macOS {}, {methode}){}", std::env::consts::ARCH, if NOTES_ACTIVES.load(Ordering::Relaxed) { "" } else { ", notes off" }));
    if reparation {
        log("sync repair: installed (macOS, through the sync notes hooks), mode FullDelta");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> Option<Vec<u8>> {
        let home = std::env::var_os("HOME")?;
        let p = std::path::Path::new(&home).join("Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS/Civ6_Exe_Child");
        std::fs::read(p).ok()
    }

    fn octets(b: &[u8], cpu: u32, a: usize, n: usize) -> Vec<u8> {
        let be = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let t = (0..be(4)).find_map(|i| (be(8 + 20 * i) as u32 == cpu).then(|| &b[be(16 + 20 * i)..be(16 + 20 * i) + be(20 + 20 * i)])).unwrap();
        let u32_ = |o: usize| u32::from_le_bytes(t[o..o + 4].try_into().unwrap()) as usize;
        let u64_ = |o: usize| u64::from_le_bytes(t[o..o + 8].try_into().unwrap()) as usize;
        let mut o = 32;
        for _ in 0..u32_(16) {
            if u32_(o) == 0x19 {
                let (vm, fo, fs) = (u64_(o + 24), u64_(o + 40), u64_(o + 48));
                if (vm..vm + fs).contains(&a) {
                    return t[fo + a - vm..fo + a - vm + n].to_vec();
                }
            }
            o += u32_(o + 4);
        }
        panic!("{a:#x} hors des segments");
    }

    fn mot(b: &[u8], a: usize) -> u32 {
        u32::from_le_bytes(octets(b, 0x0100_000c, a, 4).try_into().unwrap())
    }

    #[test]
    fn exe_des_deux_architectures() {
        let Some(b) = exe() else { return };
        for (cpu, e) in [(0x0100_000c, &ARM), (0x0100_0007, &X86)] {
            for g in std::iter::once(&e.gestionnaire).chain(e.appels.iter().map(|(_, g)| g)) {
                assert_eq!(fnv(&octets(&b, cpu, g.adresse, g.taille)), g.empreinte, "{cpu:#x} {:#x}", g.adresse);
            }
            for (site, g) in &e.appels {
                assert!((e.gestionnaire.adresse..e.gestionnaire.adresse + e.gestionnaire.taille).contains(site));
                let cible = if cpu == 0x0100_0007 {
                    patch::cible_rel32_x86(*site, &octets(&b, cpu, *site, 5))
                } else {
                    patch::cible_branche(*site, mot(&b, *site))
                };
                assert_eq!(cible, Some(g.adresse), "{cpu:#x} {site:#x}");
            }
        }
        // Après l'insertion : `str wzr, [x0, #0x10]` ; `movl $0, 0x10(%rax)`.
        assert_eq!(mot(&b, 0x1_00bd_c288), 0xb900_101f);
        assert_eq!(octets(&b, 0x0100_0007, 0x1_00c8_8ab1, 7), [0xc7, 0x40, 0x10, 0, 0, 0, 0]);
        // Drapeau de test et joueur : `ldrb w8, [x20, #0x39]` ; `movzbl 0x39(%rcx), %ecx`.
        assert_eq!(mot(&b, 0x1_00bd_bc44), 0x3940_e688);
        assert_eq!(octets(&b, 0x0100_0007, 0x1_00c8_82f6, 4), [0x0f, 0xb6, 0x49, 0x39]);
        // Nom de l'archive : `ldp x23, x8, [x8, #0x68]`.
        assert_eq!(mot(&b, 0x1_00bd_c3a8), 0xa946_a117);
        // Taille du sérialiseur : `ldr x8, [x8, #0x18]` ; `callq *0x18(%rax)`.
        assert_eq!(mot(&b, 0x1_00bd_d010), 0xf940_0d08);
        assert_eq!(octets(&b, 0x0100_0007, 0x1_00c8_9b71, 3), [0xff, 0x50, 0x18]);
        // Prologue x86_64 recopié : push × 7, sub rsp, 0x468 (20 octets).
        assert_eq!(octets(&b, 0x0100_0007, X86.gestionnaire.adresse, 20), [0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x81, 0xec, 0x68, 0x04, 0, 0]);
    }
}
