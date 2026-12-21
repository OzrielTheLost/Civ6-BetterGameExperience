//! Hôte seulement : un joueur qui reçoit trop de réparations à un contrôle de synchro de fin de tour
//! fait recharger tout le monde (`reload_all`), au lieu de lui renvoyer chaque tour des archives qui
//! ne convergent pas.
//!
//! Rapports BGE-2890AC et BGE-AEA3D7 (`analyses/passage_de_tour_reseau`) : un joueur revenu en plein
//! tour recevait à chaque contrôle 5,5 à 5,9 Mo de deltas sur 74 à 83 archives (7,24 Mo et 107 au
//! tour de son retour), plus que la sauvegarde entière (4,18 Mo), pendant 30 tours, et la barrière
//! de synchro coûtait environ 45 s de plus par tour. Ces deltas sont surtout ceux du jeu : supprimer
//! `reparation_synchro` n'y changeait rien, et `reload_all` ne se déclenche que pour des objets d'un
//! seul côté. Un joueur sain reçoit 3 à 16 Ko par contrôle, et au plus une dizaine d'archives.
//!
//! **Seuils** (`rollover_proxy.cfg`, lus à chaque contrôle) : `resynchro_volume_ko=500` (Ko de deltas
//! envoyés au joueur à un contrôle) ou `resynchro_volume_archives=30` (archives réparées).
//! `resynchro_volume=off` coupe tout. Le volume est mesuré par `sync_notes` (taille de chaque delta
//! que le gestionnaire de l'hôte copie dans la réparation).
//!
//! **Deux contrôles de suite** : une grosse réparation qui a marché est suivie d'un petit contrôle, et
//! personne ne recharge. Seul un dépassement au contrôle suivant du même joueur dit qu'elle ne converge
//! pas. Un contrôle sous les seuils, une partie chargée ou plus de [`ECART`] tours entre les deux
//! remettent le compte à zéro.
//!
//! **Garde-fou** : au plus un rechargement de tout le monde par ce chemin tous les [`PERIODE`]
//! tours. Deux nouveaux dépassements de suite pendant la période ne rechargent rien : la période
//! devient une pause, annoncée une fois dans le chat avec le tour de reprise. Le compte repart de zéro
//! au chargement : le premier gros contrôle de la partie rechargée n'est qu'un premier dépassement.
//! Si un chargement recréait lui-même la divergence, on ne rechargerait donc pas en boucle.
//! Un rechargement déjà en cours (un autre joueur, ou le chemin des objets d'un seul côté) n'est ni
//! compté ni gêné. Pas de rechargement non plus au tour où un joueur est parti (BGE-9AAB65,
//! `reload_all::note_left`) : le contrôle tardif d'un client qui n'avait pas encore vu le départ
//! différait sur les unités du joueur parti, et le rechargement lancé pendant que les connexions
//! changeaient encore a fait exploser le salon. Le tour vient de `partie.lua` (`Civ6Proxy_ResyncVolume(tour)`) ; un tour plus
//! petit que celui du dernier rechargement (autre partie, sauvegarde plus ancienne) remet la garde
//! à zéro.

use crate::log;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

#[path = "resynchro_volume_regle.rs"]
mod regle;
pub use regle::*;

static TOUR: AtomicI32 = AtomicI32::new(-1);
static GARDE: Mutex<Garde> = Mutex::new(Garde::nouvelle());
static SUITES: Mutex<Suites> = Mutex::new(Suites::nouvelles());
/// Pour `partie.lua` : "R|joueur|archives|Ko" (rechargement lancé) ou "P|joueur|archives|Ko|reprise".
/// Gardées à travers le rechargement (le Lua de la partie rechargée les lit).
static ANNONCES: Mutex<Vec<String>> = Mutex::new(Vec::new());
const MAX_ANNONCES: usize = 16;

fn annoncer(a: String) {
    let mut g = ANNONCES.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() < MAX_ANNONCES {
        g.push(a);
    }
}

/// Une partie se charge (`sync_notes`) : ce qui a été réparé avant ne compte plus.
pub fn nouvelle_partie() {
    *SUITES.lock().unwrap_or_else(|e| e.into_inner()) = Suites::nouvelles();
}

/// Fin d'un contrôle de fin de tour traité par l'hôte (`sync_notes`) : `archives` réparées pour
/// `joueur`, `octets` de deltas.
pub fn apres_controle(joueur: i32, archives: u32, octets: u64) {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    let s = seuils(&cfg);
    let tour = TOUR.load(Ordering::Relaxed);
    let suite = SUITES.lock().unwrap_or_else(|e| e.into_inner()).noter(joueur, tour, depasse(&s, octets, archives));
    if suite == 0 {
        return;
    }
    let ko = octets / 1024;
    if tour < 0 || !crate::reload_all::host_ready(&cfg) {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired; no reload of everyone (turn unknown or reload_all unavailable)"));
        return;
    }
    if suite < CONTROLES {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour}: the host reloads everyone only if the next check is also over the limit"));
        return;
    }
    // Un rechargement en cours, ou impossible maintenant : ni compté, ni gêné.
    let etat = unsafe { crate::reload_all::state_for(tour, joueur) };
    if etat == crate::reload_all::PLAYER_LEFT {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired at turn {tour}; a player left during this turn: no reload of everyone"));
        return;
    }
    if etat != crate::reload_all::CAN_START {
        log(&format!("resync volume: player {joueur}: {archives} archive(s), {ko} KB repaired; reload of everyone not possible now (state {etat})"));
        return;
    }
    let mut garde = GARDE.lock().unwrap_or_else(|e| e.into_inner());
    match garde.decider(tour) {
        Decision::Recharger => {
            let r = unsafe { crate::reload_all::start_for(tour, joueur) };
            if r == crate::reload_all::CAN_START {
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

/// `Civ6Proxy_ResyncVolume(tour)` : note le tour en cours ; rend les annonces depuis le dernier
/// appel, séparées par ";" (vide sans rien).
pub(crate) unsafe extern "C-unwind" fn lua_resync(l: *mut c_void) -> i32 {
    let Some(h) = crate::options::hks() else { return 0 };
    let mut len = 0usize;
    let texte = (h.to_lstring)(l, 1, &mut len);
    if !texte.is_null() {
        if let Some(t) = std::str::from_utf8(std::slice::from_raw_parts(texte.cast::<u8>(), len)).ok().and_then(|t| t.trim().parse::<f64>().ok()) {
            TOUR.store(t as i32, Ordering::Relaxed);
        }
    }
    let annonces = std::mem::take(&mut *ANNONCES.lock().unwrap_or_else(|e| e.into_inner())).join(";");
    crate::options::push_str(h, l, &annonces);
    1
}

/// Le tour noté par `partie.lua` (-1 avant le premier).
pub fn tour() -> i32 {
    TOUR.load(Ordering::Relaxed)
}
