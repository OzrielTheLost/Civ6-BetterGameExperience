//! `messages_retenus` (messages_retenus.rs, voir son en-tête) sous macOS : la boucle qui vide la file
//! des messages de GameCore s'arrête tant que l'export `BgdEvenementsEnAttente` du chargeur
//! (startup_proxy/src/macos_attente_ecouteurs.rs) le demande. Correctif POL à bit
//! (`POL_BIT_ATTENTE_ECOUTEURS`, version.rs) pas encore essayé avec un PC : posé seulement avec
//! `macos_essai=on`, ou une fois son bit dans `MAC_SANS_ESSAI` (`poser_essais`, macos.rs), et
//! appliqué d'après le chargeur, qui ne retient rien sans ce bit ou hors réseau.
//!
//! Retrouvé dans GameCore_XP2 arm64 (Civ6 Aspyr 1.4.6), adresses relatives à l'image :
//! `ProcessMessages` `0x848ba0` (Windows `1800372f0`, même constante `0x9ea4c222` après chaque
//! message). Elle compte les messages de la liste, puis `cbnz w8` (`0x848bec`) va au traitement du
//! premier (`0x848bfc`), ou à la sortie (`0x848c70`, l'épilogue). Ce `cbnz` devient un `b` vers un
//! relais qui refait le test, demande au chargeur s'il faut retenir le message, et sort si oui : le
//! message reste en tête, la tâche suivante le prendra. Aucun registre volatil n'est vivant à ce
//! point (le traitement recharge les siens, l'épilogue ne lit que la pile) ; `x30`, que l'appel
//! écrase, a été rangé par le prologue. La fonction est vérifiée entière (empreinte FNV-1a) avant
//! l'écriture.
//!
//! Les comptes du chargeur repartent de zéro à chaque nouvelle partie (`nouvelle_partie`, appelée par
//! le détour de `DllCreateGameContext`, drop_slot_mac.rs) : le correctif demande ce détour. Pas encore
//! porté en x86_64 (Rosetta, Mac Intel). Journal : `messages retenus (macos_essai) : …`.

// En x86_64, seuls `nouvelle_partie` et les tests servent.
#![cfg_attr(target_arch = "x86_64", allow(dead_code))]

use std::ffi::{c_char, c_void, CStr};

extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

/// `ProcessMessages`, entière.
const BOUCLE: usize = 0x84_8ba0;
const TAILLE: usize = 0xfc;
const EMPREINTE: u64 = 0x5023_fa09_9029_a65a;
/// `cbnz w8, #0x848bfc` : le test remplacé, le traitement d'un message, et la sortie de la boucle.
const TEST: usize = 0x84_8bec;
const TEST_MOT: u32 = 0x3500_0088;
const SUITE: usize = 0x84_8bfc;
const SORTIE: usize = 0x84_8c70;

/// Un export du chargeur (injecté par `DYLD_INSERT_LIBRARIES`, donc visible de tous), ou 0.
fn export(nom: &CStr) -> usize {
    unsafe { dlsym(RTLD_DEFAULT, nom.as_ptr()) as usize }
}

/// Nouvelle partie (le détour de `DllCreateGameContext`) : les comptes du chargeur repartent de zéro.
/// Sans l'export (chargeur plus ancien), rien.
pub fn nouvelle_partie() {
    let f = export(c"BgdEvenementsNouvellePartie");
    if f != 0 {
        let f: extern "C" fn() = unsafe { std::mem::transmute(f) };
        f();
    }
}

fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Le relais : `cbz w8, sortie ; ldr x16, =retenir ; blr x16 ; cbnz w0, sortie ; ldr x16, =suite ;
/// br x16 ; sortie: ldr x16, =sortie ; br x16`, puis les trois adresses.
fn relais(retenir: u64, suite: u64, sortie: u64) -> Vec<u8> {
    const LDR_X16: u32 = 0x5800_0010; // ldr x16, #(imm19 × 4)
    let mots: [u32; 8] = [
        0x3400_0008 | 6 << 5, // cbz w8, +0x18
        LDR_X16 | 7 << 5,     // ldr x16, [+0x20]
        0xd63f_0200,          // blr x16
        0x3500_0000 | 3 << 5, // cbnz w0, +0x18
        LDR_X16 | 6 << 5,     // ldr x16, [+0x28]
        0xd61f_0200,          // br x16
        LDR_X16 | 6 << 5,     // ldr x16, [+0x30]
        0xd61f_0200,          // br x16
    ];
    let mut v: Vec<u8> = mots.iter().flat_map(|m| m.to_le_bytes()).collect();
    for a in [retenir, suite, sortie] {
        v.extend_from_slice(&a.to_le_bytes());
    }
    v
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn installer(base: usize) -> Result<String, String> {
    if !super::drop_slot::nouvelle_partie_suivie() {
        return Err("détour de DllCreateGameContext absent (drop_slot), rien posé".into());
    }
    let retenir = export(c"BgdEvenementsEnAttente");
    if retenir == 0 {
        return Err("chargeur sans l'export BgdEvenementsEnAttente, rien posé".into());
    }
    if fnv(std::slice::from_raw_parts((base + BOUCLE) as *const u8, TAILLE)) != EMPREINTE {
        return Err(format!("GameCore inattendu (ProcessMessages en {BOUCLE:#x}), rien posé"));
    }
    let code = relais(retenir as u64, (base + SUITE) as u64, (base + SORTIE) as u64);
    let p = super::patch::executable_near(&code, base + TEST, 120 << 20)?;
    let saut = super::patch::branche(base + TEST, p).ok_or("page hors de portée, rien posé")?;
    let methode = super::patch::write_code(base + TEST, &saut)?;
    Ok(format!("la file des messages attend les écouteurs Lua des événements suivis (test {TEST:#x}) ({methode})"))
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

    /// Les branchements du relais, depuis sa propre adresse.
    #[test]
    fn relais_arm64() {
        let c = relais(0x1111, 0x2222, 0x3333);
        assert_eq!(c.len(), 0x38);
        let mot = |o: usize| u32::from_le_bytes(c[o..o + 4].try_into().unwrap());
        let cible = |o: usize| o + ((mot(o) >> 5) & 0x7_ffff) as usize * 4;
        let adresse = |o: usize| u64::from_le_bytes(c[o..o + 8].try_into().unwrap());
        assert_eq!((mot(0) & 0xff00_001f, cible(0)), (0x3400_0008, 0x18), "cbz w8");
        assert_eq!((mot(0xc) & 0xff00_001f, cible(0xc)), (0x3500_0000, 0x18), "cbnz w0");
        assert_eq!(adresse(cible(4)), 0x1111);
        assert_eq!(adresse(cible(0x10)), 0x2222);
        assert_eq!(adresse(cible(0x18)), 0x3333);
        assert_eq!((mot(8), mot(0x14), mot(0x1c)), (0xd63f_0200, 0xd61f_0200, 0xd61f_0200));
    }

    /// La boucle, son test, la constante qui suit chaque message, et la sortie (l'épilogue).
    #[test]
    fn boucle_du_gamecore_arm64() {
        let Some(b) = gamecore() else { return };
        let t = super::super::macho::tranche_arm64(&b).expect("tranche arm64");
        assert_eq!(fnv(&t[BOUCLE..BOUCLE + TAILLE]), EMPREINTE);
        let mot = |a: usize| u32::from_le_bytes(t[a..a + 4].try_into().unwrap());
        assert_eq!(mot(TEST), TEST_MOT);
        assert_eq!(TEST + ((TEST_MOT >> 5) & 0x7_ffff) as usize * 4, SUITE);
        assert_eq!((mot(0x84_8c58), mot(0x84_8c5c)), (0x5298_4440, 0x72b3_d480), "mov w0, #0x9ea4c222");
        assert_eq!(mot(SORTIE), 0xa945_7bfd, "ldp x29, x30, [sp, #0x50]");
        assert_eq!(mot(0x84_8bf8), 0x3400_03c8, "cbz w8, sortie (liste vide)");
    }
}
