//! GameCore retient ses messages tant que les écouteurs Lua de certains événements n'ont pas tourné,
//! tant que les correctifs POL sont actifs en partie réseau (`attente_ecouteurs=on`, par défaut).
//! Windows seulement. Exe 1.0.12.74, DX11 et DX12 : sites trouvés par motif (test
//! `sites_in_installed_exes`) ; les adresses citées ici sont celles de l'exe DX11.
//!
//! GameCore annonce un événement (`CityProductionChanged`…) par un message que reçoit une fonction de
//! l'exe propre à l'événement (le « puits », `141950` pour la production). Le puits recopie le message,
//! appelle un éventuel écouteur immédiat, range l'événement dans une file (`12c7820`), puis rend la
//! section critique de la file (`LeaveCriticalSection`). Le fil de l'application lance les tâches de
//! GameCore (`f3df0`, au plus une par image, si GameCore a du travail) ; le fil de la partie les
//! exécute (`f6900`) : chacune vide la file des messages de GameCore, et chaque message peut faire
//! avancer la partie (`Game::Processor::Update`). L'application ne vide la file des événements que si
//! aucune tâche n'est en cours (`f4a40`) : pour chaque événement, elle appelle un relais (`d7a20`),
//! qui appelle tous les écouteurs inscrits (`db800`), dont ceux des scripts de gameplay
//! (`Events.X.Add`). Selon la vitesse de chaque machine, une tâche exécute plus ou moins de messages
//! avant que l'application trouve un creux : un tirage aléatoire d'un écouteur (`Game.GetRandNum`)
//! tombe entre deux tirages de la partie qui ne sont pas les mêmes d'une machine à l'autre. Les suites
//! de tirages divergent, et la partie avec elles.
//!
//! Ce module redirige deux appels par événement suivi : la sortie de section critique du puits compte
//! l'événement rangé, et l'appel des écouteurs dans le relais le compte distribué une fois les
//! écouteurs revenus. Tant qu'un événement rangé n'est pas distribué, l'export `BgdEvenementsEnAttente`
//! répond 1 : le proxy de GameCore (`messages_retenus`) arrête alors de vider la file des messages et
//! la tâche se termine. L'application, elle, ne lance pas de nouvelle tâche (la condition qui saute le
//! lancement, `169530`, est redirigée et répond « pas de tâche ») : elle trouve donc le creux, distribue
//! l'événement, et la tâche suivante reprend au message suivant. Les écouteurs tournent ainsi juste
//! après le message qui a lancé leur événement, sur toutes les machines.
//!
//! Les comptes repartent de zéro au début de chaque chargement (`nouvelle_partie`, export
//! `BgdEvenementsNouvellePartie`, que le proxy de GameCore appelle à chaque `DllCreateGameContext`),
//! avant le premier événement de la partie. Rien n'est retenu avant la première distribution vue
//! (au début d'un chargement, l'application ne vide pas encore la file). Pas à l'écran de
//! chargement : quand il se ferme, l'application distribue déjà, et une remise à zéro là laisserait
//! le premier événement de la partie au moment d'origine. Au-delà de `DELAI_MS` sans
//! distribution, la retenue cesse jusqu'à la distribution suivante, et ce qui restait en file n'est
//! plus attendu : ces événements-là tournent au moment d'origine, propre à chaque machine, et la
//! divergence d'origine peut revenir. Leurs distributions tardives comptent ensuite pour des
//! événements plus récents, dont la retenue peut finir trop tôt tant que ce retard n'est pas
//! résorbé. Un appel direct du relais (hors de la file) ne fait pas avancer le compte au-delà de ce
//! qui a été rangé, mais il compte comme une distribution : il peut finir une retenue en cours.
//!
//! Événements suivis (`EVENEMENTS`) : ceux qu'écoutent les scripts de gameplay des mods courants, et
//! qui tombent pendant le tour des IA. Chacun coûte à GameCore le reste de l'image du fil de
//! l'application : une retenue dure en général une ou deux images (17 à 27 ms en moyenne, plus sur
//! une machine lente), et les tours d'IA riches en tels événements s'allongent. L'application garde
//! parfois elle-même des événements en file, derrière une animation d'unité ou une fenêtre qui retient
//! la file des événements : la retenue dure alors jusqu'à la fin de l'animation, ou `DELAI_MS`.
//!
//! Correctif POL : il change le moment où des scripts de gameplay agissent sur la partie, donc
//! seulement quand `salon::pol_actifs()` en partie réseau (ni solo, ni hotseat, ni PlayByCloud). Une
//! machine où il ne se pose pas (exe inconnu, appel non redirigé, `attente_ecouteurs=off`) laisserait
//! ces écouteurs au moment d'origine pendant que les autres attendent : elle n'annonce pas les
//! correctifs POL (`salon::retirer_pol` ; côté GameCore, `messages_retenus` retire `ST_POL`). Pas de
//! réglage joueur : seuls les builds de diagnostic (feature `diag`) lisent `attente_ecouteurs=on|off`
//! dans `rollover_proxy.cfg`. Journal : `event wait: ...`.

use crate::pe::Image;
use crate::{exe, log, motifs, win};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Les événements suivis, par leur nom dans l'exe (la clé du puits en dérive).
pub const EVENEMENTS: [&str; 3] = ["CITY_PRODUCTION_CHANGED", "IMPROVEMENT_ADDED_TO_MAP", "PLAYER_TURN_DEACTIVATED"];
const N: usize = EVENEMENTS.len();
/// Au-delà sans distribution, l'application ne vide plus la file : la partie repart.
const DELAI_MS: u64 = 2000;
/// Le type des messages d'événement de GameCore, vérifié par chaque puits.
const MESSAGE: [u8; 6] = [0x81, 0x3a, 0x3d, 0xc3, 0x47, 0x64];
const KERNEL32: &str = "KERNEL32.dll";
const SORTIE: &str = "LeaveCriticalSection";

/// CRC-32 (zlib).
fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &x in b {
        c ^= x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// La clé sous laquelle l'exe inscrit le puits d'un événement : le CRC-32 du nom, sans l'inversion
/// finale.
pub fn cle(nom: &str) -> u32 {
    !crc32(nom.as_bytes())
}

/// Le réglage `attente_ecouteurs` dans le texte des réglages (dernière occurrence ; `on` par défaut).
pub fn enabled(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("attente_ecouteurs=")).last().map_or(true, |v| v.trim() != "off")
}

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
}

impl Comptes {
    /// Au lancement et au début de chaque chargement : rien de rangé, aucune distribution vue.
    const NEUFS: Comptes = Comptes { ranges: [0; N], distribues: [0; N], pause: true, debut: None, progres: None };
}

/// La réponse à GameCore avant un message.
#[derive(Debug, PartialEq)]
enum Issue {
    /// Rien n'attend.
    Libre,
    /// Des événements attendent leurs écouteurs : le message attend.
    Retenue,
    /// Les derniers événements sont distribués : fin d'une retenue de cette durée.
    Fin(Duration),
    /// Délai dépassé : les messages repartent, plus de retenue jusqu'à la prochaine distribution.
    Delai,
}

struct Attente {
    comptes: Mutex<Comptes>,
    delai: Duration,
}

impl Attente {
    const fn new(delai: Duration) -> Self {
        Attente { comptes: Mutex::new(Comptes::NEUFS), delai }
    }

    fn comptes(&self) -> std::sync::MutexGuard<'_, Comptes> {
        self.comptes.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Début d'un chargement : ce qu'une partie précédente a laissé en file n'est plus attendu,
    /// et rien n'est retenu avant la première distribution de celle-ci.
    fn remettre(&self) {
        *self.comptes() = Comptes::NEUFS;
    }

    /// Fil de la partie : l'événement `e` est rangé.
    fn range(&self, e: usize) {
        self.comptes().ranges[e] += 1;
    }

    /// Fil de l'application : l'événement `e` est distribué (ses écouteurs ont tourné).
    fn distribue(&self, e: usize, maintenant: Instant) {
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
    fn retenir(&self, actif: bool, maintenant: Instant) -> Issue {
        let mut c = self.comptes();
        if !actif {
            // Rien de ce qui a été rangé jusqu'ici ne sera attendu.
            c.distribues = c.ranges;
        }
        let attend = !c.pause && (0..N).any(|e| c.ranges[e] > c.distribues[e]);
        if !attend {
            c.progres = None;
            return c.debut.take().map_or(Issue::Libre, |d| Issue::Fin(maintenant.saturating_duration_since(d)));
        }
        let debut = *c.debut.get_or_insert(maintenant);
        let progres = *c.progres.get_or_insert(debut);
        if maintenant.saturating_duration_since(progres) >= self.delai {
            c.distribues = c.ranges;
            c.pause = true;
            c.debut = None;
            c.progres = None;
            return Issue::Delai;
        }
        Issue::Retenue
    }
}

static ATTENTE: Attente = Attente::new(Duration::from_millis(DELAI_MS));
static INSTALLE: AtomicBool = AtomicBool::new(false);
/// Cibles d'origine des appels redirigés.
static SORTIES: [AtomicUsize; N] = [const { AtomicUsize::new(0) }; N];
static DISTRIBUTIONS: [AtomicUsize; N] = [const { AtomicUsize::new(0) }; N];

/// Bilan des retenues, journalisé de temps en temps.
struct Bilan {
    retenues: u64,
    total: Duration,
    max: Duration,
    delais: u64,
}
static BILAN: Mutex<Bilan> = Mutex::new(Bilan { retenues: 0, total: Duration::ZERO, max: Duration::ZERO, delais: 0 });
const BILAN_TOUS: u64 = 200;
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 40;

fn log_limited(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("event wait: {msg}"));
    }
}

fn noter(issue: &Issue) {
    let mut b = BILAN.lock().unwrap_or_else(|p| p.into_inner());
    match issue {
        Issue::Libre | Issue::Retenue => {}
        Issue::Fin(d) => {
            b.retenues += 1;
            b.total += *d;
            b.max = b.max.max(*d);
            if b.retenues == 1 || b.retenues % BILAN_TOUS == 0 {
                let moyenne = b.total.as_secs_f64() * 1000.0 / b.retenues as f64;
                let msg = format!("{} holds, {:.1} ms on average, {:.0} ms at most, {} timeouts", b.retenues, moyenne, b.max.as_secs_f64() * 1000.0, b.delais);
                drop(b);
                log_limited(&msg);
            }
        }
        Issue::Delai => {
            b.delais += 1;
            drop(b);
            log_limited(&format!("events not run by the game after {DELAI_MS} ms, GameCore goes on without waiting until the next one"));
        }
    }
}

fn actif() -> bool {
    crate::salon::pol_actifs() && crate::salon::partie_reseau()
}

/// Export lu par le proxy de GameCore (`messages_retenus`) avant chaque message : 1 s'il doit
/// arrêter de vider sa file, des événements suivis attendant leurs écouteurs.
pub fn en_attente() -> u32 {
    if !INSTALLE.load(Ordering::Relaxed) {
        return 0;
    }
    let issue = ATTENTE.retenir(actif(), Instant::now());
    noter(&issue);
    (issue == Issue::Retenue) as u32
}

/// Début d'un chargement (export `BgdEvenementsNouvellePartie`, que le proxy de GameCore appelle à
/// chaque `DllCreateGameContext`) : les comptes repartent de zéro.
pub fn nouvelle_partie() {
    ATTENTE.remettre();
}

type Sortie = unsafe extern "system" fn(usize);
type Distribution = unsafe extern "system-unwind" fn(usize, usize) -> usize;

/// Remplace la sortie de section critique du puits de l'événement `E`.
unsafe extern "system" fn sortie<const E: usize>(section: usize) {
    // Compté avant de rendre la section : l'application ne peut pas distribuer l'événement avant.
    ATTENTE.range(E);
    let origine: Sortie = std::mem::transmute::<usize, Sortie>(SORTIES[E].load(Ordering::Relaxed));
    origine(section);
}

/// Remplace l'appel des écouteurs dans le relais de l'événement `E`.
unsafe extern "system-unwind" fn distribution<const E: usize>(contexte: usize, ecouteurs: usize) -> usize {
    let origine: Distribution = std::mem::transmute::<usize, Distribution>(DISTRIBUTIONS[E].load(Ordering::Relaxed));
    let r = origine(contexte, ecouteurs);
    ATTENTE.distribue(E, Instant::now());
    r
}

type Porte = unsafe extern "system" fn() -> u32;
static PORTE: AtomicUsize = AtomicUsize::new(0);

/// Remplace, sur le fil de l'application, la condition qui saute le lancement d'une tâche de
/// GameCore : pas de nouvelle tâche tant que des événements attendent leurs écouteurs.
unsafe extern "system" fn sans_tache() -> u32 {
    if en_attente() == 1 {
        return 1;
    }
    let origine: Porte = std::mem::transmute::<usize, Porte>(PORTE.load(Ordering::Relaxed));
    origine()
}

const SORTIES_HOOKS: [Sortie; N] = [sortie::<0>, sortie::<1>, sortie::<2>];
const DISTRIBUTIONS_HOOKS: [Distribution; N] = [distribution::<0>, distribution::<1>, distribution::<2>];

/// En adresses relatives, pour un événement.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Sites {
    /// Le puits.
    pub puits: u32,
    /// Son appel de `LeaveCriticalSection`, et l'entrée de la table d'imports qu'atteint le saut.
    pub sortie: u32,
    pub import: u32,
    /// La fiche de l'événement (écouteur immédiat en +10h, relais en +20h).
    pub fiche: u32,
    /// Le relais, son appel des écouteurs, et la fonction appelée.
    pub relais: u32,
    pub distribution: u32,
    pub distributeur: u32,
}

/// Les deux formes d'inscription d'un puits : `mov [rbp+10h],cle ; lea rdx,[rbp+10h] ; mov [rax],rcx ;
/// lea rcx,[table] ; call inserer ; lea rcx,[puits]`, et `mov [rbp-10h],cle ; call inserer ;
/// mov rax,[rbp+18h] ; lea rcx,[puits] ; mov [rax+28h],rcx`. (Troisième octet du `mov`, motif après la clé,
/// position du `lea` depuis le `mov`.)
const INSCRIPTIONS: [(u8, &str, usize); 2] = [
    (0x10, "48 8D 55 10 48 89 08 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8D 0D", 26),
    (0xf0, "E8 ?? ?? ?? ?? 48 8B 45 18 48 8D 0D ?? ?? ?? ?? 48 89 48 28", 16),
];
/// La sortie du puits : `mov eax,[indice] ; lea rcx,[rax+rax*8] ; shl rcx,4 ; lea rax,[files+50h] ;
/// add rcx,rax ; call LeaveCriticalSection`.
const QUEUE_SORTIE: &str = "8B 05 ?? ?? ?? ?? 48 8D 0C C0 48 C1 E1 04 48 8D 05 ?? ?? ?? ?? 48 03 C8 E8";
const QUEUE_SORTIE_APPEL: usize = 24;
/// L'écouteur immédiat lu par le puits : `lea rax,[fiches+10h]` puis `mov rax,[rcx+rax]`.
const FICHE_LECTURE: [u8; 4] = [0x48, 0x8b, 0x04, 0x01];
/// L'inscription du relais dans la fiche : `lea rax,[fiches] ; shl rcx,0Bh ; add rcx,rax ;
/// lea rax,[relais] ; mov [rcx+20h],rax`.
const RELAIS_INSCRIPTION: &str = "48 8D 05 ?? ?? ?? ?? 48 C1 E1 0B 48 03 C8 48 8D 05 ?? ?? ?? ?? 48 89 41 20";
/// Dans le relais : `mov rdx,rbx ; mov rcx,rdi ; call distribuer ; lea rcx,[rsp+20h] ; call`.
const RELAIS_APPEL: &str = "48 8B D3 48 8B CF E8 ?? ?? ?? ?? 48 8D 4C 24 20 E8";
const RELAIS_APPEL_DECALAGE: usize = 6;
/// Taille maximale d'un puits (son code s'arrête à la fin de son entrée de la table des exceptions,
/// son premier `ret`), d'un relais examiné.
const PUITS_MAX: usize = 0x400;
const RELAIS_MAX: usize = 0x80;

/// Le fil de l'application, avant de lancer une tâche de GameCore : `call sans_tache ; test dil,dil ;
/// je ; test al,al ; jne` (la tâche n'est lancée que si GameCore a du travail et que `sans_tache`
/// rend 0), puis, au plus `LANCEMENT_MAX` octets plus loin, `mov dl,1 ; mov rcx,rbx ; call debut ;
/// mov rcx,rbx ; call lancer`.
const LANCEMENT: &str = "E8 ?? ?? ?? ?? 40 84 FF 74 ?? 84 C0 75 ??";
const LANCEMENT_SUITE: &str = "B2 01 48 8B CB E8 ?? ?? ?? ?? 48 8B CB E8";
const LANCEMENT_MAX: usize = 0x40;
/// La condition qui saute le lancement, entière : `xor eax,eax ; cmp [rip+x],eax ; setne al ; ret`.
/// Une simple lecture : la sauter pendant une retenue ne saute rien d'autre.
const CONDITION: &str = "33 C0 39 05 ?? ?? ?? ?? 0F 95 C0 C3";

/// En adresses relatives : le lancement des tâches de GameCore.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Lancement {
    /// L'appel de la condition qui saute le lancement, et la condition.
    pub porte: u32,
    pub condition: u32,
    /// La fonction qui lance la tâche.
    pub lancer: u32,
}

pub fn locate_lancement(img: &Image) -> Result<Lancement, String> {
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let tete = motifs::motif(LANCEMENT);
    let suite = motifs::motif(LANCEMENT_SUITE);
    let trouves: Vec<Lancement> = motifs::trouver(code, &tete)
        .into_iter()
        .filter_map(|h| {
            let debut = h + tete.len();
            let [s] = motifs::trouver(&code[debut..(debut + LANCEMENT_MAX).min(code.len())], &suite)[..] else { return None };
            let appel = text.rva + (debut + s + suite.len() - 1) as u32;
            let porte = text.rva + h as u32;
            Some(Lancement { porte, condition: img.rel32_target(porte)?, lancer: img.rel32_target(appel)? })
        })
        .collect();
    let [l] = trouves[..] else {
        return Err(format!("{} GameCore job starts instead of 1", trouves.len()));
    };
    let condition = motifs::motif(CONDITION);
    match img.at(l.condition, condition.len()) {
        Some(b) if motifs::trouver(b, &condition) == [0] => Ok(l),
        _ => Err(format!("the GameCore job start's condition {:#x} is not a plain read", l.condition)),
    }
}

fn rel32(b: &[u8], at: usize) -> i64 {
    i32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as i64
}

/// La cible d'un `lea r64,[rip+disp32]` de 7 octets en `rva`.
fn cible_lea(img: &Image, rva: u32) -> Option<u32> {
    let b = img.at(rva, 7)?;
    Some((rva as i64 + 7 + rel32(b, 3)) as u32)
}

/// L'entrée de la table d'imports qu'atteint le saut `jmp [rip+x]` en `rva` (avec ou sans REX).
fn saut_import(img: &Image, rva: u32) -> Option<u32> {
    let b = img.at(rva, 7)?;
    match b {
        [0xff, 0x25, ..] => Some((rva as i64 + 6 + rel32(b, 2)) as u32),
        [0x48, 0xff, 0x25, ..] => Some((rva as i64 + 7 + rel32(b, 3)) as u32),
        _ => None,
    }
}

pub fn locate(img: &Image) -> Result<[Sites; N], String> {
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let cles: Vec<u32> = EVENEMENTS.iter().map(|n| cle(n)).collect();
    let formes: Vec<(u8, Vec<Option<u8>>, usize)> = INSCRIPTIONS.iter().map(|&(d, m, l)| (d, motifs::motif(m), l)).collect();
    // Les inscriptions des puits : une seule passe sur le code.
    let mut puits: [Vec<u32>; N] = Default::default();
    for i in 0..code.len().saturating_sub(64) {
        if code[i] != 0xc7 || code[i + 1] != 0x45 {
            continue;
        }
        let k = u32::from_le_bytes(code[i + 3..i + 7].try_into().unwrap());
        let Some(e) = cles.iter().position(|&c| c == k) else { continue };
        for (d, m, l) in &formes {
            if code[i + 2] == *d && motifs::trouver(&code[i + 7..i + 7 + m.len()], m) == [0] {
                let lea = text.rva + (i + l) as u32;
                puits[e].push(cible_lea(img, lea).ok_or("unreadable sink")?);
            }
        }
    }
    let relais_inscriptions: Vec<(u32, u32)> = motifs::trouver(code, &motifs::motif(RELAIS_INSCRIPTION))
        .into_iter()
        .filter_map(|h| {
            let at = text.rva + h as u32;
            Some((cible_lea(img, at)?, cible_lea(img, at + 14)?))
        })
        .collect();
    let mut out = Vec::new();
    for (e, nom) in EVENEMENTS.iter().enumerate() {
        let [p] = puits[e][..] else {
            return Err(format!("{nom}: {} sinks instead of 1", puits[e].len()));
        };
        // Le code du puits seul : une fin de file plus loin serait celle d'une autre fonction.
        let taille = img.chunk_end(p).map_or(0, |f| f.saturating_sub(p) as usize);
        if !(0x20..=PUITS_MAX).contains(&taille) {
            return Err(format!("{nom}: sink of {taille:#x} bytes by the exception table"));
        }
        let corps = img.at(p, taille).ok_or(format!("{nom}: unreadable sink"))?;
        if motifs::trouver(&corps[..0x20], &MESSAGE.map(Some)).is_empty() {
            return Err(format!("{nom}: the sink does not check the event message"));
        }
        // La fiche : le premier `lea rax,[rip+x]` suivi de la lecture de l'écouteur immédiat.
        let fiche = (0..(taille - 0x20).min(0x100))
            .find(|&i| corps[i..i + 3] == [0x48, 0x8d, 0x05] && motifs::trouver(&corps[i + 7..i + 0x20], &FICHE_LECTURE.map(Some)).len() == 1)
            .map(|i| (p as i64 + i as i64 + 7 + rel32(corps, i + 3) - 0x10) as u32)
            .ok_or(format!("{nom}: event record not found"))?;
        // La sortie : la fin de file du puits, dont l'appel va à un import.
        let sorties: Vec<(u32, u32)> = motifs::trouver(corps, &motifs::motif(QUEUE_SORTIE))
            .into_iter()
            .filter_map(|h| {
                let appel = p + (h + QUEUE_SORTIE_APPEL) as u32;
                Some((appel, saut_import(img, img.rel32_target(appel)?)?))
            })
            .collect();
        let [(sortie, import)] = sorties[..] else {
            return Err(format!("{nom}: {} queue releases in the sink instead of 1", sorties.len()));
        };
        let relais = match relais_inscriptions.iter().filter(|r| r.0 == fiche).collect::<Vec<_>>()[..] {
            [r] => r.1,
            ref rs => return Err(format!("{nom}: {} dispatch wrappers instead of 1", rs.len())),
        };
        let corps_relais = img.at(relais, RELAIS_MAX).ok_or(format!("{nom}: unreadable wrapper"))?;
        let distribution = match motifs::trouver(corps_relais, &motifs::motif(RELAIS_APPEL))[..] {
            [h] => relais + (h + RELAIS_APPEL_DECALAGE) as u32,
            ref hs => return Err(format!("{nom}: {} listener calls in the wrapper instead of 1", hs.len())),
        };
        let distributeur = img.rel32_target(distribution).ok_or(format!("{nom}: unreadable listener call"))?;
        out.push(Sites { puits: p, sortie, import, fiche, relais, distribution, distributeur });
    }
    if out.iter().any(|s| s.distributeur != out[0].distributeur || s.import != out[0].import) {
        return Err("the events do not share the same queue and listener call".into());
    }
    Ok(out.try_into().unwrap())
}

/// Sans ce correctif, cette machine laisserait les écouteurs au moment d'origine pendant que les
/// autres attendent : elle n'annonce pas les correctifs POL.
fn sans_pol(raison: &str) {
    crate::salon::retirer_pol(&format!("attente des écouteurs non posée ({raison})"));
    log(&format!("event wait: not installed ({raison}), POL fixes not announced"));
}

/// Appelé par DllMain : aucun code de l'exe n'a encore tourné.
pub fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("event wait: not installed (actif=off)");
        return;
    }
    // Correctif POL sans réglage joueur : `attente_ecouteurs=off` n'est lu que par les builds de diagnostic.
    if cfg!(feature = "diag") && !enabled(&cfg) {
        return sans_pol("attente_ecouteurs=off");
    }
    unsafe {
        let module = win::GetModuleHandleW(std::ptr::null()) as usize;
        let Some(img) = Image::mapped(module) else {
            return sans_pol("unreadable exe image");
        };
        let (sites, lancement) = match locate(&img).and_then(|s| Ok((s, locate_lancement(&img)?))) {
            Ok(s) => s,
            Err(e) => return sans_pol(&format!("unknown exe: {e}")),
        };
        let at = |r: u32| module + r as usize;
        if exe::iat_slot(module, KERNEL32, SORTIE) != Some(at(sites[0].import)) {
            return sans_pol(&format!("the sinks do not call {KERNEL32}!{SORTIE}"));
        }
        // Tout ou rien : un appel redirigé seul fausserait les comptes.
        let mut poses: Vec<(usize, usize)> = Vec::new();
        let mut erreur = None;
        for (e, s) in sites.iter().enumerate() {
            SORTIES[e].store(motifs::cible_rel32(at(s.sortie)), Ordering::Relaxed);
            DISTRIBUTIONS[e].store(motifs::cible_rel32(at(s.distribution)), Ordering::Relaxed);
            for (site, hook) in [(s.distribution, DISTRIBUTIONS_HOOKS[e] as usize), (s.sortie, SORTIES_HOOKS[e] as usize)] {
                match motifs::rediriger_appel(at(site), hook) {
                    Ok(ancienne) => poses.push((at(site), ancienne)),
                    Err(m) => {
                        erreur = Some(m);
                        break;
                    }
                }
            }
            if erreur.is_some() {
                break;
            }
        }
        if erreur.is_none() {
            PORTE.store(motifs::cible_rel32(at(lancement.porte)), Ordering::Relaxed);
            match motifs::rediriger_appel(at(lancement.porte), sans_tache as *const () as usize) {
                Ok(ancienne) => poses.push((at(lancement.porte), ancienne)),
                Err(m) => erreur = Some(m),
            }
        }
        if let Some(m) = erreur {
            for (site, ancienne) in poses.into_iter().rev() {
                if let Some(rel) = crate::patch::rel32(site, ancienne) {
                    crate::patch::write_rel32(site, rel);
                }
            }
            return sans_pol(&m);
        }
        INSTALLE.store(true, Ordering::Relaxed);
        let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
        let liste: Vec<String> = sites.iter().zip(EVENEMENTS).map(|(s, n)| format!("{n} {:#x}/{:#x}", ghidra(s.sortie), ghidra(s.distribution))).collect();
        // Que GameCore retienne ses messages dépend du proxy de GameCore (`messages_retenus`), qui le
        // dit dans son propre journal.
        log(&format!(
            "event wait: tracked events counted, and GameCore asked to hold its messages until their listeners have run while the POL fixes are on in network games, {DELAI_MS} ms at most ({}, job start {:#x})",
            liste.join(", "),
            ghidra(lancement.porte)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting() {
        assert!(enabled(""));
        assert!(!enabled("attente_ecouteurs=off\n"));
        assert!(enabled("attente_ecouteurs=off\nattente_ecouteurs=on\n"));
    }

    #[test]
    fn keys_from_names() {
        assert_eq!(cle("CITY_PRODUCTION_CHANGED"), 0x2842_ce14);
        assert_eq!(cle("IMPROVEMENT_ADDED_TO_MAP"), 0xe5b2_0b82);
        assert_eq!(cle("PLAYER_TURN_DEACTIVATED"), 0x6c4d_c5c4);
    }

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

    /// Délai sans distribution : ce qui reste en file n'est plus attendu, et plus rien jusqu'à la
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
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(180)), Issue::Delai);
        a.range(2);
        assert_eq!(a.retenir(true, t0 + Duration::from_millis(190)), Issue::Libre, "en pause");
        a.distribue(2, t0 + Duration::from_millis(200));
        let c = a.comptes();
        assert_eq!(c.distribues, c.ranges);
        assert!(!c.pause);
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

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    const fn s(puits: u32, sortie: u32, import: u32, fiche: u32, relais: u32, distribution: u32, distributeur: u32) -> Sites {
        Sites { puits, sortie, import, fiche, relais, distribution, distributeur }
    }
    /// Sites attendus, dans l'ordre de `crate::test_exe` (1.0.12.74 puis 1.0.12.58, DX12 puis DX11), un
    /// par événement de `EVENEMENTS` ; `None` : non relevés.
    const EXPECTED: [(&str, Option<([Sites; N], Lancement)>); 4] = [
        (
            "CivilizationVI_DX12.exe",
            Some((
                [
                    s(0x14_2330, 0x14_23e4, 0xfa_6650, 0x130_00c0, 0xd_89a0, 0xd_89e4, 0x89_e5a0),
                    s(0x14_97c0, 0x14_98a0, 0xfa_6650, 0x130_09c0, 0xd_9b40, 0xd_9b84, 0x89_e5a0),
                    s(0x14_ca10, 0x14_cafe, 0xfa_6650, 0x12f_f1f0, 0xd_5160, 0xd_51a4, 0x89_e5a0),
                ],
                Lancement { porte: 0x7_7a13, condition: 0x16_9e70, lancer: 0xf_4b40 },
            )),
        ),
        (
            "CivilizationVI.exe",
            Some((
                [
                    s(0x14_1950, 0x14_1a04, 0xf9_7728, 0x12c_8a80, 0xd_7a20, 0xd_7a64, 0xd_b800),
                    s(0x14_8de0, 0x14_8ec0, 0xf9_7728, 0x12c_9380, 0xd_8bc0, 0xd_8c04, 0xd_b800),
                    s(0x14_c030, 0x14_c11e, 0xf9_7728, 0x12c_7bb0, 0xd_41e0, 0xd_4224, 0xd_b800),
                ],
                Lancement { porte: 0x7_6ac3, condition: 0x16_9530, lancer: 0xf_3df0 },
            )),
        ),
        ("CivilizationVI_DX12.exe", None),
        ("CivilizationVI.exe", None),
    ];

    #[test]
    fn sites_in_installed_exes() {
        let mut seen = 0;
        for (i, (name, sites)) in EXPECTED.iter().enumerate() {
            let path = crate::test_exe(EXE_DIR, i, name);
            let Ok(file) = std::fs::read(&path) else {
                eprintln!("{path} missing, skipped");
                continue;
            };
            seen += 1;
            let img = Image::file(&file).unwrap();
            let found = locate(&img).unwrap_or_else(|e| panic!("{path}: {e}"));
            let lancement = locate_lancement(&img).unwrap_or_else(|e| panic!("{path}: {e}"));
            eprintln!("{path}: {found:x?} {lancement:x?}");
            if let Some((sites, l)) = sites {
                assert_eq!(&found, sites, "{path}");
                assert_eq!(&lancement, l, "{path}");
            }
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
