//! Analyse des villes par l'IA : les notes des bâtiments ne dépendent plus de l'ordre où les fils de
//! travail avancent. Correctif POL : il change la simulation, il n'est appliqué que si tous les joueurs
//! ont le proxy (voir `pol`), et seulement en réseau. Adresses du GameCore 1.0.12.72 (les mêmes en
//! 1.0.12.58) ; les sites sont cherchés par leurs octets.
//!
//! À chaque tour, pour chaque joueur, le gestionnaire des IA de ville (`AI::CityBuild`) lance une
//! tâche « City Analysis » par ville (`1803d8fc0`, appelé par un événement de l'IA du joueur qu'inscrit
//! `1803d9210` ; lancement `1803e2590`, tâche en `+0x490` de l'IA de ville, travail `1803e2a40`). Les
//! tâches tournent en parallèle sur les fils de travail du jeu. Chacune réécrit sur place les fiches
//! des cases de sa ville (`+0x4c8`, 0x78 octets chacune, leur nombre en `+0x4d8`), case après case :
//! notes des aménagements, puis notes des bâtiments (`m_buildingEvaluations` dans l'archive).
//!
//! Deux choses changent pendant que ces tâches lisent :
//! - les fiches des autres villes, que leurs tâches sont en train de réécrire ;
//! - les réservations de cases : l'IA de contrôle (`AI::Control`, `+0x6b0` du joueur) réserve des
//!   cases pour ses contrats (`m_reservations`, `+0x3d0` de l'IA de ville, un emplacement par case que
//!   la fiche désigne en `+0x48` : identifiant du contrat, -1 si aucun ; écriture `1803ea040`). Le fil
//!   principal en crée et en termine pendant le tour, et l'analyse saute une case tenue par un contrat
//!   vivant (sept contrôles, recherche du contrat `1804019f0`).
//!
//! Deux notes de bâtiment en dépendent :
//! - un bâtiment à l'effet `EFFECT_ADJUST_UNIT_BUILD_CHARGES` (les pyramides, ou un bâtiment qu'un mod
//!   en dote) gagne un bonus proportionnel au meilleur score d'aménagement de **toutes** les villes du
//!   joueur (`180481460`) : pour chaque ville, la meilleure case pour l'aménagement qu'elle vise
//!   (`m_bestImprovementToMake`, `+0x250` ; `1803e5750`, réservations comprises) et le score de cette
//!   case (`1803e8000`) ;
//! - un bâtiment à l'effet `EFFECT_ADJUST_VALID_FEATURES_DISTRICTS` (le canal de Panama d'un mod
//!   courant : canaux, barrages et aqueducs sur bois, marais et forêt tropicale) gagne un bonus selon
//!   les villes du joueur qui n'ont ni le quartier ni de bonne case pour lui. Le modificateur porte sur
//!   **toutes** les villes du joueur (`MODIFIER_PLAYER_CITIES_ADJUST_VALID_FEATURES_DISTRICTS`), et son
//!   évaluation, pour chacune, cherche la meilleure case de cette ville pour le quartier (`1803e5550` :
//!   ses fiches, ses réservations, et les notes de ses quartiers que la fiche désigne en `+0x20`), puis
//!   une case à la caractéristique (`1803e6480`, ses fiches).
//!
//! La note dépend donc de la machine. L'hôte et un client trouvent deux valeurs (la colonne de ce
//! bâtiment, sur toutes les cases de la ville), le contrôle de synchro répare par delta, et tout
//! recommence au tour suivant. Sur une partie standard à 150 mods, des villes l'ont fait vingt tours
//! de suite (le canal de Panama), jusqu'à la limite de volume des réparations, qui a rechargé tout le
//! monde.
//!
//! Un octet des fiches dépend en plus de la mémoire de chaque machine. Le constructeur d'une fiche
//! (`1803ee350`, `1803ee560`) met tout à zéro sauf `+0x51` (quartier en chantier sur la case), et
//! la mise à jour de la fiche (`1803e2aa0`) ne l'écrit pas pour une case tenue par une autre ville.
//! La case à une caractéristique saute une case où cet octet n'est pas nul. Sur la partie de test,
//! une case tenue par une autre ville du même joueur y gardait 112 sur l'hôte et 0 sur le client,
//! tour après tour : la ville comptait pour le canal de Panama sur le client seulement.
//!
//! Le gestionnaire repasse tant qu'il lui reste des tâches à lancer : le lancement attend que les IA
//! de recherche, de culture et de diplomatie du joueur aient fini leurs tâches hors tour (sur les fils
//! de travail), puis il marque la tâche commencée (`+0x1b0`). Le passage qui lance les tâches dépend
//! donc lui aussi de la machine : relever l'état à ce passage (première version de ce correctif)
//! laissait passer les réservations changées entre-temps.
//!
//! Le correctif relève l'état à un moment fixe :
//! - au début de chaque tour de jeu, la routine de début de tour (celle qui écrit « Game Turn »)
//!   prévient l'IA de contrôle de chaque joueur, dans l'ordre des joueurs, sur le fil principal, et
//!   celle-ci remet le gestionnaire à zéro (`1803d98f0`). Aucune tâche d'analyse ne tourne encore.
//!   Chaque ville du gestionnaire reçoit sa valeur, calculée par les deux fonctions du jeu sur ses
//!   fiches telles que l'analyse précédente les a laissées, ses cases tenues par un contrat vivant,
//!   lues comme les lisent les contrôles, et une copie de ses fiches et des notes de ses quartiers (les
//!   vues des fiches sur ces notes recalées dans la copie). Chaque ville y est connue par son IA et par
//!   son identifiant (`+0xa8`) : une IA de ville libérée puis rendue à une autre ville pendant le tour
//!   n'est pas prise pour l'ancienne ;
//! - toute tâche d'une ville de ce joueur lit ce relevé jusqu'au tour suivant. Dans la boucle de la
//!   note des charges, elle prend la meilleure valeur du relevé, quelle que soit la ville du nœud : le
//!   maximum ne dépend pas des villes que la liste tient encore quand la tâche la parcourt. Une ville
//!   perdue pendant le tour compte jusqu'au tour suivant ; une ville fondée ou prise pendant le tour ne
//!   compte pas, et ses cases sont libres, sur toutes les machines ;
//! - quand une tâche cherche la meilleure case d'une autre ville du joueur pour un quartier, ou une case
//!   à une caractéristique, la fonction du jeu reçoit une IA de ville de remplacement : la ville, et la
//!   copie de ses fiches avec leur nombre (tout ce que ces deux fonctions lisent de l'IA de ville). Pour
//!   la ville de la tâche, ce sont ses propres fiches, comme dans le jeu ;
//! - le relevé ne sert qu'aux villes de son joueur et aux contrôles de réservation de son IA de
//!   contrôle : une autre tâche que le système exécuterait sur ce fil pendant une attente lit comme hors
//!   des tâches ;
//! - pour une case tenue par une autre ville, la mise à jour de la fiche écrit aussi `+0x51` à zéro,
//!   comme elle le fait déjà pour `+0x55` et `+0x57`. Seules les tâches mènent à ce code : chacune pose
//!   le drapeau du saut à son entrée, y compris au tour d'un chargement, et une nouvelle partie le
//!   remet à zéro.
//!
//! L'IA calcule aussi la note des charges hors des tâches d'analyse (dans la partie de test, six fois
//! par tour à partir du tour 116), pendant que les tâches réécrivent les fiches : là, elle lit le
//! dernier relevé du joueur de la ville, ville par ville. Hors des tâches, les réservations se lisent
//! comme dans le jeu. Pour un joueur pas encore relevé (le tour d'un chargement), les valeurs, les
//! réservations et les fiches se lisent comme dans le jeu. Sans les correctifs POL, rien ne change :
//! les relais appellent les mêmes fonctions, avec les mêmes arguments, dans le même ordre, le saut de
//! la fiche fait les deux mêmes écritures, et les relevés sont effacés à chaque début de tour.
//!
//! Limites connues, par lecture : l'évaluation de l'effet des quartiers parcourt les villes que le
//! joueur a quand la tâche l'évalue (une ville prise pendant que les tâches de son joueur tournent peut
//! compter sur une machine et pas sur l'autre) ; un client qui rejoint en cours de tour n'a pas de
//! relevé avant le début du tour suivant, alors que l'hôte en a un.
//!
//! Les sites, cherchés par leurs octets dans `.text` (les mêmes en 1.0.12.72 et 1.0.12.74) :
//! l'entrée de la remise à zéro du gestionnaire et celle du travail d'une tâche (détours) ;
//! l'entrée de la meilleure case pour un quartier et celle de la case à une caractéristique
//! (détours, trouvées par leurs appels dans l'évaluation de l'effet, leurs débuts vérifiés, la
//! lecture de `+0x20` dans la première, le tableau des notes des quartiers en `+0x508`, données
//! `+0x518`, nombre `+0x528`) ; le corps de la boucle de la note des charges sur les villes,
//! remplacé par l'appel d'un relais (nœud de la liste dans `rcx`, meilleur score dans `edx`, rendu
//! dans `eax`) ; les sept contrôles de réservation de l'analyse (le même code, l'emplacement dans
//! un registre qui change d'un site à l'autre), dont l'appel de la recherche du contrat passe par
//! un saut qui copie l'emplacement dans `r8` (l'écriture d'une réservation, qui a le même code avec
//! l'emplacement dans `rbx`, n'est pas touchée ; l'un des sept est dans une fonction que seuls le
//! lancement des tâches et le changement d'une case appellent, sur le fil principal, et lit donc
//! comme le jeu) ; les deux écritures de la mise à jour d'une fiche pour une case d'une autre ville,
//! remplacées par l'appel d'un saut qui les refait puis écrit `+0x51` à zéro quand les correctifs
//! POL sont actifs (l'écriture de `+0x51` sur les autres chemins, et sa lecture par la case à une
//! caractéristique, vérifiées) ; l'identifiant de la ville en `+0xa8`, que l'écriture d'une
//! réservation compare à la ville d'une case. Sans tous ses sites, la machine n'annonce pas les
//! correctifs POL. Windows seulement : le portage macOS ne l'a pas, et y annonce une version
//! partielle (pas de correctifs POL dans une partie mixte).

use crate::{log, pe, pol, win};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Corps de la boucle de la note sur les villes du joueur (nœud `rbx`, meilleur score `edi`) : IA de
/// la ville (`ville +0x1948`), aménagement visé (`+0x250`), meilleure case, score de la case, maximum.
const BOUCLE: &str = "48 8B 03 45 33 C9 41 83 C8 FF 48 8B B0 48 19 00 00 48 8B CE 8B AE 50 02 00 00 8B D5 \
                      E8 ?? ?? ?? ?? 83 FD FF 74 20 48 85 C0 74 1B 4C 8B C8 48 8D 94 24 80 00 00 00 44 8B C5 \
                      48 8B CE E8 ?? ?? ?? ?? 3B 38 0F 4C 38";
const BOUCLE_LEN: usize = 0x46;
/// Les deux appels de la boucle : meilleure case, score de la case.
const APPEL_CASE: u32 = 0x1c;
const APPEL_SCORE: u32 = 0x3c;
/// Remise à zéro du gestionnaire (gestionnaire `rcx`) : prologue, liste de ses IA de ville (`+0x98`),
/// puis pour chacune le drapeau de tâche commencée (`+0x1a0`, valeur en `+0x1b0`) et la tâche finie
/// (`+0x4c0`).
const RAZ: &str = "48 89 5C 24 20 55 48 83 EC 20 48 8B 99 98 00 00 00 48 8B E9 48 85 DB 74 5C 48 89 74 24 38 \
                   48 89 7C 24 40 C6 44 24 30 00 0F B6 7C 24 30 0F 1F 00 48 8B 33 48 8D 54 24 30 44 0F B6 C7 \
                   48 8D 8E A0 01 00 00 E8 ?? ?? ?? ?? C6 86 C0 04 00 00 00 48 8B 5B 10 48 85 DB 75 D8";
/// `mov [rsp+20h],rbx ; push rbp ; sub rsp,20h ; mov rbx,[rcx+98h]`.
const RAZ_PROLOGUE: usize = 17;
/// Entrée du travail d'une tâche (tâche `rcx`) : prologue, puis le vecteur des fiches (`+0x28`).
const TRAVAIL: &str = "48 89 6C 24 18 56 48 83 EC 20 48 8B 41 28 8B F2 48 8B E9 48 85 C0 74 3D";
/// `mov [rsp+18h],rbp ; push rsi ; sub rsp,20h ; mov rax,[rcx+28h]`.
const TRAVAIL_PROLOGUE: usize = 14;
/// Lancement d'une tâche : `cmp byte [rcx+1B0h],0` (tâche déjà commencée) et `lea rdx,[rsi+490h]` (la
/// tâche dans l'IA de ville), dans la fonction qui nomme la tâche.
const LANCEMENT_COMMENCEE: [u8; 7] = [0x80, 0xB9, 0xB0, 0x01, 0x00, 0x00, 0x00];
const LANCEMENT_TACHE: [u8; 7] = [0x48, 0x8D, 0x96, 0x90, 0x04, 0x00, 0x00];
/// Meilleure case : `mov rax,[rcx+90h] ; mov ecx,[rax+0D8h]` (la ville de l'IA, son joueur), dans ses
/// premiers octets.
const CASE_JOUEUR: [u8; 13] = [0x48, 0x8B, 0x81, 0x90, 0x00, 0x00, 0x00, 0x8B, 0x88, 0xD8, 0x00, 0x00, 0x00];

/// Contrôle d'une réservation dans l'analyse : `mov ecx,[rax+0D8h] ; call joueur ; mov edx,[emplacement] ;
/// mov rcx,[rax+6B0h] ; call contrat ; test rax,rax`, l'emplacement lu dans la fiche (`+0x48`). Le
/// registre de l'emplacement change d'un site à l'autre.
const RESERVATION_DEBUT: &str = "8B 88 D8 00 00 00 E8 ?? ?? ?? ??";
const RESERVATION_FIN: &str = "48 8B 88 B0 06 00 00 E8 ?? ?? ?? ?? 48 85 C0";
/// Par registre de l'emplacement : sa lecture (`mov edx,[reg]`) et sa copie dans `r8` (`mov r8,reg`).
/// L'écriture d'une réservation (`1803ea040`) le lit dans `rbx` : elle n'est pas touchée.
const RESERVATION_REGISTRES: [(&str, [u8; 3]); 5] = [
    ("41 8B 14 24", [0x4D, 0x8B, 0xC4]), // r12
    ("41 8B 55 00", [0x4D, 0x8B, 0xC5]), // r13
    ("8B 17", [0x4C, 0x8B, 0xC7]),       // rdi
    ("41 8B 16", [0x4D, 0x8B, 0xC6]),    // r14
    ("8B 16", [0x4C, 0x8B, 0xC6]),       // rsi
];
/// Contrôles de réservation de l'analyse en 1.0.12.72 et 1.0.12.74.
const RESERVATIONS: usize = 7;
/// Fiches des cases dans la meilleure case : leur nombre (`mov eax,[rcx+4D8h]`), le vecteur
/// (`mov rdi,[rcx+4C8h]`), leur taille (`imul r12,rax,78h`) et l'emplacement (`mov rsi,[rdi+48h]`).
const CASE_FICHES: [&[u8]; 4] = [
    &[0x8B, 0x81, 0xD8, 0x04, 0x00, 0x00],
    &[0x48, 0x8B, 0xB9, 0xC8, 0x04, 0x00, 0x00],
    &[0x4C, 0x6B, 0xE0, 0x78],
    &[0x48, 0x8B, 0x77, 0x48],
];

/// Évaluation de `EFFECT_ADJUST_VALID_FEATURES_DISTRICTS` (ville `rcx`, arguments `rbx`) : IA de la ville
/// (`+0x1948`), la ville a-t-elle le quartier (`+0xb58`), meilleure case de la ville pour le quartier,
/// puis une case à la caractéristique.
const EFFET_QUARTIERS: &str = "48 8B B1 48 19 00 00 48 81 C1 58 0B 00 00 E8 ?? ?? ?? ?? 48 85 C0 0F 85 ?? ?? ?? ?? \
                               8B 53 08 45 33 C0 48 8B CE E8 ?? ?? ?? ?? 48 85 C0 75 ?? 8B 53 0C 41 B1 01 45 33 C0 \
                               48 8B CE E8 ?? ?? ?? ??";
const APPEL_QUARTIER: u32 = 0x25;
const APPEL_CARACTERISTIQUE: u32 = 0x3b;
/// Meilleure case pour un quartier : `mov [rsp+18h],r8b ; push rbx ; push r13 ; push r14 ; sub rsp,40h`,
/// puis `mov r14,rcx`.
const QUARTIER_DEBUT: [u8; 17] = [
    0x44, 0x88, 0x44, 0x24, 0x18, 0x53, 0x41, 0x55, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x40, 0x4C, 0x8B, 0xF1,
];
const QUARTIER_PROLOGUE: usize = 14;
/// Elle lit la vue des notes des quartiers de chaque fiche : `mov rax,[rdi+20h]`.
const QUARTIER_VUE: [u8; 4] = [0x48, 0x8B, 0x47, 0x20];
/// Case à la caractéristique : `mov r11,[rcx+4C8h] ; mov eax,[rcx+4D8h] ; imul r10,rax,78h`.
const CARACTERISTIQUE_DEBUT: [u8; 17] = [
    0x4C, 0x8B, 0x99, 0xC8, 0x04, 0x00, 0x00, 0x8B, 0x81, 0xD8, 0x04, 0x00, 0x00, 0x4C, 0x6B, 0xD0, 0x78,
];
const CARACTERISTIQUE_PROLOGUE: usize = 17;
/// Notes des quartiers de l'IA de ville (`m_districtEvaluations`, tableau archivé en `+0x508`) : son
/// nombre (`mov ebx,[r14+528h]`), ses données (`mov rdi,[r14+518h]`).
const TABLEAU_QUARTIERS: &str = "49 8D 8E 08 05 00 00 49 8B 86 08 05 00 00 49 8B D7 41 8B 9E 28 05 00 00";
const DONNEES_QUARTIERS: &str = "49 8B BE 18 05 00 00";
/// Mise à jour de la fiche d'une case (`1803e2aa0`), case tenue par une autre ville : `mov rdx,[rbp-40h] ;
/// mov rcx,[r12+20h] ; mov byte [r12+57h],0 ; mov byte [r12+55h],0 ; mov rax,[rdx+8] ; sub rax,[rdx]`.
/// Ce chemin n'écrit pas l'octet `+0x51` (quartier en chantier sur la case), que le constructeur de la
/// fiche (`1803ee350`, `1803ee560`) ne met pas à zéro non plus.
const AUTRE_VILLE: &str = "48 8B 55 C0 49 8B 4C 24 20 41 C6 44 24 57 00 41 C6 44 24 55 00 48 8B 42 08 48 2B 02";
/// Les deux écritures du jeu, remplacées par l'appel du saut.
const AUTRE_VILLE_ECRITURES: u32 = 9;
const AUTRE_VILLE_LEN: usize = 12;
/// Les autres chemins l'écrivent : `mov [r12+51h],al`.
const ECRITURE_51: [u8; 5] = [0x41, 0x88, 0x44, 0x24, 0x51];
/// La case à une caractéristique la lit, la fiche + 4 dans `rax` : `cmp [rax+4Dh],r8b`.
const LECTURE_51: [u8; 4] = [0x44, 0x38, 0x40, 0x4D];
/// Identifiant de la ville (`+0xa8`), que l'écriture d'une réservation compare à la ville d'une case :
/// `mov rcx,[r14+90h] ; mov edx,[rax+0Ch] ; cmp edx,[rcx+0A8h]`.
const ID_VILLE: &str = "49 8B 8E 90 00 00 00 8B 50 0C 3B 91 A8 00 00 00";

const LISTE: usize = 0x98;
const SUIVANT: usize = 0x10;
const TACHE: usize = 0x490;
const IA_VILLE: usize = 0x1948;
const AMELIORATION: usize = 0x250;
const VILLE: usize = 0x90;
const JOUEUR: usize = 0xd8;
const ID: usize = 0xa8;
const FICHES: usize = 0x4c8;
const NB_FICHES: usize = 0x4d8;
const FICHE: usize = 0x78;
const EMPLACEMENT: usize = 0x48;
const CONTROLE: usize = 0x6b0;
const QUARTIERS: usize = 0x518;
const NB_QUARTIERS: usize = 0x528;
const VUE_QUARTIERS: usize = 0x20;
/// Taille de l'IA de ville de remplacement : jusqu'au nombre des fiches.
const FAUSSE_IA: usize = 0x4e0;

static RAZ_ORIG: AtomicUsize = AtomicUsize::new(0);
static TRAVAIL_ORIG: AtomicUsize = AtomicUsize::new(0);
static MEILLEURE_CASE: AtomicUsize = AtomicUsize::new(0);
static SCORE_CASE: AtomicUsize = AtomicUsize::new(0);
static JOUEUR_DE: AtomicUsize = AtomicUsize::new(0);
static CONTRAT: AtomicUsize = AtomicUsize::new(0);
static QUARTIER_ORIG: AtomicUsize = AtomicUsize::new(0);
static CARACTERISTIQUE_ORIG: AtomicUsize = AtomicUsize::new(0);
/// Sites posés : (adresse, octets d'origine), pour les remettre au déchargement.
static POSES: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());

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
/// Lu par le saut de la fiche d'une case d'une autre ville : 1 si les correctifs POL sont actifs (posé à
/// l'entrée de chaque tâche, remis à zéro à chaque nouvelle partie).
static ECRIRE_51: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Relevé que lit la tâche en cours sur ce fil.
    static EN_COURS: RefCell<Option<Travail>> = const { RefCell::new(None) };
}

/// Une ville au début du tour, telle que la relève la remise à zéro de son gestionnaire.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ville {
    /// Son IA de ville.
    ia: usize,
    /// Son joueur et son identifiant (`+0xd8`, `+0xa8` de la ville).
    joueur: i32,
    id: i32,
    /// L'IA de contrôle de son joueur (`+0x6b0` du joueur), 0 si illisible.
    controle: usize,
    /// Meilleur score d'aménagement, None si elle ne vise rien ou n'a pas de case pour.
    valeur: Option<i32>,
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

/// Le meilleur score après une ville de valeur `v`, comme le `cmovl` de la boucle du jeu (comparaison
/// signée ; une ville sans valeur ne change rien).
fn plus_grand(meilleur: i32, v: Option<i32>) -> i32 {
    match v {
        Some(v) if v > meilleur => v,
        _ => meilleur,
    }
}

/// Copie des fiches d'une ville au début du tour : les fiches, leur nombre, et les notes des quartiers
/// (`m_districtEvaluations`) que désigne la vue de chaque fiche (`+0x20`), recopiées, la vue désignant
/// la copie. Le reste (emplacement de réservation, autres vues) désigne toujours la ville.
#[derive(Debug, Default)]
struct Fiches {
    octets: Vec<u8>,
    nombre: u32,
    /// Lu par le jeu seulement, par les vues des fiches copiées.
    #[allow(dead_code)]
    quartiers: Vec<u32>,
}

impl Fiches {
    /// `octets` : `nombre` fiches, dont la vue des quartiers désigne `quartiers`, recopié de l'adresse
    /// `ancien`. Rend la copie, le nombre de vues re-désignées, et celui des vues hors du tableau
    /// (laissées telles quelles).
    fn copier(mut octets: Vec<u8>, nombre: u32, quartiers: Vec<u32>, ancien: usize) -> (Fiches, u32, u32) {
        let (nouveau, taille) = (quartiers.as_ptr() as usize, quartiers.len() * 4);
        let (mut dedans, mut dehors) = (0, 0);
        for k in 0..nombre as usize {
            let at = k * FICHE + VUE_QUARTIERS;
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

    /// Correctifs POL coupés : aucun relevé d'avant ne doit servir s'ils reviennent dans la partie.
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

fn actif() -> bool {
    pol::actifs() && pol::partie_reseau()
}

/// Joueur (comme le lit la meilleure case) et identifiant de la ville de l'IA de ville `ia`.
unsafe fn ville_de(ia: usize) -> Option<(i32, i32)> {
    let ville = rd::<usize>(ia + VILLE);
    (ville != 0).then(|| (rd::<i32>(ville + JOUEUR), rd::<i32>(ville + ID)))
}

/// Meilleur score d'aménagement de la ville, par les fonctions du jeu, comme dans sa boucle.
unsafe fn valeur(ia: usize) -> Option<i32> {
    type Case = unsafe extern "system-unwind" fn(usize, i32, i32, i32) -> usize;
    type Score = unsafe extern "system-unwind" fn(usize, *mut u64, i32, usize) -> *const i32;
    let case: Case = std::mem::transmute(MEILLEURE_CASE.load(Ordering::Relaxed));
    let score: Score = std::mem::transmute(SCORE_CASE.load(Ordering::Relaxed));
    let amelioration = rd::<i32>(ia + AMELIORATION);
    let c = case(ia, amelioration, -1, 0);
    if amelioration == -1 || c == 0 {
        return None;
    }
    // Le jeu passe 8 octets de sa pile (`[rsp+80h]`, avant `rsi` sauvé en `+88h`).
    let mut sortie = 0u64;
    Some(rd::<i32>(score(ia, &mut sortie, amelioration, c) as usize))
}

/// Relais du corps de la boucle : le meilleur score après la ville du nœud `noeud`. Dans une tâche
/// de son joueur, la meilleure valeur du relevé ; ailleurs, la valeur de la ville dans le dernier relevé
/// de son joueur, ou comme le jeu.
unsafe extern "system-unwind" fn ville(noeud: usize, meilleur: i32) -> i32 {
    let ia = rd::<usize>(rd::<usize>(noeud) + IA_VILLE);
    let cle = ville_de(ia);
    let v = match EN_COURS.with(|c| c.borrow().as_ref().and_then(|t| t.boucle(cle.map(|(j, _)| j)))) {
        Some(v) => v,
        None => {
            let hors = match (actif(), cle) {
                (true, Some((j, id))) => RELEVES.lock().unwrap_or_else(|e| e.into_inner()).de(j, ia, id),
                _ => None,
            };
            match hors {
                Some(v) => {
                    HORS.fetch_add(1, Ordering::Relaxed);
                    v
                }
                None => valeur(ia),
            }
        }
    };
    plus_grand(meilleur, v)
}

type JoueurDe = unsafe extern "system-unwind" fn(i32) -> usize;
type Contrat = unsafe extern "system-unwind" fn(usize, i32) -> usize;

/// IA de contrôle du joueur `joueur` (`+0x6b0`), 0 si le joueur est illisible.
unsafe fn controle_de(joueur: i32) -> usize {
    let joueur_de: JoueurDe = std::mem::transmute(JOUEUR_DE.load(Ordering::Relaxed));
    let p = joueur_de(joueur);
    if p == 0 {
        0
    } else {
        rd::<usize>(p + CONTROLE)
    }
}

/// Emplacements de réservation des cases de la ville `ia` qu'un contrat vivant tient, lus comme les
/// sites : la fiche (`+0x48`), l'identifiant du contrat (-1 : aucun), puis sa recherche dans l'IA de
/// contrôle `controle` du joueur.
unsafe fn reservees(ia: usize, controle: usize) -> Vec<usize> {
    let contrat: Contrat = std::mem::transmute(CONTRAT.load(Ordering::Relaxed));
    let (fiches, n) = (rd::<usize>(ia + FICHES), rd::<u32>(ia + NB_FICHES) as usize);
    let mut r = Vec::new();
    if fiches == 0 || controle == 0 {
        return r;
    }
    for k in 0..n.min(1024) {
        let e = rd::<usize>(fiches + k * FICHE + EMPLACEMENT);
        if e == 0 || rd::<i32>(e) == -1 {
            continue;
        }
        if contrat(controle, rd::<i32>(e)) != 0 {
            r.push(e);
        }
    }
    r
}

/// Relais d'un contrôle de réservation de l'analyse (IA de contrôle `rcx`, identifiant du contrat `edx`,
/// emplacement `r8`, mis là par le saut du site) : dans une tâche du joueur de cette IA de contrôle,
/// l'emplacement comme au début du tour (1 s'il était tenu, 0 sinon) ; ailleurs, la recherche du jeu.
/// Les sites ne testent que zéro.
unsafe extern "system-unwind" fn reservation(controle: usize, id: i32, e: usize) -> usize {
    if let Some(tenu) = EN_COURS.with(|c| c.borrow().as_ref().and_then(|t| t.reservee(controle, e))) {
        return tenu as usize;
    }
    let f: Contrat = std::mem::transmute(CONTRAT.load(Ordering::Relaxed));
    f(controle, id)
}

type Originale = unsafe extern "system-unwind" fn(usize, usize, usize, usize) -> usize;

/// Copie des fiches de la ville `ia`, au début du tour (voir `Fiches::copier`).
unsafe fn copier_fiches(ia: usize) -> (Fiches, u32, u32) {
    let (fiches, nombre) = (rd::<usize>(ia + FICHES), rd::<u32>(ia + NB_FICHES));
    if fiches == 0 || nombre == 0 || nombre > 1024 {
        return (Fiches::default(), 0, 0);
    }
    let octets = std::slice::from_raw_parts(fiches as *const u8, nombre as usize * FICHE).to_vec();
    let (q, nq) = (rd::<usize>(ia + QUARTIERS), rd::<u32>(ia + NB_QUARTIERS) as usize);
    let quartiers = match q != 0 && nq <= 1 << 20 {
        true => std::slice::from_raw_parts(q as *const u32, nq).to_vec(),
        false => Vec::new(),
    };
    Fiches::copier(octets, nombre, quartiers, q)
}

/// Une fonction qui lit les fiches de l'IA de ville `ia` (meilleure case pour un quartier, case à une
/// caractéristique), appelée par une tâche pour une autre ville de son joueur : elle lit la copie du
/// début du tour, par une IA de ville de remplacement (la ville en `+0x90`, les fiches en `+0x4c8`,
/// leur nombre en `+0x4d8` : tout ce que ces deux fonctions lisent de l'IA de ville). Ailleurs, comme
/// le jeu.
unsafe fn lire_fiches(orig: &AtomicUsize, ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f: Originale = std::mem::transmute(orig.load(Ordering::Relaxed));
    let cle = ville_de(ia);
    // Le relevé reste tenu pendant l'appel : la copie vit avec lui.
    let copie = EN_COURS.with(|c| {
        c.borrow().as_ref().and_then(|t| {
            let (joueur, id) = cle?;
            t.fiches_de(ia, joueur, id).map(|x| (t.releve.clone(), x))
        })
    });
    match copie {
        Some((_releve, (fiches, nombre))) => {
            let mut faux = [0u64; FAUSSE_IA / 8];
            faux[VILLE / 8] = rd::<usize>(ia + VILLE) as u64;
            faux[FICHES / 8] = fiches as u64;
            faux[NB_FICHES / 8] = nombre as u64;
            f(faux.as_ptr() as usize, a2, a3, a4)
        }
        None => f(ia, a2, a3, a4),
    }
}

/// Détour de la meilleure case pour un quartier (IA de ville, quartier, drapeau).
unsafe extern "system-unwind" fn quartier(ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    lire_fiches(&QUARTIER_ORIG, ia, a2, a3, a4)
}

/// Détour de la recherche d'une case à une caractéristique (IA de ville, caractéristique, deux drapeaux).
unsafe extern "system-unwind" fn caracteristique(ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    lire_fiches(&CARACTERISTIQUE_ORIG, ia, a2, a3, a4)
}

/// Détour de la remise à zéro du gestionnaire, au début du tour : relève toutes ses villes, puis le
/// jeu les remet à zéro. Sans les correctifs POL, efface les relevés.
unsafe extern "system-unwind" fn raz(g: usize, a2: usize, a3: usize, a4: usize) -> usize {
    if actif() {
        let (mut villes, mut tenues, mut fiches) = (Vec::new(), Vec::new(), Vec::new());
        let mut controles: BTreeMap<i32, usize> = BTreeMap::new();
        let (mut vues, mut hors) = (0, 0);
        let mut n = rd::<usize>(g + LISTE);
        while n != 0 && villes.len() < 4096 {
            let ia = rd::<usize>(n);
            if let Some((joueur, id)) = ville_de(ia) {
                let controle = *controles.entry(joueur).or_insert_with(|| controle_de(joueur));
                villes.push(Ville { ia, joueur, id, controle, valeur: valeur(ia) });
                tenues.extend(reservees(ia, controle).into_iter().map(|e| (joueur, e)));
                let (f, dedans, dehors) = copier_fiches(ia);
                fiches.push((ia, f));
                (vues, hors) = (vues + dedans, hors + dehors);
            }
            n = rd::<usize>(n + SUIVANT);
        }
        if !villes.is_empty() {
            let releves = RELEVES.lock().unwrap_or_else(|e| e.into_inner()).relever(&villes, &tenues, fiches);
            let remises = REMISES.fetch_add(1, Ordering::Relaxed) + 1;
            if remises <= 3 || hors > 0 && !HORS_TABLEAU_SIGNALE.swap(true, Ordering::Relaxed) {
                log(&format!(
                    "city analysis: turn start {remises}: {releves} cities recorded, {} reserved plots, {vues} district \
                     views copied, {hors} outside the array",
                    tenues.len()
                ));
            }
        }
    } else {
        RELEVES.lock().unwrap_or_else(|e| e.into_inner()).vider();
    }
    let f: Originale = std::mem::transmute(RAZ_ORIG.load(Ordering::Relaxed));
    f(g, a2, a3, a4)
}

/// Détour du travail d'une tâche : le relevé de son joueur, pour ce fil, et le drapeau du saut de la
/// fiche (seules les tâches mènent à la mise à jour des fiches).
unsafe extern "system-unwind" fn travail(tache: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let ia = tache.wrapping_sub(TACHE);
    let actif = actif();
    ECRIRE_51.store(actif as u8, Ordering::Relaxed);
    let t = match (actif, ville_de(ia)) {
        (true, Some((joueur, _))) => RELEVES.lock().unwrap_or_else(|e| e.into_inner()).prendre(joueur, ia),
        _ => None,
    };
    if t.is_some() {
        let taches = TACHES.fetch_add(1, Ordering::Relaxed) + 1;
        if taches <= 3 || taches.is_multiple_of(2000) {
            log(&format!(
                "city analysis: {taches} jobs read a turn-start record; {} records made, {} city values read in jobs, \
                 {} outside, {} reservations read in jobs, {} other cities' records read in copies",
                REMISES.load(Ordering::Relaxed),
                LUES.load(Ordering::Relaxed),
                HORS.load(Ordering::Relaxed),
                RESERVATIONS_LUES.load(Ordering::Relaxed),
                COPIES_LUES.load(Ordering::Relaxed)
            ));
        }
    }
    let _remise = Remise(EN_COURS.with(|c| c.replace(t)));
    let f: Originale = std::mem::transmute(TRAVAIL_ORIG.load(Ordering::Relaxed));
    let r = f(tache, a2, a3, a4);
    EN_COURS.with(|c| {
        if let Some(t) = c.borrow().as_ref() {
            LUES.fetch_add(t.lues.get(), Ordering::Relaxed);
            RESERVATIONS_LUES.fetch_add(t.reservations.get(), Ordering::Relaxed);
            COPIES_LUES.fetch_add(t.copies.get(), Ordering::Relaxed);
        }
    });
    r
}

/// Les sites, en adresses relatives.
#[derive(Debug, PartialEq)]
struct Sites {
    boucle: u32,
    case: u32,
    score: u32,
    raz: u32,
    travail: u32,
    /// Contrôles de réservation : (`call` de la recherche du contrat, copie de l'emplacement dans `r8`).
    reservations: Vec<(u32, [u8; 3])>,
    joueur_de: u32,
    contrat: u32,
    quartier: u32,
    caracteristique: u32,
    /// Les deux écritures de la fiche d'une case d'une autre ville.
    autre_ville: u32,
}

fn unique(image: &pe::Image, motif: &str, nom: &str) -> Result<u32, String> {
    let s = image.section(".text").ok_or(".text introuvable")?;
    let trouves = pe::find_pattern(image.data(&s), &pe::pattern(motif));
    match trouves[..] {
        [i] => Ok(s.rva + i as u32),
        _ => Err(format!("{nom} : {} occurrence(s) au lieu de 1", trouves.len())),
    }
}

fn contient(image: &pe::Image, rva: u32, n: usize, octets: &[u8], nom: &str) -> Result<(), String> {
    let code = image.at(rva, n).ok_or_else(|| format!("{nom} : code illisible"))?;
    match code.windows(octets.len()).any(|w| w == octets) {
        true => Ok(()),
        false => Err(format!("{nom} introuvable")),
    }
}

fn locate(image: &pe::Image) -> Result<Sites, String> {
    let boucle = unique(image, BOUCLE, "boucle de la note")?;
    let case = image.rel32_target(boucle + APPEL_CASE).ok_or("appel de la meilleure case illisible")?;
    let score = image.rel32_target(boucle + APPEL_SCORE).ok_or("appel du score illisible")?;
    let raz = unique(image, RAZ, "remise à zéro du gestionnaire")?;
    let travail = unique(image, TRAVAIL, "travail d'une tâche")?;
    // La tâche est bien en `+0x490` de l'IA de ville, et commencée en `+0x1b0` ; la ville et son
    // joueur sont là où les lit la meilleure case.
    let lancement = image.function_of_string(b"City Analysis")?;
    contient(image, lancement, 0x200, &LANCEMENT_COMMENCEE, "lancement d'une tâche : tâche commencée")?;
    contient(image, lancement, 0x200, &LANCEMENT_TACHE, "lancement d'une tâche : place de la tâche")?;
    contient(image, case, 0xc0, &CASE_JOUEUR, "meilleure case : joueur de la ville")?;
    for octets in CASE_FICHES {
        contient(image, case, 0xc0, octets, "meilleure case : fiches des cases")?;
    }
    let (reservations, joueur_de, contrat) = reservations(image)?;
    let effet = unique(image, EFFET_QUARTIERS, "évaluation des caractéristiques des quartiers")?;
    let quartier = image.rel32_target(effet + APPEL_QUARTIER).ok_or("appel de la meilleure case d'un quartier illisible")?;
    let caracteristique =
        image.rel32_target(effet + APPEL_CARACTERISTIQUE).ok_or("appel de la case à une caractéristique illisible")?;
    for (rva, debut, nom) in [
        (quartier, &QUARTIER_DEBUT[..], "meilleure case d'un quartier"),
        (caracteristique, &CARACTERISTIQUE_DEBUT[..], "case à une caractéristique"),
    ] {
        if image.at(rva, debut.len()) != Some(debut) {
            return Err(format!("{nom} : début inattendu"));
        }
    }
    contient(image, quartier, 0x180, &QUARTIER_VUE, "meilleure case d'un quartier : vue des quartiers")?;
    unique(image, TABLEAU_QUARTIERS, "tableau des notes des quartiers")?;
    unique(image, DONNEES_QUARTIERS, "données des notes des quartiers")?;
    let autre_ville = unique(image, AUTRE_VILLE, "fiche d'une case d'une autre ville")? + AUTRE_VILLE_ECRITURES;
    contient(image, autre_ville, 0x180, &ECRITURE_51, "fiche d'une case : écriture de +0x51")?;
    contient(image, caracteristique, 0x40, &LECTURE_51, "case à une caractéristique : lecture de +0x51")?;
    unique(image, ID_VILLE, "identifiant de la ville")?;
    Ok(Sites { boucle, case, score, raz, travail, reservations, joueur_de, contrat, quartier, caracteristique, autre_ville })
}

/// Les contrôles de réservation de l'analyse, triés, et les deux fonctions qu'ils appellent (le joueur,
/// la recherche d'un contrat), les mêmes partout.
fn reservations(image: &pe::Image) -> Result<(Vec<(u32, [u8; 3])>, u32, u32), String> {
    let s = image.section(".text").ok_or(".text introuvable")?;
    let (mut sites, mut fonctions) = (Vec::new(), None);
    for (lecture, copie) in RESERVATION_REGISTRES {
        let motif = pe::pattern(&format!("{RESERVATION_DEBUT} {lecture} {RESERVATION_FIN}"));
        for i in pe::find_pattern(image.data(&s), &motif) {
            let debut = s.rva + i as u32;
            let appel = debut + 6 + 5 + lecture.split_whitespace().count() as u32 + 7;
            let f = (
                image.rel32_target(debut + 6).ok_or("contrôle de réservation illisible")?,
                image.rel32_target(appel).ok_or("contrôle de réservation illisible")?,
            );
            if *fonctions.get_or_insert(f) != f {
                return Err("contrôles de réservation : deux fonctions de recherche".into());
            }
            sites.push((appel, copie));
        }
    }
    sites.sort();
    match (sites.len(), fonctions) {
        (RESERVATIONS, Some((joueur_de, contrat))) => Ok((sites, joueur_de, contrat)),
        (n, _) => Err(format!("contrôles de réservation : {n} au lieu de {RESERVATIONS}")),
    }
}

/// Le corps de la boucle : `mov rcx,rbx ; mov edx,edi ; call relais ; mov edi,eax ; jmp fin`, puis
/// `int3` jusqu'à la fin.
fn code_boucle(rel: i32) -> [u8; BOUCLE_LEN] {
    let mut c = [0xCC; BOUCLE_LEN];
    c[..14].copy_from_slice(&[0x48, 0x8B, 0xCB, 0x8B, 0xD7, 0xE8, 0, 0, 0, 0, 0x8B, 0xF8, 0xEB, (BOUCLE_LEN - 14) as u8]);
    c[6..10].copy_from_slice(&rel.to_le_bytes());
    c
}
/// Place de l'appel dans le corps de la boucle.
const APPEL_RELAIS: usize = 5;

/// Saut d'un contrôle de réservation : l'emplacement dans `r8` (`copie`), puis `jmp [rip+0]` vers le
/// relais.
fn code_reservation(copie: [u8; 3], relais: usize) -> [u8; 17] {
    let mut c = [0u8; 17];
    c[..3].copy_from_slice(&copie);
    c[3..].copy_from_slice(&saut(relais));
    c
}

/// Saut de la fiche d'une case d'une autre ville, appelé à la place des deux écritures du jeu : les
/// mêmes écritures, puis `+0x51` à zéro si l'octet `drapeau` ne l'est pas. `rax` et les drapeaux du
/// processeur sont libres à cet endroit (`rax` est rechargé juste après).
const CODE_AUTRE_VILLE_LEN: usize = 34;
fn code_autre_ville(drapeau: usize) -> [u8; CODE_AUTRE_VILLE_LEN] {
    let mut c = [0u8; CODE_AUTRE_VILLE_LEN];
    c[..2].copy_from_slice(&[0x48, 0xB8]); // mov rax, drapeau
    c[2..10].copy_from_slice(&(drapeau as u64).to_le_bytes());
    c[10..13].copy_from_slice(&[0x80, 0x38, 0x00]); // cmp byte [rax], 0
    c[13..19].copy_from_slice(&[0x41, 0xC6, 0x44, 0x24, 0x57, 0x00]); // mov byte [r12+57h], 0
    c[19..25].copy_from_slice(&[0x41, 0xC6, 0x44, 0x24, 0x55, 0x00]); // mov byte [r12+55h], 0
    c[25..27].copy_from_slice(&[0x74, 0x06]); // je ret
    c[27..33].copy_from_slice(&[0x41, 0xC6, 0x44, 0x24, 0x51, 0x00]); // mov byte [r12+51h], 0
    c[33] = 0xC3; // ret
    c
}

/// Ce qui remplace les deux écritures : `call` du saut, puis un `nop` de 7 octets.
fn appel_autre_ville(rel: i32) -> [u8; AUTRE_VILLE_LEN] {
    let mut c = [0xE8, 0, 0, 0, 0, 0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00];
    c[1..5].copy_from_slice(&rel.to_le_bytes());
    c
}

/// `jmp [rip+0]` vers `cible`.
fn saut(cible: usize) -> [u8; 14] {
    let mut s = [0xFF, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    s[6..].copy_from_slice(&(cible as u64).to_le_bytes());
    s
}

unsafe fn ecrire(at: usize, octets: &[u8]) -> bool {
    let mut old = 0u32;
    if win::VirtualProtect(at as *mut c_void, octets.len(), win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(octets.as_ptr(), at as *mut u8, octets.len());
    win::VirtualProtect(at as *mut c_void, octets.len(), old, &mut old);
    win::FlushInstructionCache(win::GetCurrentProcess(), at as *const c_void, octets.len());
    true
}

unsafe fn poser(base: usize) -> Result<String, String> {
    let image = pe::Image::mapped(base).ok_or("image de GameCore illisible")?;
    let s = locate(&image)?;
    let a = |rva: u32| base + rva as usize;
    MEILLEURE_CASE.store(a(s.case), Ordering::Relaxed);
    SCORE_CASE.store(a(s.score), Ordering::Relaxed);
    JOUEUR_DE.store(a(s.joueur_de), Ordering::Relaxed);
    CONTRAT.store(a(s.contrat), Ordering::Relaxed);
    let relais = crate::patch::alloc_near(a(s.boucle)).ok_or("pas de mémoire à moins de 2 Go de GameCore")?;
    let rel = crate::patch::rel32(a(s.boucle) + APPEL_RELAIS, relais).ok_or("relais hors de portée")?;
    std::ptr::copy_nonoverlapping(saut(ville as *const () as usize).as_ptr(), relais as *mut u8, 14);
    let copie = |at: usize, n: usize| std::slice::from_raw_parts(at as *const u8, n).to_vec();
    let mut poses = POSES.lock().unwrap_or_else(|e| e.into_inner());
    for (rva, n, orig, detour, nom) in [
        (s.raz, RAZ_PROLOGUE, &RAZ_ORIG, raz as *const () as usize, "remise à zéro"),
        (s.travail, TRAVAIL_PROLOGUE, &TRAVAIL_ORIG, travail as *const () as usize, "travail"),
        (s.quartier, QUARTIER_PROLOGUE, &QUARTIER_ORIG, quartier as *const () as usize, "meilleure case d'un quartier"),
        (
            s.caracteristique,
            CARACTERISTIQUE_PROLOGUE,
            &CARACTERISTIQUE_ORIG,
            caracteristique as *const () as usize,
            "case à une caractéristique",
        ),
    ] {
        let prologue = copie(a(rva), n);
        match crate::patch::install_at(nom, a(rva), &prologue, a(rva) + n, detour) {
            Ok(t) => orig.store(t, Ordering::Relaxed),
            Err(e) => {
                defaire(&mut poses);
                return Err(e);
            }
        }
        poses.push((a(rva), prologue));
    }
    let avant = copie(a(s.boucle), BOUCLE_LEN);
    if !ecrire(a(s.boucle), &code_boucle(rel)) {
        defaire(&mut poses);
        return Err("écriture de la boucle impossible".into());
    }
    poses.push((a(s.boucle), avant));
    // Un saut par contrôle de réservation, dans la page du relais, après lui.
    for (i, &(site, vers_r8)) in s.reservations.iter().enumerate() {
        let saut_site = relais + 0x20 * (i + 1);
        std::ptr::copy_nonoverlapping(code_reservation(vers_r8, reservation as *const () as usize).as_ptr(), saut_site as *mut u8, 17);
        let Some(rel) = crate::patch::rel32(a(site), saut_site) else {
            defaire(&mut poses);
            return Err("saut d'un contrôle de réservation hors de portée".into());
        };
        let avant = copie(a(site), 5);
        let mut appel = [0xE8, 0, 0, 0, 0];
        appel[1..].copy_from_slice(&rel.to_le_bytes());
        if !ecrire(a(site), &appel) {
            defaire(&mut poses);
            return Err("écriture d'un contrôle de réservation impossible".into());
        }
        poses.push((a(site), avant));
    }
    // La fiche d'une case d'une autre ville : un appel du saut, dans la même page, après ceux des contrôles.
    let saut_fiche = relais + 0x20 * (s.reservations.len() + 1);
    let code = code_autre_ville(ECRIRE_51.as_ptr() as usize);
    std::ptr::copy_nonoverlapping(code.as_ptr(), saut_fiche as *mut u8, code.len());
    let Some(rel) = crate::patch::rel32(a(s.autre_ville), saut_fiche) else {
        defaire(&mut poses);
        return Err("saut de la fiche d'une autre ville hors de portée".into());
    };
    let avant = copie(a(s.autre_ville), AUTRE_VILLE_LEN);
    if !ecrire(a(s.autre_ville), &appel_autre_ville(rel)) {
        defaire(&mut poses);
        return Err("écriture de la fiche d'une autre ville impossible".into());
    }
    poses.push((a(s.autre_ville), avant));
    Ok(format!(
        "city analysis: installed (note loop {:#x}, manager reset {:#x}, job {:#x}, {} reservation checks, district plot {:#x}, \
         feature plot {:#x}, other city's plot {:#x}; POL, network games)",
        s.boucle,
        s.raz,
        s.travail,
        s.reservations.len(),
        s.quartier,
        s.caracteristique,
        s.autre_ville
    ))
}

unsafe fn defaire(poses: &mut Vec<(usize, Vec<u8>)>) {
    for (at, octets) in poses.drain(..).rev() {
        ecrire(at, &octets);
    }
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    match poser(base) {
        Ok(m) => log(&m),
        Err(e) => {
            // Sans ce correctif, la machine noterait autrement que celles qui l'ont.
            crate::STATUS.fetch_and(!crate::ST_POL, Ordering::Relaxed);
            log(&format!("city analysis: {e}, nothing installed (POL fixes unavailable)"));
        }
    }
}

/// Le proxy est déchargé alors que l'originale reste en mémoire : on remet les octets d'origine.
pub unsafe fn on_proxy_unload() {
    defaire(&mut POSES.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Nouvelle partie : les relevés de la précédente ne valent plus, et le saut de la fiche refait les
/// écritures du jeu jusqu'à la première tâche.
pub fn reset() {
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
            let mut f = vec![0u8; FICHE];
            f[VUE_QUARTIERS..VUE_QUARTIERS + 8].copy_from_slice(&vue.to_le_bytes());
            f
        };
        let mut r = Releves::new();
        let (a, _, _) = Fiches::copier(fiche(0), 1, Vec::new(), 0);
        let (b, _, _) = Fiches::copier([fiche(0), fiche(0)].concat(), 2, Vec::new(), 0);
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
        let mut octets = vec![0u8; 3 * FICHE];
        for (k, vue) in [ancien + 8, ancien + 0x1000, 0].into_iter().enumerate() {
            octets[k * FICHE + VUE_QUARTIERS..k * FICHE + VUE_QUARTIERS + 8].copy_from_slice(&vue.to_le_bytes());
        }
        let (f, dedans, dehors) = Fiches::copier(octets, 3, vec![1, 2, 3, 4], ancien);
        assert_eq!((dedans, dehors), (1, 2), "a view outside the array is left as it is");
        let vue = |k: usize| usize::from_le_bytes(f.octets[k * FICHE + VUE_QUARTIERS..][..8].try_into().unwrap());
        assert_eq!(vue(0), f.quartiers.as_ptr() as usize + 8);
        assert_eq!(unsafe { *(vue(0) as *const u32) }, 3);
        assert_eq!((vue(1), vue(2)), (ancien + 0x1000, 0));
    }

    #[test]
    fn reservation_jump() {
        let c = code_reservation([0x4C, 0x8B, 0xC6], 0x1122_3344_5566_7788);
        assert_eq!(&c[..9], &[0x4C, 0x8B, 0xC6, 0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(&c[9..], &0x1122_3344_5566_7788u64.to_le_bytes());
    }

    #[test]
    fn an_empty_manager_changes_nothing() {
        let mut r = Releves::new();
        r.relever(&[v(0xa, 1, Some(10))], &[], Vec::new());
        assert_eq!(r.relever(&[], &[], Vec::new()), 0);
        assert_eq!(lu(&r, 1, &[0xa]), [Some(10)]);
    }

    /// The copied prologues are whole instructions, fixed in the patterns, with nothing relative to
    /// RIP: register saves and `sub rsp` / `mov rbx,[rcx+98h]` / `mov rax,[rcx+28h]`.
    #[test]
    fn prologues() {
        for (motif, n) in [(RAZ, RAZ_PROLOGUE), (TRAVAIL, TRAVAIL_PROLOGUE)] {
            assert!(n >= 14, "the jump fits in the copied prologue");
            assert!(pe::pattern(motif)[..n].iter().all(|b| b.is_some()));
        }
        // push / sub rsp, then mov r14,rcx; mov r11 / mov eax / imul, then add r10,r11: whole instructions.
        assert!(QUARTIER_PROLOGUE >= 14 && QUARTIER_DEBUT[QUARTIER_PROLOGUE..] == [0x4C, 0x8B, 0xF1]);
        assert!(CARACTERISTIQUE_PROLOGUE >= 14 && CARACTERISTIQUE_PROLOGUE == CARACTERISTIQUE_DEBUT.len());
        assert_eq!(pe::pattern(RAZ)[RAZ_PROLOGUE..RAZ_PROLOGUE + 3], [Some(0x48), Some(0x8B), Some(0xE9)], "next instruction: mov rbp,rcx");
        assert_eq!(pe::pattern(TRAVAIL)[TRAVAIL_PROLOGUE], Some(0x8B), "next instruction: mov esi,edx");
    }

    /// Le saut refait les deux écritures du jeu, saute la troisième si le drapeau est nul, et l'appel
    /// tient dans les deux écritures remplacées.
    #[test]
    fn other_city_plot_code() {
        let motif = pe::pattern(AUTRE_VILLE);
        let jeu: Vec<u8> = motif[AUTRE_VILLE_ECRITURES as usize..][..AUTRE_VILLE_LEN].iter().map(|b| b.unwrap()).collect();
        let c = code_autre_ville(0x1122_3344_5566_7788);
        assert_eq!(&c[2..10], &0x1122_3344_5566_7788u64.to_le_bytes());
        assert_eq!(&c[13..25], &jeu[..], "the game's two writes, unchanged");
        assert_eq!(c[25..27], [0x74, 6], "the jump skips exactly the +0x51 write");
        assert_eq!(c[27..33], [0x41, 0xC6, 0x44, 0x24, 0x51, 0x00]);
        assert_eq!(c[33], 0xC3);
        let a = appel_autre_ville(-0x10);
        assert_eq!(a[..5], [0xE8, 0xF0, 0xFF, 0xFF, 0xFF]);
        assert_eq!(a.len(), jeu.len());
        // The next instruction reloads rax: mov rax,[rdx+8].
        assert_eq!(motif[AUTRE_VILLE_ECRITURES as usize + AUTRE_VILLE_LEN..][..4], [Some(0x48), Some(0x8B), Some(0x42), Some(0x08)]);
        assert!(0x20 * (7 + 1) + CODE_AUTRE_VILLE_LEN <= 0x1000, "fits in the relay page");
    }

    #[test]
    fn loop_code() {
        let c = code_boucle(0x1234_5678);
        assert_eq!(&c[..14], &[0x48, 0x8B, 0xCB, 0x8B, 0xD7, 0xE8, 0x78, 0x56, 0x34, 0x12, 0x8B, 0xF8, 0xEB, 0x38]);
        assert!(c[14..].iter().all(|&b| b == 0xCC));
        assert_eq!(APPEL_RELAIS, 5);
        // The short jump lands right after the loop body.
        assert_eq!(14 + c[13] as usize, BOUCLE_LEN);
        assert_eq!(pe::pattern(BOUCLE).len(), BOUCLE_LEN);
        assert_eq!(saut(0x1122_3344_5566_7788)[..6], [0xFF, 0x25, 0, 0, 0, 0]);
    }

    /// Les GameCore connus (installé, `binaires_jeu`) : chaque site une fois, aux adresses relevées
    /// pour la 1.0.12.74 (test sauté sans GameCore).
    #[test]
    fn sites_in_known_gamecores() {
        let installed = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\DLC\Expansion2\Binaries\Win64";
        let mut dirs: Vec<String> = vec![installed.to_string()];
        dirs.extend(std::env::var("CIV6_EXE_58_DIR"));
        for d in ["1.0.12.58", "1.0.12.58_gamecore_2024-06-26", "1.0.12.74"] {
            dirs.push(format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/{}"), d));
        }
        let mut seen = 0;
        for dir in dirs {
            let path = std::path::Path::new(&dir).join(crate::noms::GAMECORE);
            let Ok(file) = std::fs::read(&path) else { continue };
            seen += 1;
            let img = pe::Image::file(&file).unwrap();
            let s = locate(&img).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            eprintln!("{}: {s:x?}", path.display());
            // One site missing: `locate` fails, so nothing is placed.
            let mut abime = file.clone();
            let appel = img.at(s.reservations[0].0, 16).unwrap().to_vec();
            let at = abime.windows(16).position(|w| w == &appel[..]).unwrap();
            abime[at] = 0x90;
            let e = locate(&pe::Image::file(&abime).unwrap()).unwrap_err();
            assert!(e.contains("6 au lieu de 7"), "{}: {e}", path.display());
            let nt = u32::from_le_bytes(file[0x3c..0x40].try_into().unwrap()) as usize;
            if u32::from_le_bytes(file[nt + 8..nt + 12].try_into().unwrap()) == 0x6af3_bcb5 {
                let (r12, r13, rdi, r14, rsi) = ([0x4D, 0x8B, 0xC4], [0x4D, 0x8B, 0xC5], [0x4C, 0x8B, 0xC7], [0x4D, 0x8B, 0xC6], [0x4C, 0x8B, 0xC6]);
                let reservations = vec![
                    (0x3de70b, r12),
                    (0x3e136e, r13),
                    (0x3e43be, rdi),
                    (0x3e4ce0, r14),
                    (0x3e4f27, rsi),
                    (0x3e50ce, rsi),
                    (0x3e79c3, rsi),
                ];
                let attendu = Sites {
                    boucle: 0x4814d0,
                    case: 0x3e5010,
                    score: 0x3e78c0,
                    raz: 0x3d91b0,
                    travail: 0x3e2300,
                    reservations,
                    joueur_de: 0x44f00,
                    contrat: 0x4019d0,
                    quartier: 0x3e4e10,
                    caracteristique: 0x3e5d40,
                    autre_ville: 0x3e25f4,
                };
                assert_eq!(s, attendu, "{}", path.display());
            }
        }
        if seen == 0 {
            eprintln!("no GameCore found, test skipped");
        }
    }
}
