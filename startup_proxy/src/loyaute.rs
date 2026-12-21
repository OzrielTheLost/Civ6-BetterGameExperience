//! La loyauté des villes entre dans le contrôle de synchro (`loyaute_synchro=on`, par défaut). Jeu
//! 1.0.12.58, 1.0.12.74 et 1.0.12.54 (Epic Games), exes DX11 et DX12 ; tout est trouvé par motif (tests `sites_in_installed_exes` et
//! `offset_in_installed_gamecore`) ; les adresses citées ici viennent de la 1.0.12.72.
//!
//! La loyauté d'une ville est une archive, `City::CulturalIdentity` (`180112100`, ville +0x1630), avec
//! le gestionnaire de synchro de la partie. Mais rien ne lui donne de clé : elle n'est jamais inscrite,
//! donc jamais comparée ni réparée. Un écart dans ce dont elle dépend (population, gouverneurs, âges),
//! réparé au tour suivant, y reste jusqu'au prochain rechargement complet, et peut faire basculer une
//! ville d'un seul côté.
//!
//! Ce module lui donne une clé, celle de sa ville avec le type [`TYPE_LOYAUTE`]. Une archive que
//! l'hôte n'attend pas coûterait un rechargement complet à chaque tour, d'où trois règles :
//!
//! - **le client** ne les déclare que si l'hôte les connaît (`synchro_commune`) : avant de construire
//!   son contrôle (`1407f6640`), il donne leur clé à toutes, ou la retire à toutes ;
//! - **l'hôte** compare ce que ce client déclare : avant de traiter un contrôle (`1407f46c0`), il donne
//!   leur clé à celles que le contrôle contient et la retire aux autres. À un client qui en déclare, il
//!   donne aussi la leur aux loyautés des villes que ce client n'a pas : il lui en envoie les données de
//!   création, que le client lit dans la ville qu'il crée (`creation_sur_place`) ;
//! - **refus** : si un instantané dit qu'une de ces archives n'existe pas chez l'hôte alors que sa ville
//!   y est, le client retire toutes les clés avant que le gestionnaire d'origine ne le lise, et ne les
//!   déclare plus à cet hôte.
//!
//! Une ville fondée, prise, perdue ou relue par un chargement est donc vue au contrôle suivant, des deux
//! côtés. Une ville qui manque au client lui arrive avec sa loyauté ; une ville en trop chez lui part
//! avec la sienne, que le destructeur de l'archive désinscrit.
//!
//! **Champs dérivés.** Deux champs de la loyauté ne sont pas des variables de l'archive : le sens du
//! changement (`+0x200` : 1 en baisse, 2 en hausse, 0 sinon) et les tours restants (`+0x204`). Le jeu ne
//! les recalcule (`180118400`) qu'au tour de la ville : après une réparation, un client garderait ceux de
//! l'écart jusque-là. Or l'IA compte les villes en baisse, les siennes et celles des autres, pour choisir
//! ses stratégies (`180451d80`) : elle pourrait créer d'un seul côté un objet qui forcerait un
//! rechargement complet. Les recalculer sur place ne suffit pas : ils dépendent du monde au moment du
//! calcul de l'hôte. Ils deviennent donc deux variables de plus à la fin de l'archive, du même type que
//! `m_xLoyalty`, copiées du jeu avant chaque contrôle et rendues au jeu quand un delta les change. Le jeu
//! ne les marque pas modifiées : `reparation_synchro` envoie toujours toutes les variables de cette
//! archive. Le sens et les tours restants sont dans la sauvegarde, donc justes après un rechargement.
//!
//! Pas un correctif POL : il ne change que ce que le contrôle compare.

use crate::archives::{
    est_du_type, inscrite, noeud, noeuds, AR_KEY, AR_MGR, AR_REGISTERED, MGR_BUCKETS, MGR_NODE_ARCHIVE, MGR_NODE_NEXT, MGR_REGISTER,
    MGR_UNREGISTER,
};
use crate::pe::{find_pattern, pattern, Image};
use crate::{exe, log, patch, synchro_commune, win};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

// ------------------------------------------------------------------ exe

/// Constructeur du contrôle du client : `… ; movzx ebx,dl ; mov r13,rcx ; mov edx,[rcx+8] ;
/// mov rcx,[parties réseau] ; call recherche ; mov r12,rax ; test rax,rax ; jnz`.
const BUILDER: &str = "48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 ?? ?? ?? ?? 48 81 EC ?? ?? ?? ?? \
                       0F B6 DA 4C 8B E9 8B 51 08 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B E0 48 85 C0 0F 85";
const BUILDER_FIND: usize = 0x2f;
/// Début du contrôle, réponse à l'hôte, contrôle d'essai (un saut).
const BUILDER_SITES: usize = 3;
/// Ses champs du gestionnaire de synchro : `mov ecx,[r13+20h]`, `mov rax,[r13+18h]`.
const BUILDER_MARKS: [&[u8]; 2] = [&[0x41, 0x8b, 0x4d, 0x20], &[0x49, 0x8b, 0x45, 0x18]];

/// En adresses relatives.
#[derive(Debug, PartialEq)]
pub struct Sites {
    pub builder: u32,
    pub builder_sites: Vec<u32>,
    pub check_call: u32,
    pub net_find: u32,
}

pub fn locate(img: &Image) -> Result<Sites, String> {
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let one = |p: &str, what: &str| -> Result<u32, String> {
        match find_pattern(code, &pattern(p))[..] {
            [h] => Ok(text.rva + h as u32),
            ref hits => Err(format!("{what}: {} matches instead of 1", hits.len())),
        }
    };
    let builder = one(BUILDER, "check builder")?;
    let body = img.at(builder, 0x400).ok_or("check builder: unreadable")?;
    if BUILDER_MARKS.iter().any(|m| !body.windows(m.len()).any(|w| w == *m)) {
        return Err("check builder: unexpected fields".into());
    }
    let builder_sites: Vec<u32> = img.rel32_sites(builder).into_iter().map(|s| s.0).collect();
    if builder_sites.len() != BUILDER_SITES {
        return Err(format!("check builder: {} calls instead of {BUILDER_SITES}", builder_sites.len()));
    }
    let check = one(crate::reparation_synchro::SIG_CHECK, "host check call")?;
    Ok(Sites {
        builder,
        builder_sites,
        check_call: check + crate::reparation_synchro::SIG_CHECK_CALL as u32,
        net_find: img.rel32_target(builder + BUILDER_FIND as u32).ok_or("check builder: unreadable network game call")?,
    })
}

// ------------------------------------------------------------------ GameCore

/// Nom de l'archive, que son constructeur désigne.
pub const NOM: &[u8] = b"City::CulturalIdentity";
const NOM_VILLE: &[u8] = b"City";
/// L'archive d'une ville, dans la ville.
const VILLE_ARCHIVE: usize = 0x08;
/// La ville d'une loyauté.
const LOYAUTE_VILLE: usize = 0x90;
/// Variables de l'archive, celles de Gathering Storm ; la première est `m_xLoyalty`.
const VARIABLES: usize = 14;
const PREMIERE: usize = 0x98;

/// Recalcul des champs dérivés : `cmp dword [rcx+disp],0 ; mov rbx,rcx ; mov esi,[rcx+sens] ;
/// mov r14d,2 ; mov edi,[rcx+tours]`.
const DERIVES: &str = "83 B9 ?? ?? 00 00 00 48 8B D9 8B B1 ?? ?? 00 00 41 BE 02 00 00 00 8B B9 ?? ?? 00 00";
const DERIVES_DISP: [usize; 2] = [12, 24];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// La loyauté, dans la ville.
    pub loyaute: usize,
    /// Le sens et les tours restants, dans la loyauté.
    pub derives: [usize; 2],
}

/// Place de la loyauté dans la ville, d'après le seul appel à son constructeur, celui du constructeur de
/// la ville (`lea rcx,[ville+place] ; call`), et de ses champs dérivés.
pub fn place(img: &Image) -> Result<Place, String> {
    let ctor = img.function_of_string(NOM)?;
    let calls: Vec<u32> = img.rel32_sites(ctor).into_iter().filter(|s| s.1 == 0xe8).map(|s| s.0).collect();
    let [call] = calls[..] else { return Err(format!("loyalty constructor: {} calls instead of 1", calls.len())) };
    let lea = img.at(call - 7, 7).ok_or("loyalty constructor call: unreadable")?;
    if lea[0] & 0xfe != 0x48 || lea[1] != 0x8d || !(0x88..=0x8f).contains(&lea[2]) {
        return Err("loyalty constructor call: unexpected bytes".into());
    }
    let at = i32::from_le_bytes(lea[3..].try_into().unwrap());
    if !(0x100..0x4000).contains(&at) {
        return Err(format!("loyalty at {at:#x} in its city"));
    }
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let [h] = find_pattern(code, &pattern(DERIVES))[..] else { return Err("loyalty direction: not 1 match".into()) };
    let derives = DERIVES_DISP.map(|d| u32::from_le_bytes(code[h + d..h + d + 4].try_into().unwrap()) as usize);
    if derives.iter().any(|d| !(0x100..0x1000).contains(d)) {
        return Err(format!("loyalty direction at {derives:x?}"));
    }
    Ok(Place { loyaute: at as usize, derives })
}

/// Le GameCore qui a créé la dernière ville vue : (table virtuelle de son archive, place).
static PLACE: Mutex<(usize, Option<Place>)> = Mutex::new((0, None));

/// `place` dans le GameCore de cette table virtuelle, cherchée une fois. Un autre GameCore à la même
/// adresse aurait une autre table ; les contrôles de `loyaute_de` restent dans tous les cas.
unsafe fn place_pour(table: usize) -> Option<Place> {
    let mut p = PLACE.lock().unwrap_or_else(|e| e.into_inner());
    if p.0 != table {
        let r = match crate::motifs::module_de(table).and_then(|m| Image::mapped(m)) {
            Some(img) => place(&img),
            None => Err("no module".into()),
        };
        match &r {
            Ok(p) => log_limited(&format!("city loyalty at {:#x} in its city, direction and turns left at {:x?}", p.loyaute, p.derives)),
            Err(e) => log_limited(&format!("GameCore not recognised ({e}), city loyalty stays out of the sync check")),
        }
        *p = (table, r.ok());
    }
    p.1
}

// ------------------------------------------------------------------ archives

/// Types de composant dans une clé d'archive : une ville, et la loyauté (celui de
/// `Player::CulturalIdentity`, dont le numéro est 0 ; celui d'une ville ne l'est jamais).
const TYPE_VILLE: u64 = 2;
const TYPE_LOYAUTE: u64 = 0x2b;
const SANS_CLE: u64 = 0xffff_ffff;
// Archive : ses variables {début, fin, capacité} (ses autres champs : `archives`).
const AR_VARS: usize = 0x08;
const AR_VARS_END: usize = 0x10;
const AR_VARS_CAP: usize = 0x18;
/// Table virtuelle d'une archive : enregistre le nom d'une variable.
const AR_NOMMER: usize = 0x10;
// Contrôle d'un client : joueur, archives déclarées (voir `reparation_synchro`).
const MSG_PLAYER: usize = 0x24;
const MSG_BUCKETS: usize = 0x48;
const MSG_NODE_NEXT: usize = 0x28;
type Fn2 = unsafe extern "system-unwind" fn(usize, usize) -> usize;
type Fn3 = unsafe extern "system-unwind" fn(usize, usize, usize) -> usize;

unsafe fn rd<T: Copy>(at: usize) -> T {
    exe::rd::<T>(at)
}

unsafe fn wr<T: Copy>(at: usize, v: T) {
    std::ptr::write_unaligned(at as *mut T, v)
}

unsafe fn vfn<F: Copy>(obj: usize, slot: usize) -> F {
    let at = rd::<usize>(rd::<usize>(obj) + slot);
    std::mem::transmute_copy::<usize, F>(&at)
}

fn type_de(cle: u64) -> u64 {
    cle >> 16 & 0xffff
}

/// Clé de la loyauté de la ville `ville` ; `None` si ce n'est pas la clé d'une ville.
fn cle_loyaute(ville: u64) -> Option<u64> {
    (type_de(ville) == TYPE_VILLE && ville >> 32 != 0).then_some(ville & !0xffff_0000 | TYPE_LOYAUTE << 16)
}

/// Clé de la ville dont `cle` est la loyauté.
fn cle_ville(cle: u64) -> Option<u64> {
    (type_de(cle) == TYPE_LOYAUTE && cle >> 32 != 0).then_some(cle & !0xffff_0000 | TYPE_VILLE << 16)
}

/// La loyauté de la ville dont `archive` est l'archive, si tout y est comme attendu.
unsafe fn loyaute_de(mgr: usize, archive: usize, place: usize) -> Option<usize> {
    let ville = archive - VILLE_ARCHIVE;
    let l = ville + place;
    (rd::<usize>(l + AR_MGR) == mgr && rd::<usize>(l + LOYAUTE_VILLE) == ville && est_du_type(l, NOM)).then_some(l)
}

/// Une variable ajoutée : celle du jeu (table virtuelle, archive, valeur), puis la valeur au dernier
/// contrôle.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Derivee {
    table: usize,
    archive: usize,
    valeur: i32,
    vue: i32,
}

const NOMS_DERIVES: [&[u8]; 2] = [b"m_eLoyaltyDirection\0", b"m_iTurnsToConversion\0"];
/// Les variables ajoutées, par archive. Une archive détruite garde les siennes pour la suivante à la même
/// adresse.
static DERIVEES: Mutex<BTreeMap<usize, Box<[Derivee; 2]>>> = Mutex::new(BTreeMap::new());

/// Les deux variables ajoutées de la loyauté `l`, ajoutées maintenant si elles n'y sont pas ; `None` si
/// ses variables ne sont pas celles attendues.
unsafe fn derivees(l: usize) -> Option<*mut [Derivee; 2]> {
    let (debut, fin, bout) = (rd::<usize>(l + AR_VARS), rd::<usize>(l + AR_VARS_END), rd::<usize>(l + AR_VARS_CAP));
    if debut == 0 || fin < debut || bout < fin {
        return None;
    }
    let n = (fin - debut) / 8;
    let mut t = DERIVEES.lock().unwrap_or_else(|e| e.into_inner());
    if n == VARIABLES + 2 {
        let d = t.get_mut(&l)?;
        let ici = (0..2).all(|i| rd::<usize>(debut + 8 * (VARIABLES + i)) == &d[i] as *const Derivee as usize);
        return ici.then_some(&mut **d as *mut _);
    }
    let modele = l + PREMIERE;
    if n != VARIABLES || bout - fin < 16 || rd::<usize>(debut) != modele || rd::<usize>(modele + 8) != l {
        return None;
    }
    let d = t.entry(l).or_default();
    **d = [Derivee { table: rd::<usize>(modele), archive: l, valeur: 0, vue: 0 }; 2];
    let d = &mut **d as *mut [Derivee; 2];
    for i in 0..2 {
        wr(fin + 8 * i, d as usize + i * std::mem::size_of::<Derivee>());
    }
    wr(l + AR_VARS_END, fin + 16);
    // Leur nom, comme le constructeur d'une variable : il sert aux journaux du jeu.
    for (i, nom) in NOMS_DERIVES.iter().enumerate() {
        let debut = nom.as_ptr() as usize;
        let texte = [debut, debut + nom.len() - 1, debut + nom.len()];
        vfn::<Fn3>(l, AR_NOMMER)(l, d as usize + i * std::mem::size_of::<Derivee>(), texte.as_ptr() as usize);
    }
    Some(d)
}

/// Avant un contrôle : les valeurs du jeu.
unsafe fn relever(l: usize, d: *mut [Derivee; 2], champs: [usize; 2]) {
    for (v, champ) in (*d).iter_mut().zip(champs) {
        v.valeur = rd::<i32>(l + champ);
        v.vue = v.valeur;
    }
}

/// Après une réparation : rend au jeu celles qu'un delta a changées. Rend si c'est arrivé.
unsafe fn rendre(l: usize, d: *mut [Derivee; 2], champs: [usize; 2]) -> bool {
    let mut change = false;
    for (v, champ) in (*d).iter_mut().zip(champs) {
        if v.valeur != v.vue {
            wr::<i32>(l + champ, v.valeur);
            v.vue = v.valeur;
            change = true;
        }
    }
    change
}

/// Une loyauté inscriptible : sa clé, l'archive, ses variables ajoutées et leurs champs.
struct Loyaute {
    cle: u64,
    archive: usize,
    derivees: *mut [Derivee; 2],
    champs: [usize; 2],
}

/// Les villes inscrites et leur loyauté. Relevées avant tout changement du gestionnaire.
unsafe fn loyautes(mgr: usize) -> Vec<Loyaute> {
    let mut out = Vec::new();
    for n in noeuds(mgr + MGR_BUCKETS, MGR_NODE_NEXT) {
        let Some(cle) = cle_loyaute(rd::<u64>(n)) else { continue };
        let archive = rd::<usize>(n + MGR_NODE_ARCHIVE);
        if archive == 0 || !est_du_type(archive, NOM_VILLE) {
            continue;
        }
        let Some(place) = place_pour(rd::<usize>(archive)) else { return Vec::new() };
        if let Some(l) = loyaute_de(mgr, archive, place.loyaute) {
            if let Some(d) = derivees(l) {
                out.push(Loyaute { cle, archive: l, derivees: d, champs: place.derives });
            }
        }
    }
    out
}

/// Comme le jeu (`180996680`) : désinscrit, change la clé, inscrit. Rend vrai si l'archive est inscrite
/// sous `cle`.
unsafe fn donner_cle(archive: usize, cle: u64) -> bool {
    if rd::<u64>(archive + AR_KEY) != cle {
        let mgr = rd::<usize>(archive + AR_MGR);
        if rd::<u8>(archive + AR_REGISTERED) != 0 {
            vfn::<Fn2>(mgr, MGR_UNREGISTER)(mgr, archive);
            wr::<u8>(archive + AR_REGISTERED, 0);
        }
        wr::<u64>(archive + AR_KEY, cle);
        // Jamais à la place d'une autre archive : l'inscription du jeu l'écraserait.
        if cle != SANS_CLE {
            if inscrite(mgr, cle).is_none() && vfn::<Fn2>(mgr, MGR_REGISTER)(mgr, archive) as u8 != 0 {
                wr::<u8>(archive + AR_REGISTERED, 1);
            } else {
                wr::<u64>(archive + AR_KEY, SANS_CLE);
            }
        }
    }
    cle != SANS_CLE && rd::<u8>(archive + AR_REGISTERED) != 0
}

/// Retire sa clé à cette loyauté (`creation_sur_place`, pour une ville que l'hôte n'a pas).
pub unsafe fn sans_cle(archive: usize) {
    donner_cle(archive, SANS_CLE);
}

/// La loyauté d'une ville que le client vient de créer (`creation_sur_place`) : ses variables ajoutées,
/// puis les données de création de l'hôte (`lire`), puis sa clé. Ses champs dérivés suivent après le
/// gestionnaire d'origine (`apres_instantane`). Rend son archive.
pub unsafe fn creer(mgr: usize, cle: u64, lire: impl FnOnce(usize)) -> Result<usize, String> {
    let ville = cle_ville(cle).ok_or("not a city loyalty key")?;
    let archive = inscrite(mgr, ville)
        .filter(|&a| a != 0 && est_du_type(a, NOM_VILLE))
        .ok_or("its city is missing")?;
    let place = place_pour(rd::<usize>(archive)).ok_or("GameCore not recognised")?;
    let l = loyaute_de(mgr, archive, place.loyaute).ok_or("its city has no loyalty where expected")?;
    if rd::<u8>(l + AR_REGISTERED) != 0 {
        return Err("its city's loyalty already has a key".into());
    }
    // L'hôte en envoie toutes les variables, les deux ajoutées comprises.
    derivees(l).ok_or("unexpected loyalty variables")?;
    lire(l);
    if !donner_cle(l, cle) {
        return Err("not registered".into());
    }
    Ok(l)
}

/// Donne leur clé à celles que `voulue` retient, avec leurs champs dérivés du moment, la retire aux
/// autres. Rend combien en ont une.
unsafe fn appliquer(mgr: usize, voulue: impl Fn(u64) -> bool) -> usize {
    let mut n = 0;
    for l in loyautes(mgr) {
        if donner_cle(l.archive, if voulue(l.cle) { l.cle } else { SANS_CLE }) {
            relever(l.archive, l.derivees, l.champs);
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------------ client

/// L'hôte qui n'a pas voulu de ces archives : (partie réseau, joueur).
static REFUS: Mutex<Option<(u32, i32)>> = Mutex::new(None);
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Noté une fois : l'hôte a notre niveau, mais ce client ne refait pas les objets.
static SANS_CREATION: AtomicBool = AtomicBool::new(false);
static BUILDER_FN: AtomicUsize = AtomicUsize::new(0);
static CHECK_FN: AtomicUsize = AtomicUsize::new(0);
/// Dernier état noté : client (nombre d'archives déclarées), hôte (joueurs qui en déclarent).
static DERNIER: AtomicUsize = AtomicUsize::new(0);
static JOUEURS: Mutex<u64> = Mutex::new(0);
/// Le contrôle en cours vient d'un client qui a le niveau de synchro.
static NIVEAU_DU_CLIENT: AtomicBool = AtomicBool::new(false);
/// Lignes écrites depuis le chargement de la partie.
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 500;

fn log_limited(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("loyalty check: {msg}"));
    }
}

/// Une partie se charge (`creation_sur_place::nouvelle_partie`) : le journal retrouve toutes ses lignes.
pub fn nouvelle_partie() {
    LOGS.store(0, Ordering::Relaxed);
}

/// Le réglage `loyaute_synchro` (dernière occurrence ; `on` par défaut).
pub fn enabled(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("loyaute_synchro=")).last().map(str::trim) != Some("off")
}

/// Déclarer ces archives : l'hôte les connaît, et ne les a pas refusées.
fn declarees(connues: bool, partie: Option<(u32, i32)>, refus: Option<(u32, i32)>) -> bool {
    connues && partie.is_some() && refus != partie
}

fn refus() -> Option<(u32, i32)> {
    *REFUS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cet hôte de cette partie n'a pas voulu de ces archives.
pub fn refusees_par(partie: (u32, i32)) -> bool {
    refus() == Some(partie)
}

/// Plus d'hôte reconnu (`synchro_commune`) : le prochain repart de zéro.
pub fn oublier_refus() {
    *REFUS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Remplace les appels au constructeur du contrôle du client.
unsafe extern "system-unwind" fn construire(mgr: usize, essai: usize) -> usize {
    if mgr != 0 {
        // Les déclarer dit aussi à l'hôte que ce client refait les modificateurs qu'il lui envoie.
        let connues = synchro_commune::avec_hote(mgr);
        let pret = connues && crate::creation_sur_place::pret();
        if connues && !pret && !SANS_CREATION.swap(true, Ordering::Relaxed) {
            log_limited("not reported to the host: in-place creation is off or GameCore not recognised");
        }
        let oui = declarees(pret, synchro_commune::partie(mgr), refus());
        let n = appliquer(mgr, |_| oui);
        let avant = DERNIER.swap(n, Ordering::Relaxed);
        if (avant == 0) != (n == 0) {
            log_limited(&match n {
                0 => "city loyalty no longer reported to the host".to_string(),
                _ => format!("{n} city loyalty archive(s) reported to the host"),
            });
        }
    }
    let f: Fn2 = std::mem::transmute(BUILDER_FN.load(Ordering::Relaxed));
    f(mgr, essai)
}

/// Une archive de la liste des absentes chez l'hôte est la loyauté d'une ville qui n'y est pas.
fn refusees(absentes: &[u64]) -> usize {
    absentes.iter().filter(|&&c| cle_ville(c).is_some_and(|v| !absentes.contains(&v))).count()
}

/// Appelé par `creation_sur_place` avant le gestionnaire d'origine de l'instantané, chez un client, avec
/// les clés des archives absentes chez l'hôte.
pub unsafe fn instantane(mgr: usize, absentes: &[u64]) {
    if !INSTALLED.load(Ordering::Relaxed) {
        return;
    }
    let n = refusees(absentes);
    if n == 0 {
        return;
    }
    if let Some(p) = synchro_commune::partie(mgr) {
        *REFUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
        log_limited(&format!("the host (player {}) does not know {n} city loyalty archive(s), no longer reported to it", p.1));
    }
    appliquer(mgr, |_| false);
    DERNIER.store(0, Ordering::Relaxed);
}

/// Appelé par `creation_sur_place` après le gestionnaire d'origine, chez un client.
pub unsafe fn apres_instantane(mgr: usize) {
    if !INSTALLED.load(Ordering::Relaxed) {
        return;
    }
    let inscrites = loyautes(mgr).into_iter().filter(|l| rd::<u8>(l.archive + AR_REGISTERED) != 0);
    let n = inscrites.filter(|l| rendre(l.archive, l.derivees, l.champs)).count();
    if n != 0 {
        log_limited(&format!("direction or turns left of {n} city loyalty archive(s) set to the host's"));
    }
}

// ------------------------------------------------------------------ hôte

/// Le contrôle que l'hôte traite vient-il d'un client qui a le niveau de synchro ? Lui seul y déclare la
/// loyauté de ses villes.
pub fn client_au_niveau() -> bool {
    NIVEAU_DU_CLIENT.load(Ordering::Relaxed)
}

/// Chez l'hôte, pour un client qui a le niveau : la loyauté qu'il déclare, et celle d'une ville qu'il
/// n'a pas, dont l'hôte lui envoie alors les données de création avec celles de la ville.
fn comparee(declaree: impl Fn(u64) -> bool, cle: u64) -> bool {
    declaree(cle) || cle_ville(cle).is_some_and(|v| !declaree(v))
}

/// Remplace l'appel au gestionnaire du contrôle d'un client.
unsafe extern "system-unwind" fn controler(mgr: usize, msg: usize) -> usize {
    if mgr != 0 && msg != 0 {
        let declaree = |cle| noeud(msg + MSG_BUCKETS, MSG_NODE_NEXT, cle).is_some();
        let n = appliquer(mgr, declaree);
        if n != 0 {
            appliquer(mgr, |cle| comparee(declaree, cle));
        }
        NIVEAU_DU_CLIENT.store(n != 0, Ordering::Relaxed);
        let joueur = rd::<i32>(msg + MSG_PLAYER);
        if (0..64).contains(&joueur) {
            let mut j = JOUEURS.lock().unwrap_or_else(|e| e.into_inner());
            if (*j >> joueur & 1 != 0) != (n != 0) {
                *j ^= 1 << joueur;
                log_limited(&format!("player {joueur} reports {n} city loyalty archive(s)"));
            }
        }
    }
    let f: Fn2 = std::mem::transmute(CHECK_FN.load(Ordering::Relaxed));
    let r = f(mgr, msg);
    NIVEAU_DU_CLIENT.store(false, Ordering::Relaxed);
    r
}

// ------------------------------------------------------------------ installation

/// Appelé par DllMain, après `reparation_synchro` (qui redirige le même appel) et
/// `creation_sur_place` (dont le détour appelle `instantane`).
pub fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("loyalty check: not installed (actif=off)");
        return;
    }
    if !enabled(&cfg) {
        log("loyalty check: city loyalty stays out of the sync check, no sync level announced (loyaute_synchro=off)");
        return;
    }
    let Some((_, net_find)) = crate::creation_sur_place::partie_reseau() else {
        log("loyalty check: snapshot handler not hooked, not installed");
        return;
    };
    unsafe {
        let module = win::GetModuleHandleW(std::ptr::null()) as usize;
        let Some(img) = Image::mapped(module) else { return };
        let s = match locate(&img) {
            Ok(s) => s,
            Err(e) => {
                log(&format!("loyalty check: unknown exe ({e}), not installed"));
                return;
            }
        };
        let Some(page) = patch::alloc_near(module) else {
            log("loyalty check: no memory within 2 GB of the exe, not installed");
            return;
        };
        // Deux relais : jmp [rip+0] ; dq détour.
        for (k, hook) in [(0usize, construire as Fn2 as usize), (16, controler as Fn2 as usize)] {
            let mut code = vec![0xff, 0x25, 0, 0, 0, 0];
            code.extend_from_slice(&(hook as u64).to_le_bytes());
            std::ptr::copy_nonoverlapping(code.as_ptr(), (page + k) as *mut u8, code.len());
        }
        let at = |r: u32| module + r as usize;
        if at(s.net_find) != net_find {
            log("loyalty check: two searches of the network game, not installed");
            return;
        }
        let mut sites: Vec<(usize, usize)> = s.builder_sites.iter().map(|&r| (at(r), page)).collect();
        sites.push((at(s.check_call), page + 16));
        let rels: Option<Vec<(usize, i32)>> = sites.iter().map(|&(site, to)| Some((site, patch::rel32(site, to)?))).collect();
        let Some(rels) = rels else {
            log("loyalty check: relay out of range, not installed");
            return;
        };
        BUILDER_FN.store(at(s.builder), Ordering::Relaxed);
        // Ce que l'appel atteint maintenant : `reparation_synchro` et `sync_notes` voient toujours
        // chaque contrôle.
        CHECK_FN.store(crate::motifs::cible_rel32(at(s.check_call)), Ordering::Relaxed);
        for (site, rel) in rels {
            patch::write_rel32(site, rel);
        }
        INSTALLED.store(true, Ordering::Relaxed);
        // Hôte, cette machine compare la loyauté de ce que déclare un client et lui envoie les
        // modificateurs à refaire (`reparation_synchro`) : sans lui, elle n'annonce pas de niveau.
        if crate::reparation_synchro::installed() {
            synchro_commune::poser();
        } else {
            log("loyalty check: sync repair not installed, no sync level announced");
        }
        let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
        log(&format!(
            "loyalty check: installed, sync level {} (check builder {:#x}, host check call {:#x})",
            synchro_commune::NIVEAU_SYNCHRO,
            ghidra(s.builder),
            ghidra(s.check_call)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archives::{AR_TYPE, AR_TYPE_END};

    #[test]
    fn setting() {
        assert!(enabled(""));
        assert!(!enabled("loyaute_synchro=off\n"));
        assert!(enabled("loyaute_synchro=off\nloyaute_synchro=on\n"));
    }

    fn cle(joueur: u16, genre: u64, numero: u32) -> u64 {
        joueur as u64 | genre << 16 | (numero as u64) << 32
    }

    #[test]
    fn keys() {
        let ville = cle(62, TYPE_VILLE, 0x0003_0001);
        assert_eq!(cle_loyaute(ville), Some(cle(62, TYPE_LOYAUTE, 0x0003_0001)));
        assert_eq!(cle_ville(cle_loyaute(ville).unwrap()), Some(ville));
        // Une autre archive, la loyauté d'un joueur, un numéro nul.
        assert_eq!(cle_loyaute(cle(62, 3, 0x0003_0001)), None);
        assert_eq!(cle_ville(cle(62, TYPE_LOYAUTE, 0)), None);
        assert_eq!(cle_loyaute(cle(62, TYPE_VILLE, 0)), None);
    }

    /// Chez l'hôte : la loyauté déclarée, et celle d'une ville que le client n'a pas ; pas celle d'une ville
    /// qu'il a sans la déclarer.
    #[test]
    fn compared_by_the_host() {
        let (v1, v2, v3) = (cle(1, TYPE_VILLE, 0x1_0000), cle(1, TYPE_VILLE, 0x2_0001), cle(2, TYPE_VILLE, 0x1_0000));
        let declarees = [v1, cle_loyaute(v1).unwrap(), v2];
        let declaree = |c| declarees.contains(&c);
        assert!(comparee(declaree, cle_loyaute(v1).unwrap()));
        assert!(!comparee(declaree, cle_loyaute(v2).unwrap()));
        assert!(comparee(declaree, cle_loyaute(v3).unwrap()));
        assert!(!comparee(declaree, cle(1, 3, 0x1_0000)));
    }

    #[test]
    fn reported_to() {
        assert!(declarees(true, Some((7, 0)), None));
        assert!(!declarees(false, Some((7, 0)), None));
        assert!(!declarees(true, None, None));
        // Refusé : par cet hôte dans cette partie seulement.
        assert!(!declarees(true, Some((7, 0)), Some((7, 0))));
        assert!(declarees(true, Some((8, 0)), Some((7, 0))));
        assert!(declarees(true, Some((7, 1)), Some((7, 0))));
    }

    /// Une loyauté absente chez l'hôte avec sa ville n'est pas un refus ; sans elle, si.
    #[test]
    fn refusal() {
        let (a, b) = (cle(1, TYPE_VILLE, 0x1_0000), cle(1, TYPE_VILLE, 0x2_0001));
        let (la, lb) = (cle_loyaute(a).unwrap(), cle_loyaute(b).unwrap());
        assert_eq!(refusees(&[]), 0);
        assert_eq!(refusees(&[la, a, cle(1, 0x3f, 5)]), 0);
        assert_eq!(refusees(&[la, a, lb]), 1);
        assert_eq!(refusees(&[cle(1, TYPE_LOYAUTE, 0)]), 0);
    }

    // Gestionnaire factice : un seau, des nœuds {clé, archive, suivant}.
    unsafe extern "system-unwind" fn inscrire(mgr: usize, archive: usize) -> usize {
        let seau = rd::<usize>(mgr + MGR_BUCKETS);
        let n = Box::into_raw(Box::new([rd::<u64>(archive + AR_KEY) as usize, archive, rd::<usize>(seau)])) as usize;
        wr(seau, n);
        1
    }

    unsafe extern "system-unwind" fn desinscrire(mgr: usize, archive: usize) -> usize {
        let seau = rd::<usize>(mgr + MGR_BUCKETS);
        let mut at = seau;
        while rd::<usize>(at) != 0 {
            let n = rd::<usize>(at);
            if rd::<u64>(n) == rd::<u64>(archive + AR_KEY) {
                wr(at, rd::<usize>(n + MGR_NODE_NEXT));
                drop(Box::from_raw(n as *mut [usize; 3]));
                return 0;
            }
            at = n + MGR_NODE_NEXT;
        }
        0
    }

    const PLACE_TEST: usize = 0x200;
    const CHAMPS: [usize; 2] = [0x200, 0x204];

    static NOMMEES: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn nommer(archive: usize, _var: usize, texte: usize) -> usize {
        let (d, f) = (rd::<usize>(texte), rd::<usize>(texte + 8));
        let nom = std::str::from_utf8(std::slice::from_raw_parts(d as *const u8, f - d)).unwrap().to_string();
        NOMMEES.lock().unwrap().push((archive, nom));
        0
    }

    struct Jeu {
        _archive: Box<[usize; 3]>,
        mgr: Box<[usize; 8]>,
        _table: Box<[usize; 2]>,
        _seaux: Box<[usize; 2]>,
    }

    impl Jeu {
        fn new() -> Jeu {
            let table = Box::new([inscrire as Fn2 as usize, desinscrire as Fn2 as usize]);
            let seaux = Box::new([0usize; 2]);
            let mut mgr = Box::new([0usize; 8]);
            mgr[0] = table.as_ptr() as usize;
            mgr[MGR_BUCKETS / 8] = seaux.as_ptr() as usize;
            mgr[MGR_BUCKETS / 8 + 1] = 1;
            let archive = Box::new([0, 0, nommer as Fn3 as usize]);
            Jeu { _archive: archive, mgr, _table: table, _seaux: seaux }
        }

        fn mgr(&mut self) -> usize {
            self.mgr.as_mut_ptr() as usize
        }

        /// Une ville inscrite sous `cle`, sa loyauté sans clé. Rend l'adresse de la loyauté.
        unsafe fn ville(&mut self, cle: u64) -> usize {
            let mgr = self.mgr();
            // Jamais libérée : `NOMMEES` et `DERIVEES` gardent son adresse.
            let ville = Box::leak(Box::new([0usize; 0xa0])).as_mut_ptr() as usize;
            let l = ville + PLACE_TEST;
            for (a, nom) in [(ville + VILLE_ARCHIVE, NOM_VILLE), (l, NOM)] {
                wr(a + AR_MGR, mgr);
                wr(a + AR_KEY, SANS_CLE);
                wr(a + AR_TYPE, nom.as_ptr() as usize);
                wr(a + AR_TYPE_END, nom.as_ptr() as usize + nom.len());
            }
            // Ses variables, avec la place qu'un vecteur de 14 a en plus.
            let vars = Box::leak(Box::new([0usize; 19])).as_mut_ptr() as usize;
            wr(vars, l + PREMIERE);
            wr(l, self._archive.as_ptr() as usize);
            wr(l + PREMIERE, 0x1234usize);
            wr(l + PREMIERE + 8, l);
            wr(l + AR_VARS, vars);
            wr(l + AR_VARS_END, vars + 8 * VARIABLES);
            wr(l + AR_VARS_CAP, vars + 8 * 19);
            wr(l + LOYAUTE_VILLE, ville);
            assert!(donner_cle(ville + VILLE_ARCHIVE, cle));
            l
        }
    }

    /// Les loyautés sont reconnues à leur ville, et un écart à ce qui est attendu les écarte.
    #[test]
    fn recognition() {
        let mut j = Jeu::new();
        unsafe {
            let l = j.ville(cle(1, TYPE_VILLE, 0x1_0000));
            let (mgr, ville) = (j.mgr(), l - PLACE_TEST + VILLE_ARCHIVE);
            assert_eq!(loyaute_de(mgr, ville, PLACE_TEST), Some(l));
            assert_eq!(loyaute_de(mgr, ville, PLACE_TEST + 8), None);
            assert_eq!(loyaute_de(mgr + 8, ville, PLACE_TEST), None);
            wr(l + LOYAUTE_VILLE, ville);
            assert_eq!(loyaute_de(mgr, ville, PLACE_TEST), None);
        }
    }

    /// Les deux variables ajoutées : une fois, nommées, du type de la première, reprises par l'archive
    /// suivante à la même adresse. Rien si les variables ne sont pas celles attendues.
    #[test]
    fn derived_variables() {
        let mut j = Jeu::new();
        unsafe {
            let l = j.ville(cle(1, TYPE_VILLE, 0x1_0000));
            let vars = rd::<usize>(l + AR_VARS);
            let d = derivees(l).unwrap();
            assert_eq!(rd::<usize>(l + AR_VARS_END), vars + 8 * (VARIABLES + 2));
            for i in 0..2 {
                let v = rd::<usize>(vars + 8 * (VARIABLES + i));
                assert_eq!(v, &(*d)[i] as *const Derivee as usize);
                assert_eq!((rd::<usize>(v), rd::<usize>(v + 8)), (0x1234, l));
            }
            assert_eq!(derivees(l), Some(d), "once");
            assert_eq!(rd::<usize>(l + AR_VARS_END), vars + 8 * (VARIABLES + 2));
            let noms: Vec<String> = NOMMEES.lock().unwrap().iter().filter(|n| n.0 == l).map(|n| n.1.clone()).collect();
            assert_eq!(noms, ["m_eLoyaltyDirection", "m_iTurnsToConversion"]);
            // Une nouvelle archive à la même adresse.
            wr(l + AR_VARS_END, vars + 8 * VARIABLES);
            wr(l + PREMIERE, 0x5678usize);
            assert_eq!(derivees(l), Some(d));
            assert_eq!((*d)[0].table, 0x5678);
            // Les variables d'un autre, une de moins, plus de place, une autre première variable.
            wr(vars + 8 * VARIABLES, 0x99usize);
            assert_eq!(derivees(l), None);
            wr(l + AR_VARS_END, vars + 8 * (VARIABLES - 1));
            assert_eq!(derivees(l), None);
            wr(l + AR_VARS_END, vars + 8 * VARIABLES);
            wr(l + AR_VARS_CAP, vars + 8 * (VARIABLES + 1));
            assert_eq!(derivees(l), None);
            wr(l + AR_VARS_CAP, vars + 8 * 19);
            wr(vars, l);
            assert_eq!(derivees(l), None);
        }
    }

    /// Relevés avant un contrôle, rendus seulement si un delta les a changés : ce que le jeu a calculé
    /// entre-temps reste.
    #[test]
    fn derived_values() {
        let mut j = Jeu::new();
        unsafe {
            let l = j.ville(cle(1, TYPE_VILLE, 0x1_0000));
            let d = derivees(l).unwrap();
            let jeu = |l: usize| CHAMPS.map(|c| rd::<i32>(l + c));
            wr::<i32>(l + CHAMPS[0], 2);
            wr::<i32>(l + CHAMPS[1], -1);
            relever(l, d, CHAMPS);
            assert_eq!(((*d)[0].valeur, (*d)[1].valeur), (2, -1));
            assert!(!rendre(l, d, CHAMPS));
            wr::<i32>(l + CHAMPS[1], 5);
            assert!(!rendre(l, d, CHAMPS));
            assert_eq!(jeu(l), [2, 5], "no delta: the game's values stay");
            (*d)[0].valeur = 1;
            assert!(rendre(l, d, CHAMPS));
            assert_eq!(jeu(l), [1, 5]);
            assert!(!rendre(l, d, CHAMPS), "once");
        }
    }

    /// La clé donnée inscrit, retirée désinscrit, deux fois la même ne change rien, et une clé déjà prise
    /// reste à son archive.
    #[test]
    fn keying() {
        let mut j = Jeu::new();
        unsafe {
            let (a, b) = (cle(1, TYPE_VILLE, 0x1_0000), cle(2, TYPE_VILLE, 0x1_0001));
            let (la, lb) = (j.ville(a), j.ville(b));
            let mgr = j.mgr();
            let la_cle = cle_loyaute(a).unwrap();
            let sous = |c: u64| inscrite(mgr, c);
            assert_eq!(noeuds(mgr + MGR_BUCKETS, MGR_NODE_NEXT).len(), 2);
            for _ in 0..2 {
                assert!(donner_cle(la, la_cle));
                assert_eq!((sous(la_cle), rd::<u8>(la + AR_REGISTERED)), (Some(la), 1));
                assert_eq!(noeuds(mgr + MGR_BUCKETS, MGR_NODE_NEXT).len(), 3);
            }
            assert!(!donner_cle(lb, la_cle));
            assert_eq!((sous(la_cle), rd::<u64>(lb + AR_KEY), rd::<u8>(lb + AR_REGISTERED)), (Some(la), SANS_CLE, 0));
            for _ in 0..2 {
                assert!(!donner_cle(la, SANS_CLE));
                assert_eq!((sous(la_cle), rd::<u8>(la + AR_REGISTERED)), (None, 0));
            }
            assert_eq!(noeuds(mgr + MGR_BUCKETS, MGR_NODE_NEXT).len(), 2);
        }
    }

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";

    /// Chaque exe installé a les sites, et le constructeur cherche sa partie comme `creation_sur_place`.
    #[test]
    fn sites_in_installed_exes() {
        for (i, name) in ["CivilizationVI_DX12.exe", "CivilizationVI.exe"].iter().cycle().take(6).enumerate() {
            let path = crate::test_exe(EXE_DIR, i, name);
            let Ok(file) = std::fs::read(&path) else {
                eprintln!("{path} missing, skipped");
                continue;
            };
            let img = Image::file(&file).unwrap();
            let s = locate(&img).unwrap_or_else(|e| panic!("{path}: {e}"));
            eprintln!("{path}: {s:x?}");
            assert_eq!(s.builder_sites.len(), BUILDER_SITES);
            let c = crate::creation_sur_place::locate(&img).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(s.net_find, c.net_find, "{path}");
        }
    }

    #[test]
    fn offset_in_installed_gamecore() {
        let path = &crate::test_gamecore();
        let Ok(file) = std::fs::read(path) else {
            eprintln!("{path} missing, skipped");
            return;
        };
        let img = Image::file(&file).unwrap();
        assert_eq!(place(&img), Ok(Place { loyaute: 0x1630, derives: [0x200, 0x204] }));
    }
}
