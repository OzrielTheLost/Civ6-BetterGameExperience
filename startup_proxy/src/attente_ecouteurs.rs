//! GameCore retient ses messages tant que les écouteurs Lua de certains événements n'ont pas tourné,
//! tant que les correctifs POL sont actifs en partie réseau (`attente_ecouteurs=on`, par défaut).
//! Exes Windows 1.0.12.58, 1.0.12.74 et 1.0.12.54 (Epic Games), DX11 et DX12 : sites trouvés par motif
//! (test `sites_in_installed_exes`) ; les adresses citées ici sont celles de l'exe DX11 1.0.12.74. Sur Mac : macos_attente_ecouteurs.rs, avec la
//! même règle (attente_ecouteurs_regle.rs, les comptes et la réponse à GameCore).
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
//! le premier événement de la partie au moment d'origine.
//!
//! L'application garde parfois elle-même des événements en file : une animation de combat (même en
//! combat rapide), une tempête ou une fenêtre (`UI.ReferenceCurrentEvent`) garde en cours l'événement
//! qui l'a lancée (compte en `+44h` de l'événement), et les suivants attendent qu'elle le rende, sur
//! les seules machines qui la montrent. Au-delà de `DELAI_MS`, la file n'attend plus : l'appel qui la
//! vide (`6d420`, une fois par image) est redirigé, et le réglage que l'exe y écrit juste avant
//! (`+48h` : attendre ou non les événements en cours, 0 hors de la partie) est mis à 0, jusqu'à ce que
//! plus rien ne garde la file. L'animation ou la fenêtre continue et rend son événement comme
//! d'habitude ; les écouteurs, eux, tournent pendant que GameCore les attend encore, donc au même
//! point de la partie que sur les autres machines.
//!
//! Si rien n'est distribué malgré cela (`ABANDON_MS`), la retenue cesse jusqu'à la distribution
//! suivante, et ce qui restait en file n'est plus attendu : ces événements-là tournent au moment
//! d'origine, propre à chaque machine, et la divergence d'origine peut revenir. Leurs distributions
//! tardives comptent ensuite pour des événements plus récents, dont la retenue peut finir trop tôt
//! tant que ce retard n'est pas résorbé. Un appel direct du relais (hors de la file) ne fait pas avancer le compte au-delà de ce
//! qui a été rangé, mais il compte comme une distribution : il peut finir une retenue en cours.
//!
//! Événements suivis (`EVENEMENTS`) : ceux qu'écoutent les scripts de gameplay des mods courants, et
//! qui tombent pendant le tour des IA. Chacun coûte à GameCore le reste de l'image du fil de
//! l'application : une retenue dure en général une ou deux images (17 à 27 ms en moyenne, plus sur
//! une machine lente), et les tours d'IA riches en tels événements s'allongent. Derrière une animation
//! ou une fenêtre, elle dure jusqu'à sa fin, ou `DELAI_MS`.
//!
//! Correctif POL à bit (`POL_BIT_ATTENTE_ECOUTEURS`, version.rs) : il change le moment où des scripts
//! de gameplay agissent sur la partie, donc seulement quand `salon::pol_bit` le dit en partie réseau
//! (ni solo, ni hotseat, ni PlayByCloud ; tous les humains ont ce correctif). Une machine où il ne
//! se pose pas (exe inconnu, appel non redirigé, `attente_ecouteurs=off`) laisserait ces écouteurs
//! au moment d'origine pendant que les autres attendent : elle n'annonce pas les
//! correctifs POL (`salon::retirer_pol` ; côté GameCore, `messages_retenus` retire `ST_POL`). Pas de
//! réglage joueur : seuls les builds de diagnostic (feature `diag`) lisent `attente_ecouteurs=on|off`
//! dans `rollover_proxy.cfg`. Journal : `event wait: ...`.

use crate::attente_ecouteurs_regle::{Attente, Bilan, Issue, Note, Passage, ABANDON_MS, DELAI_MS, FILES, FILE_ACTIVE, N};
use crate::pe::Image;
use crate::{exe, log, motifs, win};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Les événements suivis, par leur nom dans l'exe (la clé du puits en dérive).
pub const EVENEMENTS: [&str; N] = ["CITY_PRODUCTION_CHANGED", "IMPROVEMENT_ADDED_TO_MAP", "PLAYER_TURN_DEACTIVATED"];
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

static ATTENTE: Attente = Attente::new(Duration::from_millis(DELAI_MS));
static INSTALLE: AtomicBool = AtomicBool::new(false);
/// Cibles d'origine des appels redirigés.
static SORTIES: [AtomicUsize; N] = [const { AtomicUsize::new(0) }; N];
static DISTRIBUTIONS: [AtomicUsize; N] = [const { AtomicUsize::new(0) }; N];
static VIDAGE: AtomicUsize = AtomicUsize::new(0);

static BILAN: Mutex<Bilan> = Mutex::new(Bilan::NEUF);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 40;

fn log_limited(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("event wait: {msg}"));
    }
}

fn noter(issue: &Issue) {
    let note = BILAN.lock().unwrap_or_else(|p| p.into_inner()).noter(issue);
    match note {
        Some(Note::Bilan { retenues, moyenne_ms, max_ms, passages, delais }) => log_limited(&format!(
            "{retenues} holds, {moyenne_ms:.1} ms on average, {max_ms:.0} ms at most, {passages} held queues run, {delais} timeouts"
        )),
        Some(Note::Delai) => {
            log_limited(&format!("events not run by the game after {ABANDON_MS} ms, GameCore goes on without waiting until the next one"))
        }
        None => {}
    }
}

fn actif() -> bool {
    crate::salon::pol_bit(crate::version::POL_BIT_ATTENTE_ECOUTEURS) && crate::salon::partie_reseau()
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
type Vidage = unsafe extern "system" fn(usize);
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

/// Remplace, sur le fil de l'application, l'appel qui vide la file des événements (une fois par image,
/// sans tâche de GameCore en cours).
unsafe extern "system" fn vider(gestionnaire: usize) {
    if ATTENTE.avant_de_vider(gestionnaire, Instant::now()) == Passage::Debut {
        BILAN.lock().unwrap_or_else(|p| p.into_inner()).passage();
        log_limited(&format!("events still held by an animation or a window after {DELAI_MS} ms, the queue runs without waiting for it"));
    }
    let origine: Vidage = std::mem::transmute::<usize, Vidage>(VIDAGE.load(Ordering::Relaxed));
    origine(gestionnaire);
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

/// Le fil de l'application, une fois par image, sans tâche en cours : `mov eax,[gestionnaire+4] ;
/// lea rbx,[gestionnaire] ; movsd xmm2,[...] ; lea r9,[...] ; lea rdx,[rax+rax*8] ; add rdx,rdx ;
/// mov [rbx+rdx*8+68h],cl` (`ATTENDRE` de la file active), puis `lea rdx,[nom] ; lea rcx,[rsp+20h] ;
/// call profiler ; mov rcx,rbx ; call vider`.
const VIDAGE_APPEL: &str = "8B 05 ?? ?? ?? ?? 48 8D 1D ?? ?? ?? ?? F2 0F 10 15 ?? ?? ?? ?? 4C 8D 0D ?? ?? ?? ?? 48 8D 14 C0 48 03 D2 88 4C D3 68 48 8D 15 ?? ?? ?? ?? 48 8D 4C 24 20 E8 ?? ?? ?? ?? 48 8B CB E8";
/// Dans `vider`, avant de mettre en cours chaque événement : `cmp byte [r14+48h],0 ; lea r13,[rbx+10h] ;
/// je` (sans attente, rien ne le bloque).
const VIDAGE_TEST: &str = "41 80 7E 48 00 4C 8D 6B 10 74";

/// La section critique d'une file.
const SECTION: usize = 0x50;

/// En adresses relatives : l'appel qui vide la file des événements, et le gestionnaire des files.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Vidange {
    pub appel: u32,
    pub gestionnaire: u32,
}

/// `sites` : les puits et les fiches doivent être ceux de ce gestionnaire.
pub fn locate_vidage(img: &Image, sites: &[Sites; N]) -> Result<Vidange, String> {
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let m = motifs::motif(VIDAGE_APPEL);
    let [h] = motifs::trouver(code, &m)[..] else {
        return Err("event queue run not found, or several".into());
    };
    if motifs::trouver(code, &motifs::motif(VIDAGE_TEST)).len() != 1 {
        return Err("the event queue does not test whether to wait for held events".into());
    }
    let at = text.rva + h as u32;
    let gestionnaire = cible_lea(img, at + 6).ok_or("unreadable event queue")?;
    let indice = (at as i64 + 6 + rel32(code, h + 2)) as u32;
    // La section critique que rend chaque puits : le `lea` de `QUEUE_SORTIE`, 10 octets avant l'appel.
    let section = gestionnaire + (FILES + SECTION) as u32;
    if indice != gestionnaire + FILE_ACTIVE as u32 || sites.iter().any(|s| cible_lea(img, s.sortie - 10) != Some(section)) {
        return Err("the tracked events do not go through the queue that the game runs".into());
    }
    Ok(Vidange { appel: at + m.len() as u32 - 1, gestionnaire })
}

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
        let (sites, lancement, vidange) = match locate(&img).and_then(|s| Ok((s, locate_lancement(&img)?, locate_vidage(&img, &s)?))) {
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
        for (origine, site, hook) in [(&PORTE, lancement.porte, sans_tache as *const () as usize), (&VIDAGE, vidange.appel, vider as *const () as usize)] {
            if erreur.is_some() {
                break;
            }
            origine.store(motifs::cible_rel32(at(site)), Ordering::Relaxed);
            match motifs::rediriger_appel(at(site), hook) {
                Ok(ancienne) => poses.push((at(site), ancienne)),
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
            "event wait: tracked events counted, and GameCore asked to hold its messages until their listeners have run while the POL fixes are on in network games, {DELAI_MS} ms at most behind an animation or a window ({}, job start {:#x}, queue run {:#x})",
            liste.join(", "),
            ghidra(lancement.porte),
            ghidra(vidange.appel)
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

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    const fn s(puits: u32, sortie: u32, import: u32, fiche: u32, relais: u32, distribution: u32, distributeur: u32) -> Sites {
        Sites { puits, sortie, import, fiche, relais, distribution, distributeur }
    }
    /// Sites attendus, dans l'ordre de `crate::test_exe` (1.0.12.74, 1.0.12.58 puis 1.0.12.54
    /// d'Epic Games ; DX12 puis DX11), un par événement de `EVENEMENTS`.
    const EXPECTED: [(&str, ([Sites; N], Lancement, Vidange)); 6] = [
        (
            "CivilizationVI_DX12.exe",
            (
                [
                    s(0x14_2330, 0x14_23e4, 0xfa_6650, 0x130_00c0, 0xd_89a0, 0xd_89e4, 0x89_e5a0),
                    s(0x14_97c0, 0x14_98a0, 0xfa_6650, 0x130_09c0, 0xd_9b40, 0xd_9b84, 0x89_e5a0),
                    s(0x14_ca10, 0x14_cafe, 0xfa_6650, 0x12f_f1f0, 0xd_5160, 0xd_51a4, 0x89_e5a0),
                ],
                Lancement { porte: 0x7_7a13, condition: 0x16_9e70, lancer: 0xf_4b40 },
                Vidange { appel: 0x6_e672, gestionnaire: 0x12f_ee40 },
            ),
        ),
        (
            "CivilizationVI.exe",
            (
                [
                    s(0x14_1950, 0x14_1a04, 0xf9_7728, 0x12c_8a80, 0xd_7a20, 0xd_7a64, 0xd_b800),
                    s(0x14_8de0, 0x14_8ec0, 0xf9_7728, 0x12c_9380, 0xd_8bc0, 0xd_8c04, 0xd_b800),
                    s(0x14_c030, 0x14_c11e, 0xf9_7728, 0x12c_7bb0, 0xd_41e0, 0xd_4224, 0xd_b800),
                ],
                Lancement { porte: 0x7_6ac3, condition: 0x16_9530, lancer: 0xf_3df0 },
                Vidange { appel: 0x6_d762, gestionnaire: 0x12c_7800 },
            ),
        ),
        (
            "CivilizationVI_DX12.exe",
            (
                [
                    s(0x13_def0, 0x13_dfa4, 0xfa_1650, 0x12f_b000, 0xd_3dd0, 0xd_3e14, 0xd_7bb0),
                    s(0x14_5380, 0x14_5460, 0xfa_1650, 0x12f_b900, 0xd_4f70, 0xd_4fb4, 0xd_7bb0),
                    s(0x14_85d0, 0x14_86be, 0xfa_1650, 0x12f_a130, 0xd_0590, 0xd_05d4, 0xd_7bb0),
                ],
                Lancement { porte: 0x7_80b3, condition: 0x16_5990, lancer: 0xf_0330 },
                Vidange { appel: 0x6_ec82, gestionnaire: 0x12f_9d80 },
            ),
        ),
        (
            "CivilizationVI.exe",
            (
                [
                    s(0x13_c240, 0x13_c2f4, 0xf9_1728, 0x12c_29c0, 0xd_2670, 0xd_26b4, 0xd_6450),
                    s(0x14_36d0, 0x14_37b0, 0xf9_1728, 0x12c_32c0, 0xd_3810, 0xd_3854, 0xd_6450),
                    s(0x14_6920, 0x14_6a0e, 0xf9_1728, 0x12c_1af0, 0xc_ee30, 0xc_ee74, 0xd_6450),
                ],
                Lancement { porte: 0x7_6c83, condition: 0x16_3dc0, lancer: 0xe_ea60 },
                Vidange { appel: 0x6_d912, gestionnaire: 0x12c_1740 },
            ),
        ),
        (
            "CivilizationVI_DX12.exe",
            (
                [
                    s(0x12_31b0, 0x12_3264, 0xf6_1800, 0x12b_0140, 0xb_a1b0, 0xb_a1f4, 0xb_df90),
                    s(0x12_a640, 0x12_a720, 0xf6_1800, 0x12b_0a40, 0xb_b350, 0xb_b394, 0xb_df90),
                    s(0x12_d890, 0x12_d97e, 0xf6_1800, 0x12a_f270, 0xb_6970, 0xb_69b4, 0xb_df90),
                ],
                Lancement { porte: 0x7_4ad3, condition: 0x14_aa70, lancer: 0xd_5be0 },
                Vidange { appel: 0x6_bb32, gestionnaire: 0x12a_eec0 },
            ),
        ),
        (
            "CivilizationVI.exe",
            (
                [
                    s(0x12_0be0, 0x12_0c94, 0xf5_2808, 0x127_8b00, 0xb_74e0, 0xb_7524, 0xb_b2c0),
                    s(0x12_8070, 0x12_8150, 0xf5_2808, 0x127_9400, 0xb_8680, 0xb_86c4, 0xb_b2c0),
                    s(0x12_b2c0, 0x12_b3ae, 0xf5_2808, 0x127_7c30, 0xb_3ca0, 0xb_3ce4, 0xb_b2c0),
                ],
                Lancement { porte: 0x7_2663, condition: 0x14_8560, lancer: 0xd_3260 },
                Vidange { appel: 0x6_9772, gestionnaire: 0x127_7880 },
            ),
        ),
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
            let vidange = locate_vidage(&img, &found).unwrap_or_else(|e| panic!("{path}: {e}"));
            eprintln!("{path}: {found:x?} {lancement:x?} {vidange:x?}");
            let (sites, l, v) = sites;
            assert_eq!(&found, sites, "{path}");
            assert_eq!(&lancement, l, "{path}");
            assert_eq!(&vidange, v, "{path}");
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
