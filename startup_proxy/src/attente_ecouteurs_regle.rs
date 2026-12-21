//! La règle de l'attente des écouteurs, commune à Windows (attente_ecouteurs.rs, voir son en-tête) et
//! à macOS (macos_attente_ecouteurs.rs) : les comptes des événements suivis, rangés dans la file par
//! le fil de la partie et distribués par celui de l'application, la réponse à GameCore avant chaque
//! message, quand passer outre une file gardée par une animation ou une fenêtre, et le bilan des
//! retenues que chaque portage journalise.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Le nombre d'événements suivis (`EVENEMENTS`, attente_ecouteurs.rs).
pub const N: usize = 3;
/// Au-delà sans distribution, une animation ou une fenêtre garde la file : l'application la vide
/// sans l'attendre (`passer`).
pub const DELAI_MS: u64 = 2000;
/// Au-delà sans distribution malgré cela, l'application ne vide plus la file : la partie repart.
pub const ABANDON_MS: u64 = ABANDON_DELAIS as u64 * DELAI_MS;
const ABANDON_DELAIS: u32 = 2;
/// Un bilan des retenues toutes les `BILAN_TOUS` retenues (et à la première).
const BILAN_TOUS: u64 = 200;

/// Les comptes des événements : rangés dans la file par le fil de la partie, distribués par celui
/// de l'application.
struct Comptes {
    ranges: [u64; N],
    distribues: [u64; N],
    /// Pas de retenue : aucune distribution vue, ou délai dépassé depuis la dernière.
    pause: bool,
    /// Début de la retenue en cours, et dernière distribution pendant celle-ci.
    debut: Option<Instant>,
    progres: Option<Instant>,
    /// La file se vide sans attendre ce qui la garde, jusqu'à ce que plus rien ne la garde.
    passe: bool,
}

impl Comptes {
    /// Au lancement et au début de chaque chargement : rien de rangé, aucune distribution vue.
    const NEUFS: Comptes = Comptes { ranges: [0; N], distribues: [0; N], pause: true, debut: None, progres: None, passe: false };

    /// Un événement suivi attend ses écouteurs.
    fn attend(&self) -> bool {
        !self.pause && (0..N).any(|e| self.ranges[e] > self.distribues[e])
    }
}

/// La réponse à GameCore avant un message.
#[derive(Debug, PartialEq)]
pub enum Issue {
    /// Rien n'attend.
    Libre,
    /// Des événements attendent leurs écouteurs : le message attend.
    Retenue,
    /// Les derniers événements sont distribués : fin d'une retenue de cette durée.
    Fin(Duration),
    /// Abandon : les messages repartent, plus de retenue jusqu'à la prochaine distribution.
    Delai,
}

/// La file des événements, même disposition dans les exe Windows et macOS. Dans son gestionnaire :
/// l'indice de la file active, et les files.
pub const FILE_ACTIVE: usize = 0x4;
pub const FILES: usize = 0x20;
const FILE_TAILLE: usize = 0x90;
/// Dans une file : ses deux tampons (adresse ; taille utilisée en `+10h`), le compte de leurs échanges
/// (son bit bas, inversé, donne celui des événements en cours), l'attente des événements en cours (0 :
/// aucune).
const TAMPON_TAILLE: usize = 0x18;
const TAMPON_UTILISE: usize = 0x10;
const ECHANGES: usize = 0x30;
const ATTENDRE: usize = 0x48;
/// Dans un événement : sa taille (en `+0`), et le compte de ce qui le garde en cours. L'en-tête
/// entier, que suivent les données.
const EVENEMENT_GARDES: usize = 0x44;
const EVENEMENT_ENTETE: usize = 0x50;

unsafe fn lire<T: Copy>(a: usize) -> T {
    std::ptr::read_unaligned(a as *const T)
}

/// Un événement en cours de la file est-il gardé (animation, fenêtre) ? Fil de l'application, qui seul
/// change le tampon des événements en cours.
unsafe fn gardee(file: usize) -> bool {
    let tampon = file + (!lire::<u32>(file + ECHANGES) & 1) as usize * TAMPON_TAILLE;
    let (debut, utilise) = (lire::<usize>(tampon), lire::<u32>(tampon + TAMPON_UTILISE) as usize);
    let mut i = 0;
    while debut != 0 && i + EVENEMENT_ENTETE <= utilise {
        if lire::<u32>(debut + i + EVENEMENT_GARDES) != 0 {
            return true;
        }
        i += (lire::<u32>(debut + i) as usize).max(EVENEMENT_ENTETE);
    }
    false
}

/// La réponse à l'application avant qu'elle vide la file.
#[derive(Debug, PartialEq)]
pub enum Passage {
    /// Comme le jeu : ce qui garde la file retient les événements suivants.
    Non,
    /// Délai dépassé : la file se vide sans attendre ce qui la garde, à partir de maintenant.
    Debut,
    /// La même chose garde encore la file.
    Suite,
}

pub struct Attente {
    comptes: Mutex<Comptes>,
    delai: Duration,
}

impl Attente {
    pub const fn new(delai: Duration) -> Self {
        Attente { comptes: Mutex::new(Comptes::NEUFS), delai }
    }

    fn comptes(&self) -> std::sync::MutexGuard<'_, Comptes> {
        self.comptes.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Début d'un chargement : ce qu'une partie précédente a laissé en file n'est plus attendu,
    /// et rien n'est retenu avant la première distribution de celle-ci.
    pub fn remettre(&self) {
        *self.comptes() = Comptes::NEUFS;
    }

    /// Fil de la partie : l'événement `e` est rangé.
    pub fn range(&self, e: usize) {
        self.comptes().ranges[e] += 1;
    }

    /// Fil de l'application : l'événement `e` est distribué (ses écouteurs ont tourné).
    pub fn distribue(&self, e: usize, maintenant: Instant) {
        let mut c = self.comptes();
        // Un appel direct du relais ne vient pas de la file : le compte ne dépasse pas ce qui a été rangé.
        if c.distribues[e] < c.ranges[e] {
            c.distribues[e] += 1;
        }
        c.pause = false;
        if c.debut.is_some() {
            c.progres = Some(maintenant);
        }
    }

    /// GameCore, avant chaque message : faut-il le retenir ? `actif` : correctifs POL en partie réseau.
    pub fn retenir(&self, actif: bool, maintenant: Instant) -> Issue {
        let mut c = self.comptes();
        if !actif {
            // Rien de ce qui a été rangé jusqu'ici ne sera attendu.
            c.distribues = c.ranges;
            c.passe = false;
        }
        if !c.attend() {
            c.progres = None;
            return c.debut.take().map_or(Issue::Libre, |d| Issue::Fin(maintenant.saturating_duration_since(d)));
        }
        let debut = *c.debut.get_or_insert(maintenant);
        let progres = *c.progres.get_or_insert(debut);
        if maintenant.saturating_duration_since(progres) >= self.delai * ABANDON_DELAIS {
            c.distribues = c.ranges;
            c.pause = true;
            c.debut = None;
            c.progres = None;
            return Issue::Delai;
        }
        Issue::Retenue
    }

    /// Fil de l'application, avant de vider la file : faut-il passer outre ce qui la garde ? `gardee` :
    /// un événement déjà distribué y est gardé en cours (animation, fenêtre), et bloque les suivants.
    /// Une fois le délai dépassé, oui jusqu'à ce que plus rien ne la garde : une fenêtre laissée
    /// ouverte coûte un délai, pas un par événement.
    pub fn passer(&self, gardee: bool, maintenant: Instant) -> Passage {
        let mut c = self.comptes();
        if !gardee {
            c.passe = false;
            return Passage::Non;
        }
        if c.passe {
            return Passage::Suite;
        }
        let depuis = if c.attend() { c.progres.or(c.debut) } else { None };
        if depuis.is_none_or(|d| maintenant.saturating_duration_since(d) < self.delai) {
            return Passage::Non;
        }
        c.passe = true;
        Passage::Debut
    }

    /// Fil de l'application, juste avant l'appel qui vide la file : applique `passer` à la file active.
    /// L'exe réécrit `ATTENDRE` avant chaque appel.
    pub unsafe fn avant_de_vider(&self, gestionnaire: usize, maintenant: Instant) -> Passage {
        let file = gestionnaire + FILES + lire::<u32>(gestionnaire + FILE_ACTIVE) as usize * FILE_TAILLE;
        let passage = self.passer(gardee(file), maintenant);
        if passage != Passage::Non {
            ((file + ATTENDRE) as *mut u8).write(0);
        }
        passage
    }
}

/// Bilan des retenues, journalisé de temps en temps.
pub struct Bilan {
    retenues: u64,
    total: Duration,
    max: Duration,
    passages: u64,
    delais: u64,
}

/// Ce qu'une issue donne à journaliser.
#[derive(Debug, PartialEq)]
pub enum Note {
    /// Le bilan : retenues finies, leur durée moyenne et la plus longue (ms), files vidées sans
    /// attendre ce qui les gardait, abandons.
    Bilan { retenues: u64, moyenne_ms: f64, max_ms: f64, passages: u64, delais: u64 },
    /// Un abandon.
    Delai,
}

impl Bilan {
    pub const NEUF: Bilan = Bilan { retenues: 0, total: Duration::ZERO, max: Duration::ZERO, passages: 0, delais: 0 };

    /// Compte une file vidée sans attendre ce qui la gardait.
    pub fn passage(&mut self) {
        self.passages += 1;
    }

    /// Compte l'issue ; rend le bilan à la première retenue finie puis toutes les `BILAN_TOUS`, et
    /// chaque abandon.
    pub fn noter(&mut self, issue: &Issue) -> Option<Note> {
        match issue {
            Issue::Libre | Issue::Retenue => None,
            Issue::Fin(d) => {
                self.retenues += 1;
                self.total += *d;
                self.max = self.max.max(*d);
                (self.retenues == 1 || self.retenues % BILAN_TOUS == 0).then(|| Note::Bilan {
                    retenues: self.retenues,
                    moyenne_ms: self.total.as_secs_f64() * 1000.0 / self.retenues as f64,
                    max_ms: self.max.as_secs_f64() * 1000.0,
                    passages: self.passages,
                    delais: self.delais,
                })
            }
            Issue::Delai => {
                self.delais += 1;
                Some(Note::Delai)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rien n'est retenu avant la première distribution ; ensuite, les messages attendent qu'un
    /// événement rangé soit distribué.
    #[test]
    fn messages_wait_for_the_listeners() {
        let a = Attente::new(Duration::from_secs(2));
        let t0 = Instant::now();
        a.range(0);
        assert_eq!(a.retenir(true, t0), Issue::Libre, "aucune distribution vue");
        a.distribue(0, t0);
        a.range(1);
        assert_eq!(a.retenir(true, t0), Issue::Retenue);
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(30)), Issue::Retenue);
        a.distribue(1, t0 + Duration::from_millis(40));
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(50)), Issue::Fin(Duration::from_millis(50)));
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(60)), Issue::Libre);
    }

    /// Correctifs inactifs : rien n'est retenu, et ce qui a été rangé entre-temps n'est pas attendu
    /// ensuite.
    #[test]
    fn nothing_held_while_inactive() {
        let a = Attente::new(Duration::from_secs(2));
        let t0 = Instant::now();
        a.distribue(2, t0);
        a.range(2);
        assert_eq!(a.retenir(false, t0), Issue::Libre);
        assert_eq!(a.retenir(true, t0), Issue::Libre);
    }

    /// Deux délais sans distribution : ce qui reste en file n'est plus attendu, et plus rien jusqu'à la
    /// prochaine distribution. Une distribution pendant la retenue repousse le délai.
    #[test]
    fn timeout_catches_up_and_pauses() {
        let a = Attente::new(Duration::from_millis(100));
        let t0 = Instant::now();
        a.distribue(2, t0);
        a.range(2);
        a.range(2);
        assert_eq!(a.retenir(true, t0), Issue::Retenue);
        a.distribue(2, t0 + Duration::from_millis(80));
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(150)), Issue::Retenue, "progrès à 80 ms");
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(279)), Issue::Retenue, "la file peut encore passer outre");
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(280)), Issue::Delai);
        a.range(2);
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(290)), Issue::Libre, "en pause");
        a.distribue(2, t0 + Duration::from_millis(300));
        let c = a.comptes();
        assert_eq!(c.distribues, c.ranges);
        assert!(!c.pause);
    }

    /// Une animation ou une fenêtre garde la file : passé le délai, elle se vide sans l'attendre, pour
    /// cet événement et les suivants, jusqu'à ce que plus rien ne la garde.
    #[test]
    fn held_queue_runs_after_the_timeout() {
        let a = Attente::new(Duration::from_millis(100));
        let t0 = Instant::now();
        let a_ms = |n| t0 + Duration::from_millis(n);
        a.distribue(2, t0);
        assert_eq!(a.passer(true, a_ms(500)), Passage::Non, "rien n'attend");
        a.range(2);
        assert_eq!(a.passer(true, a_ms(500)), Passage::Non, "GameCore n'est pas encore retenu");
        assert_eq!(a.retenir(true, a_ms(500)), Issue::Retenue);
        assert_eq!(a.passer(true, a_ms(599)), Passage::Non);
        assert_eq!(a.passer(false, a_ms(600)), Passage::Non, "rien ne garde la file : le jeu la vide");
        assert_eq!(a.passer(true, a_ms(600)), Passage::Debut);
        a.distribue(2, a_ms(601));
        assert_eq!(a.retenir(true, a_ms(602)), Issue::Fin(Duration::from_millis(102)));
        a.range(0);
        assert_eq!(a.retenir(true, a_ms(603)), Issue::Retenue);
        assert_eq!(a.passer(true, a_ms(604)), Passage::Suite, "la même fenêtre ne coûte pas un second délai");
        a.distribue(0, a_ms(605));
        assert_eq!(a.retenir(true, a_ms(606)), Issue::Fin(Duration::from_millis(3)));
        assert_eq!(a.passer(false, a_ms(700)), Passage::Non, "la fenêtre est fermée");
        a.range(0);
        assert_eq!(a.retenir(true, a_ms(701)), Issue::Retenue);
        assert_eq!(a.passer(true, a_ms(702)), Passage::Non, "une autre a son propre délai");
    }

    /// Une file en mémoire : le tampon des événements en cours est celui que le compte des échanges
    /// désigne, et un seul événement gardé, où qu'il soit, garde la file.
    #[test]
    fn held_events() {
        let evenement = |taille: usize, gardes: u32| {
            let mut e = vec![0u8; taille];
            e[..4].copy_from_slice(&(taille as u32).to_le_bytes());
            e[EVENEMENT_GARDES..EVENEMENT_GARDES + 4].copy_from_slice(&gardes.to_le_bytes());
            e
        };
        let libres = [evenement(0x50, 0), evenement(0x68, 0)].concat();
        let gardes = [evenement(0x68, 0), evenement(0x50, 0), evenement(0x70, 1)].concat();
        let file = |echanges: u32| {
            let mut f = vec![0u8; FILE_TAILLE];
            for (i, t) in [&libres, &gardes].into_iter().enumerate() {
                f[i * TAMPON_TAILLE..][..8].copy_from_slice(&(t.as_ptr() as usize).to_le_bytes());
                f[i * TAMPON_TAILLE + TAMPON_UTILISE..][..4].copy_from_slice(&(t.len() as u32).to_le_bytes());
            }
            f[ECHANGES..ECHANGES + 4].copy_from_slice(&echanges.to_le_bytes());
            f
        };
        unsafe {
            assert!(!gardee(file(1).as_ptr() as usize), "en cours : le premier tampon");
            assert!(gardee(file(2).as_ptr() as usize), "en cours : le second");
            assert!(gardee(file(0).as_ptr() as usize));
            assert!(!gardee(vec![0u8; FILE_TAILLE].as_ptr() as usize), "file jamais utilisée");
        }
    }

    /// Un appel direct du relais (hors file) ne compte pas d'avance pour un événement à venir.
    #[test]
    fn direct_calls_do_not_run_ahead() {
        let a = Attente::new(Duration::from_secs(2));
        let t0 = Instant::now();
        a.distribue(0, t0);
        a.distribue(0, t0);
        a.range(0);
        assert_eq!(a.retenir(true, t0), Issue::Retenue, "l'appel direct d'avant n'a pas compté");
    }

    /// Une partie quittée avec des événements en file, puis un nouveau chargement : la partie
    /// suivante ne les attend pas, et rien n'est retenu avant sa première distribution.
    #[test]
    fn each_load_starts_afresh() {
        let a = Attente::new(Duration::from_secs(2));
        let t0 = Instant::now();
        a.distribue(1, t0);
        a.range(1);
        a.range(2);
        assert_eq!(a.retenir(true, t0), Issue::Retenue);
        a.remettre();
        assert_eq!(a.retenir(true, t0), Issue::Libre, "rien de la partie quittée");
        a.range(0);
        assert_eq!(a.retenir(true, t0), Issue::Libre, "aucune distribution vue dans cette partie");
        a.distribue(0, t0);
        a.range(0);
        assert_eq!(a.retenir(true, t0), Issue::Retenue);
    }

    /// Le bilan à la première retenue finie, puis toutes les `BILAN_TOUS` ; chaque délai à part.
    #[test]
    fn summary_now_and_then() {
        let mut b = Bilan::NEUF;
        assert_eq!(b.noter(&Issue::Libre), None);
        assert_eq!(b.noter(&Issue::Retenue), None);
        assert_eq!(b.noter(&Issue::Delai), Some(Note::Delai));
        assert_eq!(b.noter(&Issue::Fin(Duration::from_millis(20))), Some(Note::Bilan { retenues: 1, moyenne_ms: 20.0, max_ms: 20.0, passages: 0, delais: 1 }));
        b.passage();
        for _ in 2..BILAN_TOUS {
            assert_eq!(b.noter(&Issue::Fin(Duration::from_millis(10))), None);
        }
        let Some(Note::Bilan { retenues, moyenne_ms, max_ms, passages, delais }) = b.noter(&Issue::Fin(Duration::from_millis(40))) else {
            panic!("pas de bilan à {BILAN_TOUS}")
        };
        assert_eq!((retenues, max_ms, passages, delais), (BILAN_TOUS, 40.0, 1, 1));
        assert!((moyenne_ms - (20.0 + 10.0 * (BILAN_TOUS - 2) as f64 + 40.0) / BILAN_TOUS as f64).abs() < 1e-9);
    }
}
