//! Hôte seulement : les contrôles de synchro de fin de tour qu'un joueur avait encore en attente en
//! quittant une partie ne sont pas comparés dans la partie suivante.
//!
//! Le gestionnaire des contrôles (`FGameSyncManager`, 0xc8 octets) est créé une fois au démarrage
//! du jeu et détruit à sa fermeture. L'hôte range chaque contrôle reçu d'un client dans une file
//! (données en `+0x40`, nombre en `+0x50`, entrées de 0x68 octets) ; à chaque mise à jour, une boucle
//! passe la file dans l'ordre et appelle le gestionnaire de l'hôte sur chaque entrée
//! (`1407f53d0` en DX11 1.0.12.74, le même que `sync_notes`). Une entrée n'est retirée que si
//! celui-ci rend vrai : le contrôle est traité. Un contrôle d'un tour que l'hôte n'a pas encore
//! atteint reste dans la file.
//!
//! Rien ne vide cette file quand on quitte la partie (`1402831a0` en DX11, « Network manager leaving
//! game ») ni quand une autre commence. Un joueur qui quitte une partie qu'il hébergeait avec des
//! contrôles en attente, puis héberge une autre partie sans relancer le jeu, compare ces contrôles
//! aux archives de la nouvelle partie : écarts imaginaires, réparations envoyées au joueur qui a ce
//! numéro dans la nouvelle partie, objets « d'un seul côté » et rechargement de tout le monde
//! (`reload_all`).
//!
//! **Le correctif.** Au départ d'une partie, le module relève l'empreinte de chaque contrôle encore
//! dans la file : les champs de l'en-tête du message (joueur, contrôle de test…) que la boucle
//! recopie quand elle décale la file, et le nombre d'archives. Quand un contrôle relevé arrive
//! ensuite au gestionnaire, il rend « traité » sans le comparer : la boucle le retire et le détruit
//! comme un contrôle traité. Chaque empreinte relevée ne sert qu'une fois, et le premier contrôle
//! qui n'est pas relevé vide la liste : les contrôles relevés sont en tête de file et sont tous
//! passés avant lui.
//!
//! - **Pas l'adresse des données** : quand une entrée est retirée, la boucle recopie les suivantes
//!   une case plus bas (`1407f0f40`) ; chaque case garde son propre stockage. Une adresse désigne
//!   une case, pas un contrôle.
//! - **Pourquoi une empreinte égale ne trompe pas** : la file est dans l'ordre d'arrivée et la boucle
//!   la parcourt depuis le début. Les contrôles relevés au départ sont devant tout contrôle de la
//!   partie suivante, et passent donc avant lui au gestionnaire. Un contrôle neuf identique à un
//!   contrôle relevé (même partie rechargée, même tour, même joueur) ne peut être pris pour lui
//!   qu'une fois le contrôle relevé consommé : l'empreinte ne sert plus.
//! - **Une seule voie de sortie** : le gestionnaire de l'hôte n'a qu'un appelant (la boucle), la
//!   recopie qu'un seul (la même boucle). Seule la destruction du gestionnaire, à la fermeture du
//!   jeu, retire autrement des entrées.
//! - **Le fil du départ** : quitter la partie par le menu (retour au menu principal) appelle la
//!   fonction de départ sur le fil qui parcourt la file. `Network.LeaveGame`, appelé depuis le Lua de
//!   l'interface en partie, l'appelle sur un autre fil : le jeu ne le fait que depuis le menu
//!   principal, mais un mod peut le faire. Le relevé lit alors la file pendant que la boucle peut la
//!   décaler, et peut se tromper de deux façons. Une empreinte mal lue : son contrôle n'est pas
//!   reconnu et vide la liste ; lui et les contrôles relevés après lui sont comparés, comme sans ce
//!   module. Un contrôle relevé deux fois, recopié une case plus bas avant que la boucle baisse le
//!   nombre d'entrées : l'empreinte en trop reste dans la liste après le passage des vrais
//!   contrôles, jusqu'au premier contrôle de la partie suivante, qui vide la liste. Au pire, ce
//!   premier contrôle est identique à celui relevé deux fois (même partie rechargée, même tour,
//!   même joueur) : il est rendu « traité » sans être comparé. Un seul contrôle sauté. Un contrôle
//!   reçu pendant ce relevé peut aussi agrandir la file, et son ancien tableau être libéré : le
//!   relevé copie la file d'un seul appel qui ne fait pas de faute sur une mémoire rendue
//!   (`ReadProcessMemory` sur le processus), et ne relève rien s'il échoue.
//!
//! Sites, sans table d'adresses, vérifiés à l'installation et par les tests sur les exe :
//! - le départ de la partie : la fonction qui écrit « Network manager leaving game. » dans le
//!   journal du réseau, dont le début est un motif exact (son appel à `__chkstk` est refait dans le
//!   trampoline) ;
//! - le gestionnaire : le pointeur global écrit par sa fonction de création, celle qui alloue
//!   0xc8 octets avec le nom de fichier `FGameSyncManager.h` ;
//! - l'appel du gestionnaire de l'hôte dans la boucle : le motif de `reparation_synchro`, suivi de la
//!   lecture du nombre d'entrées (`[rsi+50h]`) et de leur taille (0x68).
//!
//! L'appel de la boucle est redirigé après tous les autres modules qui le redirigent (`sync_notes`,
//! `reparation_synchro`, `loyaute`…) : ce détour est le premier appelé, et un contrôle périmé
//! n'atteint aucun d'eux. Réglage : `controles_perimes=off` dans `rollover_proxy.cfg` ne pose rien.
//! Windows seulement.

use crate::exe::rd;
use crate::pe::{find_pattern, pattern, Image};
use crate::{log, patch, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[link(name = "kernel32")]
extern "system" {
    fn ReadProcessMemory(process: *mut c_void, base: *const c_void, buffer: *mut c_void, size: usize, read: *mut usize) -> i32;
}

/// Début de la fonction de départ : `push rbp ; push r15 ; mov eax,20e8h ; call __chkstk ;
/// sub rsp,rax ; mov [rsp+2110h],rbx`. Les 14 premiers octets sont recopiés dans le trampoline.
const SIG_DEPART: &str = "40 55 41 57 B8 E8 20 00 00 E8 ?? ?? ?? ?? 48 2B E0 48 89 9C 24 10 21 00 00";
const DEPART_COPIE: usize = 14;
const DEPART_CHKSTK: usize = 9;
const DEPART_TEXTE: &[u8] = b"Network manager leaving game.\r\n";
/// Création du gestionnaire : `mov ecx,0C8h ; call alloc ; test rax,rax ; jz ; mov rcx,rax ;
/// call ctor ; mov [rip+global],rax ; add rsp,38h ; ret`, précédé de `lea r8,[rip+nom du fichier]`.
const SIG_CREATION: &str = "B9 C8 00 00 00 E8 ?? ?? ?? ?? 48 85 C0 74 ?? 48 8B C8 E8 ?? ?? ?? ?? 48 89 05 ?? ?? ?? ?? 48 83 C4 38 C3";
const CREATION_GLOBAL: usize = 23;
const CREATION_FICHIER: &[u8] = b"FGameSyncManager.h";
/// Après l'appel de la boucle : `mov eax,[rsi+50h] ; imul rbp,rax,68h`.
const BOUCLE_TAILLE: &[u8] = &[0x8b, 0x46, 0x50, 0x48, 0x6b, 0xe8, 0x68];

const FILE_DONNEES: usize = 0x40;
const FILE_NOMBRE: usize = 0x50;
const ENTREE: usize = 0x68;
/// Champs de l'en-tête que la boucle recopie en décalant la file : deux octets en `+8`, les mots de
/// `+0xc` à `+0x33` et l'octet `+0x34`, l'octet `+0x38` (contrôle de test). Puis le nombre
/// d'archives de la table en `+0x40` (`+0x54`).
const EN_TETE: [(usize, usize); 3] = [(0x08, 2), (0x0c, 0x29), (0x38, 1)];
const ARCHIVES: usize = 0x54;
const JOUEUR: usize = 0x24;
/// Au-delà, la file est illisible : rien n'est relevé.
const FILE_MAX: u32 = 4096;

type Empreinte = [u8; 48];

/// Empreinte d'un contrôle de la file, lue par `lire(décalage, n)`.
fn empreinte(lire: impl Fn(usize, usize) -> Vec<u8>) -> Empreinte {
    let mut e = [0u8; 48];
    let mut k = 0;
    for (at, n) in EN_TETE.iter().copied().chain([(ARCHIVES, 4)]) {
        let b = lire(at, n);
        e[k..k + n].copy_from_slice(&b[..n]);
        k += n;
    }
    debug_assert_eq!(k, e.len());
    e
}

/// Les contrôles relevés au départ d'une partie, qui n'ont pas encore été rencontrés.
#[derive(Default)]
struct Perimes {
    attendus: Vec<Empreinte>,
}

impl Perimes {
    /// Départ d'une partie : la file entière est périmée, contrôles relevés plus tôt compris.
    fn depart(&mut self, file: Vec<Empreinte>) {
        self.attendus = file;
    }

    /// Un contrôle arrive au gestionnaire : périmé (et consommé) ou non. Rend le nombre restant.
    /// Un contrôle qui n'est pas relevé vide la liste : les contrôles relevés, en tête de file, sont
    /// tous passés avant lui. Avec un relevé exact elle est déjà vide ; ce qui y reste a été lu en
    /// trop pendant un décalage de la file (voir « Le fil du départ ») et n'attend plus rien.
    fn rencontre(&mut self, e: &Empreinte) -> Option<usize> {
        let Some(i) = self.attendus.iter().position(|a| a == e) else {
            self.attendus.clear();
            return None;
        };
        self.attendus.remove(i);
        Some(self.attendus.len())
    }
}

static PERIMES: Mutex<Perimes> = Mutex::new(Perimes { attendus: Vec::new() });
/// Nombre de contrôles relevés et pas encore rencontrés : le cas courant (zéro) ne prend pas le verrou.
static EN_ATTENTE: AtomicUsize = AtomicUsize::new(0);
static GLOBAL: AtomicUsize = AtomicUsize::new(0);
static CONTROLE: AtomicUsize = AtomicUsize::new(0);
static DEPART: AtomicUsize = AtomicUsize::new(0);

fn perimes() -> std::sync::MutexGuard<'static, Perimes> {
    PERIMES.lock().unwrap_or_else(|e| e.into_inner())
}

fn enabled(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("controles_perimes=")).last().map(str::trim) != Some("off")
}

/// Copie de `n` octets en `adresse`, sans faute de page sur une mémoire rendue entre-temps ; `None` si
/// elle n'est pas lisible en entier (voir « Le fil du départ »).
unsafe fn copier(adresse: usize, n: usize) -> Option<Vec<u8>> {
    let mut v = vec![0u8; n];
    let mut lus = 0usize;
    let ok = ReadProcessMemory(win::GetCurrentProcess(), adresse as *const c_void, v.as_mut_ptr().cast(), n, &mut lus);
    (ok != 0 && lus == n).then_some(v)
}

/// Les contrôles dans la file du gestionnaire, maintenant.
unsafe fn file_actuelle() -> Vec<Empreinte> {
    let global = GLOBAL.load(Ordering::Relaxed);
    if global == 0 {
        return Vec::new();
    }
    let gestionnaire = rd::<usize>(global);
    if gestionnaire == 0 {
        return Vec::new();
    }
    let (donnees, nombre) = (rd::<usize>(gestionnaire + FILE_DONNEES), rd::<u32>(gestionnaire + FILE_NOMBRE));
    if donnees == 0 || nombre == 0 || nombre > FILE_MAX {
        return Vec::new();
    }
    let Some(file) = copier(donnees, nombre as usize * ENTREE) else {
        log("stale sync checks: the queue changed while it was read, nothing recorded");
        return Vec::new();
    };
    file.chunks_exact(ENTREE).map(|entree| empreinte(|at, n| entree[at..at + n].to_vec())).collect()
}

type Depart = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
type Controle = unsafe extern "system" fn(usize, usize) -> u64;

/// Remplace le début de la fonction de départ : relève la file, puis le jeu quitte la partie.
unsafe extern "system" fn depart(reseau: usize, a: usize, b: usize, c: usize) -> usize {
    let file = file_actuelle();
    let n = file.len();
    {
        // Le compteur suit la liste sous le verrou : le départ peut croiser la boucle sur un autre fil.
        let mut p = perimes();
        p.depart(file);
        EN_ATTENTE.store(n, Ordering::Relaxed);
    }
    if n > 0 {
        log(&format!(
            "stale sync checks: leaving the game with {n} client check(s) still queued; if they come up in a later game, they are answered as handled without a comparison"
        ));
    }
    let original: Depart = std::mem::transmute(DEPART.load(Ordering::Relaxed));
    original(reseau, a, b, c)
}

/// Remplace l'appel du gestionnaire de l'hôte dans la boucle de la file.
unsafe extern "system" fn controle(gestionnaire: usize, message: usize) -> u64 {
    if EN_ATTENTE.load(Ordering::Relaxed) > 0 {
        let e = empreinte(|at, n| std::slice::from_raw_parts((message + at) as *const u8, n).to_vec());
        let (avant, reste) = {
            let mut p = perimes();
            let avant = p.attendus.len();
            let reste = p.rencontre(&e);
            EN_ATTENTE.store(p.attendus.len(), Ordering::Relaxed);
            (avant, reste)
        };
        let joueur = rd::<i32>(message + JOUEUR);
        match reste {
            Some(reste) => {
                log(&format!(
                    "stale sync checks: player {joueur}'s check from a game left earlier answered as handled, not compared ({reste} left)"
                ));
                return 1;
            }
            None if avant > 0 => log(&format!(
                "stale sync checks: player {joueur}'s check was not noted when the game was left; the {avant} noted check(s) that never came up are dropped"
            )),
            None => {}
        }
    }
    let original: Controle = std::mem::transmute(CONTROLE.load(Ordering::Relaxed));
    original(gestionnaire, message)
}

/// Sites, en adresses relatives à l'image.
#[derive(Debug, PartialEq)]
struct Sites {
    depart: u32,
    chkstk: u32,
    global: u32,
    appel: u32,
}

fn locate(img: &Image) -> Result<Sites, String> {
    let text = img.section(".text").ok_or("no .text")?;
    let code = img.data(&text);
    let unique = |sig: &str, nom: &str| -> Result<u32, String> {
        match find_pattern(code, &pattern(sig))[..] {
            [i] => Ok(text.rva + i as u32),
            ref v => Err(format!("{nom}: {} matches instead of 1", v.len())),
        }
    };
    let depart = img.function_of_string(DEPART_TEXTE)?;
    let debut = img.at(depart, 25).ok_or("leave function unreadable")?;
    if find_pattern(debut, &pattern(SIG_DEPART)) != [0] {
        return Err(format!("leave function {:#x}: unexpected start", depart as u64 + 0x1_4000_0000));
    }
    let chkstk = img.rel32_target(depart + DEPART_CHKSTK as u32).ok_or("leave function: __chkstk unreadable")?;

    // Plusieurs objets de 0xc8 octets : celui dont le nom de fichier est celui du gestionnaire.
    let mut globals = Vec::new();
    for i in find_pattern(code, &pattern(SIG_CREATION)) {
        let at = text.rva + i as u32;
        let Some(lea) = img.at(at - 7, 7) else { continue };
        if lea[..3] != [0x4c, 0x8d, 0x05] {
            continue;
        }
        let nom = (at as i64 + i32::from_le_bytes(lea[3..7].try_into().unwrap()) as i64) as u32;
        let Some(texte) = img.at(nom, 160) else { continue };
        let texte = texte.split(|&b| b == 0).next().unwrap_or(&[]);
        if texte.ends_with(CREATION_FICHIER) {
            let store = at + CREATION_GLOBAL as u32;
            let rel = i32::from_le_bytes(img.at(store + 3, 4).ok_or("manager creation unreadable")?.try_into().unwrap());
            globals.push((store as i64 + 7 + rel as i64) as u32);
        }
    }
    let [global] = globals[..] else {
        return Err(format!("sync manager creation: {} matches instead of 1", globals.len()));
    };

    let appel = unique(crate::reparation_synchro::SIG_CHECK, "queue loop call")? + crate::reparation_synchro::SIG_CHECK_CALL as u32;
    let suite = img.at(appel, 0x40).ok_or("queue loop unreadable")?;
    if !suite.windows(BOUCLE_TAILLE.len()).any(|w| w == BOUCLE_TAILLE) {
        return Err("queue loop: entry count or size not where expected".to_string());
    }
    Ok(Sites { depart, chkstk, global, appel })
}

/// Trampoline du départ : ses 9 premiers octets, puis `call [rip+2] ; jmp +8 ; dq __chkstk` à la
/// place de son `call rel32`.
fn prologue(debut: &[u8], chkstk: u64) -> Vec<u8> {
    let mut p = debut[..DEPART_CHKSTK].to_vec();
    p.extend_from_slice(&[0xff, 0x15, 0x02, 0x00, 0x00, 0x00, 0xeb, 0x08]);
    p.extend_from_slice(&chkstk.to_le_bytes());
    p
}

/// Appelé par DllMain, après tous les modules qui redirigent l'appel de la boucle.
pub unsafe fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("stale sync checks: not installed (actif=off)");
        return;
    }
    if !enabled(&cfg) {
        log("stale sync checks: turned off (controles_perimes=off)");
        return;
    }
    let module = win::GetModuleHandleW(std::ptr::null()) as usize;
    let Some(img) = Image::mapped(module) else { return };
    let s = match locate(&img) {
        Ok(s) => s,
        Err(e) => {
            log(&format!("stale sync checks: unknown exe ({e}), not installed"));
            return;
        }
    };
    let Some(page) = patch::alloc_near(module) else {
        log("stale sync checks: no memory within 2 GB of the exe, not installed");
        return;
    };
    let appel = module + s.appel as usize;
    let Some(rel) = patch::rel32(appel, page) else {
        log("stale sync checks: relay out of range, not installed");
        return;
    };
    // Relais : jmp [rip+0] ; détour. Un saut : le détour a la pile de l'appel d'origine.
    let mut relais = vec![0xff, 0x25, 0, 0, 0, 0];
    relais.extend_from_slice(&(controle as *const () as usize as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(relais.as_ptr(), page as *mut u8, relais.len());

    let at = module + s.depart as usize;
    let debut = std::slice::from_raw_parts(at as *const u8, DEPART_COPIE);
    let tramp = match patch::install_at("leave game", at, &prologue(debut, (module + s.chkstk as usize) as u64), at + DEPART_COPIE, depart as *const () as usize) {
        Ok(t) => t,
        Err(e) => {
            log(&format!("stale sync checks: {e}, not installed"));
            return;
        }
    };
    DEPART.store(tramp, Ordering::Relaxed);
    GLOBAL.store(module + s.global as usize, Ordering::Relaxed);
    // Ce que l'appel atteint maintenant : le gestionnaire du jeu, ou les détours des autres modules.
    CONTROLE.store(crate::motifs::cible_rel32(appel), Ordering::Relaxed);
    patch::write_rel32(appel, rel);
    let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
    log(&format!(
        "stale sync checks: installed (leave {:#x}, manager global {:#x}, queue loop call {:#x})",
        ghidra(s.depart),
        ghidra(s.global),
        ghidra(s.appel)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copie_sans_faute() {
        let b: Vec<u8> = (0..=255).collect();
        assert_eq!(unsafe { copier(b.as_ptr() as usize, b.len()) }, Some(b.clone()));
        assert_eq!(unsafe { copier(0x10, 8) }, None, "page nulle : pas de faute, rien de copié");
    }

    #[test]
    fn setting() {
        assert!(enabled(""));
        assert!(enabled("controles_perimes=on"));
        assert!(!enabled("controles_perimes=off\r\n"));
        assert!(enabled("controles_perimes=off\ncontroles_perimes=on"), "la dernière ligne l'emporte");
    }

    /// Une entrée de file : en-tête, joueur en +0x24, nombre d'archives en +0x54.
    fn entree(joueur: u8, tour: u8, archives: u8) -> Empreinte {
        let mut b = [0u8; ENTREE];
        b[0x18] = 7;
        b[0x24] = joueur;
        b[0x2c] = tour;
        b[0x54] = archives;
        // Hors empreinte : table virtuelle, octets de bourrage, stockage de la table.
        b[0x00] = 0xaa;
        b[0x0a] = 0xbb;
        b[0x48] = 0xcc;
        empreinte(|at, n| b[at..at + n].to_vec())
    }

    #[test]
    fn fingerprint_ignores_slot_storage() {
        let a = entree(1, 50, 30);
        let mut b = [0u8; ENTREE];
        b[0x18] = 7;
        b[0x24] = 1;
        b[0x2c] = 50;
        b[0x54] = 30;
        b[0x48] = 0x11;
        assert_eq!(empreinte(|at, n| b[at..at + n].to_vec()), a, "autre case, même contrôle");
        assert_ne!(entree(2, 50, 30), a, "autre joueur");
        assert_ne!(entree(1, 51, 30), a, "autre tour");
        assert_ne!(entree(1, 50, 31), a, "autre nombre d'archives");
    }

    #[test]
    fn each_queued_check_is_skipped_once() {
        let mut p = Perimes::default();
        let (a, b) = (entree(1, 50, 30), entree(2, 50, 30));
        assert_eq!(p.rencontre(&a), None, "rien de relevé");
        p.depart(vec![a, b, a]);
        assert_eq!(p.rencontre(&a), Some(2));
        assert_eq!(p.rencontre(&b), Some(1));
        assert_eq!(p.rencontre(&a), Some(0), "deux contrôles identiques en file : deux passages");
        assert_eq!(p.rencontre(&a), None, "un contrôle neuf identique, ensuite : comparé");
    }

    #[test]
    fn a_new_departure_replaces_the_list() {
        let mut p = Perimes::default();
        let (a, b) = (entree(1, 50, 30), entree(3, 12, 8));
        p.depart(vec![a]);
        p.depart(vec![b]);
        assert_eq!(p.attendus, vec![b]);
    }

    /// Relevé pendant un décalage de la file : `b` lu deux fois. L'empreinte en trop ne survit pas
    /// au premier contrôle de la partie suivante.
    #[test]
    fn a_fingerprint_noted_twice_is_dropped_at_the_first_new_check() {
        let mut p = Perimes::default();
        let (a, b, neuf) = (entree(1, 50, 30), entree(2, 50, 30), entree(1, 3, 2));
        p.depart(vec![a, b, b]);
        assert_eq!(p.rencontre(&a), Some(2));
        assert_eq!(p.rencontre(&b), Some(1), "la file réelle est vide ; reste l'empreinte en trop");
        assert_eq!(p.rencontre(&neuf), None, "premier contrôle de la partie suivante : comparé");
        assert!(p.attendus.is_empty(), "et la liste est vidée");
        assert_eq!(p.rencontre(&b), None, "un contrôle identique à `b`, plus tard : comparé");
    }

    #[test]
    fn trampoline_redoes_chkstk() {
        let debut = [0x40, 0x55, 0x41, 0x57, 0xb8, 0xe8, 0x20, 0x00, 0x00, 0xe8, 1, 2, 3, 4];
        let p = prologue(&debut, 0x1_40e9_4fd0);
        assert_eq!(&p[..9], &debut[..9]);
        assert_eq!(&p[9..17], &[0xff, 0x15, 2, 0, 0, 0, 0xeb, 8]);
        assert_eq!(&p[17..], &0x1_40e9_4fd0u64.to_le_bytes());
    }

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    /// (départ, __chkstk, global, appel de la boucle) attendus, dans l'ordre de `crate::test_exe`
    /// (1.0.12.74, 1.0.12.58, puis 1.0.12.54 d'Epic Games).
    const EXPECTED: [(&str, (u32, u32, u32, u32)); 6] = [
        ("CivilizationVI_DX12.exe", (0x28_49f0, 0xea_2d70, 0x239_2ee8, 0x7f_9d26)),
        ("CivilizationVI.exe", (0x28_31a0, 0xe9_4fd0, 0x235_b868, 0x7f_8b16)),
        ("CivilizationVI_DX12.exe", (0x27_f170, 0xe9_e030, 0x238_dde8, 0x7f_42b6)),
        ("CivilizationVI.exe", (0x27_db20, 0xe8_fcf0, 0x235_57e8, 0x7f_3d76)),
        ("CivilizationVI_DX12.exe", (0x25_6ab0, 0xe5_ccd0, 0x234_3460, 0x7c_cc56)),
        ("CivilizationVI.exe", (0x25_4da0, 0xe4_e270, 0x230_bde0, 0x7c_9ee6)),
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
            let (depart, chkstk, global, appel) = expected;
            assert_eq!(s, Sites { depart, chkstk, global, appel }, "{path}");
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
