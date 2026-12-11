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
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

/// Tours entre deux rechargements de tout le monde déclenchés par le volume.
pub const PERIODE: i32 = 10;

/// Dépassements de suite d'un joueur avant de recharger tout le monde.
pub const CONTROLES: u32 = 2;
/// Tours entre deux dépassements qui se suivent. Un joueur parti entre-temps ne repart de zéro que
/// si son retour vient plus de [`ECART`] tours après son dernier dépassement ; sinon le dépassement
/// de son contrôle de retour est le deuxième de suite, et tout le monde recharge.
pub const ECART: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seuils {
    pub actif: bool,
    pub octets: u64,
    pub archives: u32,
}

impl Default for Seuils {
    fn default() -> Self {
        Seuils { actif: true, octets: 500 * 1024, archives: 30 }
    }
}

/// Les réglages (dernière occurrence de chaque clé).
pub fn seuils(cfg: &str) -> Seuils {
    let mut s = Seuils::default();
    for l in cfg.lines().map(str::trim) {
        if let Some(v) = l.strip_prefix("resynchro_volume=") {
            s.actif = v.trim() != "off";
        } else if let Some(v) = l.strip_prefix("resynchro_volume_ko=") {
            if let Ok(n) = v.trim().parse::<u64>() {
                s.octets = n.max(1) * 1024;
            }
        } else if let Some(v) = l.strip_prefix("resynchro_volume_archives=") {
            if let Ok(n) = v.trim().parse::<u32>() {
                s.archives = n.max(1);
            }
        }
    }
    s
}

pub fn depasse(s: &Seuils, octets: u64, archives: u32) -> bool {
    s.actif && (octets >= s.octets || archives >= s.archives)
}

/// Dépassements de suite par joueur : (tour du dernier, nombre).
#[derive(Default, Debug)]
pub struct Suites(HashMap<i32, (i32, u32)>);

impl Suites {
    /// Un contrôle du joueur au tour `tour` ; rend ses dépassements de suite, celui-ci compris (zéro
    /// sous les seuils).
    pub fn noter(&mut self, joueur: i32, tour: i32, depasse: bool) -> u32 {
        let avant = self.0.remove(&joueur);
        if !depasse {
            return 0;
        }
        let n = avant.filter(|&(t, _)| (0..=ECART).contains(&(tour - t))).map_or(0, |(_, n)| n) + 1;
        self.0.insert(joueur, (tour, n));
        n
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Garde {
    /// Tour du dernier rechargement déclenché ici.
    dernier: Option<i32>,
    /// La pause de cette période a été annoncée.
    annonce: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Recharger tout le monde.
    Recharger,
    /// Dépassement pendant la période : rien, annoncé (reprise au tour donné).
    Pause { reprise: i32 },
    /// Dépassement pendant une pause déjà annoncée : rien.
    Silence,
}

impl Garde {
    /// Un dépassement au tour `tour`.
    pub fn decider(&mut self, tour: i32) -> Decision {
        let Some(t) = self.dernier else { return Decision::Recharger };
        if tour < t {
            *self = Garde::default();
            return Decision::Recharger;
        }
        if tour - t >= PERIODE {
            return Decision::Recharger;
        }
        if std::mem::replace(&mut self.annonce, true) {
            Decision::Silence
        } else {
            Decision::Pause { reprise: t + PERIODE }
        }
    }

    /// Le rechargement a démarré.
    pub fn recharge(&mut self, tour: i32) {
        *self = Garde { dernier: Some(tour), annonce: false };
    }
}

static TOUR: AtomicI32 = AtomicI32::new(-1);
static GARDE: Mutex<Garde> = Mutex::new(Garde { dernier: None, annonce: false });
static SUITES: Mutex<Option<Suites>> = Mutex::new(None);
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
    *SUITES.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Fin d'un contrôle de fin de tour traité par l'hôte (`sync_notes`) : `archives` réparées pour
/// `joueur`, `octets` de deltas.
pub fn apres_controle(joueur: i32, archives: u32, octets: u64) {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    let s = seuils(&cfg);
    let tour = TOUR.load(Ordering::Relaxed);
    let suite = SUITES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Suites::default)
        .noter(joueur, tour, depasse(&s, octets, archives));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reglages() {
        assert_eq!(seuils(""), Seuils::default());
        let s = seuils("resynchro_volume_ko=800\nresynchro_volume_archives=50\nresynchro_volume_ko=abc\n");
        assert_eq!(s, Seuils { actif: true, octets: 800 * 1024, archives: 50 });
        assert!(!seuils("resynchro_volume=off\r\n").actif);
        assert!(seuils("resynchro_volume=off\nresynchro_volume=on\n").actif, "la dernière occurrence l'emporte");
    }

    /// Les cas des rapports : un joueur sain ne déclenche rien, le joueur 6 de BGE-2890AC si.
    #[test]
    fn seuils_des_rapports() {
        let s = Seuils::default();
        assert!(!depasse(&s, 16 * 1024, 10), "joueur sain au plus haut observé");
        assert!(depasse(&s, 5_800 * 1024, 80), "joueur 6, chaque tour");
        assert!(depasse(&s, 7_240 * 1024, 107), "joueur 6, tour du retour");
        assert!(depasse(&s, 100 * 1024, 30), "beaucoup de petites archives");
        assert!(!depasse(&Seuils { actif: false, ..s }, 9_000 * 1024, 200));
    }

    /// Une grosse réparation suivie d'un petit contrôle ne compte pas ; deux de suite, si. Chaque joueur
    /// a son compte.
    #[test]
    fn deux_controles_de_suite() {
        let mut s = Suites::default();
        assert_eq!(s.noter(1, 5, true), 1);
        assert_eq!(s.noter(1, 6, false), 0);
        assert_eq!(s.noter(1, 7, true), 1);
        assert_eq!(s.noter(2, 7, true), 1, "un autre joueur");
        assert_eq!(s.noter(1, 8, true), CONTROLES);
        assert_eq!(s.noter(2, 8, false), 0);
        assert_eq!(s.noter(1, 9, true), 3);
    }

    /// Plus de [`ECART`] tours après le dernier dépassement (joueur parti longtemps), ou une sauvegarde
    /// plus ancienne : un premier dépassement.
    #[test]
    fn depassements_eloignes() {
        let mut s = Suites::default();
        assert_eq!(s.noter(1, 20, true), 1);
        assert_eq!(s.noter(1, 21 + ECART, true), 1);
        assert_eq!(s.noter(1, 10, true), 1);
        assert_eq!(s.noter(1, 10 + ECART, true), 2);
    }

    #[test]
    fn un_rechargement_par_periode() {
        let mut g = Garde::default();
        assert_eq!(g.decider(55), Decision::Recharger);
        g.recharge(55);
        // La partie rechargée dépasse encore deux contrôles de suite : pause annoncée une fois.
        assert_eq!(g.decider(55), Decision::Pause { reprise: 65 });
        assert_eq!(g.decider(56), Decision::Silence);
        assert_eq!(g.decider(64), Decision::Silence);
        // Fin de la période : un nouveau rechargement possible, puis une nouvelle pause.
        assert_eq!(g.decider(65), Decision::Recharger);
        g.recharge(65);
        assert_eq!(g.decider(66), Decision::Pause { reprise: 75 });
    }

    #[test]
    fn tour_plus_petit_remet_a_zero() {
        let mut g = Garde::default();
        g.recharge(80);
        assert_eq!(g.decider(12), Decision::Recharger, "autre partie ou sauvegarde plus ancienne");
        assert_eq!(g, Garde::default());
    }
}
