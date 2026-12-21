//! Les créations et les retraits de `creation_sur_place.rs` : les objets du jeu, leurs conteneurs à
//! places, le flux sur les données de création, et le [`Chantier`] qui retire et crée les objets d'un
//! seul côté puis finit ce qui suit le gestionnaire d'origine. Les contrats sont dans
//! `creation_sur_place_contrats.rs`.

use super::*;
use crate::archives::{est_du_type, inscrite, noeuds, AR_KEY, AR_REGISTERED, MGR_BUCKETS, MGR_NODE_ARCHIVE, MGR_NODE_NEXT};
use std::collections::HashSet;

// Joueur : le gestionnaire de ses arbres et leur conteneur, ses formations et ses opérations et leur
// conteneur, son gestionnaire de contrôle et les entrées de contrôle de celui-ci.
const PLAYER_TREES: usize = 0x6a8;
const TREES_POOL: usize = 0x350;
const PLAYER_FORMATIONS: usize = 0x728;
const FORMATIONS_POOL: usize = 0x08;
const PLAYER_OPERATIONS: usize = 0x680;
const OPERATIONS_POOL: usize = 0x1b8;
pub(super) const PLAYER_CONTROL: usize = 0x6b0;
const CONTROL_ENTRIES: usize = 0x110;
// Arbre : identifiant de contrôle, priorité demandée, partie contrôleur, gestionnaire du joueur.
const TREE_CONTROL_ID: usize = 0x1b0;
const TREE_PRIORITY: usize = 0x1e0;
const TREE_CONTROLLER: usize = 0x218;
const TREE_MANAGER: usize = 0x228;
// Entrée de contrôle : identifiant, deux priorités, contrôleur.
const ENTRY_ID: usize = 0x00;
const ENTRY_PRIORITIES: [usize; 2] = [0x04, 0x08];
const ENTRY_CONTROLLER: usize = 0x10;
// Opération : joueur, définitions d'équipes et leur nombre, équipes et leur nombre, arbre.
const OP_PLAYER: usize = 0x90;
const OP_DEFS: usize = 0xf0;
const OP_DEF_COUNT: usize = 0x100;
const OP_DEF_SIZE: usize = 0x30;
const OP_TEAMS: usize = 0x150;
const OP_TEAM_COUNT: usize = 0x160;
const OP_TEAM_SIZE: usize = 0x118;
const OP_TREE: usize = 0x2f8;
// Unités d'un joueur, leur conteneur ; unité : son archive, les données de son type, son type.
const PLAYER_UNITS: usize = 0x6c8;
const UNITS_POOL: usize = 0x98;
const UNIT_ARCHIVE: usize = 0x08;
const UNIT_TYPE_DATA: usize = 0x98;
const UNIT_TYPE_INDEX: usize = 0xc8;
// Unité : son numéro, sa formation ; formation : son numéro, sa liste d'unités (`m_kUnitIDList`) et leur
// nombre.
const UNIT_ID: usize = 0xb0;
const UNIT_FORMATION: usize = 0xbb8;
const FORMATION_ID: usize = 0xa8;
pub(super) const FORMATION_UNITS: usize = 0x228;
pub(super) const FORMATION_UNIT_LIST: usize = FORMATION_UNITS + VAR_VALUE + 0x20;
pub(super) const FORMATION_UNIT_COUNT: usize = FORMATION_UNITS + VAR_VALUE + 0x30;
// Quartiers et villes d'un joueur ; quartier : son lieu, sa ville, « affiché sans sa ville » ; lieu : son
// propriétaire.
const PLAYER_DISTRICTS: usize = 0x6e8;
const DISTRICTS_POOL: usize = 0x98;
const PLAYER_CITIES: usize = 0x6d0;
const CITIES_POOL: usize = 0x98;
// Ville : son archive, son numéro, son joueur, son `AI::CityBuild`, les numéros et le nombre de ses
// quartiers.
const CITY_ARCHIVE: usize = 0x08;
const CITY_ID: usize = 0xa8;
const CITY_PLAYER: usize = 0xd8;
const CITY_CITYBUILD: usize = 0x1948;
/// Taille d'une ville : son conteneur en alloue huit d'un bloc de `0xcc80` octets (`180263db0`).
const CITY_TAILLE: usize = 0x1990;
const CITY_DISTRICT_IDS: usize = 0xb60;
const CITY_DISTRICT_COUNT: usize = 0xb70;
// `AI::CityBuild` d'un joueur, leur conteneur (l'archive est au début de l'objet) ; sa ville, son
// numéro, son joueur ; l'octet que le chargement d'une partie met à 1.
const PLAYER_CITYBUILDS: usize = 0x650;
const CITYBUILDS_POOL: usize = 0x60;
const CITYBUILD_CITY: usize = 0x90;
const CITYBUILD_CITY_ID: usize = 0xa8;
const CITYBUILD_PLAYER: usize = 0xc0;
const CITYBUILD_ID: usize = 0x138;
const CITYBUILD_LOADED_FLAG: usize = 0x4c0;
const DISTRICT_PLACE: usize = 0xc0;
const DISTRICT_CITY: usize = 0xd8;
pub(super) const DISTRICT_TYPE: usize = 0xf0;
const DISTRICT_NO_CITY: usize = 0x3f8;
const MAP_PLOT: usize = 0x50;
const PLOT_DATA: usize = 0x30;
const PLOT_OWNER: usize = 0x1c;
/// Événement « quartier retiré de la carte ».
const DISTRICT_REMOVED: usize = 0xfdf1_2323;
// Bâtiments d'une ville : pour chaque type, son lieu (`i16`, -1 s'il n'y est pas) ; leur nombre. Carte : sa
// largeur. Lieu : sa merveille, finie ou en chantier (`i16`, -1 sans merveille).
pub(super) const CITY_BUILDING_PLOTS: usize = 0xcb8;
pub(super) const CITY_BUILDING_COUNT: usize = 0xcc8;
const MAP_WIDTH: usize = 0x28;
const PLOT_WONDER: usize = 0x1e;
// Événements d'un bâtiment : ajouté, retiré, changé parce que sa ville est prise, vu (type dans les bits
// hauts). Genre d'une ville dans sa clé.
const BUILDING_ADDED: usize = 0x07c8_3dae;
const BUILDING_REMOVED: usize = 0xe074_eef4;
const BUILDING_CAPTURED: usize = 0x79f8_c073_e660_12a7;
const BUILDING_SEEN: usize = 0x037a_1bee;
const CITY_KEY: u64 = 2;
// Événement « unité retirée de la carte » ; genre d'une unité dans sa clé.
pub(super) const UNIT_REMOVED: usize = 0xd8ad_fd71;
const UNIT_KEY: u64 = 1;
// Ce que voit un joueur : largeur de la carte, nombre d'unités qui voient chaque lieu (liste : nombre,
// `i16`), lieux découverts (un octet chacun).
const VIEW_WIDTH: usize = 0xc8;
const VIEW_COUNTS: usize = 0x120;
const VIEW_COUNTS_LEN: usize = 0x08;
const VIEW_COUNTS_LIST: usize = 0x10;
const VIEW_REVEALED: usize = 0x138;
// Gestionnaire des modificateurs : prochain numéro, enregistré avec la partie hors de toute archive.
const MODIFIER_COUNTER: usize = 0xb0;
// Réseau des tronçons d'une partie : dans l'instance de la partie (une par `0x120` octets), son
// prochain numéro, hors de toute archive lui aussi (`ROUTE_CREATE`, `ROUTE_NUMBER`).
pub(super) const ROUTE_INSTANCE_SIZE: usize = 0x120;
pub(super) const ROUTE_NETWORK: usize = 0xc0;
pub(super) const ROUTE_COUNTER: usize = 0xa0;
// Variable d'archive : sa valeur. Liste de poignées de contrats : nombre (dans la valeur). Poignée :
// contrat (ni écrit ni lu, relié au chargement), joueur, numéro.
pub(super) const VAR_VALUE: usize = 0x10;
// Conteneur à places : morceaux de huit places, compteur de numéros ; place {objet, suivante, précédente}.
const POOL_CHUNKS: usize = 0x00;
const POOL_CHUNKS_END: usize = 0x08;
const POOL_SERIAL: usize = 0x28;
const SLOT_SIZE: usize = 0x18;

impl Genre {
    /// Conteneur des objets de ce type chez un joueur : champ du joueur, décalage dans ce qu'il
    /// désigne. Les contrats sont dans une liste, pas dans un conteneur à places ; les tronçons et les
    /// modificateurs n'ont pas de joueur, la loyauté est dans sa ville.
    pub(super) fn conteneur(self) -> Option<(usize, usize)> {
        match self {
            Genre::Unite => Some((PLAYER_UNITS, UNITS_POOL)),
            Genre::Formation => Some((PLAYER_FORMATIONS, FORMATIONS_POOL)),
            Genre::Ville => Some((PLAYER_CITIES, CITIES_POOL)),
            Genre::IaVille => Some((PLAYER_CITYBUILDS, CITYBUILDS_POOL)),
            Genre::Quartier => Some((PLAYER_DISTRICTS, DISTRICTS_POOL)),
            Genre::Contrat | Genre::Route | Genre::Modificateur | Genre::Loyaute => None,
            Genre::Operation => Some((PLAYER_OPERATIONS, OPERATIONS_POOL)),
            Genre::Arbre => Some((PLAYER_TREES, TREES_POOL)),
        }
    }
}

// ------------------------------------------------------------------ conteneurs

/// L'objet à la place de `id`, 0 si elle est libre ou au-delà du conteneur.
pub(super) unsafe fn objet(pool: usize, id: u32) -> usize {
    let chunks = rd::<usize>(pool + POOL_CHUNKS);
    let n = (rd::<usize>(pool + POOL_CHUNKS_END) - chunks) / 8;
    let place = (id & 0xffff) as usize;
    if chunks == 0 || place / 8 >= n {
        return 0;
    }
    rd::<usize>(rd::<usize>(chunks + place / 8 * 8) + place % 8 * SLOT_SIZE)
}

/// Les objets d'un conteneur.
pub(super) unsafe fn objets(pool: usize) -> Vec<usize> {
    let chunks = rd::<usize>(pool + POOL_CHUNKS);
    if chunks == 0 {
        return Vec::new();
    }
    let n = (rd::<usize>(pool + POOL_CHUNKS_END) - chunks) / 8;
    let places = (0..n).map(|k| rd::<usize>(chunks + 8 * k)).filter(|&c| c != 0);
    places.flat_map(|c| (0..8).map(move |i| rd::<usize>(c + i * SLOT_SIZE))).filter(|&o| o != 0).collect()
}

/// Le compteur suit l'objet créé, comme si le client l'avait créé lui-même.
unsafe fn compteur_creation(pool: usize, id: u32) {
    let s = rd::<u32>(pool + POOL_SERIAL);
    wr::<u32>(pool + POOL_SERIAL, s.max(id & 0xffff_0000));
}

/// Retirer le dernier objet créé défait son numéro.
unsafe fn compteur_retrait(pool: usize, id: u32) {
    let s = rd::<u32>(pool + POOL_SERIAL);
    if s != 0 && s == id & 0xffff_0000 {
        wr::<u32>(pool + POOL_SERIAL, s - 0x1_0000);
    }
}

// ------------------------------------------------------------------ flux

/// Flux du jeu sur des octets reçus, détruit à la fin.
pub(super) struct Flux {
    pub(super) mem: Box<[u64; FLUX_SIZE / 8]>,
}

impl Flux {
    pub(super) unsafe fn sur(donnees: usize, taille: u32) -> Flux {
        let mut f = Flux { mem: Box::new([0; FLUX_SIZE / 8]) };
        let s = f.ptr();
        fonction::<Fn1>(FLUX_FNS[0].load(Ordering::Relaxed))(s);
        fonction::<FnEcrire>(FLUX_FNS[1].load(Ordering::Relaxed))(s, donnees, taille);
        fonction::<FnU32>(FLUX_FNS[2].load(Ordering::Relaxed))(s, 0);
        f
    }

    pub(super) fn ptr(&mut self) -> usize {
        self.mem.as_mut_ptr() as usize
    }
}

impl Drop for Flux {
    fn drop(&mut self) {
        let s = self.ptr();
        unsafe {
            fonction::<Fn1>(FLUX_FNS[3].load(Ordering::Relaxed))(s);
        }
    }
}

// ------------------------------------------------------------------ créations et retraits

/// Ce qui reste à faire après le gestionnaire d'origine.
#[derive(Default)]
pub(super) struct Suite {
    pub(super) unites: Vec<u64>,
    pub(super) arbres: Vec<u64>,
    pub(super) operations: Vec<u64>,
    pub(super) villes: Vec<u64>,
    pub(super) quartiers: Vec<u64>,
    pub(super) contrats: Vec<(u64, usize)>,
    /// Ceux qu'un contrat créé a remplacés dans la liste du joueur.
    pub(super) ecartes: HashSet<usize>,
    /// (joueur, numéro) des contrats que cette réparation crée.
    pub(super) contrats_crees: HashSet<(i32, u32)>,
    /// (joueur, numéro) des formations que cette réparation retire.
    pub(super) formations_retirees: HashSet<(i32, u32)>,
    /// (joueur, numéro) des formations que l'hôte a encore, quittées par leur dernière unité en trop.
    pub(super) formations_gardees: Vec<(i32, u32)>,
}

/// Ce que la carte montre d'un quartier : son lieu, son type, et ce qui y est bâti (type, fini).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Montre {
    place: [i32; 2],
    genre: u32,
    batis: Vec<(u32, bool)>,
}

impl Montre {
    /// De celui-ci à `apres` : si le quartier lui-même est à montrer de nouveau, et les bâtiments à retirer
    /// et à montrer. Une merveille finie entre-temps est retirée puis montrée finie.
    fn vers(&self, apres: &Montre) -> (bool, Vec<u32>, Vec<(u32, bool)>) {
        let quartier = (self.place, self.genre) != (apres.place, apres.genre);
        let seuls = |a: &Montre, b: &Montre| a.batis.iter().copied().filter(|x| quartier || !b.batis.contains(x)).collect::<Vec<_>>();
        (quartier, seuls(self, apres).into_iter().map(|(b, _)| b).collect(), seuls(apres, self))
    }
}

pub(super) struct Chantier<'a> {
    pub(super) o: &'a Outils,
    pub(super) mgr: usize,
}

impl Chantier<'_> {
    unsafe fn joueur(&self, cle: u64) -> Result<usize, String> {
        let j = joueur(cle);
        if !(0..64).contains(&j) {
            return Err(format!("player {j}"));
        }
        match fonction::<FnJoueur>(self.o.joueur)(j) {
            0 => Err(format!("no player {j}")),
            p => Ok(p),
        }
    }

    /// Champ du joueur, qui doit être posé.
    pub(super) unsafe fn champ(&self, cle: u64, champ: usize) -> Result<usize, String> {
        match rd::<usize>(self.joueur(cle)? + champ) {
            0 => Err(format!("player field {champ:#x} empty")),
            p => Ok(p),
        }
    }

    pub(super) unsafe fn conteneur(&self, g: Genre, cle: u64) -> Result<Option<usize>, String> {
        match g.conteneur() {
            Some((champ, o)) => Ok(Some(self.champ(cle, champ)? + o)),
            None => Ok(None),
        }
    }

    unsafe fn detruire(&self, g: Genre, cle: u64) {
        match self.o.fabrique.get(&g) {
            Some(f) => {
                fonction::<FnBool>(f.detruire)(&cle as *const u64 as usize);
            }
            // La loyauté meurt avec sa ville : seule sa clé lui est retirée.
            None => {
                if let Some(a) = inscrite(self.mgr, cle) {
                    crate::loyaute::sans_cle(a);
                }
            }
        }
    }

    pub(super) unsafe fn retirer(&self, x: &Objet, suite: &mut Suite) -> Result<(), String> {
        let id = numero(x.cle);
        let pool = self.conteneur(x.genre, x.cle)?;
        // Un retrait précédent a pu l'emporter (le contrat d'un arbre, la formation d'une unité).
        if let Some(archive) = inscrite(self.mgr, x.cle) {
            self.retirer_archive(x, archive, suite)?;
        }
        if let Some(p) = pool {
            if objet(p, id) == 0 {
                compteur_retrait(p, id);
            }
        }
        Ok(())
    }

    unsafe fn retirer_archive(&self, x: &Objet, archive: usize, suite: &mut Suite) -> Result<(), String> {
        match x.genre {
            Genre::Contrat => self.retirer_contrat(x.cle, archive, suite)?,
            Genre::Arbre => {
                let entrees = self.champ(x.cle, PLAYER_CONTROL)? + CONTROL_ENTRIES;
                let cid = rd::<u32>(archive + TREE_CONTROL_ID);
                let a_lui = cid != u32::MAX && {
                    let e = objet(entrees, cid);
                    e != 0 && rd::<u32>(e + ENTRY_ID) == cid && rd::<usize>(e + ENTRY_CONTROLLER) == archive + TREE_CONTROLLER
                };
                self.detruire(x.genre, x.cle);
                if a_lui && objet(entrees, cid) == 0 {
                    compteur_retrait(entrees, cid);
                }
            }
            Genre::Operation => {
                // Son destructeur marque son arbre à détruire ; s'il reste, c'est que l'hôte l'a encore.
                wr::<u32>(archive + OP_TREE, u32::MAX);
                if rd::<usize>(archive + OP_PLAYER) == 0 {
                    wr::<usize>(archive + OP_PLAYER, self.joueur(x.cle)?);
                }
                self.detruire(x.genre, x.cle);
            }
            Genre::Quartier => {
                // La destruction de la fabrique le laisserait affiché, et ce qui y est bâti.
                for (b, _) in self.batiments(archive, x.cle) {
                    self.cacher_batiment(archive + DISTRICT_PLACE, b);
                }
                self.cacher_quartier(x.cle, archive + DISTRICT_PLACE);
                self.detruire(x.genre, x.cle);
            }
            Genre::IaVille => {
                detacher_ia_ville(archive);
                self.detruire(x.genre, x.cle);
            }
            Genre::Unite => {
                self.garder_formation(x, archive, suite);
                self.detruire(x.genre, x.cle);
            }
            Genre::Ville => {
                // Son destructeur retire ses bâtiments de la carte, pas une merveille en chantier.
                let quartiers = self.champ(x.cle, PLAYER_DISTRICTS)? + DISTRICTS_POOL;
                for id in quartiers_de(archive - CITY_ARCHIVE) {
                    let q = objet(quartiers, id);
                    if q != 0 {
                        self.batiments(q, x.cle).into_iter().filter(|b| !b.1).for_each(|(b, _)| self.cacher_batiment(q + DISTRICT_PLACE, b));
                    }
                }
                self.detruire(x.genre, x.cle);
            }
            Genre::Formation | Genre::Loyaute | Genre::Route | Genre::Modificateur => {
                self.detruire(x.genre, x.cle)
            }
        }
        if inscrite(self.mgr, x.cle).is_some() {
            return Err("still registered after its removal".into());
        }
        Ok(())
    }

    /// Une unité en trop, seule dans une formation que l'hôte a encore, la quitte avant d'être retirée :
    /// son retrait détruirait la formation (voir « Formation gardée »).
    unsafe fn garder_formation(&self, x: &Objet, archive: usize, suite: &mut Suite) {
        let u = archive - UNIT_ARCHIVE;
        let f = rd::<usize>(u + UNIT_FORMATION);
        if f == 0 || rd::<u32>(f + FORMATION_UNIT_COUNT) != 1 {
            return;
        }
        let formation = (joueur(x.cle), rd::<u32>(f + FORMATION_ID));
        if suite.formations_retirees.contains(&formation) {
            return;
        }
        fonction::<FnU32>(self.o.quitter_formation)(f, rd::<u32>(u + UNIT_ID));
        wr::<usize>(u + UNIT_FORMATION, 0);
        suite.formations_gardees.push(formation);
        log_limited(&format!("Formation {}-{:x} kept for the host's unit: {} left it first", formation.0, formation.1, x.nom()));
    }

    /// Le conteneur des formations du joueur `j`, 0 s'il n'en a pas.
    unsafe fn formations(&self, j: i32) -> usize {
        let Some((champ, place)) = Genre::Formation.conteneur() else { return 0 };
        let p = fonction::<FnJoueur>(self.o.joueur)(j);
        let gestion = if p == 0 { 0 } else { rd::<usize>(p + champ) };
        if gestion == 0 { 0 } else { gestion + place }
    }

    /// La formation `(joueur, numéro)`, 0 si elle n'existe pas.
    unsafe fn formation(&self, (j, id): (i32, u32)) -> usize {
        let pool = self.formations(j);
        if pool == 0 { 0 } else { objet(pool, id) }
    }

    /// La formation du joueur `j` dont la liste compte l'unité `id`, 0 s'il n'y en a pas.
    unsafe fn formation_listant(&self, j: i32, id: u32) -> usize {
        let pool = self.formations(j);
        if pool == 0 {
            return 0;
        }
        let liste = |f: usize| {
            let (debut, n) = (rd::<usize>(f + FORMATION_UNIT_LIST), rd::<u32>(f + FORMATION_UNIT_COUNT) as usize);
            debut != 0 && (0..n).any(|k| rd::<u32>(debut + 4 * k) == id)
        };
        objets(pool).into_iter().find(|&f| liste(f)).unwrap_or(0)
    }

    pub(super) unsafe fn creer(&self, x: &Objet, suite: &mut Suite) -> Result<(), String> {
        let id = numero(x.cle);
        let pool = self.conteneur(x.genre, x.cle)?;
        if inscrite(self.mgr, x.cle).is_some() {
            return Err("already registered".into());
        }
        if pool.is_some_and(|p| objet(p, id) != 0) {
            return Err("its slot is taken".into());
        }
        let mut flux = Flux::sur(x.donnees, x.taille);
        let archive = match (x.genre, pool) {
            (Genre::Arbre, Some(p)) => self.creer_arbre(x, p, &mut flux)?,
            (Genre::Operation, Some(p)) => self.creer_operation(x, p, &mut flux)?,
            (Genre::Contrat, _) => self.creer_contrat(x, &mut flux, suite)?,
            (Genre::Unite, _) => self.creer_unite(x, &mut flux)?,
            (Genre::Ville, _) => self.creer_ville(x, &mut flux)?,
            (Genre::IaVille, _) => self.creer_ia_ville(x, &mut flux)?,
            (Genre::Loyaute, _) => crate::loyaute::creer(self.mgr, x.cle, |l| self.lire(l, &mut flux))?,
            (Genre::Quartier, _) => self.creer_quartier(x, &mut flux)?,
            (Genre::Route, _) => {
                let compteur = self.compteur_troncons()?;
                let a = self.par_la_fabrique(x, &mut flux)?;
                // Le chargement d'une partie lui donne sa clé ; la fabrique l'oublie.
                fonction::<FnCle>(self.o.donner_cle)(a, x.cle);
                // Son numéro vient du compteur de l'hôte : le client ne doit pas le redonner.
                wr::<u32>(compteur, compteur_apres_creation(rd::<u32>(compteur), id));
                a
            }
            (Genre::Modificateur, _) => {
                let compteur = self.compteur_modificateurs()?;
                let a = self.par_la_fabrique(x, &mut flux)?;
                wr::<u32>(compteur, compteur_apres_creation(rd::<u32>(compteur), id));
                a
            }
            _ => self.par_la_fabrique(x, &mut flux)?,
        };
        if inscrite(self.mgr, x.cle) != Some(archive) {
            if x.genre == Genre::IaVille {
                detacher_ia_ville(archive);
            }
            self.detruire(x.genre, x.cle);
            return Err("not registered after its creation".into());
        }
        if let Some(p) = pool {
            compteur_creation(p, id);
        }
        Ok(())
    }

    unsafe fn par_la_fabrique(&self, x: &Objet, flux: &mut Flux) -> Result<usize, String> {
        non_nul(fonction::<Fn2>(self.o.fabrique[&x.genre].creer)(&x.cle as *const u64 as usize, flux.ptr()))
    }

    /// Adresse du compteur des modificateurs.
    unsafe fn compteur_modificateurs(&self) -> Result<usize, String> {
        let m = &self.o.modificateur;
        let partie = rd::<usize>(m.partie);
        let s = if partie == 0 { 0 } else { fonction::<Fn1>(m.systeme)(partie) };
        match if s == 0 { 0 } else { rd::<usize>(s) } {
            0 => Err("no modifier system".into()),
            s => Ok(s + MODIFIER_COUNTER),
        }
    }

    /// Adresse du compteur des tronçons, dans le réseau que leur création trouve.
    unsafe fn compteur_troncons(&self) -> Result<usize, String> {
        let t = &self.o.troncon;
        if !t.compteur_vu {
            return Err("trade segment counter not found".into());
        }
        let i = rd::<u32>(t.partie) as usize;
        let v = fonction::<Fn0>(t.instances)();
        let (debut, fin) = if v == 0 { (0, 0) } else { (rd::<usize>(v + 8), rd::<usize>(v + 0x10)) };
        let reseau = if debut == 0 || i >= fin.saturating_sub(debut) / ROUTE_INSTANCE_SIZE {
            0
        } else {
            rd::<usize>(debut + i * ROUTE_INSTANCE_SIZE)
        };
        if reseau == 0 { Err("no trade network".into()) } else { Ok(reseau + ROUTE_NETWORK + ROUTE_COUNTER) }
    }

    /// Les tronçons retirés : comme pour les modificateurs, retirer les derniers créés défait leurs numéros.
    pub(super) unsafe fn defaire_compteur_troncons(&self, ids: &[u32]) -> Result<(), String> {
        if !ids.is_empty() {
            let compteur = self.compteur_troncons()?;
            wr::<u32>(compteur, compteur_apres_retraits(rd::<u32>(compteur), ids));
        }
        Ok(())
    }

    /// Les retraits faits, dont ceux que leur propriétaire a emportés.
    pub(super) unsafe fn defaire_compteur_modificateurs(&self, ids: &[u32]) -> Result<(), String> {
        if !ids.is_empty() {
            let compteur = self.compteur_modificateurs()?;
            wr::<u32>(compteur, compteur_apres_retraits(rd::<u32>(compteur), ids));
        }
        Ok(())
    }

    /// Modificateurs inscrits.
    pub(super) unsafe fn modificateurs(&self) -> HashSet<u64> {
        let nom = Genre::Modificateur.nom().as_bytes();
        noeuds(self.mgr + MGR_BUCKETS, MGR_NODE_NEXT)
            .into_iter()
            .filter(|&n| {
                let a = rd::<usize>(n + MGR_NODE_ARCHIVE);
                a != 0 && est_du_type(a, nom)
            })
            .map(|n| rd::<u64>(n))
            .collect()
    }

    /// Détruit des modificateurs, derniers numéros d'abord.
    pub(super) unsafe fn detruire_modificateurs(&self, cles: impl IntoIterator<Item = u64>) -> Result<Vec<u32>, String> {
        let mut cles: Vec<u64> = cles.into_iter().collect();
        cles.sort_by_key(|&c| std::cmp::Reverse(numero(c)));
        for &c in &cles {
            // Un retrait précédent a pu l'emporter.
            if inscrite(self.mgr, c).is_some() {
                self.detruire(Genre::Modificateur, c);
                if inscrite(self.mgr, c).is_some() {
                    return Err(format!("DynamicModifier {:x} still registered after its removal", numero(c)));
                }
            }
        }
        Ok(cles.into_iter().map(numero).collect())
    }

    /// Retire les modificateurs inscrits hors de `attendus`, nés des étapes d'avant.
    pub(super) unsafe fn retirer_imprevus(&self, attendus: &HashSet<u64>) -> Result<(), String> {
        let imprevus: Vec<u64> = self.modificateurs().difference(attendus).copied().collect();
        if !imprevus.is_empty() {
            log_limited(&format!("{} modifier(s) that the repair itself created removed", imprevus.len()));
            let ids = self.detruire_modificateurs(imprevus)?;
            self.defaire_compteur_modificateurs(&ids)?;
        }
        Ok(())
    }

    pub(super) unsafe fn lire(&self, archive: usize, flux: &mut Flux) {
        fonction::<Fn2>(self.o.lire)(archive, flux.ptr());
    }

    unsafe fn creer_arbre(&self, x: &Objet, pool: usize, flux: &mut Flux) -> Result<usize, String> {
        let arbres = self.champ(x.cle, PLAYER_TREES)?;
        let entrees = self.champ(x.cle, PLAYER_CONTROL)? + CONTROL_ENTRIES;
        let arbre = non_nul(fonction::<FnU32>(self.o.arbre.place)(pool, numero(x.cle)))?;
        self.lire(arbre, flux);
        wr::<usize>(arbre + TREE_MANAGER, arbres);
        fonction::<Fn1>(self.o.arbre.abonner)(arbre);
        let cid = rd::<u32>(arbre + TREE_CONTROL_ID);
        if cid != u32::MAX {
            let mut e = objet(entrees, cid);
            if e != 0 && rd::<u32>(e + ENTRY_ID) != cid {
                self.detruire(x.genre, x.cle);
                return Err(format!("control entry {cid:x} is taken"));
            }
            // Celle d'un arbre encore inscrit : la prendre lui volerait ses unités.
            let autre = if e == 0 { 0 } else { rd::<usize>(e + ENTRY_CONTROLLER) };
            if autre != 0 && autre != arbre + TREE_CONTROLLER && rd::<u8>(autre - TREE_CONTROLLER + AR_REGISTERED) != 0 {
                self.detruire(x.genre, x.cle);
                return Err(format!("control entry {cid:x} belongs to another tree"));
            }
            if e == 0 {
                e = fonction::<FnU32>(self.o.arbre.entree)(entrees, cid);
                if e == 0 {
                    self.detruire(x.genre, x.cle);
                    return Err(format!("control entry {cid:x} not created"));
                }
                wr::<u32>(e + ENTRY_ID, cid);
                for p in ENTRY_PRIORITIES {
                    wr::<u32>(e + p, rd::<u32>(arbre + TREE_PRIORITY));
                }
                compteur_creation(entrees, cid);
            }
            wr::<usize>(e + ENTRY_CONTROLLER, arbre + TREE_CONTROLLER);
        }
        fonction::<Fn1>(self.o.arbre.liens)(arbre);
        fonction::<Fn1>(self.o.arbre.contrats)(arbre);
        Ok(arbre)
    }

    unsafe fn creer_operation(&self, x: &Objet, pool: usize, flux: &mut Flux) -> Result<usize, String> {
        let joueur = self.joueur(x.cle)?;
        let op = non_nul(fonction::<FnU32>(self.o.operation_place)(pool, numero(x.cle)))?;
        self.lire(op, flux);
        completer_operation(op, joueur);
        Ok(op)
    }

    /// Les étapes de la fabrique, et les données de son type avant les deux dernières.
    unsafe fn creer_unite(&self, x: &Objet, flux: &mut Flux) -> Result<usize, String> {
        let o = &self.o.unite;
        let unites = self.champ(x.cle, PLAYER_UNITS)?;
        let u = non_nul(fonction::<FnU32>(o.place)(unites, numero(x.cle)))?;
        self.lire(u + UNIT_ARCHIVE, flux);
        fonction::<Fn1>(o.typer)(u);
        // Pas inscrite : il manque toujours un objet, le rechargement est demandé. Elle quitte d'abord son
        // conteneur, où l'IA la trouverait sans les données de son type. Pas par la fabrique : la mort
        // d'une unité prévient ses écouteurs, qui les liraient aussi.
        if rd::<usize>(u + UNIT_TYPE_DATA) == 0 {
            fonction::<FnU32>(o.liberer)(unites + UNITS_POOL, numero(x.cle));
            return Err("its type is unknown".into());
        }
        for f in [o.inscrire, o.afficher] {
            fonction::<Fn1>(f)(u);
        }
        Ok(u + UNIT_ARCHIVE)
    }

    /// Les étapes de la fabrique et la table du chargement. L'affichage attend les deltas
    /// (`afficher_ville`).
    unsafe fn creer_ville(&self, x: &Objet, flux: &mut Flux) -> Result<usize, String> {
        let o = &self.o.ville;
        let villes = self.champ(x.cle, PLAYER_CITIES)?;
        let v = non_nul(fonction::<FnU32>(o.place)(villes, numero(x.cle)))?;
        self.lire(v + CITY_ARCHIVE, flux);
        fonction::<Fn1>(o.inscrire)(v);
        fonction::<Fn1>(o.table)(v);
        Ok(v + CITY_ARCHIVE)
    }

    /// Celles du chargement d'une partie, si sa ville existe et n'en a pas d'autre : la liaison écrirait
    /// dans une ville absente, ou laisserait l'autre lié à une ville qui ne le connaît plus. La fabrique ne
    /// le met pas en place, et le jeu plante au premier tour sur ses tables vides : comme le chargement,
    /// la mise en place pour sa ville, que la première lecture donne, puis une seconde lecture, puisque
    /// la mise en place remet ses valeurs à zéro, et la fin du chargement.
    unsafe fn creer_ia_ville(&self, x: &Objet, flux: &mut Flux) -> Result<usize, String> {
        let o = &self.o.ia_ville;
        let conteneur = self.champ(x.cle, PLAYER_CITYBUILDS)? + CITYBUILDS_POOL;
        let villes = self.champ(x.cle, PLAYER_CITIES)? + CITIES_POOL;
        let ia = non_nul(fonction::<FnU32>(o.place)(conteneur, numero(x.cle)))?;
        self.lire(ia, flux);
        let id = rd::<u32>(ia + CITYBUILD_CITY_ID);
        let sienne = rd::<i16>(ia + CITYBUILD_PLAYER) as i32 == joueur(x.cle) && rd::<u32>(ia + CITYBUILD_ID) == numero(x.cle);
        let v = if sienne && id != u32::MAX { objet(villes, id) } else { 0 };
        let autre = if v == 0 { 0 } else { rd::<usize>(v + CITY_CITYBUILD) };
        let erreur = if v == 0 || rd::<u32>(v + CITY_ID) != id {
            Some(format!("its city {id:x} is missing"))
        } else if autre != 0 && autre != ia && rd::<u8>(autre + AR_REGISTERED) != 0 {
            Some(format!("its city {id:x} has another one"))
        } else {
            None
        };
        if let Some(e) = erreur {
            // Son destructeur ne lit que le joueur de sa ville (`1803dd080`) ; une ville de toute sa
            // taille, à zéro, pour que rien ne lise au-delà.
            let mut ville = vec![0u8; CITY_TAILLE];
            wr::<i32>(ville.as_mut_ptr() as usize + CITY_PLAYER, joueur(x.cle));
            wr::<usize>(ia + CITYBUILD_CITY, ville.as_mut_ptr() as usize);
            self.detruire(x.genre, x.cle);
            return Err(e);
        }
        fonction::<FnPreparer>(o.preparer)(ia, v, 1);
        self.lire(ia, &mut Flux::sur(x.donnees, x.taille));
        wr::<u8>(ia + CITYBUILD_LOADED_FLAG, 1);
        fonction::<Fn1>(o.charger)(ia);
        fonction::<Fn1>(o.inscrire)(ia);
        fonction::<Fn1>(o.contrats)(ia);
        Ok(ia)
    }

    /// L'affichage attend que les deltas aient rendu son lieu à son propriétaire (`afficher_quartier`).
    unsafe fn creer_quartier(&self, x: &Objet, flux: &mut Flux) -> Result<usize, String> {
        let quartiers = self.champ(x.cle, PLAYER_DISTRICTS)?;
        let q = non_nul(fonction::<FnU32>(self.o.quartier.place)(quartiers, numero(x.cle)))?;
        self.lire(q, flux);
        Ok(q)
    }

    /// La carte, et les données du lieu d'un quartier.
    unsafe fn lieu(&self, q: usize) -> Result<(usize, usize), String> {
        let carte = non_nul(fonction::<Fn0>(self.o.quartier.carte)())?;
        let lieu = non_nul(vfn::<Fn2>(carte, MAP_PLOT)(carte, q + DISTRICT_PLACE))?;
        Ok((carte, non_nul(vfn::<Fn1>(lieu, PLOT_DATA)(lieu))?))
    }

    /// Ce que la dernière étape de la fabrique lit sans le vérifier : le propriétaire du lieu et la ville.
    unsafe fn verifier_quartier(&self, q: usize, cle: u64) -> Result<(), String> {
        if rd::<u8>(q + DISTRICT_NO_CITY) == 0 {
            let (_, donnees) = self.lieu(q)?;
            let proprietaire = rd::<i8>(donnees + PLOT_OWNER) as i32;
            if proprietaire != joueur(cle) {
                return Err(format!("its plot belongs to {proprietaire}"));
            }
            let villes = self.champ(cle, PLAYER_CITIES)? + CITIES_POOL;
            let ville = rd::<u32>(q + DISTRICT_CITY);
            if ville == u32::MAX || objet(villes, ville) == 0 {
                return Err(format!("its city {ville:x} is missing"));
            }
        }
        Ok(())
    }

    /// La dernière étape de la fabrique.
    unsafe fn afficher_quartier(&self, q: usize, cle: u64) -> Result<(), String> {
        self.verifier_quartier(q, cle)?;
        fonction::<Fn1>(self.o.quartier.afficher)(q);
        Ok(())
    }

    /// Ce qui est bâti sur le lieu d'un quartier : (type, fini).
    unsafe fn batiments(&self, q: usize, cle: u64) -> Vec<(u32, bool)> {
        let (Ok((carte, donnees)), Ok(villes)) = (self.lieu(q), self.champ(cle, PLAYER_CITIES)) else {
            return Vec::new();
        };
        match objet(villes + CITIES_POOL, rd::<u32>(q + DISTRICT_CITY)) {
            0 => Vec::new(),
            v => batis(v, index_lieu(q + DISTRICT_PLACE, rd::<i32>(carte + MAP_WIDTH)), rd::<i16>(donnees + PLOT_WONDER)),
        }
    }

    /// Les événements de la prise d'une ville, qui montre ainsi les bâtiments qu'elle garde ; pour une
    /// merveille en chantier, ceux de sa mise en chantier, sans « changé ».
    unsafe fn montrer_batiment(&self, q: usize, cle: u64, b: u32, fini: bool) {
        let (o, place) = (&self.o.batiment, q + DISTRICT_PLACE);
        fonction::<FnEvenementLieu>(o.ajout)(BUILDING_ADDED, place, b, 0);
        if fini {
            let ville = cle & 0xffff | CITY_KEY << 16 | (rd::<u32>(q + DISTRICT_CITY) as u64) << 32;
            let ville = &ville as *const u64 as usize;
            fonction::<FnEvenement>(self.o.quartier.evenement)(BUILDING_CAPTURED, ville, place, b, 100);
        }
        let vue = vue_du_lieu(fonction::<Fn0>(o.vue)(), place);
        if vue != 0 {
            fonction::<FnEcrire>(o.lieu)(BUILDING_SEEN | (b as usize) << 32, place, vue);
        }
    }

    unsafe fn cacher_batiment(&self, place: usize, b: u32) {
        fonction::<FnEcrire>(self.o.batiment.lieu)(BUILDING_REMOVED, place, b);
    }

    unsafe fn cacher_quartier(&self, cle: u64, place: usize) {
        fonction::<FnEvenement>(self.o.quartier.evenement)(DISTRICT_REMOVED, &cle as *const u64 as usize, place, 0, 0);
    }

    unsafe fn montre(&self, q: usize, cle: u64) -> Montre {
        Montre {
            place: [rd::<i32>(q + DISTRICT_PLACE), rd::<i32>(q + DISTRICT_PLACE + 4)],
            genre: rd::<u32>(q + DISTRICT_TYPE),
            batis: self.batiments(q, cle),
        }
    }

    /// Ce que la carte montre de chaque quartier avant le gestionnaire d'origine, sauf ceux que cette
    /// réparation a créés (`terminer` les montre).
    pub(super) unsafe fn quartiers_montres(&self, suite: Option<&Suite>) -> HashMap<u64, Montre> {
        let mut m = HashMap::new();
        for j in 0..64 {
            let p = fonction::<FnJoueur>(self.o.joueur)(j);
            let quartiers = if p == 0 { 0 } else { rd::<usize>(p + PLAYER_DISTRICTS) };
            if quartiers == 0 {
                continue;
            }
            for q in objets(quartiers + DISTRICTS_POOL) {
                let cle = rd::<u64>(q + AR_KEY);
                if rd::<u8>(q + AR_REGISTERED) != 0 && !suite.is_some_and(|s| s.quartiers.contains(&cle)) {
                    m.insert(cle, self.montre(q, cle));
                }
            }
        }
        m
    }

    /// Un quartier que les deltas ont changé de type, de lieu ou de bâtiments : rien ne le dit à la carte.
    /// L'ancien en est retiré, puis le nouveau montré. Rend les clés de ceux-là.
    pub(super) unsafe fn remontrer_quartiers(&self, avant: &HashMap<u64, Montre>) -> Vec<u64> {
        let mut cles: Vec<u64> = avant.keys().copied().collect();
        cles.sort_unstable();
        cles.retain(|&cle| {
            let Some(q) = inscrite(self.mgr, cle) else { return false };
            let (ancien, nouveau) = (&avant[&cle], self.montre(q, cle));
            if *ancien == nouveau || self.verifier_quartier(q, cle).is_err() {
                return false;
            }
            let (quartier, caches, montres) = ancien.vers(&nouveau);
            let place = ancien.place.as_ptr() as usize;
            for b in caches {
                self.cacher_batiment(place, b);
            }
            if quartier {
                self.cacher_quartier(cle, place);
                fonction::<Fn1>(self.o.quartier.afficher)(q);
            }
            for (b, fini) in montres {
                self.montrer_batiment(q, cle, b, fini);
            }
            true
        });
        cles
    }

    /// La dernière étape de la fabrique, qui affiche aussi ses quartiers.
    unsafe fn afficher_ville(&self, v: usize, cle: u64) -> Result<(), String> {
        let quartiers = self.champ(cle, PLAYER_DISTRICTS)? + DISTRICTS_POOL;
        for id in quartiers_de(v) {
            let q = objet(quartiers, id);
            if q != 0 {
                self.verifier_quartier(q, cle).map_err(|e| format!("district {id:x}: {e}"))?;
            }
        }
        fonction::<Fn1>(self.o.ville.afficher)(v);
        Ok(())
    }

    /// Après le gestionnaire d'origine, qui a pu relire les objets créés. Rend ce qui demande le
    /// rechargement complet.
    pub(super) unsafe fn terminer(&self, suite: &Suite) -> Option<String> {
        let mut recharger = None;
        for &f in &suite.formations_gardees {
            let o = self.formation(f);
            if o == 0 || rd::<u32>(o + FORMATION_UNIT_COUNT) == 0 {
                recharger.get_or_insert(format!("Formation {}-{:x} kept for the host's unit has no unit after the deltas", f.0, f.1));
            }
        }
        // Une unité créée dans une formation : la liste de la formation la compte (deltas), mais rien ne
        // relie l'unité à elle (sa création ne cherche pas sa formation) ; la formation relie ses unités,
        // comme à la fin de sa propre création.
        for &cle in &suite.unites {
            let Some(a) = inscrite(self.mgr, cle) else { continue };
            let u = a - UNIT_ARCHIVE;
            let f = self.formation_listant(joueur(cle), rd::<u32>(u + UNIT_ID));
            if f != 0 && rd::<usize>(u + UNIT_FORMATION) != f {
                fonction::<Fn1>(self.o.lier_formation)(f);
                log_limited(&format!("Unit {}-{:x} linked to its formation {:x}", joueur(cle), numero(cle), rd::<u32>(f + FORMATION_ID)));
            }
        }
        for &cle in &suite.arbres {
            if let Some(a) = inscrite(self.mgr, cle) {
                fonction::<Fn1>(self.o.arbre.liens)(a);
            }
        }
        for &cle in &suite.operations {
            if let (Some(a), Ok(j)) = (inscrite(self.mgr, cle), self.joueur(cle)) {
                completer_operation(a, j);
            }
        }
        let mut villes = HashSet::new();
        for &cle in &suite.villes {
            if let Some(a) = inscrite(self.mgr, cle) {
                villes.insert((joueur(cle), numero(cle)));
                if let Err(e) = self.afficher_ville(a - CITY_ARCHIVE, cle) {
                    recharger.get_or_insert(format!("City {}-{:x} not shown on the map ({e})", joueur(cle), numero(cle)));
                }
            }
        }
        for &cle in &suite.quartiers {
            if let Some(q) = inscrite(self.mgr, cle) {
                // Ceux d'une ville créée : elle les a affichés.
                let r = if villes.contains(&(joueur(cle), rd::<u32>(q + DISTRICT_CITY))) {
                    self.verifier_quartier(q, cle)
                } else {
                    self.afficher_quartier(q, cle)
                };
                if let Err(e) = r {
                    recharger.get_or_insert(format!("District::Instance {}-{:x} not shown on the map ({e})", joueur(cle), numero(cle)));
                    continue;
                }
                for (b, fini) in self.batiments(q, cle) {
                    self.montrer_batiment(q, cle, b, fini);
                }
            }
        }
        self.terminer_contrats(suite, &mut recharger);
        recharger
    }

    /// Une unité que les deltas ont fait changer de type garde les données de l'ancien (`+0x98`) : le jeu
    /// ne les pose qu'à la création et au chargement. Le modèle de l'ancien est aussi retiré de la carte, et
    /// l'unité montrée de nouveau par la dernière étape de sa création, qui n'envoie que des événements.
    /// Rend le nombre d'unités remises à jour.
    pub(super) unsafe fn retyper(&self) -> usize {
        let o = &self.o.unite;
        let base = fonction::<Fn0>(o.base)();
        if base == 0 {
            return 0;
        }
        let mut n = 0;
        for j in 0..64 {
            let p = fonction::<FnJoueur>(self.o.joueur)(j);
            let unites = if p == 0 { 0 } else { rd::<usize>(p + PLAYER_UNITS) };
            if unites == 0 {
                continue;
            }
            for u in objets(unites + UNITS_POOL) {
                if rd::<u8>(u + UNIT_ARCHIVE + AR_REGISTERED) == 0 {
                    continue;
                }
                let t = fonction::<FnU32>(o.donnees)(base, rd::<u32>(u + UNIT_TYPE_INDEX));
                if t != 0 && t != rd::<usize>(u + UNIT_TYPE_DATA) {
                    let cle = j as u64 | UNIT_KEY << 16 | (rd::<u32>(u + UNIT_ID) as u64) << 32;
                    fonction::<Fn2>(o.evenement)(UNIT_REMOVED, &cle as *const u64 as usize);
                    fonction::<Fn1>(o.typer)(u);
                    fonction::<Fn1>(o.afficher)(u);
                    n += 1;
                }
            }
        }
        n
    }
}

pub(super) fn non_nul(p: usize) -> Result<usize, String> {
    if p == 0 {
        Err("nothing created".into())
    } else {
        Ok(p)
    }
}

/// Un `AI::CityBuild` qui va être détruit sans sa ville : le destructeur de la ville le détruirait encore.
unsafe fn detacher_ia_ville(ia: usize) {
    let v = rd::<usize>(ia + CITYBUILD_CITY);
    if v != 0 && rd::<usize>(v + CITY_CITYBUILD) == ia {
        wr::<usize>(v + CITY_CITYBUILD, 0);
    }
}

/// Numéros des quartiers d'une ville.
unsafe fn quartiers_de(v: usize) -> Vec<u32> {
    let (ids, n) = (rd::<usize>(v + CITY_DISTRICT_IDS), rd::<u32>(v + CITY_DISTRICT_COUNT) as usize);
    if ids == 0 || n > 0x1000 {
        return Vec::new();
    }
    (0..n).map(|i| rd::<u32>(ids + 4 * i)).collect()
}

/// Numéro d'un lieu `{x, y}` sur une carte de cette largeur.
unsafe fn index_lieu(place: usize, largeur: i32) -> i32 {
    rd::<i32>(place + 4) * largeur + rd::<i32>(place)
}

/// Les bâtiments d'une ville sur ce lieu, et sa merveille si elle est encore en chantier : (type, fini).
unsafe fn batis(v: usize, lieu: i32, merveille: i16) -> Vec<(u32, bool)> {
    let (lieux, n) = (rd::<usize>(v + CITY_BUILDING_PLOTS), rd::<u32>(v + CITY_BUILDING_COUNT));
    if lieux == 0 || n > 0x1000 {
        return Vec::new();
    }
    let mut b: Vec<_> = (0..n).filter(|&i| rd::<i16>(lieux + 2 * i as usize) as i32 == lieu).map(|i| (i, true)).collect();
    if merveille >= 0 && !b.iter().any(|&(i, _)| i == merveille as u32) {
        b.push((merveille as u32, false));
    }
    b
}

/// Ce que voit un joueur d'un lieu : 2 visible, 1 découvert, 0 inconnu.
unsafe fn vue_du_lieu(vue: usize, place: usize) -> u32 {
    if vue == 0 {
        return 0;
    }
    let i = index_lieu(place, rd::<i32>(vue + VIEW_WIDTH)) as usize;
    let vus = rd::<usize>(vue + VIEW_COUNTS);
    if i < rd::<u32>(vus + VIEW_COUNTS_LEN) as usize && rd::<i16>(rd::<usize>(vus + VIEW_COUNTS_LIST) + 2 * i) > 0 {
        return 2;
    }
    (rd::<u8>(rd::<usize>(vue + VIEW_REVEALED) + i) != 0) as u32
}

/// Ce que fait le chargement d'une partie : le joueur, et pour chaque équipe son joueur et sa
/// définition.
unsafe fn completer_operation(op: usize, joueur: usize) {
    wr::<usize>(op + OP_PLAYER, joueur);
    let (defs, equipes) = (rd::<usize>(op + OP_DEFS), rd::<usize>(op + OP_TEAMS));
    let n = rd::<u32>(op + OP_TEAM_COUNT).min(rd::<u32>(op + OP_DEF_COUNT)) as usize;
    for i in 0..n {
        wr::<usize>(equipes + i * OP_TEAM_SIZE, joueur);
        wr::<usize>(equipes + i * OP_TEAM_SIZE + 8, defs + i * OP_DEF_SIZE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La ville oublie son `AI::CityBuild`, pas celui d'un autre.
    #[test]
    fn citybuild_detached() {
        let (mut ville, mut ia, mut autre) = (vec![0u8; 0x2000], vec![0u8; 0x200], vec![0u8; 0x200]);
        let (v, i, a) = (ville.as_mut_ptr() as usize, ia.as_mut_ptr() as usize, autre.as_mut_ptr() as usize);
        unsafe {
            wr::<usize>(i + CITYBUILD_CITY, v);
            wr::<usize>(a + CITYBUILD_CITY, v);
            wr::<usize>(v + CITY_CITYBUILD, a);
            detacher_ia_ville(i);
            assert_eq!(rd::<usize>(v + CITY_CITYBUILD), a);
            detacher_ia_ville(a);
            assert_eq!(rd::<usize>(v + CITY_CITYBUILD), 0);
            wr::<usize>(i + CITYBUILD_CITY, 0);
            detacher_ia_ville(i);
        }
    }

    /// Numéros des quartiers d'une ville ; une liste vide ou absurde : aucun.
    #[test]
    fn city_districts() {
        let ids = [0x0001_0000u32, 0x0003_0002];
        let mut ville = vec![0u8; 0x1000];
        let v = ville.as_mut_ptr() as usize;
        unsafe {
            assert_eq!(quartiers_de(v), []);
            wr::<usize>(v + CITY_DISTRICT_IDS, ids.as_ptr() as usize);
            wr::<u32>(v + CITY_DISTRICT_COUNT, 2);
            assert_eq!(quartiers_de(v), ids);
            wr::<u32>(v + CITY_DISTRICT_COUNT, 0x10000);
            assert_eq!(quartiers_de(v), []);
        }
    }

    /// Ce qui est bâti sur un lieu : les bâtiments de la ville, la merveille en chantier que seul le lieu
    /// connaît, et une seule fois celle qui est finie.
    #[test]
    fn buildings_on_a_plot() {
        let lieux = [-1i16, 47, 30, 47];
        let mut ville = vec![0u8; 0x1000];
        let v = ville.as_mut_ptr() as usize;
        unsafe {
            assert_eq!(batis(v, 47, -1), []);
            wr::<usize>(v + CITY_BUILDING_PLOTS, lieux.as_ptr() as usize);
            wr::<u32>(v + CITY_BUILDING_COUNT, 4);
            assert_eq!(batis(v, 47, -1), [(1, true), (3, true)]);
            assert_eq!(batis(v, 47, 3), [(1, true), (3, true)]);
            assert_eq!(batis(v, 30, 0), [(2, true), (0, false)]);
            assert_eq!(batis(v, 12, 0), [(0, false)]);
            assert_eq!(batis(v, 12, -1), []);
            let place = [7i32, 4];
            assert_eq!(index_lieu(place.as_ptr() as usize, 10), 47);
        }
    }

    /// Ce que la carte doit changer d'un quartier relu : rien, ses bâtiments seuls, ou tout.
    #[test]
    fn district_shown_again() {
        let m = |x, genre, batis: &[(u32, bool)]| Montre { place: [x, 4], genre, batis: batis.to_vec() };
        let a = m(7, 2, &[(4, true), (9, true)]);
        assert_eq!(a.vers(&a), (false, vec![], vec![]));
        // Une bibliothèque de plus, un autre bâtiment de moins.
        assert_eq!(a.vers(&m(7, 2, &[(4, true), (5, true)])), (false, vec![9], vec![(5, true)]));
        // Un autre type ou un autre lieu : tout ce qui est bâti suit le quartier.
        for b in [m(7, 3, &[(4, true)]), m(8, 2, &[(4, true)])] {
            assert_eq!(a.vers(&b), (true, vec![4, 9], vec![(4, true)]));
        }
        // Deux merveilles sous le même numéro ; la même, finie chez l'hôte.
        assert_eq!(m(7, 13, &[(50, true)]).vers(&m(7, 13, &[(48, false)])), (false, vec![50], vec![(48, false)]));
        assert_eq!(m(7, 13, &[(50, false)]).vers(&m(7, 13, &[(50, true)])), (false, vec![50], vec![(50, true)]));
    }

    /// Ce que voit le joueur : un lieu visible, un lieu découvert, un lieu inconnu, et pas de joueur.
    #[test]
    fn plot_view() {
        let (nombres, decouverts) = ([0i16, 2, 0, 0], [0u8, 1, 1, 0]);
        let liste = [0usize, 4, nombres.as_ptr() as usize];
        let mut vue = vec![0u8; 0x200];
        let p = vue.as_mut_ptr() as usize;
        unsafe {
            wr::<i32>(p + VIEW_WIDTH, 2);
            wr::<usize>(p + VIEW_COUNTS, liste.as_ptr() as usize);
            wr::<usize>(p + VIEW_REVEALED, decouverts.as_ptr() as usize);
            let de = |x: i32, y: i32| vue_du_lieu(p, [x, y].as_ptr() as usize);
            assert_eq!([de(0, 0), de(1, 0), de(0, 1), de(1, 1)], [0, 2, 1, 0]);
            assert_eq!(vue_du_lieu(0, [0i32, 0].as_ptr() as usize), 0);
        }
    }

    /// Conteneur de deux morceaux : place libre, place prise, place au-delà ; compteur.
    #[test]
    fn pool() {
        let mut morceaux = [[0usize; 24]; 2];
        morceaux[1][3 * 2] = 0x9999;
        let table = [morceaux[0].as_ptr() as usize, morceaux[1].as_ptr() as usize];
        let mut pool = [0usize; 9];
        pool[0] = table.as_ptr() as usize;
        pool[1] = pool[0] + 16;
        let p = pool.as_mut_ptr() as usize;
        unsafe {
            assert_eq!(objet(p, 0x0005_000a), 0x9999);
            assert_eq!(objet(p, 0x0005_0002), 0);
            assert_eq!(objet(p, 0x0005_0010), 0);
            assert_eq!(objets(p), [0x9999]);
            let compteur = || rd::<u32>(p + POOL_SERIAL);
            wr::<u32>(p + POOL_SERIAL, 0x0005_0000);
            compteur_creation(p, 0x0007_000a);
            assert_eq!(compteur(), 0x0007_0000);
            compteur_creation(p, 0x0006_0001);
            assert_eq!(compteur(), 0x0007_0000);
            compteur_retrait(p, 0x0006_0001);
            assert_eq!(compteur(), 0x0007_0000);
            compteur_retrait(p, 0x0007_000a);
            assert_eq!(compteur(), 0x0006_0000);
        }
    }

    /// Deux équipes pour trois définitions ; chacune a son joueur et sa définition.
    #[test]
    fn operation_teams() {
        let mut equipes = [0u8; 2 * OP_TEAM_SIZE];
        let mut op = [0u8; 0x300];
        let (o, e) = (op.as_mut_ptr() as usize, equipes.as_mut_ptr() as usize);
        unsafe {
            wr::<usize>(o + OP_DEFS, 0x1000);
            wr::<u32>(o + OP_DEF_COUNT, 3);
            wr::<usize>(o + OP_TEAMS, e);
            wr::<u32>(o + OP_TEAM_COUNT, 2);
            completer_operation(o, 0x77);
            assert_eq!(rd::<usize>(o + OP_PLAYER), 0x77);
            assert_eq!([rd::<usize>(e), rd::<usize>(e + 8)], [0x77, 0x1000]);
            assert_eq!([rd::<usize>(e + OP_TEAM_SIZE), rd::<usize>(e + OP_TEAM_SIZE + 8)], [0x77, 0x1030]);
        }
    }

}
