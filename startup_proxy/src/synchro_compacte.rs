//! Contrôle de synchro compact (`controle_compact=on`) et réparations compressées
//! (`reparations_compressees=on`), on par défaut. Jeu 1.0.12.58, 1.0.12.74 et 1.0.12.54
//! (Epic Games), exes DX11 et DX12, sites trouvés par motifs. Les règles indépendantes de l'exe (SHA-256, trames, esquisse, reconstruction) sont
//! dans `synchro_compacte_regle.rs`.
//!
//! **Le contrôle d'origine.** À la fin d'un tour, chaque client envoie à l'hôte `NetGameSyncCheck` :
//! une ligne par AutoArchive (clé, hachage, indices des variables modifiées), 230 Ko par client en
//! fin de partie à 6 joueurs, plus d'un Mo reçu par l'hôte à chaque tour. L'hôte compare
//! (`1407f53d0` en DX11) et répond à chacun par un `NetSyncSnapshot`, vide quand tout concorde.
//!
//! **Contrôle compact (client → hôte).** À l'écriture du message, le client remplace la table par
//! une empreinte : un identifiant, le nombre de lignes, le SHA-256 de ses paires (clé, hachage)
//! triées, et en entier ses lignes de hachage 0 (l'hôte les répare toujours, avec leurs variables).
//! Il garde ses quatre dernières tables. Chez l'hôte, la lecture range l'empreinte et met dans la
//! table du message une seule ligne témoin ; le message suit le chemin d'origine jusqu'à la file du
//! gestionnaire. Au moment où le gestionnaire d'origine comparerait (même état du jeu, même test :
//! l'hôte a lui-même répondu à la ronde de synchro), ce module calcule les paires de l'hôte :
//! - même empreinte : la table du client est celle de l'hôte, plus les variables des lignes de
//!   hachage 0. Elle est reconstruite dans le message en file et passée au gestionnaire d'origine,
//!   qui répond comme toujours ;
//! - empreinte différente : l'hôte demande au client une esquisse de ses paires (4, 8 puis 16
//!   blocs de 1152 octets), en retranche la sienne, en tire les clés qui diffèrent, demande ces
//!   lignes, reconstruit la table, vérifie son empreinte et la passe au gestionnaire. Le message
//!   attend dans la file (le parcours de la file passe un contrôle non traité et revient au suivant).
//!   Le jeu ne reparcourt pas sa file pendant cet échange : quand la table est prête, ou l'échange
//!   abandonné, ce module relance lui-même le parcours, depuis le traitement de la réponse.
//! - tout échec (esquisse qui ne se décode pas en 16 blocs, empreinte fausse, trame illisible,
//!   identifiant inconnu, table reconstruite refusée par la lecture du jeu, 10 s sans réponse) : le
//!   message témoin est retiré de la file et l'hôte demande la table entière, que le client renvoie
//!   au format d'origine ; elle entre dans la file comme un contrôle du jeu. Pour un contrôle qu'il ne
//!   garde plus, ou une demande sans identifiant (trame illisible, empreinte inconnue de l'hôte), le
//!   client renvoie sa dernière table : celle d'un contrôle plus récent, que l'hôte peut alors comparer
//!   deux fois. C'est rare ; si cet état diffère, `reparation_synchro` peut y voir deux écarts de
//!   suite et envoyer sans besoin l'archive entière (`fulldelta`). `resynchro_volume` ne le compte
//!   qu'une fois (voir [`Comparees`]).
//!
//! **Jamais d'attente sans fin.** Un client à qui l'hôte demande l'esquisse ou les lignes d'un
//! contrôle qu'il ne garde plus le dit (`NonGarde`) : l'hôte abandonne l'échange. Une réponse qui
//! n'arrive pas du tout (envoi perdu, client parti) n'a, elle, rien pour relancer le parcours : pendant
//! un échange, l'hôte arme donc un minuteur Windows (`SetTimer`, chaque seconde) sur le thread qui
//! traite les contrôles, le seul où le minuteur se déclenche. Passé 10 s sans réponse, il relance le
//! parcours : le contrôle sort de la file et l'hôte demande la table entière. Il n'est comparé que si
//! elle arrive ; un client qui ne garde plus aucune table (rechargé entre-temps) répond « not kept »,
//! et ce contrôle est abandonné. Le minuteur s'arrête quand plus aucun échange n'attend. Une réponse
//! arrivée plus tard est ignorée : l'échange n'existe plus.
//!
//! Les demandes et réponses sont aussi des `NetGameSyncCheck`, reconnues à leur premier mot (à la
//! place du nombre de lignes) et traitées avant la file ; elles n'y entrent jamais.
//!
//! **Réparations compressées (hôte → client).** À l'écriture d'un `NetSyncSnapshot`, les cinq parties
//! (deltas, suppressions, créations, piles d'appels, priorités) sont compressées (deflate, avec leur
//! taille et leur SHA-256), l'en-tête et les deux octets de fin restent ceux du jeu. Le client vérifie
//! tailles et empreinte avant que rien n'atteigne le gestionnaire : un message qui échoue n'est pas
//! appliqué et le client demande l'instantané complet, comme le jeu quand une réparation ne passe
//! pas.
//!
//! **Avec qui.** Dans le salon, chaque machine dont les détours sont en place annonce le protocole de
//! ces trames (`BGD_SYNCHRO_COMPACTE` = « <protocole>#<son jeton du salon> », salon.lua,
//! `Civ6Proxy_SynchroCompacteProtocole`), à part de sa version : une machine sans ces détours (autre
//! exe, build sans ce module, Mac) garde la même version, et les correctifs POL avec les autres.
//! `partie.lua` passe (`Civ6Proxy_SynchroCompacte`) les joueurs connectés qui annoncent la version de
//! BGE de cette machine sous leur propre identité et le même protocole qu'elle avec leur jeton, en
//! partie réseau, POL actifs. Un client n'envoie d'empreinte qu'à un hôte de cette liste ; l'hôte ne
//! compresse que pour un client de cette liste. La lecture reconnaît toujours les deux formes.
//!
//! Réglages (`rollover_proxy.cfg`, relus à chaque partie) : `controle_compact=on|off` (ce que cette
//! machine, cliente, envoie), `reparations_compressees=on|off` (ce que cette machine, hôte, envoie).
//! `actif=off` ne pose rien.

#[path = "synchro_compacte_regle.rs"]
mod regle;

use crate::pe::{find_pattern, pattern, Image};
use crate::{log, patch, win};
use regle::{Cellule, Ligne, Trame};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------------
// Signatures (octets `??` : déplacements rel32 et offsets libres d'une compilation à l'autre).

/// Écriture de `NetGameSyncCheck` : en-tête, octet testSync, puis `jmp` à l'écriture de la table.
const SIG_ECRITURE: &str = "48 89 5C 24 08 57 48 83 EC 20 48 8B FA 48 8B D9 E8 ?? ?? ?? ?? 48 8B 07 48 8D 53 38 \
                            41 B8 01 00 00 00 48 8B CF FF 50 28 48 8D 53 40 48 8B CF 48 8B 5C 24 30 48 83 C4 20 5F E9";
/// Lecture de `NetGameSyncCheck` : en-tête, octet testSync, puis `jmp` à la lecture de la table.
const SIG_LECTURE: &str = "48 89 5C 24 08 57 48 83 EC 50 48 8B FA 48 8B D9 E8 ?? ?? ?? ?? 33 C0 48 C7 44 24 20 FF FF FF FF \
                           48 89 44 24 38 4C 8D 43 38 48 89 44 24 40 48 8D 54 24 20 48 8B 07 41 B9 01 00 00 00 48 8B CF \
                           48 C7 44 24 28 01 00 00 00 48 C7 44 24 30 10 00 00 00 FF 50 30 48 8B 07 48 8B CF FF 50 40 \
                           48 8D 53 40 48 8B CF 48 8B 5C 24 60 48 83 C4 50 5F E9";
/// Écriture de `NetSyncSnapshot` : en-tête, cinq parties, puis l'octet unitTest.
const SIG_INST_ECRITURE: &str = "48 89 5C 24 08 57 48 83 EC 20 48 8B FA 48 8B D9 E8 ?? ?? ?? ?? 48 8D 53 38 48 8B CF \
                                 E8 ?? ?? ?? ?? 48 8D 53 60 48 8B CF E8 ?? ?? ?? ?? 48 8D 93 88 00 00 00 48 8B CF \
                                 E8 ?? ?? ?? ?? 48 8D 93 D8 00 00 00 48 8B CF E8 ?? ?? ?? ?? 48 8D 93 00 01 00 00 \
                                 48 8B CF E8 ?? ?? ?? ?? 48 8B 07 48 8D 93 28 01 00 00 41 B8 01 00 00 00 48 8B CF FF 50 28";
/// Lecture de `NetSyncSnapshot`, même suite.
const SIG_INST_LECTURE: &str = "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 50 48 8B FA 48 8B D9 E8 ?? ?? ?? ?? \
                                48 8D 53 38 48 8B CF E8 ?? ?? ?? ?? 48 8D 53 60 48 8B CF E8 ?? ?? ?? ?? \
                                48 8D 93 88 00 00 00 48 8B CF E8 ?? ?? ?? ?? 48 8D 93 D8 00 00 00 48 8B CF \
                                E8 ?? ?? ?? ?? 48 8D 93 00 01 00 00 48 8B CF E8 ?? ?? ?? ?? 48 8B 07 4C 8D 83 28 01 00 00";
/// Traitement de `NetSyncSnapshot` : copie, puis `mov rcx,[gestionnaire]` et son entrée +0x28.
const SIG_INST_TRAITEMENT: &str = "48 81 EC 58 01 00 00 48 8B D1 48 8D 4C 24 20 E8 ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? \
                                   48 8D 54 24 20 48 8B 01 FF 50 28";
const INST_GESTIONNAIRE: usize = 20;
/// Constructeur de `NetGameSyncCheck(msg, testSync)` : type 0x4ea, puis `lea rax,[vtable]`.
const SIG_CONSTRUCTEUR: &str = "48 89 5C 24 08 57 48 83 EC 20 0F B6 DA 45 33 C0 BA EA 04 00 00 48 8B F9 E8 ?? ?? ?? ?? \
                                88 5F 38 48 8D 05";
const CONSTRUCTEUR_VTABLE: usize = 32;
/// Demande d'un instantané complet par le gestionnaire (`FGameSyncManager`, la resynchro du jeu) :
/// `mov rcx,[réseau] ; call session(réseau, id)`, puis la marque « resynchro demandée ».
const SIG_COMPLET: &str = "48 89 5C 24 08 57 48 83 EC 60 8B 51 08 48 8B D9 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? C6 43 38 01";
const COMPLET_RESEAU: usize = 16;
const COMPLET_SESSION: usize = 23;
/// Parcours de la file -> gestionnaire de l'hôte (le même motif que `reparation_synchro`).
const SIG_APPEL: &str = "48 8B D7 48 8B CE E8 ?? ?? ?? ?? 84 C0 0F 84 ?? ?? ?? ?? 48 8B 56 40";
const APPEL: usize = 6;
/// Parcours de la file (gestionnaire de synchro en `rcx`) : session, puis la file à +0x40 de 0x68
/// octets par message ; l'appel du gestionnaire de l'hôte est à +0x56.
const SIG_PARCOURS: &str = "40 56 48 83 EC 20 8B 51 08 48 8B F1 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 85 C0                             0F 84 ?? ?? ?? ?? 8B 46 50 48 6B D0 68";
const PARCOURS_APPEL: u32 = 0x56;
/// Gestionnaire de l'hôte, tête : session locale, son joueur réseau, puis le test
/// `testSync || joueur[0x1f]` (« l'hôte a répondu à la ronde de synchro »).
const MARQUE_GESTIONNAIRE: &str = "FF 93 48 01 00 00 8B D0 49 8B CE FF 93 58 01 00 00 0F B6 57 38 84 D2 75 ?? 48 85 C0 74 ?? 38 50 1F 74";
/// Appel du hachage d'archive dans le gestionnaire (celui que `cache_synchro` redirige).
const SIG_HACHAGE: &str = "48 8B 4B 08 E8 ?? ?? ?? ?? 8B F0 41 39 46 08 75 ?? 85 C0 0F 85";
const HACHAGE: usize = 4;
const MARQUE_HACHAGE: [u8; 3] = [0xff, 0x50, 0x38];

const TEXTE_CONTROLE: &[u8] = b"NetGameSyncCheck : testSync=%i, numAutoArchives=%i";
const TEXTE_INSTANTANE: &[u8] =
    b"NetSyncSnapshot : numDeltaArchives=%i, numCallstacks=%i, numDeleteArchives=%i, numCreateArchives=%i, numPriorities=%i, unitTest=%i, testSync=%i";
const TEXTE_GESTIONNAIRE: &[u8] = b"Remote client tried to process a NetGameSyncCheck message. @assign bolson\r\n";

// ---------------------------------------------------------------------------------------------
// Structures (les mêmes dans les deux exes, vérifiées par les motifs).

/// Entrées des tables virtuelles des messages : destructeur, texte, écriture, lecture, traitement.
const V_DETRUIRE: usize = 0;
const V_ECRIRE: usize = 2;
const V_LIRE: usize = 3;
const V_TRAITER: usize = 4;
/// `NetGameSyncCheck` (0x68 octets) : joueur émetteur, testSync, table (seaux, nombre de seaux,
/// nombre de lignes).
const TAILLE_CONTROLE: usize = 0x68;
const C_JOUEUR: usize = 0x24;
const C_TEST: usize = 0x38;
const C_TABLE: usize = 0x40;
const C_SEAUX: usize = 0x48;
const C_NB_SEAUX: usize = 0x50;
const C_LIGNES: usize = 0x54;
/// Nœud de la table : clé, hachage, variables, suivant.
const N_HACHAGE: usize = 0x08;
const N_SUIVANT: usize = 0x28;
/// `NetSyncSnapshot` : les cinq parties, puis unitTest et testSync.
const PARTIES: [usize; 5] = [0x38, 0x60, 0x88, 0xd8, 0x100];
const I_FIN: usize = 0x128;
/// `FGameSyncManager` : identifiant de session, archives inscrites (nœuds {clé, archive, suivant}).
const G_SESSION: usize = 0x08;
const G_SEAUX: usize = 0x18;
const G_NB_SEAUX: usize = 0x20;
/// Session : envoi à un joueur, joueur local, hôte, joueur réseau, « je suis l'hôte ».
const S_ENVOYER: usize = 0xa8;
const S_LOCAL: usize = 0x148;
const S_HOTE: usize = 0x150;
const S_JOUEUR: usize = 0x158;
const S_EST_HOTE: usize = 0x1c0;
/// Joueur réseau : a répondu à la ronde de synchro (`PLAYER_ANSWERED` de `reload_all`).
const J_A_REPONDU: usize = 0x1f;
/// Flux du jeu : écrire(flux, octets, n), lire(flux, desc, dest, n), garde(flux).
const F_ECRIRE: usize = 0x28;
const F_LIRE: usize = 0x30;
const F_GARDE: usize = 0x40;

/// Clé de la ligne témoin (son hachage : l'identifiant local de l'empreinte).
const TEMOIN: u64 = 0xb6e5_c701_7e40_1a5e;
/// Sans réponse du client pendant ce temps, l'hôte demande la table entière. Les réponses mesurées
/// arrivent dans la seconde ; une réponse plus tardive coûte seulement une table entière.
const DELAI: Duration = Duration::from_secs(10);
const ENVOIS_GARDES: usize = 4;

// ---------------------------------------------------------------------------------------------
// Adresses et état

/// Ce que la recherche a trouvé, en adresses relatives.
#[derive(Debug, PartialEq)]
pub struct Sites {
    pub vtable_controle: u32,
    pub constructeur: u32,
    pub saut_ecriture: u32,
    pub ecrire_table: u32,
    pub saut_lecture: u32,
    pub lire_table: u32,
    pub vtable_instantane: u32,
    pub ecrire_entete: u32,
    pub ecrire_parties: [u32; 5],
    pub lire_entete: u32,
    pub lire_parties: [u32; 5],
    pub appel: u32,
    pub parcours: u32,
    pub gestionnaire: u32,
    pub appel_hachage: u32,
    pub hachage: u32,
    /// Variables globales : le gestionnaire de synchro, le gestionnaire réseau.
    pub global_synchro: u32,
    pub global_reseau: u32,
    pub session: u32,
    pub demande_complete: u32,
}

/// Adresses absolues, posées par `install`.
struct Adresses {
    ecrire_table: usize,
    lire_table: usize,
    constructeur: usize,
    vtable_controle: usize,
    suite_traitement: usize,
    suite_gestionnaire: usize,
    hachage: usize,
    global_synchro: usize,
    global_reseau: usize,
    session: usize,
    demande_complete: usize,
    parcours: usize,
    ecrire_entete: usize,
    ecrire_parties: [usize; 5],
    lire_entete: usize,
    lire_parties: [usize; 5],
    inst_ecrire: usize,
    inst_traiter: usize,
}

static ADR: Mutex<Option<&'static Adresses>> = Mutex::new(None);
static POSES: AtomicBool = AtomicBool::new(false);
static COMPACT: AtomicBool = AtomicBool::new(true);
static COMPRESSE: AtomicBool = AtomicBool::new(true);
/// Joueurs équipés (`partie.lua`).
static EQUIPES: AtomicU64 = AtomicU64::new(0);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 2000;

fn adr() -> Option<&'static Adresses> {
    *ADR.lock().unwrap_or_else(|e| e.into_inner())
}

/// Les lignes répétées de chaque partie : les 30 premières, puis une sur 25 (compteurs remis à zéro
/// par `new_game`).
fn souvent(compteur: &AtomicU32) -> bool {
    let n = compteur.fetch_add(1, Ordering::Relaxed);
    n < 30 || n % 25 == 0
}

static N_ENVOIS: AtomicU32 = AtomicU32::new(0);
static N_EGALES: AtomicU32 = AtomicU32::new(0);
static N_COMPRESSEES: AtomicU32 = AtomicU32::new(0);

fn journal(msg: &str) {
    let n = LOGS.fetch_add(1, Ordering::Relaxed);
    if n < MAX_LOGS {
        log(msg);
    } else if n == MAX_LOGS {
        log("compact sync: log limit reached");
    }
}

thread_local! {
    /// Joueur auquel le gestionnaire de l'hôte répond (pendant l'appel d'origine), ou -1.
    static CIBLE: Cell<i32> = const { Cell::new(-1) };
    /// Profondeur des parcours de la file en cours sur ce thread (le minuteur n'en lance pas dedans).
    static PARCOURS: Cell<u32> = const { Cell::new(0) };
    /// Pendant l'appel d'origine : la table comparée est celle que l'hôte a comparée en dernier pour ce
    /// joueur (voir [`table_deja_comparee`]).
    static REPETEE: Cell<bool> = const { Cell::new(false) };
}

/// Une table de contrôle envoyée en empreinte (client).
struct Envoi {
    id: u64,
    test: u8,
    lignes: Vec<Ligne>,
    /// La table au format du jeu, telle qu'il l'a écrite.
    brut: Vec<u8>,
}

enum Etape {
    /// Pas encore comparée.
    Nouvelle,
    /// Esquisse demandée : cellules reçues du client, blocs demandés.
    Esquisse { hote: Vec<(u64, u32)>, recues: Vec<Cellule>, fin: u32 },
    /// Lignes demandées.
    Lignes { hote: Vec<(u64, u32)>, hote_seuls: Vec<(u64, u32)> },
    /// Table reconstruite, à passer au gestionnaire.
    Prete(Vec<Ligne>),
    /// Abandonnée : table entière demandée.
    Echec,
}

/// Une empreinte reçue (hôte), sous son identifiant local (le hachage de la ligne témoin).
struct Recue {
    joueur: i32,
    id: u64,
    lignes: u32,
    empreinte: [u8; 32],
    nulles: Vec<Ligne>,
    etape: Etape,
    depuis: Instant,
}

enum Entrant {
    Trame(Trame),
    Illisible,
}

#[derive(Default)]
struct Etat {
    envois: Vec<Envoi>,
    recues: HashMap<u32, Recue>,
    prochaine: u32,
    /// Trames lues, par message, en attendant son traitement.
    entrants: HashMap<usize, Entrant>,
    /// Octets à écrire à la place de la table d'un message que ce module envoie.
    sortants: HashMap<usize, Vec<u8>>,
    /// Instantanés lus dont la réparation compressée a échoué.
    rejetes: HashSet<usize>,
    /// Paires de l'hôte, pour une génération de `cache_synchro`.
    paires: Option<(crate::cache_synchro::Generation, std::sync::Arc<Vec<(u64, u32)>>)>,
    /// Empreinte de la dernière table comparée, par joueur (hôte).
    comparees: Comparees,
}

/// Empreinte de la dernière table que le gestionnaire de l'hôte a traitée, par joueur. Un repli de ce
/// module (le client renvoie sa dernière table pour un contrôle qu'il ne garde plus, ou pour une
/// demande sans identifiant) peut faire comparer deux fois le même état : la seconde fois, une
/// réparation au-dessus des seuils de `resynchro_volume` compterait comme un second dépassement de
/// suite, et tout le monde rechargerait sans attendre le contrôle suivant. Une table du même état est
/// reconnue à son empreinte, celle que le client calcule pour l'envoyer.
#[derive(Default)]
struct Comparees(HashMap<i32, [u8; 32]>);

impl Comparees {
    /// La table d'empreinte `e` est celle que l'hôte a comparée en dernier pour `joueur`.
    fn deja(&self, joueur: i32, e: &[u8; 32]) -> bool {
        self.0.get(&joueur) == Some(e)
    }

    /// Le gestionnaire a traité une table de `joueur` (un contrôle laissé en file ne compte pas).
    fn noter(&mut self, joueur: i32, e: [u8; 32]) {
        self.0.insert(joueur, e);
    }
}

/// Pour `sync_notes`, pendant la comparaison d'un contrôle par l'hôte : la table est la même que la
/// dernière comparée pour ce joueur, et `resynchro_volume` ne doit pas la compter une seconde fois.
pub fn table_deja_comparee() -> bool {
    REPETEE.with(|r| r.get())
}

static ETAT: Mutex<Option<Etat>> = Mutex::new(None);

fn etat<R>(f: impl FnOnce(&mut Etat) -> R) -> R {
    let mut g = ETAT.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Etat::default))
}

// ---------------------------------------------------------------------------------------------
// Mémoire et appels du jeu

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

unsafe fn methode<F: Copy>(objet: usize, entree: usize) -> F {
    std::mem::transmute_copy(&rd::<usize>(rd::<usize>(objet) + entree))
}

type Fn1 = unsafe extern "system-unwind" fn(usize);
type Fn2 = unsafe extern "system-unwind" fn(usize, usize);
type Gestionnaire = unsafe extern "system-unwind" fn(usize, usize) -> u8;
type Hachage = unsafe extern "system-unwind" fn(usize) -> u32;
type Constructeur = unsafe extern "system-unwind" fn(usize, u8) -> usize;
type Destructeur = unsafe extern "system-unwind" fn(usize, u32) -> usize;
type SessionDe = unsafe extern "system-unwind" fn(usize, u32) -> usize;
type Envoyer = unsafe extern "system-unwind" fn(usize, usize, i32, u32) -> usize;
type Ecrire = unsafe extern "system-unwind" fn(usize, *const u8, usize) -> usize;
type Lire = unsafe extern "system-unwind" fn(usize, *mut u64, *mut u8, usize) -> usize;

/// La session du gestionnaire de synchro, comme le jeu la retrouve (`mov edx,[mgr+8]`).
unsafe fn session(a: &Adresses) -> Option<usize> {
    let (synchro, reseau) = (rd::<usize>(a.global_synchro), rd::<usize>(a.global_reseau));
    if synchro == 0 || reseau == 0 {
        return None;
    }
    let f: SessionDe = std::mem::transmute(a.session);
    let s = f(reseau, rd::<u32>(synchro + G_SESSION));
    (s != 0).then_some(s)
}

unsafe fn est_hote(session: usize) -> bool {
    methode::<unsafe extern "system-unwind" fn(usize) -> u8>(session, S_EST_HOTE)(session) != 0
}

unsafe fn joueur_hote(session: usize) -> i32 {
    methode::<unsafe extern "system-unwind" fn(usize) -> i32>(session, S_HOTE)(session)
}

fn equipe(joueur: i32) -> bool {
    (0..64).contains(&joueur)
        && EQUIPES.load(Ordering::Relaxed) & (1 << joueur) != 0
        && crate::salon::pol_actifs()
        && crate::salon::partie_reseau()
}

/// Écriture et lecture directes sur un flux du jeu.
unsafe fn ecrire(flux: usize, octets: &[u8]) {
    if !octets.is_empty() {
        methode::<Ecrire>(flux, F_ECRIRE)(flux, octets.as_ptr(), octets.len());
    }
}

/// Comme le jeu : descripteur {-1, n, 0x10, 0, 0}, puis la garde. Une lecture qui échoue laisse la
/// destination telle quelle.
unsafe fn lire(flux: usize, dest: *mut u8, n: usize) {
    let mut desc: [u64; 5] = [u64::MAX, n as u64, 0x10, 0, 0];
    methode::<Lire>(flux, F_LIRE)(flux, desc.as_mut_ptr(), dest, n);
    methode::<Fn1>(flux, F_GARDE)(flux);
}

// ---------------------------------------------------------------------------------------------
// Flux de ce module, passés aux fonctions du jeu : un écrivain en mémoire, un lecteur en mémoire,
// et un lecteur qui rend d'abord des octets déjà lus puis lit le flux du jeu. Le jeu n'y appelle que
// écrire, lire et la garde ; toute autre entrée marque le flux en échec et rend 0.

#[repr(C)]
struct TableFlux {
    avant: [Fn1Usize; 5],
    ecrire: Ecrire,
    lire: Lire,
    entre: Fn1Usize,
    garde: Fn1Usize,
    apres: [Fn1Usize; 23],
}

type Fn1Usize = unsafe extern "system-unwind" fn(usize) -> usize;

enum Genre {
    Ecrivain(Vec<u8>),
    Lecteur { octets: *const u8, longueur: usize, position: usize },
    Repris { octets: [u8; 4], position: usize, flux: usize },
}

#[repr(C)]
struct Flux {
    vtable: &'static TableFlux,
    echec: bool,
    genre: Genre,
}

static TABLE_FLUX: TableFlux = TableFlux {
    avant: [inconnue as Fn1Usize; 5],
    ecrire: flux_ecrire,
    lire: flux_lire,
    entre: inconnue,
    garde: flux_garde,
    apres: [inconnue as Fn1Usize; 23],
};

impl Flux {
    fn ecrivain() -> Flux {
        Flux { vtable: &TABLE_FLUX, echec: false, genre: Genre::Ecrivain(Vec::new()) }
    }
    fn lecteur(octets: &[u8]) -> Flux {
        Flux { vtable: &TABLE_FLUX, echec: false, genre: Genre::Lecteur { octets: octets.as_ptr(), longueur: octets.len(), position: 0 } }
    }
    fn repris(octets: [u8; 4], flux: usize) -> Flux {
        Flux { vtable: &TABLE_FLUX, echec: false, genre: Genre::Repris { octets, position: 0, flux } }
    }
    fn adresse(&mut self) -> usize {
        self as *mut Flux as usize
    }
    /// Lecteur en mémoire lu en entier, sans échec.
    fn lu_en_entier(&self) -> bool {
        matches!(self.genre, Genre::Lecteur { longueur, position, .. } if !self.echec && position == longueur)
    }
}

unsafe extern "system-unwind" fn inconnue(flux: usize) -> usize {
    (*(flux as *mut Flux)).echec = true;
    0
}

unsafe extern "system-unwind" fn flux_ecrire(flux: usize, octets: *const u8, n: usize) -> usize {
    let f = &mut *(flux as *mut Flux);
    match &mut f.genre {
        Genre::Ecrivain(_) if n == 0 => 0,
        Genre::Ecrivain(v) if !octets.is_null() => {
            v.extend_from_slice(std::slice::from_raw_parts(octets, n));
            n
        }
        _ => {
            f.echec = true;
            0
        }
    }
}

unsafe extern "system-unwind" fn flux_lire(flux: usize, desc: *mut u64, dest: *mut u8, n: usize) -> usize {
    let f = &mut *(flux as *mut Flux);
    if dest.is_null() && n > 0 {
        f.echec = true;
        return 0;
    }
    match &mut f.genre {
        Genre::Lecteur { octets, longueur, position } => {
            if *longueur - *position < n {
                f.echec = true;
                return 0;
            }
            std::ptr::copy_nonoverlapping(octets.add(*position), dest, n);
            *position += n;
            n
        }
        Genre::Repris { octets, position, flux } => {
            let k = (octets.len() - *position).min(n);
            std::ptr::copy_nonoverlapping(octets.as_ptr().add(*position), dest, k);
            *position += k;
            if n > k {
                // Le reste au flux du jeu, avec un descripteur à sa taille.
                let mut d: [u64; 5] = if desc.is_null() { [u64::MAX, 0, 0x10, 0, 0] } else { std::ptr::read_unaligned(desc as *const [u64; 5]) };
                d[1] = (n - k) as u64;
                methode::<Lire>(*flux, F_LIRE)(*flux, d.as_mut_ptr(), dest.add(k), n - k);
            }
            n
        }
        Genre::Ecrivain(_) => {
            f.echec = true;
            0
        }
    }
}

unsafe extern "system-unwind" fn flux_garde(flux: usize) -> usize {
    let f = &*(flux as *const Flux);
    if let Genre::Repris { flux, .. } = f.genre {
        methode::<Fn1>(flux, F_GARDE)(flux);
    }
    0
}

// ---------------------------------------------------------------------------------------------
// Tables de contrôle en mémoire

/// Nœud de `cle` dans la table d'un `NetGameSyncCheck`, ou 0.
unsafe fn noeud(msg: usize, cle: u64) -> usize {
    let (seaux, n) = (rd::<usize>(msg + C_SEAUX), rd::<u32>(msg + C_NB_SEAUX) as u64);
    if seaux == 0 || n == 0 {
        return 0;
    }
    let mut p = rd::<usize>(seaux + 8 * ((cle & 0xffff_ffff) % n) as usize);
    while p != 0 {
        if rd::<u64>(p) == cle {
            return p;
        }
        p = rd::<usize>(p + N_SUIVANT);
    }
    0
}

/// Identifiant local de l'empreinte d'un message dont la table n'a que la ligne témoin.
unsafe fn temoin(msg: usize) -> Option<u32> {
    if rd::<u32>(msg + C_LIGNES) != 1 {
        return None;
    }
    let p = noeud(msg, TEMOIN);
    (p != 0).then(|| rd::<u32>(p + N_HACHAGE))
}

/// Remplit la table d'un message avec ces lignes, par la lecture du jeu.
unsafe fn remplir(a: &Adresses, table: usize, lignes: &[Ligne]) -> bool {
    let octets = regle::ecrire_table(lignes);
    let mut f = Flux::lecteur(&octets);
    let lire_table: Fn2 = std::mem::transmute(a.lire_table);
    lire_table(f.adresse(), table);
    f.lu_en_entier()
}

/// Empreinte de la table entière d'un message (format du jeu), calculée comme le client la calcule
/// pour l'envoyer.
unsafe fn empreinte_table(a: &Adresses, msg: usize) -> Option<[u8; 32]> {
    let ecrire_table: Fn2 = std::mem::transmute(a.ecrire_table);
    let mut capture = Flux::ecrivain();
    ecrire_table(capture.adresse(), msg + C_TABLE);
    if capture.echec {
        return None;
    }
    let Genre::Ecrivain(brut) = std::mem::replace(&mut capture.genre, Genre::Ecrivain(Vec::new())) else { return None };
    let lignes = regle::lire_table(&brut)?;
    Some(regle::empreinte(&regle::paires(&lignes)))
}

/// Paires (clé, hachage) des archives inscrites chez l'hôte, triées par clé. Gardées tant que la
/// génération de `cache_synchro` ne change pas.
unsafe fn paires_hote(a: &Adresses, mgr: usize) -> Option<std::sync::Arc<Vec<(u64, u32)>>> {
    let avant = crate::cache_synchro::generation_suivie();
    if let Some(g) = avant {
        if let Some(p) = etat(|e| e.paires.as_ref().filter(|(h, _)| *h == g).map(|(_, p)| p.clone())) {
            return Some(p);
        }
    }
    let (seaux, n) = (rd::<usize>(mgr + G_SEAUX), rd::<u32>(mgr + G_NB_SEAUX) as usize);
    if seaux == 0 || n == 0 || n > 1 << 24 {
        return None;
    }
    let hachage: Hachage = std::mem::transmute(a.hachage);
    let mut paires = Vec::new();
    for i in 0..n {
        let mut p = rd::<usize>(seaux + 8 * i);
        while p != 0 {
            let archive = rd::<usize>(p + 8);
            if archive != 0 {
                paires.push((rd::<u64>(p), hachage(archive)));
            }
            p = rd::<usize>(p + 0x10);
            if paires.len() > regle::MAX_LIGNES {
                return None;
            }
        }
    }
    paires.sort_unstable();
    paires.dedup_by_key(|p| p.0);
    let paires = std::sync::Arc::new(paires);
    if let (Some(g), true) = (avant, crate::cache_synchro::generation_suivie() == avant) {
        etat(|e| e.paires = Some((g, paires.clone())));
    }
    Some(paires)
}

// ---------------------------------------------------------------------------------------------
// Envoi d'une trame

/// Construit un `NetGameSyncCheck`, l'envoie à `joueur` avec ces octets à la place de sa table, et
/// le détruit. Le jeu sérialise pendant l'envoi.
unsafe fn envoyer(a: &Adresses, session: usize, joueur: i32, test: u8, octets: Vec<u8>, quoi: &str) {
    let disposition = std::alloc::Layout::from_size_align(TAILLE_CONTROLE, 16).unwrap();
    let msg = std::alloc::alloc_zeroed(disposition) as usize;
    if msg == 0 {
        return;
    }
    let construire: Constructeur = std::mem::transmute(a.constructeur);
    construire(msg, test);
    etat(|e| e.sortants.insert(msg, octets));
    methode::<Envoyer>(session, S_ENVOYER)(session, msg, joueur, 1);
    if etat(|e| e.sortants.remove(&msg)).is_some() {
        journal(&format!("compact sync: {quoi} to player {joueur} was not written during the send"));
    }
    let detruire: Destructeur = std::mem::transmute(rd::<usize>(a.vtable_controle + 8 * V_DETRUIRE));
    detruire(msg, 0);
    std::alloc::dealloc(msg as *mut u8, disposition);
}

unsafe fn envoyer_trame(a: &Adresses, session: usize, joueur: i32, t: &Trame) {
    envoyer(a, session, joueur, 0, t.octets(), t.nom());
}

// ---------------------------------------------------------------------------------------------
// Détours du contrôle

/// Fin de l'écriture de `NetGameSyncCheck` (le `jmp` à l'écriture de la table) : `table` est
/// `msg + 0x40`.
unsafe extern "system-unwind" fn ecrire_controle(flux: usize, table: usize) {
    let Some(a) = adr() else { return };
    let ecrire_table: Fn2 = std::mem::transmute(a.ecrire_table);
    let msg = table - C_TABLE;
    if let Some(octets) = etat(|e| e.sortants.remove(&msg)) {
        return ecrire(flux, &octets);
    }
    // Client, réglage actif, hôte équipé.
    let hote = match session(a) {
        Some(s) if COMPACT.load(Ordering::Relaxed) && !est_hote(s) => joueur_hote(s),
        _ => -1,
    };
    if !equipe(hote) {
        return ecrire_table(flux, table);
    }
    let mut capture = Flux::ecrivain();
    ecrire_table(capture.adresse(), table);
    let Genre::Ecrivain(brut) = std::mem::replace(&mut capture.genre, Genre::Ecrivain(Vec::new())) else { return };
    if capture.echec {
        return ecrire_table(flux, table);
    }
    let Some(lignes) = regle::lire_table(&brut) else {
        journal("compact sync: own check table not understood, sent as is");
        return ecrire(flux, &brut);
    };
    let id = nouvel_id();
    let nulles: Vec<Ligne> = lignes.iter().filter(|l| l.hachage == 0).cloned().collect();
    let trame = Trame::Empreinte { id, lignes: lignes.len() as u32, empreinte: regle::empreinte(&regle::paires(&lignes)), nulles };
    let octets = trame.octets();
    if souvent(&N_ENVOIS) {
        journal(&format!("compact sync: check {id:016x} sent as a digest to host {hote}: {} rows, {} bytes instead of {}", lignes.len(), octets.len(), brut.len()));
    }
    etat(|e| {
        e.envois.push(Envoi { id, test: rd::<u8>(msg + C_TEST), lignes, brut });
        let n = e.envois.len();
        if n > ENVOIS_GARDES {
            e.envois.drain(..n - ENVOIS_GARDES);
        }
    });
    ecrire(flux, &octets)
}

fn nouvel_id() -> u64 {
    static COMPTEUR: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let n = COMPTEUR.fetch_add(1, Ordering::Relaxed);
    let mut x = t ^ n.rotate_left(48) ^ (std::process::id() as u64).rotate_left(24);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) | 1
}

/// Fin de la lecture de `NetGameSyncCheck` (le `jmp` à la lecture de la table).
unsafe extern "system-unwind" fn lire_controle(flux: usize, table: usize) {
    let Some(a) = adr() else { return };
    let lire_table: Fn2 = std::mem::transmute(a.lire_table);
    let msg = table - C_TABLE;
    etat(|e| e.entrants.remove(&msg));
    let mut tete = [0u8; 4];
    lire(flux, tete.as_mut_ptr(), 4);
    if u32::from_le_bytes(tete) != regle::MAGIC_CONTROLE {
        let mut f = Flux::repris(tete, flux);
        lire_table(f.adresse(), table);
        if f.echec {
            journal("compact sync: check table read through an unexpected stream entry");
        }
        return;
    }
    let mut n = [0u8; 4];
    lire(flux, n.as_mut_ptr(), 4);
    let n = u32::from_le_bytes(n) as usize;
    let trame = if n == 0 || n > regle::MAX_TRAME {
        None
    } else {
        let mut corps = vec![0u8; n];
        lire(flux, corps.as_mut_ptr(), n);
        Trame::lire(&corps)
    };
    match trame {
        Some(Trame::Empreinte { id, lignes, empreinte, nulles }) => {
            let local = etat(|e| {
                // Une empreinte jamais arrivée au gestionnaire (contrôle écarté avant la file).
                e.recues.retain(|_, r| r.depuis.elapsed() < Duration::from_secs(3600));
                e.prochaine = e.prochaine.wrapping_add(1).max(1);
                let local = e.prochaine;
                let r = Recue { joueur: -1, id, lignes, empreinte, nulles, etape: Etape::Nouvelle, depuis: Instant::now() };
                e.recues.insert(local, r);
                local
            });
            remplir(a, table, &[Ligne { cle: TEMOIN, hachage: local, vars: Vec::new() }]);
        }
        Some(t) => {
            etat(|e| e.entrants.insert(msg, Entrant::Trame(t)));
        }
        None => {
            etat(|e| e.entrants.insert(msg, Entrant::Illisible));
        }
    }
}

static SUITE_TRAITEMENT: AtomicUsize = AtomicUsize::new(0);
static SUITE_GESTIONNAIRE: AtomicUsize = AtomicUsize::new(0);

/// Traitement de `NetGameSyncCheck` (entrée de sa table virtuelle) : les trames de ce module y
/// sont traitées et s'arrêtent là.
unsafe extern "system-unwind" fn traiter_controle(msg: usize, session: usize) {
    let suite: Fn2 = std::mem::transmute(SUITE_TRAITEMENT.load(Ordering::Relaxed));
    let Some(a) = adr() else { return suite(msg, session) };
    let entrant = etat(|e| e.entrants.remove(&msg));
    let joueur = rd::<i32>(msg + C_JOUEUR);
    match entrant {
        None => {
            // Une empreinte n'a de sens que chez l'hôte.
            if session != 0 && !est_hote(session) {
                if let Some(local) = temoin(msg) {
                    etat(|e| e.recues.remove(&local));
                    journal(&format!("compact sync: digest from player {joueur} received while not host, dropped"));
                    return;
                }
            }
            suite(msg, session)
        }
        Some(Entrant::Illisible) => {
            journal(&format!("compact sync: unreadable frame from player {joueur}"));
            if session != 0 && est_hote(session) {
                // Peut-être la réponse attendue : les échanges en cours de ce joueur sont abandonnés.
                let abandons = etat(|e| {
                    let mut n = 0;
                    for r in e.recues.values_mut().filter(|r| r.joueur == joueur && en_attente(r)) {
                        r.etape = Etape::Echec;
                        n += 1;
                    }
                    n
                });
                envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id: 0 });
                if abandons > 0 {
                    parcourir(a);
                }
            }
        }
        Some(Entrant::Trame(t)) if session != 0 => {
            if est_hote(session) {
                trame_hote(a, session, joueur, t)
            } else {
                trame_client(a, session, joueur, t)
            }
        }
        Some(Entrant::Trame(_)) => {}
    }
}

/// Client : une demande de l'hôte.
unsafe fn trame_client(a: &Adresses, session: usize, hote: i32, t: Trame) {
    if hote != joueur_hote(session) {
        journal(&format!("compact sync: {} from player {hote}, who is not the host, ignored", t.nom()));
        return;
    }
    let id = t.id();
    let reponse = etat(|e| {
        let envoi = if id == 0 { e.envois.last() } else { e.envois.iter().find(|x| x.id == id) };
        let envoi = match (envoi, &t) {
            (None, Trame::DemandeComplete { .. }) => e.envois.last(),
            (x, _) => x,
        }?;
        Some(match &t {
            Trame::DemandeEsquisse { debut, fin, .. } => {
                let (d, f) = (*debut as usize * regle::CELLULES_PAR_BLOC, *fin as usize * regle::CELLULES_PAR_BLOC);
                let cellules = regle::esquisse(&regle::paires(&envoi.lignes), d, f);
                (0, Trame::Esquisse { id: envoi.id, debut: *debut, fin: *fin, cellules }.octets(), "sketch")
            }
            Trame::DemandeLignes { cles, .. } => {
                let lignes = cles.iter().filter_map(|k| envoi.lignes.binary_search_by_key(k, |l| l.cle).ok().map(|i| envoi.lignes[i].clone())).collect();
                (0, Trame::Lignes { id: envoi.id, lignes }.octets(), "rows")
            }
            Trame::DemandeComplete { .. } => (envoi.test, envoi.brut.clone(), "full table"),
            _ => return None,
        })
    });
    match reponse {
        Some((test, octets, quoi)) => {
            journal(&format!("compact sync: host asked for check {id:016x}: {quoi}, {} bytes", octets.len()));
            envoyer(a, session, hote, test, octets, quoi);
        }
        // Jamais muet : l'hôte attend cette réponse pour sortir le contrôle de sa file.
        None => {
            journal(&format!("compact sync: {} for check {id:016x}, which is no longer kept: host told", t.nom()));
            envoyer_trame(a, session, hote, &Trame::NonGarde { id });
        }
    }
}

/// Hôte : une réponse d'un client à une demande de ce module.
unsafe fn trame_hote(a: &Adresses, session: usize, joueur: i32, t: Trame) {
    let (id, nom) = (t.id(), t.nom());
    // (demande à envoyer, ligne de journal, échange terminé), ou None : rien en cours pour cette
    // trame. Terminé : table prête ou échange abandonné, le contrôle en file peut en sortir.
    let suite = etat(|e| {
        let r = e.recues.values_mut().find(|r| r.joueur == joueur && r.id == id)?;
        let mut note = None;
        let demande = match (std::mem::replace(&mut r.etape, Etape::Echec), t) {
            // Abandonnée, ou déjà reconstruite : une réponse en retard ne change rien.
            (Etape::Echec, _) => return Some((None, None, false)),
            (Etape::Prete(l), _) => {
                r.etape = Etape::Prete(l);
                return Some((None, None, false));
            }
            (Etape::Esquisse { hote, mut recues, fin }, Trame::Esquisse { debut, fin: f, cellules, .. })
                if debut as usize * regle::CELLULES_PAR_BLOC == recues.len() && f == fin =>
            {
                recues.extend(cellules);
                let mut d = recues.clone();
                regle::soustraire(&mut d, &regle::esquisse(&hote, 0, recues.len()));
                match regle::eplucher(d) {
                    Some((client_seuls, hote_seuls)) => {
                        let mut cles: Vec<u64> = client_seuls.iter().map(|p| p.0).collect();
                        cles.sort_unstable();
                        cles.dedup();
                        note = Some(format!(
                            "{fin} sketch block(s) decoded: {} pair(s) on the client side only, {} on the host side only",
                            client_seuls.len(),
                            hote_seuls.len()
                        ));
                        if cles.is_empty() {
                            match regle::reconstruire(&hote, &hote_seuls, &[], &r.nulles, r.lignes, &r.empreinte) {
                                Some(lignes) => {
                                    r.etape = Etape::Prete(lignes);
                                    None
                                }
                                None => Some(Trame::DemandeComplete { id }),
                            }
                        } else {
                            r.etape = Etape::Lignes { hote, hote_seuls };
                            Some(Trame::DemandeLignes { id, cles })
                        }
                    }
                    None => match regle::blocs_suivants(fin) {
                        Some(suivante) => {
                            r.etape = Etape::Esquisse { hote, recues, fin: suivante };
                            Some(Trame::DemandeEsquisse { id, debut: fin, fin: suivante })
                        }
                        None => {
                            note = Some(format!("sketch not decoded in {fin} blocks"));
                            Some(Trame::DemandeComplete { id })
                        }
                    },
                }
            }
            (Etape::Lignes { hote, hote_seuls }, Trame::Lignes { lignes, .. }) => {
                match regle::reconstruire(&hote, &hote_seuls, &lignes, &r.nulles, r.lignes, &r.empreinte) {
                    Some(table) => {
                        note = Some(format!("{} row(s) received, table rebuilt", lignes.len()));
                        r.etape = Etape::Prete(table);
                        None
                    }
                    None => {
                        note = Some("rebuilt table does not match the digest".to_string());
                        Some(Trame::DemandeComplete { id })
                    }
                }
            }
            // Ce que le client ne garde plus, il l'envoie en entier : sa dernière table.
            (_, Trame::NonGarde { .. }) => {
                note = Some("check no longer kept by the client".to_string());
                Some(Trame::DemandeComplete { id })
            }
            (_, t) => {
                note = Some(format!("unexpected {}", t.nom()));
                Some(Trame::DemandeComplete { id })
            }
        };
        r.depuis = Instant::now();
        let termine = matches!(r.etape, Etape::Prete(_) | Etape::Echec);
        Some((demande, note, termine))
    });
    let Some((demande, note, termine)) = suite else {
        journal(&format!("compact sync: {nom} from player {joueur} for an unknown check {id:016x}"));
        return;
    };
    if let Some(n) = note {
        journal(&format!("compact sync: player {joueur}, check {id:016x}: {n}"));
    }
    if let Some(d) = demande {
        if matches!(d, Trame::DemandeComplete { .. }) {
            journal(&format!("compact sync: player {joueur}, check {id:016x}: full table requested"));
        }
        envoyer_trame(a, session, joueur, &d);
    }
    if termine {
        parcourir(a);
    }
}

/// Reprend le parcours de la file du gestionnaire, comme à l'arrivée d'un contrôle : le jeu ne la
/// reparcourt pas de lui-même. Hors de tout verrou de ce module : le parcours rappelle `gestionnaire`.
unsafe fn parcourir(a: &Adresses) {
    let mgr = rd::<usize>(a.global_synchro);
    if mgr != 0 {
        let f: Fn1 = std::mem::transmute(a.parcours);
        PARCOURS.with(|p| p.set(p.get() + 1));
        f(mgr);
        PARCOURS.with(|p| p.set(p.get() - 1));
    }
}

/// Un échange qui attend une réponse du client.
fn en_attente(r: &Recue) -> bool {
    matches!(r.etape, Etape::Esquisse { .. } | Etape::Lignes { .. })
}

#[link(name = "user32")]
extern "system" {
    fn SetTimer(fenetre: usize, id: usize, ms: u32, rappel: Option<unsafe extern "system" fn(usize, u32, usize, u32)>) -> usize;
    fn KillTimer(fenetre: usize, id: usize) -> i32;
}

/// Le minuteur de l'hôte pendant un échange (identifiant rendu par `SetTimer`), ou 0.
static MINUTEUR: AtomicUsize = AtomicUsize::new(0);
const VEILLE_MS: u32 = 1000;

/// Hôte, un échange commence : arme le minuteur sur ce thread, celui qui traite les contrôles. Sans
/// fenêtre, `SetTimer` le rattache au thread appelant : son rappel ne vient que de ce thread.
unsafe fn armer_veille() {
    if MINUTEUR.load(Ordering::Relaxed) != 0 {
        return;
    }
    let id = SetTimer(0, 0, VEILLE_MS, Some(veille));
    MINUTEUR.store(id, Ordering::Relaxed);
    if id == 0 {
        journal("compact sync: timer not set, a lost answer waits for the next check");
    }
}

/// Chaque seconde tant qu'un échange attend une réponse : passé `DELAI`, relance le parcours de la
/// file, où le gestionnaire demande la table entière. S'arrête quand plus rien n'attend, ou quand
/// cette machine n'est plus l'hôte (ses échanges ne peuvent plus aboutir).
unsafe extern "system" fn veille(_fenetre: usize, _message: u32, id: usize, _temps: u32) {
    let arreter = || {
        KillTimer(0, id);
        let _ = MINUTEUR.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    };
    // Jamais au milieu d'un parcours de la file (une boucle de messages imbriquée).
    if PARCOURS.with(|p| p.get()) > 0 {
        return;
    }
    let Some(a) = adr() else { return arreter() };
    let (attente, depasse) = etat(|e| {
        let attente = e.recues.values().filter(|r| en_attente(r));
        (attente.clone().count(), attente.filter(|r| r.depuis.elapsed() > DELAI).count())
    });
    if attente == 0 {
        return arreter();
    }
    if !session(a).is_some_and(|s| est_hote(s)) {
        etat(|e| e.recues.retain(|_, r| !en_attente(r)));
        journal(&format!("compact sync: no longer host, {attente} exchange(s) dropped"));
        return arreter();
    }
    if depasse > 0 {
        parcourir(a);
    }
}

/// Appel du parcours de la file au gestionnaire de l'hôte : une empreinte y est comparée.
unsafe extern "system-unwind" fn gestionnaire(mgr: usize, msg: usize) -> u8 {
    PARCOURS.with(|p| p.set(p.get() + 1));
    let r = comparer(mgr, msg);
    PARCOURS.with(|p| p.set(p.get() - 1));
    r
}

unsafe fn comparer(mgr: usize, msg: usize) -> u8 {
    let suite: Gestionnaire = std::mem::transmute(SUITE_GESTIONNAIRE.load(Ordering::Relaxed));
    let joueur = if msg == 0 { -1 } else { rd::<i32>(msg + C_JOUEUR) };
    // `empreinte` : celle de la table passée à la comparaison, quand on la connaît.
    let appel = |mgr: usize, msg: usize, empreinte: Option<[u8; 32]>| -> u8 {
        let deja = empreinte.is_some_and(|x| etat(|e| e.comparees.deja(joueur, &x)));
        let avant = CIBLE.with(|c| c.replace(joueur));
        let avant_repetee = REPETEE.with(|c| c.replace(deja));
        let r = suite(mgr, msg);
        REPETEE.with(|c| c.set(avant_repetee));
        CIBLE.with(|c| c.set(avant));
        if let (Some(x), true) = (empreinte, r != 0) {
            etat(|e| e.comparees.noter(joueur, x));
        }
        r
    };
    let (Some(a), Some(local)) = (adr(), if msg == 0 { None } else { temoin(msg) }) else {
        // Une table entière. D'un joueur de la liste, ce peut être la réponse à une demande de table
        // de ce module : son empreinte dit si c'est l'état déjà comparé.
        let empreinte = match adr() {
            Some(a) if msg != 0 && rd::<u8>(msg + C_TEST) == 0 && equipe(joueur) => empreinte_table(a, msg),
            _ => None,
        };
        return appel(mgr, msg, empreinte);
    };
    let Some(session) = session(a) else { return 0 };
    if !est_hote(session) {
        return 0;
    }
    // Le test du jeu : un contrôle de test, ou l'hôte a lui-même répondu à la ronde de synchro ;
    // sinon le contrôle reste en file.
    let local_np = methode::<unsafe extern "system-unwind" fn(usize, i32) -> usize>(session, S_JOUEUR)(
        session,
        methode::<unsafe extern "system-unwind" fn(usize) -> i32>(session, S_LOCAL)(session),
    );
    if rd::<u8>(msg + C_TEST) == 0 && (local_np == 0 || rd::<u8>(local_np + J_A_REPONDU) == 0) {
        return 0;
    }
    enum Suite {
        Inconnue,
        Attendre,
        Retirer,
        Comparer,
        Passer(u64, [u8; 32], Vec<Ligne>),
        Delai(u64),
    }
    enum Quoi {
        Attendre,
        Comparer,
        Passer,
        Retirer,
        Delai,
    }
    let s = etat(|e| {
        // Les empreintes d'un même joueur dans l'ordre d'arrivée.
        let plus_ancienne = e.recues.iter().any(|(&k, r)| r.joueur == joueur && k < local && !matches!(r.etape, Etape::Echec));
        let Some(r) = e.recues.get_mut(&local) else { return Suite::Inconnue };
        r.joueur = joueur;
        let quoi = match r.etape {
            Etape::Nouvelle if plus_ancienne => Quoi::Attendre,
            Etape::Nouvelle => Quoi::Comparer,
            Etape::Prete(_) => Quoi::Passer,
            Etape::Echec => Quoi::Retirer,
            _ if r.depuis.elapsed() > DELAI => Quoi::Delai,
            _ => Quoi::Attendre,
        };
        match quoi {
            Quoi::Attendre => Suite::Attendre,
            Quoi::Comparer => Suite::Comparer,
            Quoi::Passer => match e.recues.remove(&local) {
                Some(Recue { id, empreinte, etape: Etape::Prete(lignes), .. }) => Suite::Passer(id, empreinte, lignes),
                _ => Suite::Retirer,
            },
            Quoi::Retirer => {
                e.recues.remove(&local);
                Suite::Retirer
            }
            Quoi::Delai => Suite::Delai(e.recues.remove(&local).map_or(0, |r| r.id)),
        }
    });
    match s {
        Suite::Inconnue => {
            journal(&format!("compact sync: player {joueur}: digest no longer known, full table requested"));
            envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id: 0 });
            1
        }
        Suite::Attendre => 0,
        Suite::Retirer => 1,
        Suite::Delai(id) => {
            journal(&format!("compact sync: player {joueur}, check {id:016x}: no answer for {} s, full table requested", DELAI.as_secs()));
            envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id });
            1
        }
        Suite::Passer(id, empreinte, lignes) => {
            if remplir(a, msg + C_TABLE, &lignes) {
                journal(&format!("compact sync: player {joueur}: rebuilt table handed to the game's comparison ({} rows)", lignes.len()));
                appel(mgr, msg, Some(empreinte))
            } else {
                // La lecture du jeu vide la table d'abord : une table partielle ferait croire à
                // l'hôte que des archives manquent chez le client. Comme pour la même empreinte.
                journal(&format!("compact sync: player {joueur}, check {id:016x}: rebuilt table not taken by the game's reader, full table requested"));
                envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id });
                1
            }
        }
        Suite::Comparer => {
            let Some(hote) = paires_hote(a, mgr) else {
                journal("compact sync: host archives not readable, full table requested");
                let id = etat(|e| e.recues.remove(&local).map(|r| r.id)).unwrap_or(0);
                envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id });
                return 1;
            };
            let egale = etat(|e| {
                let r = e.recues.get(&local)?;
                let meme = r.lignes as usize == hote.len() && regle::empreinte(&hote) == r.empreinte;
                Some((meme, r.id, r.lignes, r.empreinte))
            });
            let Some((meme, id, n, empreinte)) = egale else { return 0 };
            if meme {
                let lignes = etat(|e| e.recues.remove(&local)).and_then(|r| regle::reconstruire(&hote, &[], &[], &r.nulles, r.lignes, &r.empreinte));
                match lignes {
                    Some(l) if remplir(a, msg + C_TABLE, &l) => {
                        if souvent(&N_EGALES) {
                            journal(&format!("compact sync: player {joueur}, check {id:016x}: same digest ({n} rows), table rebuilt"));
                        }
                        appel(mgr, msg, Some(empreinte))
                    }
                    _ => {
                        journal(&format!("compact sync: player {joueur}, check {id:016x}: same digest but table not rebuilt, full table requested"));
                        envoyer_trame(a, session, joueur, &Trame::DemandeComplete { id });
                        1
                    }
                }
            } else {
                journal(&format!("compact sync: player {joueur}, check {id:016x}: digest differs ({n} rows, host {}), sketch requested", hote.len()));
                etat(|e| {
                    if let Some(r) = e.recues.get_mut(&local) {
                        r.etape = Etape::Esquisse { hote: hote.to_vec(), recues: Vec::new(), fin: regle::BLOCS_PREMIERS };
                        r.depuis = Instant::now();
                    }
                });
                envoyer_trame(a, session, joueur, &Trame::DemandeEsquisse { id, debut: 0, fin: regle::BLOCS_PREMIERS });
                armer_veille();
                0
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Détours de l'instantané

unsafe extern "system-unwind" fn ecrire_instantane(msg: usize, flux: usize) {
    let Some(a) = adr() else { return };
    let joueur = CIBLE.with(|c| c.get());
    if !COMPRESSE.load(Ordering::Relaxed) || !equipe(joueur) {
        let f: Fn2 = std::mem::transmute(a.inst_ecrire);
        return f(msg, flux);
    }
    let entete: Fn2 = std::mem::transmute(a.ecrire_entete);
    entete(msg, flux);
    let mut capture = Flux::ecrivain();
    for (k, &partie) in a.ecrire_parties.iter().enumerate() {
        let f: Fn2 = std::mem::transmute(partie);
        f(capture.adresse(), msg + PARTIES[k]);
    }
    let Genre::Ecrivain(brut) = std::mem::replace(&mut capture.genre, Genre::Ecrivain(Vec::new())) else { return };
    if capture.echec {
        for (k, &partie) in a.ecrire_parties.iter().enumerate() {
            let f: Fn2 = std::mem::transmute(partie);
            f(flux, msg + PARTIES[k]);
        }
    } else if let Some(t) = regle::compresser_instantane(&brut) {
        if souvent(&N_COMPRESSEES) {
            journal(&format!("compact sync: repair to player {joueur} compressed, {} bytes instead of {}", t.len(), brut.len()));
        }
        ecrire(flux, &t);
    } else {
        ecrire(flux, &brut);
    }
    ecrire(flux, std::slice::from_raw_parts((msg + I_FIN) as *const u8, 1));
    ecrire(flux, std::slice::from_raw_parts((msg + I_FIN + 1) as *const u8, 1));
}

unsafe extern "system-unwind" fn lire_instantane(msg: usize, flux: usize) {
    let Some(a) = adr() else { return };
    etat(|e| e.rejetes.remove(&msg));
    let entete: Fn2 = std::mem::transmute(a.lire_entete);
    entete(msg, flux);
    let mut tete = [0u8; 4];
    lire(flux, tete.as_mut_ptr(), 4);
    let lire_parties = |f: &mut Flux| {
        for (k, &partie) in a.lire_parties.iter().enumerate() {
            let p: Fn2 = std::mem::transmute(partie);
            p(f.adresse(), msg + PARTIES[k]);
        }
    };
    let bon = if u32::from_le_bytes(tete) == regle::MAGIC_INSTANTANE {
        let mut e = [0u8; regle::ENTETE_INSTANTANE];
        lire(flux, e.as_mut_ptr(), e.len());
        match regle::entete_instantane(&e) {
            None => Err("sizes out of range".to_string()),
            Some((brut, comp, sha)) => {
                let mut c = vec![0u8; comp];
                lire(flux, c.as_mut_ptr(), comp);
                match regle::decompresser_instantane(brut, &sha, &c) {
                    None => Err(format!("{comp} bytes do not inflate to {brut} bytes of the announced digest")),
                    Some(parties) => {
                        let mut f = Flux::lecteur(&parties);
                        lire_parties(&mut f);
                        if f.lu_en_entier() {
                            Ok(())
                        } else {
                            Err("parts not read exactly".to_string())
                        }
                    }
                }
            }
        }
    } else {
        let mut f = Flux::repris(tete, flux);
        lire_parties(&mut f);
        if f.echec {
            Err("parts read through an unexpected stream entry".to_string())
        } else {
            Ok(())
        }
    };
    lire(flux, (msg + I_FIN) as *mut u8, 1);
    lire(flux, (msg + I_FIN + 1) as *mut u8, 1);
    if let Err(pourquoi) = bon {
        journal(&format!("compact sync: compressed repair rejected ({pourquoi}), a full snapshot will be requested"));
        etat(|e| e.rejetes.insert(msg));
    }
}

unsafe extern "system-unwind" fn traiter_instantane(msg: usize, session: usize) {
    let Some(a) = adr() else { return };
    if etat(|e| e.rejetes.remove(&msg)) {
        let mgr = rd::<usize>(a.global_synchro);
        if mgr != 0 {
            let f: Fn1 = std::mem::transmute(a.demande_complete);
            f(mgr);
            journal("compact sync: rejected repair not applied, full snapshot requested");
        }
        return;
    }
    let f: Fn2 = std::mem::transmute(a.inst_traiter);
    f(msg, session)
}

// ---------------------------------------------------------------------------------------------
// Lua, partie, version annoncée

/// `Civ6Proxy_SynchroCompacte(ids)` (partie.lua) : "1,3,5", les joueurs équipés, ou "".
pub(crate) unsafe extern "C-unwind" fn lua_joueurs(l: *mut std::ffi::c_void) -> i32 {
    let ids = crate::salon::arg_str(l, 1).unwrap_or_default();
    let m = regle::masque_joueurs(&ids);
    if EQUIPES.swap(m, Ordering::Relaxed) != m {
        log(&format!("compact sync: equipped players [{ids}]"));
    }
    0
}

/// Nouvelle partie : rien de la précédente, réglages relus.
pub fn new_game() {
    EQUIPES.store(0, Ordering::Relaxed);
    *ETAT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    for compteur in [&LOGS, &N_ENVOIS, &N_EGALES, &N_COMPRESSEES] {
        compteur.store(0, Ordering::Relaxed);
    }
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    COMPACT.store(regle::controle_compact(&cfg), Ordering::Relaxed);
    COMPRESSE.store(regle::reparations_compressees(&cfg), Ordering::Relaxed);
}

/// `Civ6Proxy_SynchroCompacteProtocole()` (salon.lua) → le protocole de ces trames, 0 si les détours
/// ne sont pas en place.
pub(crate) unsafe extern "C-unwind" fn lua_protocole(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = crate::options::hks() else { return 0 };
    (h.push_integer)(l, regle::protocole(POSES.load(Ordering::Relaxed)) as i32);
    1
}

// ---------------------------------------------------------------------------------------------
// Recherche et installation

/// Positions des `E8 ?? ?? ?? ??` d'un motif.
fn appels(sig: &str) -> Vec<usize> {
    let p = pattern(sig);
    (0..p.len().saturating_sub(4)).filter(|&i| p[i] == Some(0xe8) && p[i + 1..i + 5].iter().all(Option::is_none)).collect()
}

fn unique(code: &[u8], base: u32, nom: &str, sig: &str) -> Result<u32, String> {
    let hits = find_pattern(code, &pattern(sig));
    let [h] = hits[..] else { return Err(format!("{nom}: {} matches instead of 1", hits.len())) };
    Ok(base + h as u32)
}

/// Cible d'un `lea`/`mov` rip-relatif dont le déplacement est à `rva + k` et l'instruction finit à
/// `rva + fin`.
fn rip(img: &Image, rva: u32, k: u32, fin: u32) -> Option<u32> {
    let d = i32::from_le_bytes(img.at(rva + k, 4)?.try_into().ok()?);
    Some((rva as i64 + fin as i64 + d as i64) as u32)
}

pub fn locate(img: &Image) -> Result<Sites, String> {
    let text = img.section(".text").ok_or(".text not found")?;
    let code = img.data(&text);
    let call = |site: u32| img.rel32_target(site).ok_or_else(|| format!("call at {site:#x} not readable"));
    // Écriture et lecture du contrôle : le `jmp` final mène aux fonctions de la table.
    let ecriture = unique(code, text.rva, "check write", SIG_ECRITURE)?;
    let saut_ecriture = ecriture + pattern(SIG_ECRITURE).len() as u32 - 1;
    let lecture = unique(code, text.rva, "check read", SIG_LECTURE)?;
    let saut_lecture = lecture + pattern(SIG_LECTURE).len() as u32 - 1;
    let (ecrire_table, lire_table) = (call(saut_ecriture)?, call(saut_lecture)?);
    // Leur table virtuelle, recoupée par le texte du message et le constructeur.
    let vtables: Vec<u32> = img.pointers_to(".rdata", ecriture).into_iter().map(|p| p - 8 * V_ECRIRE as u32).collect();
    let [vtable_controle] = vtables[..] else { return Err(format!("check vtable: {} instead of 1", vtables.len())) };
    if img.pointer_at(vtable_controle + 8 * V_LIRE as u32) != Some(lecture) {
        return Err("check vtable: read entry differs".into());
    }
    if img.pointer_at(vtable_controle + 8) != Some(img.function_of_string(TEXTE_CONTROLE)?) {
        return Err("check vtable: text entry differs".into());
    }
    let constructeur = unique(code, text.rva, "check constructor", SIG_CONSTRUCTEUR)?;
    let k = CONSTRUCTEUR_VTABLE as u32;
    if rip(img, constructeur, k + 3, k + 7) != Some(vtable_controle) {
        return Err("check constructor: other vtable".into());
    }
    // Instantané : écriture, lecture, leurs appels, leur table virtuelle, son traitement.
    let inst_ecriture = unique(code, text.rva, "snapshot write", SIG_INST_ECRITURE)?;
    let inst_lecture = unique(code, text.rva, "snapshot read", SIG_INST_LECTURE)?;
    let (ae, al) = (appels(SIG_INST_ECRITURE), appels(SIG_INST_LECTURE));
    if ae.len() != 6 || al.len() != 6 {
        return Err("snapshot signatures: 6 calls expected".into());
    }
    let cibles = |debut: u32, pos: &[usize]| -> Result<(u32, [u32; 5]), String> {
        let mut p = [0u32; 5];
        for i in 0..5 {
            p[i] = call(debut + pos[i + 1] as u32)?;
        }
        Ok((call(debut + pos[0] as u32)?, p))
    };
    let (ecrire_entete, ecrire_parties) = cibles(inst_ecriture, &ae)?;
    let (lire_entete, lire_parties) = cibles(inst_lecture, &al)?;
    let vtables: Vec<u32> = img.pointers_to(".rdata", inst_ecriture).into_iter().map(|p| p - 8 * V_ECRIRE as u32).collect();
    let [vtable_instantane] = vtables[..] else { return Err(format!("snapshot vtable: {} instead of 1", vtables.len())) };
    if img.pointer_at(vtable_instantane + 8 * V_LIRE as u32) != Some(inst_lecture) {
        return Err("snapshot vtable: read entry differs".into());
    }
    if img.pointer_at(vtable_instantane + 8) != Some(img.function_of_string(TEXTE_INSTANTANE)?) {
        return Err("snapshot vtable: text entry differs".into());
    }
    let traitement = img.pointer_at(vtable_instantane + 8 * V_TRAITER as u32).ok_or("snapshot process entry not readable")?;
    let t = img.at(traitement, 48).ok_or("snapshot process not readable")?;
    if find_pattern(t, &pattern(SIG_INST_TRAITEMENT)).first() != Some(&0) {
        return Err(format!("snapshot process {traitement:#x}: unexpected bytes"));
    }
    let k = INST_GESTIONNAIRE as u32;
    let global_synchro = rip(img, traitement, k + 3, k + 7).ok_or("sync manager global not readable")?;
    // Demande d'instantané complet : le gestionnaire réseau et la recherche de session.
    let demande_complete = unique(code, text.rva, "full snapshot request", SIG_COMPLET)?;
    let global_reseau = rip(img, demande_complete, COMPLET_RESEAU as u32 + 3, COMPLET_RESEAU as u32 + 7).ok_or("network global not readable")?;
    let session = call(demande_complete + COMPLET_SESSION as u32)?;
    // Gestionnaire de l'hôte : son appel depuis la file, sa chaîne, le test « l'hôte a répondu »,
    // l'appel du hachage d'archive.
    let appel = unique(code, text.rva, "check handler call", SIG_APPEL)? + APPEL as u32;
    let parcours = unique(code, text.rva, "check queue walk", SIG_PARCOURS)?;
    if parcours + PARCOURS_APPEL != appel {
        return Err(format!("check queue walk {parcours:#x}: handler call not at +{PARCOURS_APPEL:#x}"));
    }
    let gestionnaire = img.function_of_string(TEXTE_GESTIONNAIRE)?;
    let tete = img.at(gestionnaire, 0x400).ok_or("check handler not readable")?;
    if find_pattern(tete, &pattern(MARQUE_GESTIONNAIRE)).len() != 1 {
        return Err(format!("check handler {gestionnaire:#x}: round test not found"));
    }
    let appel_hachage = unique(code, text.rva, "archive hash call", SIG_HACHAGE)? + HACHAGE as u32;
    if !(gestionnaire..gestionnaire + 0x2000).contains(&appel_hachage) {
        return Err(format!("archive hash call {appel_hachage:#x} outside the handler {gestionnaire:#x}"));
    }
    let hachage = call(appel_hachage)?;
    Ok(Sites {
        vtable_controle,
        constructeur,
        saut_ecriture,
        ecrire_table,
        saut_lecture,
        lire_table,
        vtable_instantane,
        ecrire_entete,
        ecrire_parties,
        lire_entete,
        lire_parties,
        appel,
        parcours,
        gestionnaire,
        appel_hachage,
        hachage,
        global_synchro,
        global_reseau,
        session,
        demande_complete,
    })
}

/// Hachage d'archive : `call [rax+38h]` (hachage d'une variable) dans ses premiers octets.
unsafe fn est_hachage(f: usize) -> bool {
    f != 0 && std::slice::from_raw_parts(f as *const u8, 0x80).windows(3).any(|w| w == MARQUE_HACHAGE)
}

/// Appelé par DllMain, après `reload_all` (entrée de traitement du contrôle) et `reparation_synchro`
/// (appel du gestionnaire) : ce module les enchaîne.
pub unsafe fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("compact sync: not installed (actif=off)");
        return;
    }
    COMPACT.store(regle::controle_compact(&cfg), Ordering::Relaxed);
    COMPRESSE.store(regle::reparations_compressees(&cfg), Ordering::Relaxed);
    let module = win::GetModuleHandleW(std::ptr::null()) as usize;
    let Some(img) = Image::mapped(module) else { return };
    let s = match locate(&img) {
        Ok(s) => s,
        Err(e) => {
            log(&format!("compact sync: unknown exe ({e}), not installed"));
            return;
        }
    };
    let m = |r: u32| module + r as usize;
    // Le hachage d'archive : celui que `cache_synchro` a trouvé, l'appel du gestionnaire menant à son
    // relais ; sinon l'appel est intact.
    let hachage = match crate::cache_synchro::fonction_hachage() {
        0 => m(s.hachage),
        h => h,
    };
    if !est_hachage(hachage) {
        log("compact sync: archive hash function not recognized, not installed");
        return;
    }
    let Some(page) = patch::alloc_near(module) else {
        log("compact sync: no memory within 2 GB of the exe, not installed");
        return;
    };
    // Relais : jmp [rip+0] ; dq détour.
    let detours = [
        (m(s.saut_ecriture), ecrire_controle as unsafe extern "system-unwind" fn(usize, usize) as usize),
        (m(s.saut_lecture), lire_controle as unsafe extern "system-unwind" fn(usize, usize) as usize),
        (m(s.appel), gestionnaire as Gestionnaire as usize),
    ];
    let mut rels = [0i32; 3];
    for (k, &(site, hook)) in detours.iter().enumerate() {
        let mut code = vec![0xff, 0x25, 0, 0, 0, 0];
        code.extend_from_slice(&(hook as u64).to_le_bytes());
        std::ptr::copy_nonoverlapping(code.as_ptr(), (page + 16 * k) as *mut u8, code.len());
        let Some(r) = patch::rel32(site, page + 16 * k) else {
            log("compact sync: relay out of range, not installed");
            return;
        };
        rels[k] = r;
    }
    // Les entrées des tables virtuelles telles qu'elles sont : celle du traitement du contrôle mène
    // à `reload_all`. Celles de l'instantané sont celles du jeu, aucun autre module ne les change ;
    // la vérification ne sert qu'à ne pas enchaîner un détour posé un jour avant celui-ci.
    let slot = |vt: u32, k: usize| m(vt) + 8 * k;
    let inst = [V_ECRIRE, V_LIRE, V_TRAITER].map(|k| crate::exe::rd::<usize>(slot(s.vtable_instantane, k)));
    let attendu = [V_ECRIRE, V_LIRE, V_TRAITER].map(|k| img.pointer_at(s.vtable_instantane + 8 * k as u32).map(m).unwrap_or(0));
    if inst != attendu {
        log("compact sync: snapshot vtable already changed, not installed");
        return;
    }
    let suite_traitement = crate::exe::rd::<usize>(slot(s.vtable_controle, V_TRAITER));
    let site_appel = m(s.appel);
    let suite_gestionnaire = (site_appel as i64 + 5 + rd::<i32>(site_appel + 1) as i64) as usize;
    let a: &'static Adresses = Box::leak(Box::new(Adresses {
        ecrire_table: m(s.ecrire_table),
        lire_table: m(s.lire_table),
        constructeur: m(s.constructeur),
        vtable_controle: m(s.vtable_controle),
        suite_traitement,
        suite_gestionnaire,
        hachage,
        global_synchro: m(s.global_synchro),
        global_reseau: m(s.global_reseau),
        session: m(s.session),
        demande_complete: m(s.demande_complete),
        parcours: m(s.parcours),
        ecrire_entete: m(s.ecrire_entete),
        ecrire_parties: s.ecrire_parties.map(m),
        lire_entete: m(s.lire_entete),
        lire_parties: s.lire_parties.map(m),
        inst_ecrire: inst[0],
        inst_traiter: inst[2],
    }));
    SUITE_TRAITEMENT.store(a.suite_traitement, Ordering::Relaxed);
    SUITE_GESTIONNAIRE.store(a.suite_gestionnaire, Ordering::Relaxed);
    *ADR.lock().unwrap_or_else(|e| e.into_inner()) = Some(a);
    // Entrées des tables virtuelles d'abord (un échec les remet), puis les trois sauts.
    let entrees = [
        (slot(s.vtable_controle, V_TRAITER), traiter_controle as Fn2 as usize, suite_traitement),
        (slot(s.vtable_instantane, V_ECRIRE), ecrire_instantane as Fn2 as usize, inst[0]),
        (slot(s.vtable_instantane, V_LIRE), lire_instantane as Fn2 as usize, inst[1]),
        (slot(s.vtable_instantane, V_TRAITER), traiter_instantane as Fn2 as usize, inst[2]),
    ];
    for (k, &(at, hook, _)) in entrees.iter().enumerate() {
        if !crate::exe::write_slot(at, hook) {
            for &(at, _, avant) in &entrees[..k] {
                crate::exe::write_slot(at, avant);
            }
            *ADR.lock().unwrap_or_else(|e| e.into_inner()) = None;
            log("compact sync: message vtables not writable, not installed");
            return;
        }
    }
    for (k, &(site, _)) in detours.iter().enumerate() {
        patch::write_rel32(site, rels[k]);
    }
    POSES.store(true, Ordering::Relaxed);
    let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
    log(&format!(
        "compact sync: installed (check vtable {:#x}, snapshot vtable {:#x}, handler {:#x}), compact checks {}, compressed repairs {}",
        ghidra(s.vtable_controle),
        ghidra(s.vtable_instantane),
        ghidra(s.gestionnaire),
        if COMPACT.load(Ordering::Relaxed) { "on" } else { "off" },
        if COMPRESSE.load(Ordering::Relaxed) { "on" } else { "off" },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    /// Adresses attendues dans les exes 1.0.12.74, 1.0.12.58 et 1.0.12.54 d'Epic Games (ordre de
    /// `crate::test_exe`) : table du contrôle, table de l'instantané, gestionnaire, parcours de la file.
    const ATTENDUES: [(&str, u64, u64, u64, u64); 6] = [
        ("CivilizationVI_DX12.exe", 0x1_4104_ead0, 0x1_4105_0d70, 0x1_407f_65e0, 0x1_407f_9cd0),
        ("CivilizationVI.exe", 0x1_4103_f590, 0x1_4104_1830, 0x1_407f_53d0, 0x1_407f_8ac0),
        ("CivilizationVI_DX12.exe", 0x1_4104_9800, 0x1_4104_bad0, 0x1_407f_0b70, 0x1_407f_4260),
        ("CivilizationVI.exe", 0x1_4103_92d0, 0x1_4103_b590, 0x1_407f_0630, 0x1_407f_3d20),
        ("CivilizationVI_DX12.exe", 0x1_4100_2d88, 0x1_4100_4710, 0x1_407c_9510, 0x1_407c_cc00),
        ("CivilizationVI.exe", 0x1_40ff_37e8, 0x1_40ff_5170, 0x1_407c_67a0, 0x1_407c_9e90),
    ];

    /// Le même état comparé deux fois pour un joueur est reconnu ; un autre état ou un autre joueur non.
    #[test]
    fn table_deja_comparee_par_joueur() {
        let mut c = Comparees::default();
        let (a, b) = ([1u8; 32], [2u8; 32]);
        assert!(!c.deja(3, &a));
        c.noter(3, a);
        assert!(c.deja(3, &a));
        assert!(!c.deja(3, &b));
        assert!(!c.deja(4, &a));
        c.noter(3, b);
        assert!(!c.deja(3, &a));
        assert!(c.deja(3, &b));
    }

    #[test]
    fn appels_des_motifs() {
        assert_eq!(appels(SIG_INST_ECRITURE), vec![16, 28, 40, 55, 70, 85]);
        assert_eq!(appels(SIG_INST_LECTURE), vec![21, 33, 45, 60, 75, 90]);
        assert_eq!(pattern(SIG_ECRITURE).last(), Some(&Some(0xe9)));
        assert_eq!(pattern(SIG_LECTURE).last(), Some(&Some(0xe9)));
    }

    /// Les sites dans chaque exe présent : uniques, recoupés, et aux adresses connues.
    #[test]
    fn sites_dans_les_exes() {
        let mut vus = 0;
        for (i, &(nom, vt, inst, gest, parcours)) in ATTENDUES.iter().enumerate() {
            let chemin = crate::test_exe(EXE_DIR, i, nom);
            let Ok(octets) = std::fs::read(&chemin) else {
                eprintln!("{chemin} missing, skipped");
                continue;
            };
            vus += 1;
            let img = Image::file(&octets).unwrap();
            let s = locate(&img).unwrap_or_else(|e| panic!("{chemin}: {e}"));
            let g = |r: u32| r as u64 + img.base;
            eprintln!("{chemin}: {:x?}", [s.vtable_controle, s.vtable_instantane, s.gestionnaire, s.parcours].map(g));
            assert_eq!(
                (g(s.vtable_controle), g(s.vtable_instantane), g(s.gestionnaire), g(s.parcours)),
                (vt, inst, gest, parcours),
                "{chemin}"
            );
            assert_eq!(s.parcours + PARCOURS_APPEL, s.appel, "{chemin}");
            // L'appel de la file mène au gestionnaire (fichier intact).
            assert_eq!(img.rel32_target(s.appel), Some(s.gestionnaire), "{chemin}");
            assert!(img.at(s.hachage, 0x80).is_some_and(|b| b.windows(3).any(|w| w == MARQUE_HACHAGE)), "{chemin}");
            // Écriture et lecture de la table : deux fonctions différentes, hors de l'instantané.
            assert_ne!(s.ecrire_table, s.lire_table);
            assert!(s.ecrire_parties.iter().chain(&s.lire_parties).all(|&p| p != 0));
            assert_ne!(s.global_synchro, s.global_reseau);
        }
        if vus == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }

    /// Les flux de ce module, comme le jeu les appelle.
    #[test]
    fn flux() {
        unsafe {
            let mut e = Flux::ecrivain();
            let a = e.adresse();
            flux_ecrire(a, b"abc".as_ptr(), 3);
            flux_ecrire(a, b"de".as_ptr(), 2);
            assert!(matches!(&e.genre, Genre::Ecrivain(v) if v == b"abcde"));
            assert!(!e.echec);
            inconnue(a);
            assert!(e.echec);

            let data = *b"0123456789";
            let mut l = Flux::lecteur(&data);
            let a = l.adresse();
            let mut d = [0u8; 4];
            let mut desc = [u64::MAX, 4, 0x10, 0, 0];
            flux_lire(a, desc.as_mut_ptr(), d.as_mut_ptr(), 4);
            assert_eq!(&d, b"0123");
            assert!(!l.lu_en_entier());
            let mut r = [9u8; 8];
            flux_lire(a, desc.as_mut_ptr(), r.as_mut_ptr(), 8);
            assert!(l.echec, "lecture au-delà de la fin");
            assert_eq!(r, [9; 8], "destination laissée telle quelle");
            let mut l = Flux::lecteur(&data);
            let a = l.adresse();
            let mut r = [0u8; 10];
            flux_lire(a, desc.as_mut_ptr(), r.as_mut_ptr(), 10);
            assert!(l.lu_en_entier());

            // Repris : quatre octets déjà lus, puis le flux du jeu (ici un lecteur de ce module).
            let reste = *b"wxyz!";
            let mut interne = Flux::lecteur(&reste);
            let mut p = Flux::repris(*b"abcd", interne.adresse());
            let a = p.adresse();
            let mut d = [0u8; 2];
            flux_lire(a, desc.as_mut_ptr(), d.as_mut_ptr(), 2);
            assert_eq!(&d, b"ab");
            let mut d = [0u8; 5];
            flux_lire(a, desc.as_mut_ptr(), d.as_mut_ptr(), 5);
            assert_eq!(&d, b"cdwxy");
            let mut d = [0u8; 2];
            flux_lire(a, desc.as_mut_ptr(), d.as_mut_ptr(), 2);
            assert_eq!(&d, b"z!");
            flux_garde(a);
            assert!(interne.lu_en_entier() && !p.echec);
            // Le vtable vu par le jeu : écrire en +0x28, lire en +0x30, garde en +0x40.
            let vt = &TABLE_FLUX as *const TableFlux as usize;
            assert_eq!(rd::<usize>(vt + F_ECRIRE), flux_ecrire as Ecrire as usize);
            assert_eq!(rd::<usize>(vt + F_LIRE), flux_lire as Lire as usize);
            assert_eq!(rd::<usize>(vt + F_GARDE), flux_garde as Fn1Usize as usize);
            assert_eq!(std::mem::size_of::<TableFlux>(), 32 * 8);
        }
    }
}
