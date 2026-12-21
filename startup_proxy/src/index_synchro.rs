//! Index des tables du contrôle de synchro (`index_synchro=on|verify|off`, `on` par défaut). Voir
//! `analyses/passage_de_tour_reseau/README.md`, piste 5.
//!
//! **Le constat.** Les tables de hachage du contrôle de synchro rangent une archive dans le seau
//! `(clé & 0xffffffff) % nombre de seaux`. Or presque toutes les clés d'archive valent
//! `(numéro << 32) | 0x0045ffff` : dans une partie de 43 000 archives, 41 700 tombent dans le même
//! seau, et chaque recherche parcourt cette chaîne. Le contrôle en fait des dizaines de milliers à
//! chaque fin de tour : environ 12 s d'image figée chez le client et 18 s chez l'hôte, avec ou sans
//! BGE.
//!
//! **Ce qui change.** Les cinq parcours de chaîne qui coûtent (relevés par échantillonnage des
//! piles pendant le gel) passent par un index clé → nœud, tenu à côté de la table. La table n'est
//! pas modifiée : mêmes seaux, mêmes nœuds, mêmes données envoyées. En DX11 .74 :
//! - construction du contrôle par le client (`1407f7350`) : les deux parcours de sa
//!   recherche-insertion (`1407f1080`) ;
//! - lecture d'un contrôle reçu (`14080afb0`) : le parcours qui précède chaque insertion ;
//! - traitement du contrôle par l'hôte (`1407f53d0`) : chaque archive du client cherchée parmi
//!   celles inscrites chez l'hôte (nœud suivant en +0x10), puis chaque archive de l'hôte parmi
//!   celles du client (+0x28).
//!
//! **Portée.** Un index ne vit que pendant l'une de ces trois fonctions, sur le fil qui l'exécute :
//! construit au premier usage d'une table, jeté à la sortie. Hors de ces fonctions, le relais fait
//! le parcours comme le jeu.
//!
//! **Un index ne sert que s'il décrit la table.** À chaque recherche, il doit retrouver le même
//! tableau de seaux, le même nombre de seaux et d'éléments. Pour les archives de l'hôte, aucune
//! inscription ni désinscription ne doit avoir été comptée par `cache_synchro` depuis (sans ses
//! compteurs, ce parcours reste celui du jeu). Une insertion du jeu juste après une recherche
//! manquée est suivie : un élément de plus, et la clé cherchée en tête de son seau, même après un
//! agrandissement du tableau (les nœuds ne bougent pas). Tout autre changement reconstruit l'index
//! depuis la table. Un nœud rendu par l'index doit porter la clé cherchée.
//!
//! **Sites, sans table d'adresses.** Les quatre parcours sont trouvés par motif (un seul chacun, en
//! DX11 comme en DX12). La construction est la seule fonction qui appelle la recherche-insertion
//! (deux fois) ; la lecture et le traitement sont les fonctions qui contiennent leurs parcours. Leurs
//! premiers octets doivent être ceux attendus : ils sont recopiés dans le trampoline.
//!
//! **Modes** (`rollover_proxy.cfg`) : `index_synchro=on|verify|off`. `verify` fait aussi le parcours
//! du jeu, rend son résultat et note tout écart avec l'index. Une ligne de journal par portée
//! utilisée : recherches, trouvées, insertions suivies, index construits, durée de la fonction.
//! `actif=off` ne pose rien.

use crate::pe::{find_pattern, pattern, Image};
use crate::{log, patch, win};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

// ---------------------------------------------------------------------------------------------
// Sites

/// La recherche-insertion du contrôle du client, de son début jusqu'après son second parcours :
/// premier parcours (nœud suivant en `[rax+28h]`) ; si la clé manque, nœud préparé (`call`), second
/// parcours (`[rbx+28h]`), puis l'insertion (`mov r9d,[rdi+14h]`, le nombre d'éléments).
const SIG_A: &str = "40 57 48 81 EC 90 00 00 00 44 8B 41 10 4C 8B D2 4C 8B 49 08 33 D2 48 8B F9 41 8B 02 41 F7 F0 \
    49 8B 04 D1 48 85 C0 74 16 49 8B 0A 0F 1F 44 00 00 48 3B 08 74 0D 48 8B 40 28 48 85 C0 75 F2 4B 8B 04 C1 \
    4B 3B 04 C1 74 0D 48 83 C0 08 48 81 C4 90 00 00 00 5F C3 33 C0 48 89 9C 24 A8 00 00 00 48 89 44 24 40 \
    48 8D 54 24 38 48 89 44 24 48 48 8D 4C 24 68 48 89 44 24 30 49 8B 02 48 89 AC 24 B0 00 00 00 48 89 44 24 58 \
    8B 44 24 30 48 89 B4 24 88 00 00 00 4C 89 BC 24 80 00 00 00 45 33 FF 89 44 24 60 4C 89 7C 24 44 \
    44 89 7C 24 4C 4C 89 7C 24 38 44 89 7C 24 40 E8 ?? ?? ?? ?? 8B 44 24 58 33 D2 44 8B 47 10 48 8B 74 24 58 \
    41 F7 F0 48 8B 47 08 8B EA 48 8B 1C D0 48 85 DB 74 15 0F 1F 00 48 3B 33 0F 84 ?? ?? ?? ?? 48 8B 5B 28 \
    48 85 DB 75 EE 44 8B 4F 14 48 8D";
/// Premier parcours : table `rdi`, clé `[r10]`, nombre de seaux `r8`, seaux `r9` ; rend dans `rax`
/// le nœud ou la fin (`[r9+r8*8]`), comparé ensuite à la fin.
const A1: (u32, u32) = (0x1f, 0x42);
/// Second parcours : table `rdi`, clé `rsi` ; `rbx` vaut le nœud (saut `je` vers la suite) ou 0
/// (l'insertion). `r8` (nombre de seaux) reste un argument de l'appel qui suit.
const A2: (u32, u32) = (0xd4, 0xf2);
const A2_SAUT: u32 = 0xe3;

/// Lecture d'un contrôle reçu : clé lue (`rdi`), seau calculé dans la table `rsi`, parcours
/// (`[r9+28h]`), puis l'insertion (`mov r9d,[rsi+14h]`).
const SIG_B: &str = "48 8B 7D EF 44 8B 65 EF 33 D2 44 8B 46 10 41 8B C4 41 F7 F0 48 8B 46 08 44 89 75 0F 44 8B F2 \
    4C 8B 0C D0 4D 85 C9 74 12 49 3B 39 0F 84 ?? ?? ?? ?? 4D 8B 49 28 4D 85 C9 75 EE 44 8B 4E 14";
/// `r9` vaut le nœud (saut `je`) ou 0 (l'insertion). `r8` reste un argument de l'appel qui suit.
const B: (u32, u32) = (0x1f, 0x3a);
const B_SAUT: u32 = 0x2b;

/// Traitement par l'hôte : la clé d'une archive du client (`[r14]`) cherchée parmi les archives
/// inscrites chez le gestionnaire `rsi` (seaux `[rsi+18h]`, nombre `[rsi+20h]`, nœud suivant en
/// +0x10).
const SIG_C: &str = "8B 4E 20 33 D2 41 8B 06 4C 8B 46 18 F7 F1 49 8B 1C D0 48 85 DB 74 16 49 8B 06 0F 1F 44 00 00 \
    48 3B 03 74 0D 48 8B 5B 10 48 85 DB 75 F2 49 8B 1C C8 8B 4E 20 49 3B 1C C8 0F 85 ?? ?? ?? ??";
/// `rbx` vaut le nœud ou la fin (`[r8+rcx*8]`). La suite relit le nombre de seaux et compare.
const C: (u32, u32) = (0x0e, 0x31);

/// Traitement par l'hôte : la clé d'une archive de l'hôte (`[rdi]`) cherchée parmi celles du client,
/// table en `rbx+40h` (seaux `[rbx+48h]`, nombre `[rbx+50h]`, nœud suivant en +0x28).
const SIG_D: &str = "48 8B 9D ?? ?? ?? ?? 44 8B 43 50 33 D2 8B 07 4C 8B 4B 48 41 F7 F0 49 8B 14 D1 48 85 D2 74 15 \
    48 8B 07 0F 1F 40 00 48 3B 02 74 0D 48 8B 52 28 48 85 D2 75 F2 4B 8B 14 C1 4B 3B 14 C1 0F 85 ?? ?? ?? ??";
/// `rdx` vaut le nœud ou la fin (`[r9+r8*8]`), comparé ensuite à la fin.
const D: (u32, u32) = (0x16, 0x38);

/// Premiers octets des trois fonctions, recopiés dans leur trampoline : aucun n'est relatif à RIP.
/// Construction : `mov [rsp+10h],rbx` puis sept `push`.
const PRO_CONSTRUCTION: [u8; 16] = [0x48, 0x89, 0x5C, 0x24, 0x10, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57];
/// Lecture : `mov [rsp+8],rcx`, cinq `push`, `lea rbp,[rsp-37h]`.
const PRO_LECTURE: [u8; 17] = [0x48, 0x89, 0x4C, 0x24, 0x08, 0x55, 0x53, 0x56, 0x41, 0x55, 0x41, 0x56, 0x48, 0x8D, 0x6C, 0x24, 0xC9];
/// Traitement : `mov [rsp+10h],rdx`, `mov [rsp+8],rcx`, quatre `push`.
const PRO_GESTIONNAIRE: [u8; 15] = [0x48, 0x89, 0x54, 0x24, 0x10, 0x48, 0x89, 0x4C, 0x24, 0x08, 0x55, 0x56, 0x57, 0x41, 0x56];

/// Ce que la recherche a trouvé, en adresses relatives.
#[derive(Debug, PartialEq)]
pub struct Sites {
    /// Début des motifs : recherche-insertion, lecture, archives de l'hôte, archives du client.
    pub a: u32,
    pub b: u32,
    pub c: u32,
    pub d: u32,
    /// Suite quand le second parcours trouve la clé : après l'insertion.
    pub a2_trouve: u32,
    pub b_trouve: u32,
    pub construction: u32,
    pub lecture: u32,
    pub gestionnaire: u32,
}

pub fn locate(img: &Image) -> Result<Sites, String> {
    let text = img.section(".text").ok_or(".text introuvable")?;
    let code = img.data(&text);
    let un = |nom: &str, sig: &str| -> Result<u32, String> {
        let hits = find_pattern(code, &pattern(sig));
        let [h] = hits[..] else { return Err(format!("{nom} : {} motifs au lieu de 1", hits.len())) };
        Ok(text.rva + h as u32)
    };
    let a = un("recherche-insertion", SIG_A)?;
    let b = un("lecture", SIG_B)?;
    let c = un("archives de l'hôte", SIG_C)?;
    let d = un("archives du client", SIG_D)?;
    // Cible d'un `jcc rel32` (0F 8x).
    let cible = |site: u32| -> Option<u32> {
        let rel = i32::from_le_bytes(img.at(site + 2, 4)?.try_into().ok()?);
        Some((site as i64 + 6 + rel as i64) as u32)
    };
    let a2_trouve = cible(a + A2_SAUT).ok_or("recherche-insertion : saut illisible")?;
    let b_trouve = cible(b + B_SAUT).ok_or("lecture : saut illisible")?;
    if img.function_start(a) != Some(a) {
        return Err(format!("recherche-insertion {a:#x} : pas un début de fonction"));
    }
    let appels: Vec<Option<u32>> = img.rel32_sites(a).iter().filter(|s| s.1 == 0xe8).map(|s| img.function_start(s.0)).collect();
    let construction = match appels[..] {
        [Some(f), Some(g)] if f == g => f,
        _ => return Err(format!("recherche-insertion : {} appels au lieu de 2, d'une même fonction", appels.len())),
    };
    let lecture = img.function_start(b).ok_or("lecture : fonction introuvable")?;
    let gestionnaire = img.function_start(c).ok_or("traitement : fonction introuvable")?;
    if img.function_start(d) != Some(gestionnaire) {
        return Err(format!("archives du client {d:#x} hors du traitement {gestionnaire:#x}"));
    }
    for (nom, f, pro) in [
        ("construction", construction, &PRO_CONSTRUCTION[..]),
        ("lecture", lecture, &PRO_LECTURE[..]),
        ("traitement", gestionnaire, &PRO_GESTIONNAIRE[..]),
    ] {
        if img.at(f, pro.len()) != Some(pro) {
            return Err(format!("{nom} {f:#x} : premiers octets inattendus"));
        }
    }
    Ok(Sites { a, b, c, d, a2_trouve, b_trouve, construction, lecture, gestionnaire })
}

// ---------------------------------------------------------------------------------------------
// Les tables du jeu

/// Les cinq parcours remplacés, dans l'ordre des relais.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Site {
    A1,
    A2,
    B,
    C,
    D,
}

impl Site {
    fn de(n: usize) -> Option<Site> {
        [Site::A1, Site::A2, Site::B, Site::C, Site::D].get(n).copied()
    }

    /// Place du nœud suivant : archives inscrites chez l'hôte en +0x10, contrôles en +0x28.
    fn suivant(self) -> usize {
        if self == Site::C {
            0x10
        } else {
            0x28
        }
    }

    /// Recherche suivie d'une insertion par le jeu quand la clé manque.
    fn insertion(self) -> bool {
        matches!(self, Site::A2 | Site::B)
    }

    /// Le jeu attend la fin de la table (`seaux[nombre]`) plutôt que 0 quand la clé manque.
    fn fin_si_absente(self) -> bool {
        matches!(self, Site::A1 | Site::C | Site::D)
    }
}

unsafe fn lire<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

/// Ce qu'un index doit retrouver dans sa table : seaux (+8), nombre de seaux (+0x10), nombre
/// d'éléments (+0x14), et les inscriptions comptées par `cache_synchro` (archives de l'hôte).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Etat {
    seaux: usize,
    nb: u32,
    elements: u32,
    inscriptions: u64,
}

unsafe fn etat(table: usize, inscriptions: u64) -> Etat {
    Etat { seaux: lire(table + 8), nb: lire(table + 0x10), elements: lire(table + 0x14), inscriptions }
}

/// Tête du seau de `cle`, comme le jeu la calcule (32 bits bas de la clé).
unsafe fn tete(e: &Etat, cle: u64) -> usize {
    lire(e.seaux + 8 * ((cle as u32) % e.nb) as usize)
}

/// Le parcours du jeu : le nœud de `cle`, ou 0.
unsafe fn parcours(e: &Etat, suivant: usize, cle: u64) -> usize {
    if e.nb == 0 {
        return 0;
    }
    let mut n = tete(e, cle);
    while n != 0 {
        if lire::<u64>(n) == cle {
            return n;
        }
        n = lire(n + suivant);
    }
    0
}

/// Hachage des clés de l'index : le mélange final de MurmurHash3, pour que les 32 bits hauts
/// comptent.
#[derive(Default)]
struct Melange(u64);

impl Hasher for Melange {
    fn finish(&self) -> u64 {
        let mut x = self.0;
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        x ^ x >> 33
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ b as u64;
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 ^= n;
    }
}

type Noeuds = HashMap<u64, usize, BuildHasherDefault<Melange>>;

/// Index d'une table : `None` si la table n'a pas pu être lue (chaînes plus longues que le nombre
/// d'éléments) ; le parcours du jeu sert alors jusqu'à la sortie de la portée.
struct Index {
    table: usize,
    suivant: usize,
    etat: Etat,
    noeuds: Option<Noeuds>,
    /// Clé d'une recherche manquée avant une insertion du jeu.
    attente: Option<u64>,
}

/// Ce qu'a fait la mise à jour d'un index.
#[derive(Debug, PartialEq)]
enum Suivi {
    Inchange,
    Suivie,
    Reconstruit,
}

impl Index {
    unsafe fn construire(table: usize, suivant: usize, etat: Etat) -> Index {
        Index { table, suivant, etat, noeuds: Self::lire_table(&etat, suivant), attente: None }
    }

    unsafe fn lire_table(e: &Etat, suivant: usize) -> Option<Noeuds> {
        let mut noeuds = Noeuds::with_capacity_and_hasher(e.elements as usize, Default::default());
        let mut vus = 0u64;
        for i in 0..e.nb as usize {
            let mut n: usize = lire(e.seaux + 8 * i);
            while n != 0 {
                vus += 1;
                if vus > e.elements as u64 {
                    return None;
                }
                // Le premier de sa chaîne, comme le parcours.
                noeuds.entry(lire(n)).or_insert(n);
                n = lire(n + suivant);
            }
        }
        (vus == e.elements as u64).then_some(noeuds)
    }

    /// Accorde l'index à la table telle qu'elle est maintenant.
    unsafe fn mettre_a_jour(&mut self, maintenant: Etat) -> Suivi {
        let attente = self.attente.take();
        if self.etat == maintenant {
            return Suivi::Inchange;
        }
        if let (Some(cle), Some(noeuds)) = (attente, self.noeuds.as_mut()) {
            // Une insertion du jeu après la recherche manquée : un élément de plus, la clé en tête
            // de son seau. Un agrandissement a pu changer les seaux, pas les nœuds.
            if maintenant.elements == self.etat.elements.wrapping_add(1) && maintenant.inscriptions == self.etat.inscriptions && maintenant.nb != 0 {
                let t = tete(&maintenant, cle);
                if t != 0 && lire::<u64>(t) == cle && !noeuds.contains_key(&cle) {
                    noeuds.insert(cle, t);
                    self.etat = maintenant;
                    return Suivi::Suivie;
                }
            }
        }
        *self = Self::construire(self.table, self.suivant, maintenant);
        Suivi::Reconstruit
    }

    /// Le nœud de `cle` selon l'index (0 s'il manque), ou `None` si la table n'a pas pu être lue.
    unsafe fn trouver(&self, cle: u64) -> Option<usize> {
        let n = self.noeuds.as_ref()?.get(&cle).copied().unwrap_or(0);
        // Un nœud libéré puis réutilisé ne porte plus la clé.
        (n == 0 || lire::<u64>(n) == cle).then_some(n)
    }
}

// ---------------------------------------------------------------------------------------------
// Portées

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Portee {
    Construction,
    Lecture,
    Gestionnaire,
}

impl Portee {
    fn nom(self) -> &'static str {
        match self {
            Portee::Construction => "client check build",
            Portee::Lecture => "received check read",
            Portee::Gestionnaire => "host check",
        }
    }
}

#[derive(Default, Debug, PartialEq)]
struct Bilan {
    recherches: u64,
    trouvees: u64,
    suivies: u64,
    construits: u64,
    /// Tables illisibles : leur parcours reste celui du jeu.
    illisibles: u64,
    /// `verify` : parcours faits, et résultats différents de l'index.
    parcours: u64,
    ecarts: u64,
}

struct Cadre {
    portee: Portee,
    debut: Instant,
    index: Vec<Index>,
    bilan: Bilan,
}

#[derive(Default)]
struct Pile {
    cadres: Vec<Cadre>,
}

impl Pile {
    fn ouvrir(&mut self, portee: Portee) -> usize {
        self.cadres.push(Cadre { portee, debut: Instant::now(), index: Vec::new(), bilan: Bilan::default() });
        self.cadres.len() - 1
    }

    /// Ferme la portée ouverte en `profondeur` (et celles au-dessus, s'il en restait) : ses index
    /// sont jetés.
    fn fermer(&mut self, profondeur: usize) -> Option<Cadre> {
        if profondeur >= self.cadres.len() {
            return None;
        }
        let c = self.cadres.drain(profondeur..).next();
        c
    }

    /// Le nœud de `cle` dans `table` (0 s'il manque), pour la recherche du site `site`. L'index
    /// d'une portée englobante sert aussi ; sinon il est construit dans la portée en cours. Il faut
    /// une portée ouverte.
    unsafe fn chercher(&mut self, site: Site, table: usize, cle: u64, inscriptions: u64, verifier: bool) -> usize {
        let suivant = site.suivant();
        let maintenant = etat(table, inscriptions);
        let Some(haut) = self.cadres.len().checked_sub(1) else { return parcours(&maintenant, suivant, cle) };
        let place = self
            .cadres
            .iter()
            .enumerate()
            .rev()
            .find_map(|(k, c)| c.index.iter().position(|i| i.table == table && i.suivant == suivant).map(|j| (k, j)));
        let (k, j, construit) = match place {
            Some((k, j)) => (k, j, false),
            None => {
                let index = Index::construire(table, suivant, maintenant);
                self.cadres[haut].index.push(index);
                (haut, self.cadres[haut].index.len() - 1, true)
            }
        };
        let index = &mut self.cadres[k].index[j];
        let suivi = if construit { Suivi::Reconstruit } else { index.mettre_a_jour(maintenant) };
        let mut trouve = index.trouver(cle);
        if trouve.is_none() && index.noeuds.is_some() {
            // Nœud qui ne porte plus sa clé : la table a changé sans que l'état le montre.
            *index = Index::construire(table, suivant, maintenant);
            trouve = index.trouver(cle);
        }
        let lisible = trouve.is_some();
        let mut noeud = trouve.unwrap_or_else(|| parcours(&maintenant, suivant, cle));
        let mut ecart = None;
        if verifier && lisible {
            let p = parcours(&maintenant, suivant, cle);
            if p != noeud {
                ecart = Some((noeud, p));
                noeud = p;
                *index = Index::construire(table, suivant, maintenant);
            }
        }
        if noeud == 0 && site.insertion() {
            index.attente = Some(cle);
        }
        let b = &mut self.cadres[haut].bilan;
        b.recherches += 1;
        b.trouvees += (noeud != 0) as u64;
        b.suivies += (suivi == Suivi::Suivie) as u64;
        b.construits += (suivi == Suivi::Reconstruit) as u64;
        b.illisibles += !lisible as u64;
        if verifier && lisible {
            b.parcours += 1;
        }
        if let Some((i, p)) = ecart {
            b.ecarts += 1;
            log_limite(&format!("sync table index: verify: {site:?} table {table:#x} key {cle:#x}: index {i:#x}, walk {p:#x}"));
        }
        noeud
    }
}

fn bilan_texte(c: &Cadre, verifier: bool) -> String {
    let b = &c.bilan;
    let mut s = format!(
        "sync table index: {}: {} lookup(s), {} found, {} insert(s) followed, {} index build(s), {} ms",
        c.portee.nom(),
        b.recherches,
        b.trouvees,
        b.suivies,
        b.construits,
        c.debut.elapsed().as_millis()
    );
    if b.illisibles > 0 {
        s += &format!(", {} unreadable", b.illisibles);
    }
    if verifier {
        s += &format!(", verify: {} walked, {} differed", b.parcours, b.ecarts);
    }
    s
}

thread_local! {
    static PILE: RefCell<Pile> = const { RefCell::new(Pile { cadres: Vec::new() }) };
}

static MODE: AtomicU32 = AtomicU32::new(0);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 2000;

fn log_limite(msg: &str) {
    let n = LOGS.fetch_add(1, Ordering::Relaxed);
    if n < MAX_LOGS {
        log(msg);
    } else if n == MAX_LOGS {
        log("sync table index: log limit reached");
    }
}

fn verifier() -> bool {
    MODE.load(Ordering::Relaxed) == Mode::Verify as u32
}

/// Portée ouverte pendant l'appel d'une des trois fonctions.
struct Garde(Option<usize>);

impl Garde {
    fn ouvrir(portee: Portee) -> Garde {
        Garde(PILE.try_with(|p| p.try_borrow_mut().ok().map(|mut p| p.ouvrir(portee))).ok().flatten())
    }
}

impl Drop for Garde {
    fn drop(&mut self) {
        let Some(profondeur) = self.0 else { return };
        let ferme = PILE.try_with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.fermer(profondeur))).ok().flatten();
        if let Some(c) = ferme.filter(|c| c.bilan.recherches > 0) {
            log_limite(&bilan_texte(&c, verifier()));
        }
    }
}

/// Appelée par les relais des sites : le nœud de `cle` dans `table`, ou ce que le jeu attend quand
/// elle manque (0, ou la fin de la table).
unsafe extern "system" fn requete(site: usize, table: usize, cle: u64) -> usize {
    let Some(site) = Site::de(site) else { return 0 };
    let inscriptions = if site == Site::C { crate::cache_synchro::inscriptions() } else { Some(0) };
    let indexe = inscriptions.and_then(|n| {
        PILE.try_with(|p| {
            let mut p = p.try_borrow_mut().ok()?;
            if p.cadres.is_empty() {
                return None;
            }
            Some(p.chercher(site, table, cle, n, verifier()))
        })
        .ok()
        .flatten()
    });
    let e = etat(table, 0);
    let noeud = indexe.unwrap_or_else(|| parcours(&e, site.suivant(), cle));
    if noeud == 0 && site.fin_si_absente() {
        lire(e.seaux + 8 * e.nb as usize)
    } else {
        noeud
    }
}

// ---------------------------------------------------------------------------------------------
// Relais des sites

/// Relais d'un site : garde les registres volatils (et xmm0-5), appelle `requete(site, table, clé)`
/// selon `$charge`, range le résultat selon `$sortie`, rend tout le reste intact. La pile arrive
/// alignée comme à l'entrée d'une fonction (le site est dans le corps d'une fonction du jeu).
macro_rules! relais_site {
    ($nom:literal, $charge:literal, $sortie:literal) => {
        std::arch::global_asm!(
            ".text",
            concat!(".globl ", $nom),
            concat!(".seh_proc ", $nom),
            concat!($nom, ":"),
            "    sub rsp, 0xb8",
            "    .seh_stackalloc 0xb8",
            "    .seh_endprologue",
            "    mov qword ptr [rsp + 0x80], rax",
            "    mov qword ptr [rsp + 0x88], rcx",
            "    mov qword ptr [rsp + 0x90], rdx",
            "    mov qword ptr [rsp + 0x98], r8",
            "    mov qword ptr [rsp + 0xa0], r9",
            "    mov qword ptr [rsp + 0xa8], r10",
            "    mov qword ptr [rsp + 0xb0], r11",
            "    movups xmmword ptr [rsp + 0x20], xmm0",
            "    movups xmmword ptr [rsp + 0x30], xmm1",
            "    movups xmmword ptr [rsp + 0x40], xmm2",
            "    movups xmmword ptr [rsp + 0x50], xmm3",
            "    movups xmmword ptr [rsp + 0x60], xmm4",
            "    movups xmmword ptr [rsp + 0x70], xmm5",
            $charge,
            "    call {requete}",
            $sortie,
            "    movups xmm0, xmmword ptr [rsp + 0x20]",
            "    movups xmm1, xmmword ptr [rsp + 0x30]",
            "    movups xmm2, xmmword ptr [rsp + 0x40]",
            "    movups xmm3, xmmword ptr [rsp + 0x50]",
            "    movups xmm4, xmmword ptr [rsp + 0x60]",
            "    movups xmm5, xmmword ptr [rsp + 0x70]",
            "    mov r11, qword ptr [rsp + 0xb0]",
            "    mov r10, qword ptr [rsp + 0xa8]",
            "    mov r9, qword ptr [rsp + 0xa0]",
            "    mov r8, qword ptr [rsp + 0x98]",
            "    mov rdx, qword ptr [rsp + 0x90]",
            "    mov rcx, qword ptr [rsp + 0x88]",
            "    mov rax, qword ptr [rsp + 0x80]",
            "    add rsp, 0xb8",
            "    ret",
            ".seh_endproc",
            requete = sym requete,
        );
    };
}

// A1 : table rdi, clé [r10] ; résultat dans rax.
relais_site!("bgd_index_a1", "    mov rdx, rdi\n    mov r8, qword ptr [r10]\n    xor ecx, ecx", "    mov qword ptr [rsp + 0x80], rax");
// A2 : table rdi, clé rsi ; résultat dans rbx (non volatil : rendu tel quel).
relais_site!("bgd_index_a2", "    mov rdx, rdi\n    mov r8, rsi\n    mov ecx, 1", "    mov rbx, rax");
// B : table rsi, clé rdi ; résultat dans r9.
relais_site!("bgd_index_b", "    mov rdx, rsi\n    mov r8, rdi\n    mov ecx, 2", "    mov qword ptr [rsp + 0xa0], rax");
// C : archives inscrites en rsi+10h, clé [r14] ; résultat dans rbx.
relais_site!("bgd_index_c", "    lea rdx, [rsi + 0x10]\n    mov r8, qword ptr [r14]\n    mov ecx, 3", "    mov rbx, rax");
// D : table du client en rbx+40h, clé [rdi] ; résultat dans rdx.
relais_site!("bgd_index_d", "    lea rdx, [rbx + 0x40]\n    mov r8, qword ptr [rdi]\n    mov ecx, 4", "    mov qword ptr [rsp + 0x90], rax");

extern "C" {
    fn bgd_index_a1();
    fn bgd_index_a2();
    fn bgd_index_b();
    fn bgd_index_c();
    fn bgd_index_d();
}

/// Octets posés sur un site, de `at` à `fin` : `call relais` ; pour un parcours suivi d'une
/// insertion, `test` du registre résultat et `jnz trouve` ; puis `jmp short fin`. Le reste : `int3`.
fn code_site(at: usize, fin: usize, relais: usize, test: Option<([u8; 3], usize)>) -> Option<Vec<u8>> {
    let mut c = vec![0xe8];
    c.extend_from_slice(&patch::rel32(at, relais)?.to_le_bytes());
    if let Some((t, trouve)) = test {
        c.extend_from_slice(&t);
        let ici = at + c.len();
        c.extend_from_slice(&[0x0f, 0x85]);
        c.extend_from_slice(&i32::try_from(trouve as i64 - (ici as i64 + 6)).ok()?.to_le_bytes());
    }
    let saut = fin.checked_sub(at + c.len() + 2)?;
    if saut > 0x7f {
        return None;
    }
    c.extend_from_slice(&[0xeb, saut as u8]);
    c.resize(fin - at, 0xcc);
    Some(c)
}

unsafe fn ecrire(at: usize, octets: &[u8]) -> bool {
    let mut old = 0u32;
    if win::VirtualProtect(at as *mut _, octets.len(), win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(octets.as_ptr(), at as *mut u8, octets.len());
    win::VirtualProtect(at as *mut _, octets.len(), old, &mut old);
    win::FlushInstructionCache(win::GetCurrentProcess(), at as *const _, octets.len());
    true
}

// ---------------------------------------------------------------------------------------------
// Portées : détours des trois fonctions

type Fonction = unsafe extern "system-unwind" fn(usize, usize, usize, usize) -> usize;

static T_CONSTRUCTION: AtomicUsize = AtomicUsize::new(0);
static T_LECTURE: AtomicUsize = AtomicUsize::new(0);
static T_GESTIONNAIRE: AtomicUsize = AtomicUsize::new(0);

/// Appelle la fonction d'origine (deux arguments, rendus tels quels avec les deux suivants) dans
/// une portée.
unsafe fn dans(portee: Portee, trampoline: &AtomicUsize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let _g = Garde::ouvrir(portee);
    let f: Fonction = std::mem::transmute(trampoline.load(Ordering::Relaxed));
    f(a, b, c, d)
}

unsafe extern "system-unwind" fn portee_construction(a: usize, b: usize, c: usize, d: usize) -> usize {
    dans(Portee::Construction, &T_CONSTRUCTION, a, b, c, d)
}

unsafe extern "system-unwind" fn portee_lecture(a: usize, b: usize, c: usize, d: usize) -> usize {
    dans(Portee::Lecture, &T_LECTURE, a, b, c, d)
}

unsafe extern "system-unwind" fn portee_gestionnaire(a: usize, b: usize, c: usize, d: usize) -> usize {
    dans(Portee::Gestionnaire, &T_GESTIONNAIRE, a, b, c, d)
}

// ---------------------------------------------------------------------------------------------
// Installation

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Off,
    On,
    Verify,
}

/// `index_synchro=on|verify|off`, la dernière ligne l'emporte ; `on` par défaut.
pub fn mode(cfg: &str) -> Mode {
    match cfg.lines().filter_map(|l| l.trim().strip_prefix("index_synchro=")).last().map(str::trim) {
        Some("off") => Mode::Off,
        Some("verify") => Mode::Verify,
        _ => Mode::On,
    }
}

/// Après les autres modules du contrôle : leurs recherches lisent ces fonctions intactes.
pub unsafe fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("sync table index: not installed (actif=off)");
        return;
    }
    let m = mode(&cfg);
    if m == Mode::Off {
        log("sync table index: turned off (index_synchro=off)");
        return;
    }
    let module = win::GetModuleHandleW(std::ptr::null()) as usize;
    let Some(img) = Image::mapped(module) else { return };
    let s = match locate(&img) {
        Ok(s) => s,
        Err(e) => {
            log(&format!("sync table index: unknown exe ({e}), not installed"));
            return;
        }
    };
    let Some(page) = patch::alloc_near(module) else {
        log("sync table index: no memory within 2 GB of the exe, not installed");
        return;
    };
    // Un relais par site dans la page proche : jmp [rip+0] ; stub.
    let stubs = [bgd_index_a1 as *const () as usize, bgd_index_a2 as *const () as usize, bgd_index_b as *const () as usize, bgd_index_c as *const () as usize, bgd_index_d as *const () as usize];
    for (k, &stub) in stubs.iter().enumerate() {
        let mut r = vec![0xff, 0x25, 0, 0, 0, 0];
        r.extend_from_slice(&(stub as u64).to_le_bytes());
        std::ptr::copy_nonoverlapping(r.as_ptr(), (page + 0x10 * k) as *mut u8, r.len());
    }
    let m_ = |r: u32| module + r as usize;
    let sites = [
        (m_(s.a + A1.0), m_(s.a + A1.1), None),
        (m_(s.a + A2.0), m_(s.a + A2.1), Some(([0x48, 0x85, 0xdb], m_(s.a2_trouve)))),
        (m_(s.b + B.0), m_(s.b + B.1), Some(([0x4d, 0x85, 0xc9], m_(s.b_trouve)))),
        (m_(s.c + C.0), m_(s.c + C.1), None),
        (m_(s.d + D.0), m_(s.d + D.1), None),
    ];
    let mut codes = Vec::new();
    for (k, &(at, fin, test)) in sites.iter().enumerate() {
        match code_site(at, fin, page + 0x10 * k, test) {
            Some(c) => codes.push((at, c)),
            None => {
                log(&format!("sync table index: site {:?} out of range, not installed", Site::de(k)));
                return;
            }
        }
    }
    // Les portées d'abord : un site posé sans elles ferait le parcours du jeu, rien de plus.
    let portees: [(&str, u32, &[u8], usize, &AtomicUsize); 3] = [
        ("construction du contrôle", s.construction, &PRO_CONSTRUCTION, portee_construction as *const () as usize, &T_CONSTRUCTION),
        ("lecture du contrôle", s.lecture, &PRO_LECTURE, portee_lecture as *const () as usize, &T_LECTURE),
        ("traitement du contrôle", s.gestionnaire, &PRO_GESTIONNAIRE, portee_gestionnaire as *const () as usize, &T_GESTIONNAIRE),
    ];
    let mut posees: Vec<(usize, &[u8])> = Vec::new();
    for (nom, rva, pro, hook, trampoline) in portees {
        let at = m_(rva);
        match patch::install_at(nom, at, pro, at + pro.len(), hook) {
            Ok(t) => {
                trampoline.store(t, Ordering::Relaxed);
                posees.push((at, pro));
            }
            Err(e) => {
                for (at, pro) in posees {
                    patch::restore_at(at, pro);
                }
                log(&format!("sync table index: {e}, not installed"));
                return;
            }
        }
    }
    MODE.store(m as u32, Ordering::Relaxed);
    for (at, code) in &codes {
        if !ecrire(*at, code) {
            log(&format!("sync table index: site {at:#x} not writable, the game's walk stays there"));
        }
    }
    let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
    log(&format!(
        "sync table index: installed, mode {m:?} (lookup-insert {:#x}, read {:#x}, host lookups {:#x} {:#x}; scopes {:#x} {:#x} {:#x}){}",
        ghidra(s.a),
        ghidra(s.b),
        ghidra(s.c),
        ghidra(s.d),
        ghidra(s.construction),
        ghidra(s.lecture),
        ghidra(s.gestionnaire),
        if crate::cache_synchro::inscriptions().is_some() { "" } else { ", host registry walk kept (no cache_synchro counters)" }
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings() {
        assert_eq!(mode(""), Mode::On, "on par défaut");
        assert_eq!(mode("index_synchro=off\r\n"), Mode::Off);
        assert_eq!(mode("index_synchro=verify"), Mode::Verify);
        assert_eq!(mode("index_synchro=off\nindex_synchro=on"), Mode::On, "la dernière ligne l'emporte");
    }

    #[test]
    fn patterns_cover_the_sites() {
        assert_eq!(pattern(SIG_A).len(), 0xf8);
        assert_eq!(pattern(SIG_B).len(), 0x3e);
        assert_eq!(pattern(SIG_C).len(), 0x3e);
        assert_eq!(pattern(SIG_D).len(), 0x42);
        for (sig, (debut, fin)) in [(SIG_A, A1), (SIG_A, A2), (SIG_B, B), (SIG_C, C), (SIG_D, D)] {
            assert!(debut < fin && fin as usize <= pattern(sig).len());
        }
    }

    #[test]
    fn site_code() {
        let at = 0x1_4000_1000usize;
        let c = code_site(at, at + 0x23, at + 0x10_0000, None).unwrap();
        assert_eq!(c.len(), 0x23);
        assert_eq!(c[0], 0xe8);
        assert_eq!(i32::from_le_bytes(c[1..5].try_into().unwrap()), 0x10_0000 - 5);
        assert_eq!(&c[5..7], &[0xeb, 0x23 - 7]);
        assert!(c[7..].iter().all(|&b| b == 0xcc));
        // Parcours suivi d'une insertion : test rbx,rbx ; jnz trouvé ; jmp fin.
        let c = code_site(at, at + 0x1e, at + 0x10_0000, Some(([0x48, 0x85, 0xdb], at + 0xc2))).unwrap();
        assert_eq!(&c[5..8], &[0x48, 0x85, 0xdb]);
        assert_eq!(&c[8..10], &[0x0f, 0x85]);
        assert_eq!(i32::from_le_bytes(c[10..14].try_into().unwrap()), 0xc2 - 14);
        assert_eq!(&c[14..16], &[0xeb, 0x1e - 16]);
        assert!(code_site(at, at + 4, at + 0x100, None).is_none(), "site trop court");
        assert!(code_site(at, at + 0x200, at + 0x100, None).is_none(), "fin hors d'un saut court");
    }

    /// Table du jeu reproduite : objet (+8 seaux, +0x10 nombre, +0x14 éléments), seaux terminés par
    /// la fin, nœuds de 0x30 octets (clé en +0, suivant en +0x28 ou +0x10 pour les archives
    /// inscrites) insérés en tête de seau.
    struct Essai {
        objet: Box<[u64; 4]>,
        seaux: Vec<usize>,
        noeuds: Vec<Box<[u64; 6]>>,
        /// Place du suivant, en mots de 8 octets.
        suivant: usize,
    }

    const FIN: usize = 0xfeed;

    impl Essai {
        fn new(nb: usize) -> Essai {
            let mut t = Essai { objet: Box::new([0; 4]), seaux: Vec::new(), noeuds: Vec::new(), suivant: 5 };
            t.seaux(nb);
            t
        }
        fn registre(nb: usize) -> Essai {
            let mut t = Essai { objet: Box::new([0; 4]), seaux: Vec::new(), noeuds: Vec::new(), suivant: 2 };
            t.seaux(nb);
            t
        }
        fn table(&self) -> usize {
            self.objet.as_ptr() as usize
        }
        fn nb(&self) -> usize {
            self.seaux.len() - 1
        }
        fn ecrire_objet(&mut self, elements: u32) {
            self.objet[1] = self.seaux.as_ptr() as u64;
            self.objet[2] = self.nb() as u64 | (elements as u64) << 32;
        }
        fn elements(&self) -> u32 {
            (self.objet[2] >> 32) as u32
        }
        /// Nouveau tableau de seaux (agrandissement) : les nœuds restent où ils sont.
        fn seaux(&mut self, nb: usize) {
            let elements = if self.seaux.is_empty() { 0 } else { self.elements() };
            let mut seaux = vec![0usize; nb + 1];
            seaux[nb] = FIN;
            let anciens: Vec<usize> = self.noeuds.iter().map(|n| n.as_ptr() as usize).collect();
            for &n in anciens.iter().rev() {
                let p = n as *mut u64;
                unsafe {
                    let i = (*p as u32 as usize) % nb;
                    *p.add(self.suivant) = seaux[i] as u64;
                    seaux[i] = n;
                }
            }
            self.seaux = seaux;
            self.ecrire_objet(elements);
        }
        fn inserer(&mut self, cle: u64) -> usize {
            let mut n = Box::new([0u64; 6]);
            let i = (cle as u32 as usize) % self.nb();
            n[0] = cle;
            n[self.suivant] = self.seaux[i] as u64;
            let p = n.as_ptr() as usize;
            self.seaux[i] = p;
            self.noeuds.push(n);
            let e = self.elements() + 1;
            self.ecrire_objet(e);
            p
        }
        fn retirer(&mut self, cle: u64) {
            let i = (cle as u32 as usize) % self.nb();
            let mut prec: Option<*mut u64> = None;
            let mut n = self.seaux[i];
            while n != 0 {
                let p = n as *mut u64;
                let suivant = unsafe { *p.add(self.suivant) } as usize;
                if unsafe { *p } == cle {
                    match prec {
                        Some(q) => unsafe { *q.add(self.suivant) = suivant as u64 },
                        None => self.seaux[i] = suivant,
                    }
                    let e = self.elements() - 1;
                    self.ecrire_objet(e);
                    return;
                }
                prec = Some(p);
                n = suivant;
            }
        }
    }

    /// Clés comme celles du jeu : presque toutes `(numéro << 32) | 0x0045ffff`.
    fn cle(n: u64) -> u64 {
        if n % 31 == 0 {
            n << 32 | 0x1234
        } else {
            n << 32 | 0x0045_ffff
        }
    }

    #[test]
    fn index_answers_like_the_walk() {
        let mut t = Essai::new(97);
        for n in 1..500 {
            t.inserer(cle(n));
        }
        let mut p = Pile::default();
        p.ouvrir(Portee::Gestionnaire);
        unsafe {
            let e = etat(t.table(), 0);
            for n in 0..600 {
                let k = cle(n);
                assert_eq!(p.chercher(Site::D, t.table(), k, 0, false), parcours(&e, 0x28, k), "clé {k:#x}");
            }
        }
        let c = p.fermer(0).unwrap();
        assert_eq!(c.bilan.recherches, 600);
        assert_eq!(c.bilan.trouvees, 499);
        assert_eq!(c.bilan.construits, 1, "un index, construit une fois");
    }

    #[test]
    fn inserts_after_a_miss_are_followed_through_a_rehash() {
        let mut t = Essai::new(8);
        let mut p = Pile::default();
        p.ouvrir(Portee::Construction);
        unsafe {
            for n in 1..200 {
                let k = cle(n);
                assert_eq!(p.chercher(Site::A1, t.table(), k, 0, false), 0);
                assert_eq!(p.chercher(Site::A2, t.table(), k, 0, false), 0);
                // Comme le jeu : l'agrandissement éventuel, puis le nœud lié en tête de son seau.
                if n % 50 == 0 {
                    let nb = t.nb() * 2 + 1;
                    t.seaux(nb);
                }
                let noeud = t.inserer(k);
                assert_eq!(p.chercher(Site::A1, t.table(), k, 0, true), noeud);
            }
        }
        let c = p.fermer(0).unwrap();
        assert_eq!(c.bilan.construits, 1);
        assert_eq!(c.bilan.suivies, 199);
        assert_eq!(c.bilan.ecarts, 0);
    }

    #[test]
    fn other_changes_rebuild() {
        let mut t = Essai::new(31);
        for n in 1..50 {
            t.inserer(cle(n));
        }
        let mut p = Pile::default();
        p.ouvrir(Portee::Gestionnaire);
        unsafe {
            assert_ne!(p.chercher(Site::D, t.table(), cle(5), 0, false), 0);
            // Insertion sans recherche manquée annoncée : reconstruit.
            let noeud = t.inserer(cle(60));
            assert_eq!(p.chercher(Site::D, t.table(), cle(60), 0, false), noeud);
            // Retrait : reconstruit.
            t.retirer(cle(5));
            assert_eq!(p.chercher(Site::D, t.table(), cle(5), 0, false), 0);
            // Archives inscrites : une inscription comptée reconstruit, même table inchangée.
            let mut r = Essai::registre(31);
            for n in 1..50 {
                r.inserer(cle(n));
            }
            assert_ne!(p.chercher(Site::C, r.table(), cle(6), 7, false), 0);
            assert_ne!(p.chercher(Site::C, r.table(), cle(6), 8, false), 0);
            assert_eq!(p.chercher(Site::C, r.table(), cle(70), 8, false), 0);
        }
        let c = p.fermer(0).unwrap();
        // D : 1 + insertion + retrait ; C : 1 + inscription.
        assert_eq!(c.bilan.construits, 5);
        assert_eq!(c.bilan.suivies, 0);
    }

    #[test]
    fn a_missed_lookup_without_an_insert_changes_nothing() {
        let mut t = Essai::new(31);
        t.inserer(cle(1));
        let mut p = Pile::default();
        p.ouvrir(Portee::Lecture);
        unsafe {
            assert_eq!(p.chercher(Site::B, t.table(), cle(2), 0, false), 0);
            assert_ne!(p.chercher(Site::B, t.table(), cle(1), 0, false), 0);
            // L'attente a été oubliée : une insertion d'une autre clé reconstruit.
            t.inserer(cle(3));
            assert_ne!(p.chercher(Site::B, t.table(), cle(3), 0, false), 0);
        }
        let c = p.fermer(0).unwrap();
        assert_eq!((c.bilan.construits, c.bilan.suivies), (2, 0));
    }

    #[test]
    fn unreadable_tables_fall_back_to_the_walk() {
        let mut t = Essai::new(7);
        for n in 1..20 {
            t.inserer(cle(n));
        }
        // Nombre d'éléments faux : l'index refuse la table.
        t.ecrire_objet(3);
        let mut p = Pile::default();
        p.ouvrir(Portee::Gestionnaire);
        unsafe {
            assert_ne!(p.chercher(Site::D, t.table(), cle(10), 0, true), 0);
            assert_eq!(p.chercher(Site::D, t.table(), cle(40), 0, true), 0);
        }
        let c = p.fermer(0).unwrap();
        assert_eq!(c.bilan.illisibles, 2);
        assert_eq!(c.bilan.parcours, 0);
    }

    #[test]
    fn scopes_nest_and_drop_their_indexes() {
        let mut t = Essai::new(31);
        t.inserer(cle(1));
        let mut p = Pile::default();
        let exterieure = p.ouvrir(Portee::Gestionnaire);
        unsafe {
            p.chercher(Site::D, t.table(), cle(1), 0, false);
            let interieure = p.ouvrir(Portee::Lecture);
            // L'index de la portée englobante sert.
            p.chercher(Site::D, t.table(), cle(1), 0, false);
            let c = p.fermer(interieure).unwrap();
            assert_eq!((c.bilan.recherches, c.bilan.construits, c.index.len()), (1, 0, 0));
        }
        let c = p.fermer(exterieure).unwrap();
        assert_eq!((c.bilan.recherches, c.index.len()), (1, 1));
        assert!(p.cadres.is_empty());
        assert!(p.fermer(0).is_none());
    }

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    /// (recherche-insertion, lecture, archives de l'hôte, archives du client, construction, lecture,
    /// traitement) attendus, dans l'ordre de `crate::test_exe` (1.0.12.74, 1.0.12.58, puis 1.0.12.54
    /// d'Epic Games).
    const EXPECTED: [(&str, [u32; 7]); 6] = [
        ("CivilizationVI_DX12.exe", [0x7f_2280, 0x80_c1cd, 0x7f_6901, 0x7f_722a, 0x7f_8560, 0x80_c010, 0x7f_65e0]),
        ("CivilizationVI.exe", [0x7f_1080, 0x80_b16d, 0x7f_56f1, 0x7f_601a, 0x7f_7350, 0x80_afb0, 0x7f_53d0]),
        ("CivilizationVI_DX12.exe", [0x7e_c8a0, 0x80_69bd, 0x7f_0e91, 0x7f_17ba, 0x7f_2af0, 0x80_6800, 0x7f_0b70]),
        ("CivilizationVI.exe", [0x7e_c2f0, 0x80_617d, 0x7f_0951, 0x7f_127a, 0x7f_25b0, 0x80_5fc0, 0x7f_0630]),
        ("CivilizationVI_DX12.exe", [0x7c_5010, 0x7d_620d, 0x7c_9831, 0x7c_a15a, 0x7c_b490, 0x7d_6050, 0x7c_9510]),
        ("CivilizationVI.exe", [0x7c_2580, 0x7d_34fd, 0x7c_6ac1, 0x7c_73ea, 0x7c_8720, 0x7d_3340, 0x7c_67a0]),
    ];

    #[test]
    fn sites_in_known_exes() {
        let mut seen = 0;
        for (i, &(name, expected)) in EXPECTED.iter().enumerate() {
            let path = crate::test_exe(EXE_DIR, i, name);
            let Ok(file) = std::fs::read(&path) else {
                eprintln!("{path} missing, skipped");
                continue;
            };
            seen += 1;
            let img = Image::file(&file).unwrap();
            let s = locate(&img).unwrap_or_else(|e| panic!("{path}: {e}"));
            eprintln!("{path}: {s:x?}");
            assert_eq!([s.a, s.b, s.c, s.d, s.construction, s.lecture, s.gestionnaire], expected, "{path}");
            assert_eq!((s.a2_trouve - s.a, s.b_trouve - s.b), (0x196, 0xd2), "{path}");
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
