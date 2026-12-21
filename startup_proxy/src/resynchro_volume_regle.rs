//! Règles de `resynchro_volume`, communes à Windows (resynchro_volume.rs, qui dit le pourquoi) et
//! à macOS (macos_resynchro_volume.rs) : seuils, dépassements de suite, garde d'un rechargement de
//! tout le monde par période.

use std::collections::BTreeMap;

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
pub struct Suites(BTreeMap<i32, (i32, u32)>);

impl Suites {
    /// Aucun dépassement encore (pour un `static`).
    pub const fn nouvelles() -> Suites {
        Suites(BTreeMap::new())
    }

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
    /// Aucune recharge encore (pour un `static`).
    pub const fn nouvelle() -> Garde {
        Garde { dernier: None, annonce: false }
    }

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
