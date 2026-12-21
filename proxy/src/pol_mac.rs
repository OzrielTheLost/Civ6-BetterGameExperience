//! État des correctifs POL et de la protection des départs sous macOS, le pendant de pol.rs : les
//! exports `BgdPolActifs`, `BgdDepartsActifs` et `BgdPolBits` du chargeur
//! (startup_proxy/src/macos_pol.rs), injecté par `DYLD_INSERT_LIBRARIES`, donc visibles de tous.
//! Chargeur absent : tout est coupé.

use super::journal::log;
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering};

/// Export `BgdPolActifs` : 0 pas encore cherché, 1 absent, sinon son adresse.
static EXPORT: AtomicUsize = AtomicUsize::new(0);
/// Dernier état journalisé : 2 inconnu, puis 0 ou 1.
static LAST: AtomicU8 = AtomicU8::new(2);
/// Export `BgdDepartsActifs` : 0 pas encore cherché, 1 absent, sinon son adresse.
static DEPARTS: AtomicUsize = AtomicUsize::new(0);
/// Dernier état de la protection des départs journalisé : 2 inconnu, puis 0 ou 1.
static LAST_DEPARTS: AtomicU8 = AtomicU8::new(2);
/// Export `BgdPolBits` : 0 pas encore cherché, 1 absent, sinon son adresse.
static BITS: AtomicUsize = AtomicUsize::new(0);
/// Derniers bits journalisés (`u32::MAX` : aucun).
static LAST_BITS: AtomicU32 = AtomicU32::new(u32::MAX);

extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

pub fn actifs() -> bool {
    let mut p = EXPORT.load(Ordering::Relaxed);
    if p == 0 {
        let f = unsafe { dlsym(RTLD_DEFAULT, c"BgdPolActifs".as_ptr()) };
        p = if f.is_null() { 1 } else { f as usize };
        if p == 1 {
            log("pol : chargeur absent, correctifs POL coupés");
        }
        EXPORT.store(p, Ordering::Relaxed);
    }
    if p == 1 {
        return false;
    }
    let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(p) };
    let on = f() != 0;
    // Lecture d'abord : appelée depuis les fils de l'IA, une écriture à chaque appel ferait passer
    // la ligne de cache d'un cœur à l'autre.
    if LAST.load(Ordering::Relaxed) != on as u8 && LAST.swap(on as u8, Ordering::Relaxed) != on as u8 {
        log(&format!("pol : correctifs POL {}", if on { "actifs" } else { "coupés" }));
    }
    on
}

/// Protection des départs (`drop_slot`, `absent_reactivation`), comme sous Windows : avec les
/// correctifs POL, ou quand tous les humains annoncent le même `NIVEAU_DEPARTS` sans avoir la même
/// version (export `BgdDepartsActifs` du chargeur, d'après le verdict de l'hôte, salon.lua). C'est
/// ce qui la rend active dans une partie entre PC et Mac où le Mac annonce une version
/// `-macos-partiel` (`macos_pol=off`) et où les correctifs POL sont coupés. Chargeur absent : coupée.
pub fn departs() -> bool {
    let pol = actifs();
    let on = pol || {
        let mut p = DEPARTS.load(Ordering::Relaxed);
        if p == 0 {
            let f = unsafe { dlsym(RTLD_DEFAULT, c"BgdDepartsActifs".as_ptr()) };
            p = if f.is_null() { 1 } else { f as usize };
            DEPARTS.store(p, Ordering::Relaxed);
        }
        p != 1 && {
            let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(p) };
            f() != 0
        }
    };
    if LAST_DEPARTS.load(Ordering::Relaxed) != on as u8 && LAST_DEPARTS.swap(on as u8, Ordering::Relaxed) != on as u8 {
        log(&format!(
            "départs : protection des départs (niveau {}) {}",
            super::version::NIVEAU_DEPARTS,
            match (on, pol) {
                (false, _) => "coupée",
                (true, true) => "active (POL)",
                (true, false) => "active (même niveau des départs, POL coupés)",
            }
        ));
    }
    on
}

/// Le correctif POL du bit `bit` (`POL_BIT_*`, version.rs), porté sur le Mac mais pas encore essayé
/// avec un PC, est-il actif ? Comme sous Windows (`pol::bit`) : avec les correctifs POL, et seulement
/// si tous les humains de la partie ont ce correctif (export `BgdPolBits` du chargeur, qui n'en
/// garde que ceux que ce Mac pose : `macos_essai=on`, ou `MAC_SANS_ESSAI`). Chargeur absent ou sans cet
/// export : coupé.
#[allow(dead_code)] // sans correctif à bit porté dans cette version (en x86_64 par exemple)
pub fn bit(bit: u32) -> bool {
    let mut p = BITS.load(Ordering::Relaxed);
    if p == 0 {
        let f = unsafe { dlsym(RTLD_DEFAULT, c"BgdPolBits".as_ptr()) };
        p = if f.is_null() { 1 } else { f as usize };
        BITS.store(p, Ordering::Relaxed);
    }
    let bits = if p == 1 {
        0
    } else {
        let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(p) };
        f()
    };
    // Lecture d'abord, comme `actifs` : appelée depuis les fils de l'IA.
    if LAST_BITS.load(Ordering::Relaxed) != bits && LAST_BITS.swap(bits, Ordering::Relaxed) != bits {
        log(&format!("pol : bits des correctifs POL {bits} sur {}", super::version::POL_BITS));
    }
    bits & bit != 0
}
