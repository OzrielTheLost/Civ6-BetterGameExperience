//! Hôte seulement : un humain de cette version rejoint une partie en cours sans tous les bits des
//! correctifs POL du verdict (un Mac qui ne les pose pas tous). Sa machine calcule sans ceux-là : sa
//! partie se désynchroniserait à chaque tour. Les baisser pour tous demande de le faire au même point
//! de la simulation sur chaque machine : ce point est un rechargement de tout le monde (`reload_all`).
//!
//! `partie.lua` baisse le verdict des bits, le diffuse, puis appelle `Civ6Proxy_BaisserBitsPol()`.
//! L'hôte fait recharger tout le monde au prochain contrôle de fin de tour qu'il traite
//! (`sync_notes`). Chaque machine relit les bits à l'écran de chargement (`chargement.lua`), avant que
//! la partie soit lue : toutes repartent de la même copie, avec les mêmes bits. Les autres correctifs
//! POL restent actifs.
//!
//! Pas tant qu'un joueur d'une autre version de BGE est connecté : le rechargement de tout le monde de
//! la 0.15.0 peut oublier la vérification de la partie chargée, et l'hôte l'attendrait jusqu'au départ
//! de ce joueur. `partie.lua` le note alors seulement au journal.
//!
//! Les bits baissent au premier rechargement de tout le monde lancé après la décision, quel que soit
//! son chemin (objets d'un seul côté, volume, ou celui-ci). Tant qu'il ne peut pas partir (hors du
//! tour de synchro, d'autres joueurs encore en chargement, rechargements du tour épuisés), chaque
//! contrôle suivant réessaie. Sans `reload_all` sur l'hôte, rien n'est demandé. Une partie chargée
//! oublie la demande.

use crate::log;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

static EN_ATTENTE: AtomicBool = AtomicBool::new(false);
/// Dernier (tour, état) journalisé pour un rechargement impossible : une ligne par tour et par état.
static DIT: AtomicI64 = AtomicI64::new(-1);

/// `Civ6Proxy_BaisserBitsPol()` → 1 si l'hôte fera recharger tout le monde pour baisser les bits des
/// correctifs POL, 0 s'il ne le peut pas (`reload_all` coupé ou non posé, correctifs POL coupés).
pub(crate) unsafe extern "C-unwind" fn lua_baisser(l: *mut c_void) -> i32 {
    let Some(h) = crate::options::hks() else { return 0 };
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    let oui = crate::reload_all::host_ready(&cfg) && crate::salon::pol_actifs();
    if oui && !EN_ATTENTE.swap(true, Ordering::Relaxed) {
        DIT.store(-1, Ordering::Relaxed);
        log("POL bits lowered: the host reloads everyone at the next turn-end check; every machine takes the lowered bits at that load");
    }
    (h.push_integer)(l, oui as i32);
    1
}

/// Ce que l'hôte fait d'une demande en attente, selon l'état de `reload_all` pour ce contrôle.
#[derive(Debug, PartialEq, Eq)]
enum Suite {
    /// Lancer le rechargement de tout le monde.
    Recharger,
    /// Correctifs POL coupés sur l'hôte : plus de bits à baisser.
    Oublier,
    /// Pas maintenant : un prochain contrôle réessaie.
    Attendre,
}

fn suite(etat: i32) -> Suite {
    match etat {
        crate::reload_all::CAN_START => Suite::Recharger,
        crate::reload_all::MIXED_VERSIONS => Suite::Oublier,
        _ => Suite::Attendre,
    }
}

/// Fin d'un contrôle de fin de tour traité par l'hôte (`sync_notes`), pour `joueur`.
pub fn apres_controle(joueur: i32) {
    if !EN_ATTENTE.load(Ordering::Relaxed) {
        return;
    }
    let tour = crate::resynchro_volume::tour();
    if tour < 0 {
        return;
    }
    let etat = unsafe { crate::reload_all::state_for(tour, joueur) };
    match suite(etat) {
        Suite::Recharger => {
            // `reload_all::start` appelle `rechargement_lance`, qui retire la demande.
            let r = unsafe { crate::reload_all::start_for(tour, joueur) };
            if r != crate::reload_all::CAN_START {
                log(&format!("POL bits lowered: turn {tour}: the reload of everyone did not start (state {r}), the next check tries again"));
            }
        }
        Suite::Oublier => {
            log("POL bits lowered: the POL fixes are off on the host, no reload needed");
            EN_ATTENTE.store(false, Ordering::Relaxed);
        }
        Suite::Attendre => {
            let cle = (i64::from(tour) << 8) | i64::from(etat & 0xff);
            if DIT.swap(cle, Ordering::Relaxed) != cle {
                log(&format!("POL bits lowered: turn {tour}: no reload of everyone now (state {etat}), the next check tries again"));
            }
        }
    }
}

/// Un rechargement de tout le monde vient de partir (`reload_all::start`) : le verdict baissé est déjà
/// posé, chaque machine le lit à ce chargement.
pub fn rechargement_lance() {
    if EN_ATTENTE.swap(false, Ordering::Relaxed) {
        log("POL bits lowered: this reload of everyone lowers the POL bits on every machine");
    }
}

/// Une partie se charge (l'interface de la partie est chargée).
pub fn nouvelle_partie() {
    EN_ATTENTE.store(false, Ordering::Relaxed);
    DIT.store(-1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reload_all::*;

    #[test]
    fn only_a_reload_that_can_start_is_started() {
        assert_eq!(suite(CAN_START), Suite::Recharger);
        for etat in [NOT_POSSIBLE, RUNNING, GAVE_UP, OTHERS_RELOADING] {
            assert_eq!(suite(etat), Suite::Attendre, "state {etat}");
        }
        assert_eq!(suite(MIXED_VERSIONS), Suite::Oublier);
    }

    #[test]
    fn a_started_reload_ends_the_request() {
        EN_ATTENTE.store(true, Ordering::Relaxed);
        rechargement_lance();
        assert!(!EN_ATTENTE.load(Ordering::Relaxed));
        EN_ATTENTE.store(true, Ordering::Relaxed);
        nouvelle_partie();
        assert!(!EN_ATTENTE.load(Ordering::Relaxed));
    }
}
