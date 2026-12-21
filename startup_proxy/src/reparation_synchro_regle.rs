//! Règles de `reparation_synchro`, communes à Windows (reparation_synchro.rs, qui dit le pourquoi)
//! et à macOS (macos_reparation_synchro.rs) : réglages, décision d'escalade, suivi des archives
//! désynchronisées d'un contrôle à l'autre.

use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Off,
    Count,
    Create,
    FullDelta,
    Ladder,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub mode: Mode,
    pub attempts: u32,
    pub max_per_check: u32,
    pub bench: Option<String>,
    pub bench_real: bool,
    pub bench_max: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { mode: Mode::FullDelta, attempts: 3, max_per_check: 32, bench: None, bench_real: false, bench_max: 4 }
    }
}

/// Lignes `clé=valeur`, la dernière l'emporte (comme `read_config` ailleurs dans BGE). Une valeur
/// inconnue laisse la valeur par défaut.
pub fn parse_config(text: &str) -> Config {
    let mut c = Config::default();
    for line in text.lines() {
        let Some((k, v)) = line.trim().split_once('=') else { continue };
        let v = v.trim();
        let num = |d: u32| v.parse::<u32>().unwrap_or(d);
        match k.trim() {
            "reparation_synchro" => {
                c.mode = match v {
                    "off" => Mode::Off,
                    "count" => Mode::Count,
                    "create" => Mode::Create,
                    "fulldelta" => Mode::FullDelta,
                    "ladder" => Mode::Ladder,
                    _ => c.mode,
                }
            }
            "reparation_synchro_essais" => c.attempts = num(c.attempts),
            "reparation_synchro_max" => c.max_per_check = num(c.max_per_check),
            "banc_synchro" => c.bench = (!v.is_empty()).then(|| v.to_ascii_lowercase()),
            "banc_synchro_reel" => c.bench_real = v == "on",
            "banc_synchro_max" => c.bench_max = num(c.bench_max),
            _ => {}
        }
    }
    c
}

// ---------------------------------------------------------------------------------------------
// Décision

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Stock,
    FullDelta,
    Create,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// Aucune variable modifiée, d'un côté ni de l'autre, ou des variables que rien ne marque (`loyaute`) :
    /// le delta ne réparerait pas tout.
    Empty,
    /// Déjà désynchronisée au contrôle précédent du même joueur.
    Consecutive,
}

/// Ce qu'il faut envoyer pour une archive désynchronisée. `streak` : contrôles de suite où cette
/// archive était désynchronisée (celui-ci compris) ; `escalated` : escalades déjà envoyées dans
/// cette série.
pub fn decide(mode: Mode, streak: u32, escalated: u32, empty: bool, attempts: u32, budget_left: bool) -> (Action, Option<Why>) {
    let why = if empty {
        Some(Why::Empty)
    } else if streak >= 2 {
        Some(Why::Consecutive)
    } else {
        None
    };
    if why.is_none() || escalated >= attempts || !budget_left {
        return (Action::Stock, why);
    }
    let action = match mode {
        Mode::Off => Action::Stock,
        Mode::Create => Action::Create,
        Mode::FullDelta | Mode::Count => Action::FullDelta,
        Mode::Ladder if escalated == 0 => Action::FullDelta,
        Mode::Ladder => Action::Create,
    };
    (action, why)
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Track {
    pub streak: u32,
    pub escalated: u32,
    /// La ligne d'abandon a été notée pour cette série.
    pub quiet: bool,
}

/// Archives désynchronisées au dernier contrôle traité, par (joueur, testSync).
#[derive(Default)]
pub struct State {
    prev: HashMap<(i32, bool), HashMap<u64, Track>>,
    cur: Option<(i32, bool, HashMap<u64, Track>, u32, u32)>, // joueur, test, archives, créations, deltas complets
}

impl State {
    pub fn begin(&mut self, player: i32, test: bool) {
        self.cur = Some((player, test, HashMap::new(), 0, 0));
    }

    /// Note un écart au contrôle en cours et rend son suivi, avant la décision de ce contrôle.
    pub fn mismatch(&mut self, key: u64) -> Track {
        let Some((p, t, seen, _, _)) = self.cur.as_mut() else { return Track { streak: 1, ..Track::default() } };
        let before = self.prev.get(&(*p, *t)).and_then(|m| m.get(&key)).copied().unwrap_or_default();
        let now = Track { streak: before.streak + 1, ..before };
        seen.insert(key, now);
        now
    }

    /// Marque la ligne d'abandon comme notée ; vrai la première fois dans une série.
    pub fn quiet(&mut self, key: u64) -> bool {
        let Some((_, _, seen, _, _)) = self.cur.as_mut() else { return false };
        seen.get_mut(&key).is_some_and(|t| !std::mem::replace(&mut t.quiet, true))
    }

    pub fn escalations(&self) -> u32 {
        self.cur.as_ref().map_or(0, |c| c.3 + c.4)
    }

    pub fn escalate(&mut self, key: u64, action: Action) {
        if let Some((_, _, seen, created, full)) = self.cur.as_mut() {
            if let Some(t) = seen.get_mut(&key) {
                t.escalated += 1;
            }
            match action {
                Action::Create => *created += 1,
                Action::FullDelta => *full += 1,
                Action::Stock => {}
            }
        }
    }

    /// Fin du gestionnaire de l'hôte. Un contrôle non traité (hôte pas prêt) reste dans la file et
    /// revient : il ne compte pas. Rend (joueur, test, archives désynchronisées, créations, deltas
    /// complets).
    pub fn end(&mut self, processed: bool) -> Option<(i32, bool, usize, u32, u32)> {
        let (p, t, seen, created, full) = self.cur.take()?;
        if !processed {
            return None;
        }
        let n = seen.len();
        self.prev.insert((p, t), seen);
        Some((p, t, n, created, full))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisions() {
        use Action::*;
        // Premier écart, avec des variables modifiées : le delta d'origine peut le réparer.
        assert_eq!(decide(Mode::Create, 1, 0, false, 3, true), (Stock, None));
        // Rien de modifié, d'un côté ni de l'autre : le delta d'origine ne porterait aucune variable.
        assert_eq!(decide(Mode::Create, 1, 0, true, 3, true), (Create, Some(Why::Empty)));
        // Deuxième contrôle de suite.
        assert_eq!(decide(Mode::Create, 2, 0, false, 3, true), (Create, Some(Why::Consecutive)));
        assert_eq!(decide(Mode::FullDelta, 2, 0, false, 3, true), (FullDelta, Some(Why::Consecutive)));
        // Ladder : delta complet d'abord, puis données de création.
        assert_eq!(decide(Mode::Ladder, 2, 0, false, 3, true).0, FullDelta);
        assert_eq!(decide(Mode::Ladder, 3, 1, false, 3, true).0, Create);
        // Le mode count annonce ce que ferait le mode par défaut, fulldelta (le détour ne l'envoie pas).
        assert_eq!(decide(Mode::Count, 2, 0, false, 3, true).0, FullDelta);
        // Abandon après `attempts` escalades, et respect du budget par contrôle.
        assert_eq!(decide(Mode::Create, 5, 3, false, 3, true), (Stock, Some(Why::Consecutive)));
        assert_eq!(decide(Mode::Create, 2, 0, false, 3, false), (Stock, Some(Why::Consecutive)));
    }

    #[test]
    fn streaks_per_player_and_kind() {
        let mut s = State::default();
        s.begin(1, false);
        assert_eq!(s.mismatch(0xaa).streak, 1);
        s.escalate(0xaa, Action::Create);
        assert_eq!(s.end(true), Some((1, false, 1, 1, 0)));
        // Un autre joueur, ou un contrôle de test, ne voit pas la vraie série du joueur 1.
        s.begin(2, false);
        assert_eq!(s.mismatch(0xaa).streak, 1);
        s.end(true);
        s.begin(1, true);
        assert_eq!(s.mismatch(0xaa).streak, 1);
        s.end(true);
        // De nouveau le joueur 1 : deuxième de suite, une escalade déjà envoyée.
        s.begin(1, false);
        assert_eq!(s.mismatch(0xaa), Track { streak: 2, escalated: 1, quiet: false });
        // Non traité (hôte pas prêt) : ne compte pas.
        assert_eq!(s.end(false), None);
        s.begin(1, false);
        assert_eq!(s.mismatch(0xaa).streak, 2);
        s.end(true);
        // Synchronisée à ce contrôle : la série s'arrête.
        s.begin(1, false);
        s.end(true);
        s.begin(1, false);
        assert_eq!(s.mismatch(0xaa), Track { streak: 1, escalated: 0, quiet: false });
    }

    #[test]
    fn settings() {
        assert_eq!(parse_config(""), Config::default());
        assert_eq!(Config::default().mode, Mode::FullDelta);
        let c = parse_config("actif=on\nreparation_synchro=ladder\nreparation_synchro_essais=5\nbanc_synchro=Player\nbanc_synchro_reel=on\nreparation_synchro=nonsense\n");
        assert_eq!(c.mode, Mode::Ladder);
        assert_eq!(c.attempts, 5);
        assert_eq!(c.bench.as_deref(), Some("player"));
        assert!(c.bench_real);
        assert_eq!(parse_config("reparation_synchro=off").mode, Mode::Off);
        assert_eq!(parse_config("banc_synchro=").bench, None);
    }

}
