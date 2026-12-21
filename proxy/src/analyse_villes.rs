//! Analyse des villes par l'IA : les notes des bâtiments ne dépendent plus de l'ordre où les fils de
//! travail avancent. Correctif POL à bit (`POL_BIT_ANALYSE_VILLES`, version.rs) : il change la
//! simulation, il n'est appliqué que si tous les joueurs ont le proxy et ce correctif (`pol::bit`), et
//! seulement en réseau. Adresses du GameCore 1.0.12.72 (les mêmes en
//! 1.0.12.58) ; les sites sont cherchés par leurs octets, et trouvés aussi en 1.0.12.74 et en 1.0.12.54
//! (Epic Games).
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
//! Les sites, cherchés par leurs octets dans `.text` (les mêmes en 1.0.12.72, 1.0.12.74 et 1.0.12.54) :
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
//! correctifs POL. La règle (relevés, lectures des tâches, corps des relais) est dans
//! analyse_villes_regle.rs, commune avec le portage macOS (analyse_villes_mac.rs) ; ce fichier
//! trouve et pose les sites du GameCore Windows.

use crate::analyse_villes_regle::{self as regle, Disposition, Jeu};
use crate::{log, pe, pol, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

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

/// Décalages du GameCore Windows (`IA_VILLE` : l'IA de la ville ; `FAUSSE_IA` : jusqu'au nombre des
/// fiches).
const DISPOSITION: Disposition = Disposition {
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
static JEU: Jeu = Jeu { d: &DISPOSITION, valeur, joueur_de, contrat, actif };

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

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

fn actif() -> bool {
    pol::bit(crate::version::POL_BIT_ANALYSE_VILLES) && pol::partie_reseau()
}

/// Meilleur score d'aménagement de la ville, par les fonctions du jeu, comme dans sa boucle.
unsafe fn valeur(ia: usize) -> Option<i32> {
    type Case = unsafe extern "system-unwind" fn(usize, i32, i32, i32) -> usize;
    type Score = unsafe extern "system-unwind" fn(usize, *mut u64, i32, usize) -> *const i32;
    let case: Case = std::mem::transmute(MEILLEURE_CASE.load(Ordering::Relaxed));
    let score: Score = std::mem::transmute(SCORE_CASE.load(Ordering::Relaxed));
    let amelioration = rd::<i32>(ia + DISPOSITION.amelioration);
    let c = case(ia, amelioration, -1, 0);
    if amelioration == -1 || c == 0 {
        return None;
    }
    // Le jeu passe 8 octets de sa pile (`[rsp+80h]`, avant `rsi` sauvé en `+88h`).
    let mut sortie = 0u64;
    Some(rd::<i32>(score(ia, &mut sortie, amelioration, c) as usize))
}

unsafe fn joueur_de(joueur: i32) -> usize {
    let f: unsafe extern "system-unwind" fn(i32) -> usize = std::mem::transmute(JOUEUR_DE.load(Ordering::Relaxed));
    f(joueur)
}

unsafe fn contrat(controle: usize, id: i32) -> usize {
    let f: unsafe extern "system-unwind" fn(usize, i32) -> usize = std::mem::transmute(CONTRAT.load(Ordering::Relaxed));
    f(controle, id)
}

/// Relais du corps de la boucle (`regle::ville`).
unsafe extern "system-unwind" fn ville(noeud: usize, meilleur: i32) -> i32 {
    regle::ville(&JEU, noeud, meilleur)
}

/// Relais d'un contrôle de réservation de l'analyse (IA de contrôle `rcx`, identifiant du contrat `edx`,
/// emplacement `r8`, mis là par le saut du site ; `regle::reservation`).
unsafe extern "system-unwind" fn reservation(controle: usize, id: i32, e: usize) -> usize {
    regle::reservation(&JEU, controle, id, e)
}

type Originale = unsafe extern "system-unwind" fn(usize, usize, usize, usize) -> usize;

unsafe fn lire_fiches(orig: &AtomicUsize, ia: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f: Originale = std::mem::transmute(orig.load(Ordering::Relaxed));
    regle::lire_fiches(&JEU, ia, |ia| f(ia, a2, a3, a4))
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
/// jeu les remet à zéro (`regle::relever`).
unsafe extern "system-unwind" fn raz(g: usize, a2: usize, a3: usize, a4: usize) -> usize {
    if let Some(d) = regle::relever(&JEU, g) {
        log(&format!(
            "city analysis: turn start {}: {} cities recorded, {} reserved plots, {} district views copied, {} outside the array",
            d.remises, d.villes, d.reservees, d.vues, d.hors
        ));
    }
    let f: Originale = std::mem::transmute(RAZ_ORIG.load(Ordering::Relaxed));
    f(g, a2, a3, a4)
}

/// Détour du travail d'une tâche (`regle::travail`).
unsafe extern "system-unwind" fn travail(tache: usize, a2: usize, a3: usize, a4: usize) -> usize {
    let f: Originale = std::mem::transmute(TRAVAIL_ORIG.load(Ordering::Relaxed));
    let journal = |b: &regle::Bilan| {
        log(&format!(
            "city analysis: {} jobs read a turn-start record; {} records made, {} city values read in jobs, {} outside, \
             {} reservations read in jobs, {} other cities' records read in copies",
            b.taches, b.remises, b.lues, b.hors, b.reservations, b.copies
        ))
    };
    regle::travail(&JEU, tache, journal, || f(tache, a2, a3, a4))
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
    let code = code_autre_ville(regle::ECRIRE_51.as_ptr() as usize);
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

/// Nouvelle partie (`regle::reset`).
pub fn reset() {
    regle::reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservation_jump() {
        let c = code_reservation([0x4C, 0x8B, 0xC6], 0x1122_3344_5566_7788);
        assert_eq!(&c[..9], &[0x4C, 0x8B, 0xC6, 0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(&c[9..], &0x1122_3344_5566_7788u64.to_le_bytes());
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
        for d in ["1.0.12.58", "1.0.12.58_gamecore_2024-06-26", "1.0.12.74", "1.0.12.54"] {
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
