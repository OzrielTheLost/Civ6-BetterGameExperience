//! Règle de l'analyse des villes, commune à Windows (analyse_villes.rs) et macOS
//! (analyse_villes_mac.rs) : le relevé de chaque gestionnaire au début du tour, ce que les tâches en
//! lisent, et le corps des relais que posent les deux. Les décalages (`Disposition`) et les fonctions
//! du jeu (`Jeu`) sont ceux de chaque GameCore. Voir l'en-tête d'analyse_villes.rs.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// Décalages d'un GameCore.
pub(crate) struct Disposition {
    /// Gestionnaire : liste de ses IA de ville, nœud suivant.
    pub liste: usize,
    pub suivant: usize,
    /// IA de ville : sa tâche, sa ville, l'aménagement qu'elle vise, ses fiches et leur nombre, les
    /// notes de ses quartiers (`m_districtEvaluations`) et leur nombre.
    pub tache: usize,
    pub ville: usize,
    pub amelioration: usize,
    pub fiches: usize,
    pub nb_fiches: usize,
    pub quartiers: usize,
    pub nb_quartiers: usize,
    /// Ville : son IA, son joueur (comme le lit la meilleure case), son identifiant.
    pub ia_ville: usize,
    pub joueur: usize,
    pub id: usize,
    /// Joueur : son IA de contrôle.
    pub controle: usize,
    /// Fiche d'une case : taille, emplacement de réservation, vue des notes des quartiers.
    pub fiche: usize,
    pub emplacement: usize,
    pub vue_quartiers: usize,
    /// Taille de l'IA de ville de remplacement : jusqu'au nombre des fiches.
    pub fausse_ia: usize,
}

/// Fonctions du jeu que lisent les relais.
pub(crate) struct Jeu {
    pub d: &'static Disposition,
    /// Meilleur score d'aménagement de la ville de cette IA, par les fonctions du jeu, comme dans sa
    /// boucle : None si elle ne vise rien ou n'a pas de case pour.
    pub valeur: unsafe fn(usize) -> Option<i32>,
    /// Le joueur d'un identifiant, 0 s'il est illisible.
    pub joueur_de: unsafe fn(i32) -> usize,
    /// Recherche d'un contrat (identifiant) dans une IA de contrôle : 0 s'il n'est pas vivant.
    pub contrat: unsafe fn(usize, i32) -> usize,
    /// Correctif actif : son bit des correctifs POL, en partie réseau.
    pub actif: fn() -> bool,
}

static RELEVES: Mutex<Releves> = Mutex::new(Releves::new());
/// Depuis le début de la partie : remises à zéro qui ont relevé des villes, tâches qui ont lu un relevé,
/// valeurs lues dans les relevés par les tâches, et hors des tâches, réservations lues par les tâches,
/// fiches d'autres villes lues dans les copies par les tâches. Une tâche compte ses lectures chez elle
/// et les ajoute à sa fin (pas d'écriture partagée à chaque lecture depuis les fils de travail).
static REMISES: AtomicU64 = AtomicU64::new(0);
static TACHES: AtomicU64 = AtomicU64::new(0);
static LUES: AtomicU64 = AtomicU64::new(0);
static HORS: AtomicU64 = AtomicU64::new(0);
static RESERVATIONS_LUES: AtomicU64 = AtomicU64::new(0);
static COPIES_LUES: AtomicU64 = AtomicU64::new(0);
/// Des vues des quartiers hors du tableau ont-elles déjà été signalées dans cette partie ?
static HORS_TABLEAU_SIGNALE: AtomicBool = AtomicBool::new(false);
/// Lu par le saut de la fiche d'une case d'une autre ville : 1 si le correctif est actif (posé à
/// l'entrée de chaque tâche, remis à zéro à chaque nouvelle partie).
pub(crate) static ECRIRE_51: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Relevé que lit la tâche en cours sur ce fil.
    static EN_COURS: RefCell<Option<Travail>> = const { RefCell::new(None) };
}

/// Une ville au début du tour, telle que la relève la remise à zéro de son gestionnaire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ville {
    /// Son IA de ville.
    pub ia: usize,
    /// Son joueur et son identifiant.
    pub joueur: i32,
    pub id: i32,
    /// L'IA de contrôle de son joueur, 0 si illisible.
    pub controle: usize,
    /// Meilleur score d'aménagement, None si elle ne vise rien ou n'a pas de case pour.
    pub valeur: Option<i32>,
}

/// Un joueur au début du tour.
#[derive(Debug)]
struct Releve {
    joueur: i32,
    /// Son IA de contrôle, que reçoivent les contrôles de réservation de ses villes.
    controle: usize,
    /// (IA de ville, identifiant de la ville, valeur).
    villes: Vec<(usize, i32, Option<i32>)>,
    /// La meilleure valeur de ses villes, None si aucune n'en a.
    meilleure: Option<i32>,
    /// Emplacements de réservation des cases de ses villes qu'un contrat vivant tenait, triés.
    reservees: Vec<usize>,
    /// Copie des fiches de ses villes : (IA de ville, identifiant de la ville, copie), triée par IA.
    fiches: Vec<(usize, i32, Fiches)>,
}

/// Valeur de la ville `ia`, d'identifiant `id`, dans le relevé : None si elle n'y est pas (une autre ville
/// a pu recevoir son IA pendant le tour) ou n'y a pas de case.
fn chercher(releve: &Releve, ia: usize, id: i32) -> Option<i32> {
    releve.villes.iter().find(|&&(c, i, _)| c == ia && i == id).and_then(|&(_, _, v)| v)
}

/// Le meilleur score après une ville de valeur `v`, comme la boucle du jeu (`cmovl` sous Windows,
/// `csel` sous macOS : comparaison signée ; une ville sans valeur ne change rien).
pub(crate) fn plus_grand(meilleur: i32, v: Option<i32>) -> i32 {
    match v {
        Some(v) if v > meilleur => v,
        _ => meilleur,
    }
}

/// Copie des fiches d'une ville au début du tour : les fiches, leur nombre, et les notes des quartiers
/// (`m_districtEvaluations`) que désigne la vue de chaque fiche, recopiées, la vue désignant la copie.
/// Le reste (emplacement de réservation, autres vues) désigne toujours la ville.
#[derive(Debug, Default)]
pub(crate) struct Fiches {
    octets: Vec<u8>,
    nombre: u32,
    /// Lu par le jeu seulement, par les vues des fiches copiées.
    #[allow(dead_code)]
    quartiers: Vec<u32>,
}

impl Fiches {
    /// `octets` : `nombre` fiches de `d.fiche` octets, dont la vue des quartiers (`d.vue_quartiers`)
    /// désigne `quartiers`, recopié de l'adresse `ancien`. Rend la copie, le nombre de vues
    /// re-désignées, et celui des vues hors du tableau (laissées telles quelles).
    pub(crate) fn copier(d: &Disposition, mut octets: Vec<u8>, nombre: u32, quartiers: Vec<u32>, ancien: usize) -> (Fiches, u32, u32) {
        let (nouveau, taille) = (quartiers.as_ptr() as usize, quartiers.len() * 4);
        let (mut dedans, mut dehors) = (0, 0);
        for k in 0..nombre as usize {
            let at = k * d.fiche + d.vue_quartiers;
            let Some(vue) = octets.get_mut(at..at + 8) else { break };
            let p = usize::from_le_bytes(vue.try_into().unwrap());
            if taille > 0 && p >= ancien && p < ancien + taille {
                vue.copy_from_slice(&(nouveau + (p - ancien)).to_le_bytes());
                dedans += 1;
            } else {
                dehors += 1;
            }
        }
        (Fiches { octets, nombre, quartiers }, dedans, dehors)
    }
}

/// Dernier relevé de chaque joueur.
#[derive(Debug)]
struct Releves {
    joueurs: BTreeMap<i32, Arc<Releve>>,
}

impl Releves {
    const fn new() -> Self {
        Releves { joueurs: BTreeMap::new() }
    }

    /// Remise à zéro d'un gestionnaire, dont la liste tient `villes` ; `reservees` : (joueur, emplacement
    /// tenu par un contrat vivant) ; `fiches` : (IA de ville, copie de ses fiches). Chaque joueur présent
    /// dans `villes` reçoit le relevé de ses villes, qui remplace le précédent (une tâche en cours garde le
    /// sien). Rend le nombre de villes relevées.
    fn relever(&mut self, villes: &[Ville], reservees: &[(i32, usize)], fiches: Vec<(usize, Fiches)>) -> usize {
        let mut par_joueur: BTreeMap<i32, Releve> = BTreeMap::new();
        let mut cle_de = BTreeMap::new();
        for v in villes {
            let r = par_joueur.entry(v.joueur).or_insert_with(|| Releve {
                joueur: v.joueur,
                controle: v.controle,
                villes: Vec::new(),
                meilleure: None,
                reservees: Vec::new(),
                fiches: Vec::new(),
            });
            r.villes.push((v.ia, v.id, v.valeur));
            r.meilleure = match (r.meilleure, v.valeur) {
                (Some(m), Some(x)) => Some(m.max(x)),
                (m, x) => m.or(x),
            };
            cle_de.insert(v.ia, (v.joueur, v.id));
        }
        for &(joueur, e) in reservees {
            if let Some(r) = par_joueur.get_mut(&joueur) {
                r.reservees.push(e);
            }
        }
        for (ia, f) in fiches {
            if let Some(&(joueur, id)) = cle_de.get(&ia) {
                if let Some(r) = par_joueur.get_mut(&joueur) {
                    r.fiches.push((ia, id, f));
                }
            }
        }
        for (joueur, mut r) in par_joueur {
            r.reservees.sort_unstable();
            r.reservees.dedup();
            r.fiches.sort_unstable_by_key(|&(ia, _, _)| ia);
            self.joueurs.insert(joueur, Arc::new(r));
        }
        villes.len()
    }

    /// Début de la tâche de la ville `ia` du joueur `joueur` : son dernier relevé, None s'il n'a pas été
    /// relevé depuis le début de la partie (ou du chargement).
    fn prendre(&self, joueur: i32, ia: usize) -> Option<Travail> {
        self.joueurs.get(&joueur).map(|releve| Travail {
            releve: releve.clone(),
            ia,
            lues: Cell::new(0),
            reservations: Cell::new(0),
            copies: Cell::new(0),
        })
    }

    /// Hors des tâches : valeur de la ville `ia`, d'identifiant `id`, dans le dernier relevé de son joueur
    /// `joueur` (None dedans si elle n'y est pas). None si le joueur n'a pas été relevé.
    fn de(&self, joueur: i32, ia: usize, id: i32) -> Option<Option<i32>> {
        self.joueurs.get(&joueur).map(|releve| chercher(releve, ia, id))
    }

    /// Correctif coupé : aucun relevé d'avant ne doit servir s'il revient dans la partie.
    fn vider(&mut self) {
        self.joueurs.clear();
    }
}

/// Ce que lit la tâche d'une ville d'un joueur relevé.
#[derive(Debug)]
struct Travail {
    releve: Arc<Releve>,
    /// IA de la ville de la tâche.
    ia: usize,
    /// Ses lectures dans le relevé : valeurs, réservations, fiches copiées.
    lues: Cell<u64>,
    reservations: Cell<u64>,
    copies: Cell<u64>,
}

fn compter(c: &Cell<u64>) {
    c.set(c.get() + 1);
}

impl Travail {
    /// Boucle de la note des charges sur les villes du joueur `joueur` (celui de la ville du nœud) : la
    /// meilleure valeur du relevé, quelle que soit la ville du nœud, puisque le maximum ne dépend pas des
    /// villes que la liste tient encore quand la tâche la parcourt. None pour un autre joueur (une autre
    /// tâche exécutée sur ce fil) : là, comme hors des tâches.
    fn boucle(&self, joueur: Option<i32>) -> Option<Option<i32>> {
        (joueur == Some(self.releve.joueur)).then(|| {
            compter(&self.lues);
            self.releve.meilleure
        })
    }

    /// Un contrôle de réservation de l'IA de contrôle `controle` : l'emplacement `e` était-il tenu par un
    /// contrat vivant au début du tour ? Non s'il n'est pas dans le relevé (une ville fondée ou prise
    /// pendant le tour). None pour l'IA de contrôle d'un autre joueur : là, la recherche du jeu.
    fn reservee(&self, controle: usize, e: usize) -> Option<bool> {
        (controle == self.releve.controle).then(|| {
            compter(&self.reservations);
            self.releve.reservees.binary_search(&e).is_ok()
        })
    }

    /// Fiches de la ville `ia` (du joueur `joueur`, d'identifiant `id`) que lit la tâche : None pour sa
    /// propre ville (elle les écrit elle-même, dans l'ordre) et pour la ville d'un autre joueur (comme le
    /// jeu) ; sinon la copie du début du tour (adresse, nombre), aucune fiche pour une ville absente du
    /// relevé.
    fn fiches_de(&self, ia: usize, joueur: i32, id: i32) -> Option<(usize, u32)> {
        if ia == self.ia || joueur != self.releve.joueur {
            return None;
        }
        compter(&self.copies);
        Some(match self.releve.fiches.binary_search_by_key(&ia, |&(c, _, _)| c) {
            Ok(i) if self.releve.fiches[i].1 == id => {
                let f = &self.releve.fiches[i].2;
                (f.octets.as_ptr() as usize, f.nombre)
            }
            _ => (0, 0),
        })
    }
}

/// Remet le relevé d'avant sur ce fil (une tâche peut en exécuter une autre pendant une attente).
struct Remise(Option<Travail>);

impl Drop for Remise {
    fn drop(&mut self) {
        let avant = self.0.take();
        EN_COURS.with(|c| *c.borrow_mut() = avant);
    }
}

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

/// Joueur et identifiant de la ville de l'IA de ville `ia`.
unsafe fn ville_de(d: &Disposition, ia: usize) -> Option<(i32, i32)> {
    let ville = rd::<usize>(ia + d.ville);
    (ville != 0).then(|| (rd::<i32>(ville + d.joueur), rd::<i32>(ville + d.id)))
}

/// Relais du corps de la boucle de la note des charges : le meilleur score après la ville du nœud
/// `noeud`. Dans une tâche de son joueur, la meilleure valeur du relevé ; ailleurs, la valeur de la ville
/// dans le dernier relevé de son joueur, ou comme le jeu.
pub(crate) unsafe fn ville(j: &Jeu, noeud: usize, meilleur: i32) -> i32 {
    let ia = rd::<usize>(rd::<usize>(noeud) + j.d.ia_ville);
    let cle = ville_de(j.d, ia);
    let v = match EN_COURS.with(|c| c.borrow().as_ref().and_then(|t| t.boucle(cle.map(|(joueur, _)| joueur)))) {
        Some(v) => v,
        None => {
            let hors = match ((j.actif)(), cle) {
                (true, Some((joueur, id))) => RELEVES.lock().unwrap_or_else(|e| e.into_inner()).de(joueur, ia, id),
                _ => None,
            };
            match hors {
                Some(v) => {
                    HORS.fetch_add(1, Ordering::Relaxed);
                    v
                }
                None => (j.valeur)(ia),
            }
        }
    };
    plus_grand(meilleur, v)
}

/// IA de contrôle du joueur `joueur`, 0 si le joueur est illisible.
unsafe fn controle_de(j: &Jeu, joueur: i32) -> usize {
    let p = (j.joueur_de)(joueur);
    if p == 0 {
        0
    } else {
        rd::<usize>(p + j.d.controle)
    }
}

/// Emplacements de réservation des cases de la ville `ia` qu'un contrat vivant tient, lus comme les
/// sites : la fiche, l'identifiant du contrat (-1 : aucun), puis sa recherche dans l'IA de contrôle
/// `controle` du joueur.
unsafe fn reservees(j: &Jeu, ia: usize, controle: usize) -> Vec<usize> {
    let d = j.d;
    let (fiches, n) = (rd::<usize>(ia + d.fiches), rd::<u32>(ia + d.nb_fiches) as usize);
    let mut r = Vec::new();
    if fiches == 0 || controle == 0 {
        return r;
    }
    for k in 0..n.min(1024) {
        let e = rd::<usize>(fiches + k * d.fiche + d.emplacement);
        if e == 0 || rd::<i32>(e) == -1 {
            continue;
        }
        if (j.contrat)(controle, rd::<i32>(e)) != 0 {
            r.push(e);
        }
    }
    r
}

/// Relais d'un contrôle de réservation de l'analyse (IA de contrôle, identifiant du contrat,
/// emplacement, que le saut du site ajoute) : dans une tâche du joueur de cette IA de contrôle,
/// l'emplacement comme au début du tour (1 s'il était tenu, 0 sinon) ; ailleurs, la recherche du jeu.
/// Les sites ne testent que zéro.
pub(crate) unsafe fn reservation(j: &Jeu, controle: usize, id: i32, e: usize) -> usize {
    if let Some(tenu) = EN_COURS.with(|c| c.borrow().as_ref().and_then(|t| t.reservee(controle, e))) {
        return tenu as usize;
    }
    (j.contrat)(controle, id)
}

/// Copie des fiches de la ville `ia`, au début du tour (voir `Fiches::copier`).
unsafe fn copier_fiches(d: &Disposition, ia: usize) -> (Fiches, u32, u32) {
    let (fiches, nombre) = (rd::<usize>(ia + d.fiches), rd::<u32>(ia + d.nb_fiches));
    if fiches == 0 || nombre == 0 || nombre > 1024 {
        return (Fiches::default(), 0, 0);
    }
    let octets = std::slice::from_raw_parts(fiches as *const u8, nombre as usize * d.fiche).to_vec();
    let (q, nq) = (rd::<usize>(ia + d.quartiers), rd::<u32>(ia + d.nb_quartiers) as usize);
    let quartiers = match q != 0 && nq <= 1 << 20 {
        true => std::slice::from_raw_parts(q as *const u32, nq).to_vec(),
        false => Vec::new(),
    };
    Fiches::copier(d, octets, nombre, quartiers, q)
}

/// Une fonction du jeu qui lit les fiches de l'IA de ville `ia` (meilleure case pour un quartier, case
/// à une caractéristique), `originale`, appelée par une tâche pour une autre ville de son joueur : elle
/// lit la copie du début du tour, par une IA de ville de remplacement (la ville, les fiches, leur
/// nombre : tout ce que ces deux fonctions lisent de l'IA de ville). Ailleurs, comme le jeu.
pub(crate) unsafe fn lire_fiches(j: &Jeu, ia: usize, originale: impl FnOnce(usize) -> usize) -> usize {
    let d = j.d;
    let cle = ville_de(d, ia);
    // Le relevé reste tenu pendant l'appel : la copie vit avec lui.
    let copie = EN_COURS.with(|c| {
        c.borrow().as_ref().and_then(|t| {
            let (joueur, id) = cle?;
            t.fiches_de(ia, joueur, id).map(|x| (t.releve.clone(), x))
        })
    });
    match copie {
        Some((_releve, (fiches, nombre))) => {
            let mut faux = vec![0u64; d.fausse_ia / 8];
            faux[d.ville / 8] = rd::<usize>(ia + d.ville) as u64;
            faux[d.fiches / 8] = fiches as u64;
            faux[d.nb_fiches / 8] = nombre as u64;
            originale(faux.as_ptr() as usize)
        }
        None => originale(ia),
    }
}

/// Ce que la remise à zéro d'un gestionnaire a relevé, à journaliser.
pub(crate) struct DebutTour {
    pub remises: u64,
    pub villes: usize,
    pub reservees: usize,
    pub vues: u32,
    pub hors: u32,
}

/// Remise à zéro du gestionnaire `g`, au début du tour, avant celle du jeu : relève toutes ses villes.
/// Correctif coupé : efface les relevés. Rend ce qu'il faut journaliser (les trois premiers relevés de
/// la partie, et le premier qui laisse des vues hors du tableau des quartiers).
pub(crate) unsafe fn relever(j: &Jeu, g: usize) -> Option<DebutTour> {
    if !(j.actif)() {
        RELEVES.lock().unwrap_or_else(|e| e.into_inner()).vider();
        return None;
    }
    let d = j.d;
    let (mut villes, mut tenues, mut fiches) = (Vec::new(), Vec::new(), Vec::new());
    let mut controles: BTreeMap<i32, usize> = BTreeMap::new();
    let (mut vues, mut hors) = (0, 0);
    let mut n = rd::<usize>(g + d.liste);
    while n != 0 && villes.len() < 4096 {
        let ia = rd::<usize>(n);
        if let Some((joueur, id)) = ville_de(d, ia) {
            let controle = *controles.entry(joueur).or_insert_with(|| controle_de(j, joueur));
            villes.push(Ville { ia, joueur, id, controle, valeur: (j.valeur)(ia) });
            tenues.extend(reservees(j, ia, controle).into_iter().map(|e| (joueur, e)));
            let (f, dedans, dehors) = copier_fiches(d, ia);
            fiches.push((ia, f));
            (vues, hors) = (vues + dedans, hors + dehors);
        }
        n = rd::<usize>(n + d.suivant);
    }
    if villes.is_empty() {
        return None;
    }
    let releves = RELEVES.lock().unwrap_or_else(|e| e.into_inner()).relever(&villes, &tenues, fiches);
    let remises = REMISES.fetch_add(1, Ordering::Relaxed) + 1;
    (remises <= 3 || hors > 0 && !HORS_TABLEAU_SIGNALE.swap(true, Ordering::Relaxed)).then_some(DebutTour {
        remises,
        villes: releves,
        reservees: tenues.len(),
        vues,
        hors,
    })
}

/// Les lectures des tâches depuis le début de la partie, à journaliser.
pub(crate) struct Bilan {
    pub taches: u64,
    pub remises: u64,
    pub lues: u64,
    pub hors: u64,
    pub reservations: u64,
    pub copies: u64,
}

/// Travail de la tâche `tache` (`originale`) : le relevé de son joueur, pour ce fil, et le drapeau du
/// saut de la fiche (seules les tâches mènent à la mise à jour des fiches). `journal` reçoit le bilan
/// des trois premières tâches qui lisent un relevé, puis d'une sur 2000, avant le travail.
pub(crate) unsafe fn travail(j: &Jeu, tache: usize, journal: impl FnOnce(&Bilan), originale: impl FnOnce() -> usize) -> usize {
    let ia = tache.wrapping_sub(j.d.tache);
    let actif = (j.actif)();
    ECRIRE_51.store(actif as u8, Ordering::Relaxed);
    let t = match (actif, ville_de(j.d, ia)) {
        (true, Some((joueur, _))) => RELEVES.lock().unwrap_or_else(|e| e.into_inner()).prendre(joueur, ia),
        _ => None,
    };
    if t.is_some() {
        let taches = TACHES.fetch_add(1, Ordering::Relaxed) + 1;
        if taches <= 3 || taches.is_multiple_of(2000) {
            journal(&Bilan {
                taches,
                remises: REMISES.load(Ordering::Relaxed),
                lues: LUES.load(Ordering::Relaxed),
                hors: HORS.load(Ordering::Relaxed),
                reservations: RESERVATIONS_LUES.load(Ordering::Relaxed),
                copies: COPIES_LUES.load(Ordering::Relaxed),
            });
        }
    }
    let _remise = Remise(EN_COURS.with(|c| c.replace(t)));
    let r = originale();
    EN_COURS.with(|c| {
        if let Some(t) = c.borrow().as_ref() {
            LUES.fetch_add(t.lues.get(), Ordering::Relaxed);
            RESERVATIONS_LUES.fetch_add(t.reservations.get(), Ordering::Relaxed);
            COPIES_LUES.fetch_add(t.copies.get(), Ordering::Relaxed);
        }
    });
    r
}

/// Nouvelle partie : les relevés de la précédente ne valent plus, et le saut de la fiche refait les
/// écritures du jeu jusqu'à la première tâche.
pub(crate) fn reset() {
    *RELEVES.lock().unwrap_or_else(|e| e.into_inner()) = Releves::new();
    ECRIRE_51.store(0, Ordering::Relaxed);
    HORS_TABLEAU_SIGNALE.store(false, Ordering::Relaxed);
    REMISES.store(0, Ordering::Relaxed);
    TACHES.store(0, Ordering::Relaxed);
    LUES.store(0, Ordering::Relaxed);
    HORS.store(0, Ordering::Relaxed);
    RESERVATIONS_LUES.store(0, Ordering::Relaxed);
    COPIES_LUES.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une disposition de test (celle du GameCore Windows).
    const D: Disposition = Disposition {
        liste: 0x98,
        suivant: 0x10,
        tache: 0x490,
        ville: 0x90,
        amelioration: 0x250,
        fiches: 0x4c8,
        nb_fiches: 0x4d8,
        quartiers: 0x518,
        nb_quartiers: 0x528,
        ia_ville: 0x1948,
        joueur: 0xd8,
        id: 0xa8,
        controle: 0x6b0,
        fiche: 0x78,
        emplacement: 0x48,
        vue_quartiers: 0x20,
        fausse_ia: 0x4e0,
    };

    /// IA de contrôle du joueur `joueur` dans les tests.
    fn controle(joueur: i32) -> usize {
        0x1000 * joueur as usize
    }

    /// Une ville du joueur `joueur`, d'identifiant son IA.
    fn v(ia: usize, joueur: i32, valeur: Option<i32>) -> Ville {
        Ville { ia, joueur, id: ia as i32, controle: controle(joueur), valeur }
    }

    /// Hors des tâches : la valeur de chaque ville (d'identifiant son IA) dans le dernier relevé du joueur.
    fn lu(r: &Releves, joueur: i32, villes: &[usize]) -> Vec<Option<i32>> {
        villes.iter().map(|&ia| r.de(joueur, ia, ia as i32).unwrap()).collect()
    }

    #[test]
    fn the_max_is_the_games() {
        assert_eq!(plus_grand(5, Some(7)), 7);
        assert_eq!(plus_grand(7, Some(5)), 7);
        assert_eq!(plus_grand(-3, Some(-1)), -1, "signed comparison");
        assert_eq!(plus_grand(-1, Some(-3)), -1);
        assert_eq!(plus_grand(4, None), 4, "a city with no value changes nothing");
    }

    #[test]
    fn a_job_reads_its_players_turn_start_record_its_own_city_included() {
        let mut r = Releves::new();
        assert_eq!(r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30)), v(0xc, 1, None)], &[], Vec::new()), 3);
        assert_eq!(lu(&r, 1, &[0xa, 0xb, 0xc]), [Some(10), Some(30), None]);
        // The job of 0xb reads the best value of the record, its own city's included.
        assert_eq!(r.prendre(1, 0xb).unwrap().boucle(Some(1)), Some(Some(30)));
        // Every job of that player reads the same record, whichever city it analyses.
        let (a, b) = (r.prendre(1, 0xa).unwrap(), r.prendre(1, 0xc).unwrap());
        assert!(Arc::ptr_eq(&a.releve, &b.releve));
        assert_eq!(a.boucle(Some(1)), b.boucle(Some(1)));
    }

    #[test]
    fn the_loop_reads_the_best_value_of_the_record_whatever_the_node() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(-5)), v(0xb, 1, None), v(0xc, 1, Some(-2))], &[], Vec::new());
        let t = r.prendre(1, 0xa).unwrap();
        // A city the list no longer holds when the job walks it (lost during the turn) still counts.
        assert_eq!(t.boucle(Some(1)), Some(Some(-2)));
        assert_eq!(t.lues.get(), 1);
        r.relever(&[v(0xd, 2, None)], &[], Vec::new());
        assert_eq!(r.prendre(2, 0xd).unwrap().boucle(Some(2)), Some(None), "no city with a value: the game's start value stays");
    }

    #[test]
    fn a_city_missing_from_the_record_does_not_count() {
        // Founded or taken during the turn: not in its player's record, its own job included.
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10))], &[], Vec::new());
        assert_eq!(lu(&r, 1, &[0xd]), [None]);
        assert_eq!(r.prendre(1, 0xd).unwrap().boucle(Some(1)), Some(Some(10)));
    }

    #[test]
    fn a_city_ai_given_to_another_city_during_the_turn_is_not_the_old_one() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30))], &[], vec![(0xb, Fiches::default())]);
        // 0xb's city AI freed, then given to a new city (another id) during the turn.
        assert_eq!(r.de(1, 0xb, 0x77), Some(None));
        assert_eq!(chercher(&r.prendre(1, 0xa).unwrap().releve, 0xb, 0x77), None);
        assert_eq!(r.prendre(1, 0xa).unwrap().fiches_de(0xb, 1, 0x77), Some((0, 0)), "no records for the new city");
    }

    #[test]
    fn the_next_turn_start_replaces_the_record_and_a_job_in_flight_keeps_its_own() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30))], &[], Vec::new());
        let en_cours = r.prendre(1, 0xa).unwrap();
        // 0xb lost or razed: the next record no longer has it.
        r.relever(&[v(0xa, 1, Some(12))], &[], Vec::new());
        assert_eq!((chercher(&en_cours.releve, 0xa, 0xa), chercher(&en_cours.releve, 0xb, 0xb)), (Some(10), Some(30)));
        assert_eq!(en_cours.boucle(Some(1)), Some(Some(30)));
        assert_eq!(lu(&r, 1, &[0xa, 0xb]), [Some(12), None]);
        assert_eq!(r.prendre(1, 0xa).unwrap().boucle(Some(1)), Some(Some(12)));
    }

    #[test]
    fn players_are_kept_apart() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30))], &[], Vec::new());
        r.relever(&[v(0xe, 2, Some(50))], &[], Vec::new());
        assert_eq!(lu(&r, 1, &[0xa, 0xe]), [Some(10), None]);
        assert_eq!(lu(&r, 2, &[0xa, 0xe]), [None, Some(50)]);
        assert!(r.prendre(3, 0).is_none(), "a player not recorded yet reads like the game");
        assert_eq!(r.de(3, 0xa, 0xa), None);
        // A list holding several players' cities gives each player its own.
        r.relever(&[v(0xa, 1, Some(11)), v(0xf, 2, Some(60))], &[], Vec::new());
        assert_eq!(lu(&r, 1, &[0xa, 0xf]), [Some(11), None]);
        assert_eq!(lu(&r, 2, &[0xe, 0xf]), [None, Some(60)]);
        assert_eq!((r.prendre(1, 0xa).unwrap().releve.controle, r.prendre(2, 0xf).unwrap().releve.controle), (controle(1), controle(2)));
    }

    #[test]
    fn a_job_reads_its_record_only_for_its_own_player() {
        // Another task run on this thread while the job waits, for another player's city.
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30))], &[(1, 0x100)], vec![(0xb, Fiches::default())]);
        let t = r.prendre(1, 0xa).unwrap();
        assert_eq!(t.boucle(Some(2)), None, "another player's loop reads like outside the jobs");
        assert_eq!(t.boucle(None), None, "a city AI with no city reads like the game");
        assert_eq!(t.reservee(controle(2), 0x100), None, "another player's control AI: the game's lookup");
        assert_eq!(t.fiches_de(0xb, 2, 0xb), None, "another player's city: its own records, like the game");
        assert_eq!((t.lues.get(), t.reservations.get(), t.copies.get()), (0, 0, 0));
    }

    #[test]
    fn outside_the_jobs_the_note_reads_the_last_record_of_the_citys_player() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, None)], &[], Vec::new());
        assert_eq!(r.de(1, 0xa, 0xa), Some(Some(10)));
        assert_eq!(r.de(1, 0xb, 0xb), Some(None), "a city with no plot counts for nothing");
        assert_eq!(r.de(1, 0xd, 0xd), Some(None), "a city missing from the record does not count");
        assert_eq!(r.de(2, 0xa, 0xa), None, "a player not recorded yet reads like the game");
        // Unlike a job in flight, the next turn start is read as soon as it is recorded.
        r.relever(&[v(0xa, 1, Some(12))], &[], Vec::new());
        assert_eq!((r.de(1, 0xa, 0xa), r.de(1, 0xb, 0xb)), (Some(Some(12)), Some(None)));
    }

    #[test]
    fn records_are_dropped_while_the_pol_fixes_are_off() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10))], &[(1, 0x100)], Vec::new());
        r.vider();
        assert!(r.prendre(1, 0xa).is_none() && r.de(1, 0xa, 0xa).is_none(), "back on in the same game: like the game until the next turn start");
    }

    #[test]
    fn a_job_reads_the_reservations_held_at_turn_start() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 2, Some(20))], &[(1, 0x10c), (1, 0x100), (2, 0x200), (3, 0x300)], Vec::new());
        let en_cours = r.prendre(1, 0xa).unwrap();
        let tenue = |t: &Travail, e: usize| t.reservee(controle(1), e).unwrap();
        assert!(tenue(&en_cours, 0x100) && tenue(&en_cours, 0x10c));
        assert!(!tenue(&en_cours, 0x118), "a slot free at turn start stays free for the jobs");
        assert!(!tenue(&en_cours, 0x200), "players are kept apart");
        assert_eq!(en_cours.reservations.get(), 4);
        assert!(r.prendre(3, 0).is_none(), "reservations of a player with no city are not recorded");
        // The next turn start: a job in flight keeps the reservations it started with.
        r.relever(&[v(0xa, 1, Some(10))], &[(1, 0x118)], Vec::new());
        assert!(tenue(&en_cours, 0x100) && !tenue(&en_cours, 0x118));
        let suivant = r.prendre(1, 0xa).unwrap();
        assert!(!tenue(&suivant, 0x100) && tenue(&suivant, 0x118));
    }

    #[test]
    fn a_job_reads_other_cities_records_in_the_turn_start_copy() {
        let fiche = |vue: usize| {
            let mut f = vec![0u8; D.fiche];
            f[D.vue_quartiers..D.vue_quartiers + 8].copy_from_slice(&vue.to_le_bytes());
            f
        };
        let mut r = Releves::new();
        let (a, _, _) = Fiches::copier(&D, fiche(0), 1, Vec::new(), 0);
        let (b, _, _) = Fiches::copier(&D, [fiche(0), fiche(0)].concat(), 2, Vec::new(), 0);
        let (pa, pb) = (a.octets.as_ptr() as usize, b.octets.as_ptr() as usize);
        r.relever(&[v(0xa, 1, Some(10)), v(0xb, 1, Some(30))], &[], vec![(0xb, b), (0xa, a), (0xe, Fiches::default())]);
        let t = r.prendre(1, 0xa).unwrap();
        assert_eq!(t.fiches_de(0xa, 1, 0xa), None, "its own city: the job writes it itself");
        assert_eq!(t.fiches_de(0xb, 1, 0xb), Some((pb, 2)));
        assert_eq!(t.fiches_de(0xd, 1, 0xd), Some((0, 0)), "a city missing from the record has no records");
        assert_eq!(t.copies.get(), 2);
        assert_eq!(r.prendre(1, 0xb).unwrap().fiches_de(0xa, 1, 0xa), Some((pa, 1)));
        assert!(r.prendre(1, 0xb).unwrap().releve.fiches.iter().all(|&(ia, _, _)| ia != 0xe), "no player, no copy");
    }

    #[test]
    fn the_copy_points_its_district_views_at_its_own_district_notes() {
        let ancien: usize = 0x1_0000;
        let mut octets = vec![0u8; 3 * D.fiche];
        for (k, vue) in [ancien + 8, ancien + 0x1000, 0].into_iter().enumerate() {
            octets[k * D.fiche + D.vue_quartiers..k * D.fiche + D.vue_quartiers + 8].copy_from_slice(&vue.to_le_bytes());
        }
        let (f, dedans, dehors) = Fiches::copier(&D, octets, 3, vec![1, 2, 3, 4], ancien);
        assert_eq!((dedans, dehors), (1, 2), "a view outside the array is left as it is");
        let vue = |k: usize| usize::from_le_bytes(f.octets[k * D.fiche + D.vue_quartiers..][..8].try_into().unwrap());
        assert_eq!(vue(0), f.quartiers.as_ptr() as usize + 8);
        assert_eq!(unsafe { *(vue(0) as *const u32) }, 3);
        assert_eq!((vue(1), vue(2)), (ancien + 0x1000, 0));
    }

    #[test]
    fn an_empty_manager_changes_nothing() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10))], &[], Vec::new());
        assert_eq!(r.relever(&[], &[], Vec::new()), 0);
        assert_eq!(lu(&r, 1, &[0xa]), [Some(10)]);
    }

    unsafe fn sans_valeur(_: usize) -> Option<i32> {
        None
    }
    unsafe fn sans_joueur(_: i32) -> usize {
        0
    }
    unsafe fn sans_contrat(_: usize, _: i32) -> usize {
        0
    }
    fn toujours() -> bool {
        true
    }

    /// La copie d'une autre ville passe par une IA de remplacement : la ville, les fiches copiées et
    /// leur nombre aux décalages de la disposition. Pour la ville de la tâche, et hors des tâches, la
    /// vraie IA de ville.
    #[test]
    fn a_replacement_city_ai_holds_the_city_and_the_copy() {
        const J: Jeu = Jeu { d: &D, valeur: sans_valeur, joueur_de: sans_joueur, contrat: sans_contrat, actif: toujours };
        let ville = |id: i32| {
            let mut c = vec![0u8; 0x200];
            c[D.joueur..D.joueur + 4].copy_from_slice(&1i32.to_le_bytes());
            c[D.id..D.id + 4].copy_from_slice(&id.to_le_bytes());
            c
        };
        let (va, vb) = (ville(0xa), ville(0xb));
        let ia = |c: &Vec<u8>| {
            let mut x = vec![0u64; D.fausse_ia / 8];
            x[D.ville / 8] = c.as_ptr() as u64;
            x
        };
        let (ia_a, ia_b) = (ia(&va), ia(&vb));
        let (pa, pb) = (ia_a.as_ptr() as usize, ia_b.as_ptr() as usize);
        let (f, _, _) = Fiches::copier(&D, vec![7u8; 2 * D.fiche], 2, Vec::new(), 0);
        let copie = f.octets.as_ptr() as usize;
        let villes = [
            Ville { ia: pa, joueur: 1, id: 0xa, controle: 0, valeur: Some(10) },
            Ville { ia: pb, joueur: 1, id: 0xb, controle: 0, valeur: None },
        ];
        RELEVES.lock().unwrap().relever(&villes, &[], vec![(pb, f)]);
        let lu = unsafe {
            travail(&J, pa + D.tache, |_| {}, || {
                assert_eq!(lire_fiches(&J, pa, |x| x), pa, "its own city: its own records");
                lire_fiches(&J, pb, |faux| {
                    let q = |o: usize| std::ptr::read_unaligned((faux + o) as *const u64);
                    assert_ne!(faux, pb);
                    assert_eq!((q(D.ville), q(D.fiches), q(D.nb_fiches) as u32), (vb.as_ptr() as u64, copie as u64, 2));
                    1
                })
            })
        };
        assert_eq!(lu, 1);
        assert_eq!(unsafe { lire_fiches(&J, pb, |x| x) }, pb, "outside the jobs: the real city AI");
        assert_eq!(ECRIRE_51.load(Ordering::Relaxed), 1);
        reset();
        assert_eq!(ECRIRE_51.load(Ordering::Relaxed), 0);
    }
}
