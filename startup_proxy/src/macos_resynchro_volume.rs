//! Hôte seulement, sous macOS : le pendant de resynchro_volume.rs (voir son en-tête, ce qu'il
//! corrige et pourquoi). Mêmes règles (resynchro_volume_regle.rs), mêmes réglages
//! (`resynchro_volume=off`, `resynchro_volume_ko`, `resynchro_volume_archives`), mêmes lignes de
//! journal et même native pour `partie.lua` (`Civ6Proxy_ResyncVolume(tour)`, une chaîne).
//!
//! Le volume vient des notes de synchro (macos_sync_notes.rs, fin du contrôle d'un client) ; le
//! rechargement de tout le monde, de macos_reload.rs (`etat_pour`, `lancer_pour`).

use super::journal::log;
use super::options::{argument_n, lire, rendre, LuaCFn};
use super::reload;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

#[path = "resynchro_volume_regle.rs"]
mod regle;
use regle::{depasse, seuils, Decision, Garde, Suites, CONTROLES};

static TOUR: AtomicI32 = AtomicI32::new(-1);
static GARDE: Mutex<Garde> = Mutex::new(Garde::nouvelle());
static SUITES: Mutex<Suites> = Mutex::new(Suites::nouvelles());
/// Pour `partie.lua` : "R|joueur|archives|Ko" ou "P|joueur|archives|Ko|reprise", gardées à travers
/// le rechargement.
static ANNONCES: Mutex<Vec<String>> = Mutex::new(Vec::new());
const MAX_ANNONCES: usize = 16;

fn annoncer(a: String) {
    let mut g = ANNONCES.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() < MAX_ANNONCES {
        g.push(a);
    }
}

/// Une partie se charge (macos_sync_notes.rs) : ce qui a été réparé avant ne compte plus.
pub fn nouvelle_partie() {
    *SUITES.lock().unwrap_or_else(|e| e.into_inner()) = Suites::nouvelles();
}

/// Fin d'un contrôle de fin de tour traité par l'hôte : `archives` réparées pour `joueur`,
/// `octets` de deltas.
pub fn apres_controle(joueur: i32, archives: u32, octets: u64) {
    let cfg = lire().unwrap_or_default();
    let s = seuils(&cfg);
    let tour = TOUR.load(Ordering::Relaxed);
    let suite = SUITES.lock().unwrap_or_else(|e| e.into_inner()).noter(joueur, tour, depasse(&s, octets, archives));
    if suite == 0 {
        return;
    }
    let ko = octets / 1024;
    if tour < 0 || !reload::hote_pret(&cfg) {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired; no reload of everyone (turn unknown or reload_all unavailable)"));
        return;
    }
    if suite < CONTROLES {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour}: the host reloads everyone only if the next check is also over the limit"));
        return;
    }
    let etat = unsafe { reload::etat_pour(tour, joueur) };
    if etat == reload::JOUEUR_PARTI {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour}; a player left during this turn: no reload of everyone"));
        return;
    }
    if etat != reload::PEUT_LANCER {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired; reload of everyone not possible now (state {etat})"));
        return;
    }
    let mut garde = GARDE.lock().unwrap_or_else(|e| e.into_inner());
    match garde.decider(tour) {
        Decision::Recharger => {
            let r = unsafe { reload::lancer_pour(tour, joueur) };
            if r == reload::PEUT_LANCER {
                garde.recharge(tour);
                log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour}: the host reloads everyone"));
                annoncer(format!("R|{joueur}|{archives}|{ko}"));
            } else {
                log(&format!("resync volume: player {joueur}: reload of everyone did not start (state {r})"));
            }
        }
        Decision::Pause { reprise } => {
            log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired again at turn {tour}, after the reload of everyone: no automatic reload before turn {reprise}"));
            annoncer(format!("P|{joueur}|{archives}|{ko}|{reprise}"));
        }
        Decision::Silence => {
            log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour} (paused)"));
        }
    }
}

/// `Civ6Proxy_ResyncVolume(tour)` : note le tour ; rend les annonces depuis le dernier appel,
/// séparées par ";" (vide sans rien). Le tour arrive en nombre ou en texte : `argument_n` rend
/// les deux en texte.
unsafe extern "C-unwind" fn lua_resync(l: *mut c_void) -> c_int {
    if let Some(t) = argument_n(l, 1).trim().parse::<f64>().ok() {
        TOUR.store(t as i32, Ordering::Relaxed);
    }
    let annonces = std::mem::take(&mut *ANNONCES.lock().unwrap_or_else(|e| e.into_inner())).join(";");
    rendre(l, &annonces)
}

/// Native de `partie.lua`, posée avec celles de macos_reload.rs.
pub(crate) const NATIVES_PARTIE: [(LuaCFn, &str); 1] = [(lua_resync, "Civ6Proxy_ResyncVolume\0")];
