//! Numéros des objets des conteneurs à places de GameCore (unités, formations, villes, quartiers, IA
//! de ville, opérations, arbres de comportement…). Correctif POL : il change la simulation, il n'est
//! appliqué que si tous les joueurs ont le proxy (voir `pol`), et seulement en réseau.
//!
//! Le numéro d'un objet est sa place, avec au-dessus un numéro de série : un compteur du conteneur
//! (`+0x28`), qui avance de `0x10000` à chaque objet pris, quelle que soit la place (`180563070` pour
//! les arbres). Une place donnée au chargement ou par la création sur place ne le fait pas avancer.
//! Un objet créé d'un seul côté, même détruit ensuite par la réparation sur place, laisse donc le
//! compteur de cette machine en avance pour toute la partie : chaque nouvel objet de ce conteneur y
//! prend un autre numéro que chez l'hôte (même place, autre série), le contrôle suivant le trouve
//! d'un seul côté, et la réparation recommence. Le compteur n'est pas dans l'instantané de
//! synchronisation, seulement dans la sauvegarde.
//!
//! Avec les correctifs POL, en réseau, la série d'un nouvel objet est au moins une base tirée du tour
//! de jeu, [`PAR_TOUR`] séries par tour : la série suivante, ou la base du tour si elle est plus
//! grande. Deux machines dont les compteurs ont divergé retrouvent la même série au premier objet
//! d'un tour dont la base dépasse les deux compteurs : le tour suivant, si aucune n'a pris plus de
//! [`PAR_TOUR`] objets dans ce conteneur en un tour, sinon quelques tours plus tard. Les numéros
//! restent croissants dans le temps, comme dans le jeu d'origine. La base s'arrête au tour
//! [`DERNIER_TOUR`], sous `0x4000` : un numéro garde son bit de signe à zéro bien au-delà, comme dans
//! le jeu d'origine. Après ce tour, la série suit le compteur. Sans les correctifs POL, rien ne change.
//!
//! Les quinze prises de place (une par type de conteneur) finissent par les mêmes octets (conteneur
//! `rbx`, place `edi`), relevés sur 1.0.12.72 et 1.0.12.74 et cherchés dans `.text`. Les dix premiers
//! (`add [rbx+28h],10000h ; mov eax,[rbx+28h]`) deviennent l'appel d'un relais qui passe `rbx` à
//! [`numero`] et rend le compteur dans `eax`, puis un `nop` ; le `or eax,edi` qui suit reste. Vient
//! ensuite l'épilogue (`add rsp`, `pop`, `ret`) : ni `rcx`, ni `rdx`, ni `r8` à `r11` ne servent
//! après, ni les drapeaux de l'`add` (le `or` refait les siens).
//!
//! Le tour est celui du jeu (une globale, `180b8aa68` sur 1.0.12.72), que lisent l'IA et le journal des
//! opérations d'unités, trouvé par celle des deux fonctions Lua `GetCurrentGameTurn` qui le lit. L'autre
//! lit une copie (le cœur de GameCore, sa méthode `+0x28`, le champ `+0x34`) qui ne suit qu'ensuite :
//! au début de chaque tour, sur chaque machine, elle donne encore le tour d'avant aux premiers objets.
//! Lue pour la base, elle avait donné à un client le tour d'avant à la fondation d'une ville, et sa
//! ville prenait une autre série que chez l'hôte.
//!
//! Au lancement d'une partie sauvegardée, ses objets passent par ces prises, au tour chargé, sur toutes
//! les machines à la fois. Un rechargement ou un retour dans la partie les lit sans elles.

use crate::{log, pe, pol, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

/// `add dword [rbx+28h],10000h ; mov eax,[rbx+28h] ; or eax,edi`.
const PRISE: [u8; 12] = [0x81, 0x43, 0x28, 0x00, 0x00, 0x01, 0x00, 0x8B, 0x43, 0x28, 0x0B, 0xC7];
/// Octets remplacés : l'`add` et le `mov`.
const REMPLACES: usize = 10;
/// Une par type de conteneur.
const SITES: usize = 15;

const POOL_SERIE: usize = 0x28;
/// Séries réservées à chaque tour.
pub const PAR_TOUR: u32 = 16;
/// Dernier tour qui a une base : la plus haute reste sous `0x4000`.
pub const DERNIER_TOUR: i32 = (0x4000 / PAR_TOUR) as i32 - 1;

/// Sites remplacés, pour remettre leurs octets d'origine au déchargement.
static POSES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// Lecture du tour : globale du jeu, place du tour dans le jeu.
static JEU: AtomicUsize = AtomicUsize::new(0);
static CHAMP: AtomicUsize = AtomicUsize::new(0);
/// Séries relevées à la base du tour depuis le début de la partie.
static RELEVEES: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 5;

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

unsafe fn wr<T: Copy>(at: usize, v: T) {
    std::ptr::write_unaligned(at as *mut T, v)
}

/// Le compteur après une prise de place : une série de plus, et avec la règle (`tour` donné) au moins
/// la base de ce tour.
pub fn suivant(ancien: u32, tour: Option<i32>) -> u32 {
    let serie = ((ancien >> 16) + 1) & 0xffff;
    let serie = match tour {
        Some(t) if (0..=DERNIER_TOUR).contains(&t) => serie.max(t as u32 * PAR_TOUR),
        _ => serie,
    };
    (serie << 16) | (ancien & 0xffff)
}

/// Le tour du jeu ; rien tant que le jeu n'existe pas.
unsafe fn tour() -> Option<i32> {
    let globale = JEU.load(Ordering::Relaxed);
    if globale == 0 {
        return None;
    }
    let jeu = rd::<usize>(globale);
    if jeu == 0 {
        return None;
    }
    Some(rd::<i32>(jeu + CHAMP.load(Ordering::Relaxed)))
}

/// À la place de l'`add` et du `mov` : le compteur du conteneur après cette prise, rendu dans `eax`.
unsafe extern "system" fn numero(conteneur: usize) -> u32 {
    let ancien = rd::<u32>(conteneur + POOL_SERIE);
    let t = if pol::actifs() && pol::partie_reseau() { tour() } else { None };
    let nouveau = suivant(ancien, t);
    if nouveau != suivant(ancien, None) {
        let n = RELEVEES.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= MAX_LOGS {
            log(&format!(
                "numéros : série {:#x} relevée à {:#x}, base du tour {} ({n})",
                ((ancien >> 16) + 1) & 0xffff,
                nouveau >> 16,
                t.unwrap_or(-1)
            ));
        }
    }
    wr::<u32>(conteneur + POOL_SERIE, nouveau);
    nouveau
}

/// Relais : aligne la pile, passe `rbx` à `numero` et revient au site, le compteur dans `eax`.
fn relais(cible: usize) -> Vec<u8> {
    let mut code = vec![
        0x41, 0x54, // push r12
        0x49, 0x89, 0xE4, // mov r12,rsp
        0x48, 0x83, 0xE4, 0xF0, // and rsp,-16
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0x48, 0x89, 0xD9, // mov rcx,rbx
        0xFF, 0x15, 0x06, 0x00, 0x00, 0x00, // call [rip+6]
        0x4C, 0x89, 0xE4, // mov rsp,r12
        0x41, 0x5C, // pop r12
        0xC3, // ret
    ];
    code.extend_from_slice(&(cible as u64).to_le_bytes());
    code
}

/// Les dix octets d'un site : `call relais`, puis un `nop` de cinq octets.
fn remplacement(rel: i32) -> [u8; REMPLACES] {
    let mut o = [0x0F, 0x1F, 0x44, 0x00, 0x00, 0x0F, 0x1F, 0x44, 0x00, 0x00];
    o[0] = 0xE8;
    o[1..5].copy_from_slice(&rel.to_le_bytes());
    o
}

/// Où lire le tour : (globale du jeu, place du tour dans le jeu), en adresses relatives, d'après la
/// fonction Lua `GetCurrentGameTurn` qui lit le jeu (l'autre lit la copie, elle est écartée par sa forme).
fn lecture_du_tour(image: &pe::Image) -> Result<(u32, usize), String> {
    let noms = image.find(".rdata", b"GetCurrentGameTurn\0");
    let [nom] = noms[..] else {
        return Err(format!("« GetCurrentGameTurn » : {} occurrences au lieu de 1", noms.len()));
    };
    // `mov rcx,[rip+jeu]` puis `call tour`, le tour rendu par `mov eax,[rcx+champ]`.
    let lua = pe::pattern("40 53 48 83 EC 20 48 8B D9 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 53 48");
    let champ = pe::pattern("8B 81 ?? ?? ?? ?? C3");
    let correspond = |rva: u32, m: &[Option<u8>]| image.at(rva, m.len()).is_some_and(|b| !pe::find_pattern(b, m).is_empty());
    let mut trouves = Vec::new();
    for r in image.lea_refs(nom) {
        // La fonction est posée juste avant son nom : `lea rdx,[rip+fonction]`, quelques instructions plus haut.
        let Some(avant) = image.at(r.saturating_sub(0x30), 0x30) else { continue };
        let Some(i) = (0..=avant.len() - 7).rev().find(|&i| avant[i..i + 3] == [0x48, 0x8D, 0x15]) else { continue };
        let lea = r - 0x30 + i as u32;
        let f = (lea as i64 + 7 + i32::from_le_bytes(avant[i + 3..i + 7].try_into().unwrap()) as i64) as u32;
        if !correspond(f, &lua) {
            continue;
        }
        let Some(t) = image.rel32_target(f + 16).filter(|&t| correspond(t, &champ)) else { continue };
        let disp = i32::from_le_bytes(image.at(f + 12, 4).unwrap().try_into().unwrap());
        let jeu = (f as i64 + 16 + disp as i64) as u32;
        trouves.push((jeu, u32::from_le_bytes(image.at(t + 2, 4).unwrap().try_into().unwrap()) as usize));
    }
    trouves.dedup();
    match trouves[..] {
        [t] => Ok(t),
        _ => Err(format!("lecture du tour : {} forme(s) de GetCurrentGameTurn reconnue(s) au lieu de 1", trouves.len())),
    }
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

/// Sans site posé, la machine n'applique pas cette règle : elle ne doit pas annoncer les correctifs POL.
fn sans_pol(raison: &str) {
    crate::STATUS.fetch_and(!crate::ST_POL, Ordering::Relaxed);
    log(&format!("numéros : {raison}, aucune prise de place remplacée (correctifs POL indisponibles)"));
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    let Some(image) = pe::Image::mapped(base) else {
        return sans_pol("image de GameCore illisible");
    };
    let (jeu, champ) = match lecture_du_tour(&image) {
        Ok(t) => t,
        Err(e) => return sans_pol(&e),
    };
    let sites: Vec<usize> = image.find(".text", &PRISE).into_iter().map(|r| base + r as usize).collect();
    if sites.len() != SITES {
        return sans_pol(&format!("{} prise(s) de place trouvée(s), {SITES} attendues", sites.len()));
    }
    let Some(stub) = crate::patch::alloc_near(base) else {
        return sans_pol("pas de mémoire à moins de 2 Go de GameCore");
    };
    JEU.store(base + jeu as usize, Ordering::Relaxed);
    CHAMP.store(champ, Ordering::Relaxed);
    let code = relais(numero as *const () as usize);
    std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
    let Some(rels) = sites.iter().map(|&s| crate::patch::rel32(s, stub)).collect::<Option<Vec<i32>>>() else {
        return sans_pol("relais hors de portée");
    };
    let mut poses = POSES.lock().unwrap_or_else(|e| e.into_inner());
    for (&s, rel) in sites.iter().zip(rels) {
        if !ecrire(s, &remplacement(rel)) {
            // Les prises déjà remplacées restent : elles suivent la même règle.
            drop(poses);
            return sans_pol(&format!("écriture impossible en {s:#x}"));
        }
        poses.push(s);
    }
    log(&format!(
        "numéros : {SITES} prises de place remplacées, série au moins à la base du tour ({PAR_TOUR} par tour ; tour lu en {jeu:#x}, champ +{champ:#x}) (POL, en réseau)"
    ));
}

/// Le proxy est déchargé alors que l'originale reste en mémoire : on remet les octets d'origine.
pub unsafe fn on_proxy_unload() {
    let mut poses = POSES.lock().unwrap_or_else(|e| e.into_inner());
    for s in poses.drain(..) {
        ecrire(s, &PRISE[..REMPLACES]);
    }
    JEU.store(0, Ordering::Relaxed);
}

/// Nouvelle partie : les journaux recommencent.
pub fn reset() {
    RELEVEES.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sans la règle : une série de plus, comme le jeu. Avec : au moins la base du tour.
    #[test]
    fn next_serial() {
        assert_eq!(suivant(0x0007_0000, None), 0x0008_0000);
        assert_eq!(suivant(0xFFFF_0000, None), 0);
        assert_eq!(suivant(0x0007_0000, Some(10)), 160 << 16);
        assert_eq!(suivant((200 << 16) | 5, Some(10)), (201 << 16) | 5);
        // Au-delà du dernier tour, ou sans tour lisible : comme le jeu.
        assert_eq!(suivant(0x0007_0000, Some(DERNIER_TOUR + 1)), 0x0008_0000);
        assert_eq!(suivant(0x0007_0000, Some(-1)), 0x0008_0000);
        assert_eq!(suivant(0, Some(DERNIER_TOUR)), (DERNIER_TOUR as u32 * PAR_TOUR) << 16);
        assert!(suivant(0, Some(DERNIER_TOUR)) < 0x4000_0000);
    }

    /// Le cas du rechargement : au tour 147, le client prend deux objets de plus que l'hôte dans un
    /// conteneur (détruits ensuite par la réparation). Au premier objet du tour 148, les deux prennent
    /// la même série, et la gardent ensemble.
    #[test]
    fn counters_meet_again_at_the_next_turn() {
        let (mut hote, mut client) = (0u32, 0u32);
        for _ in 0..3 {
            hote = suivant(hote, Some(147));
            client = suivant(client, Some(147));
        }
        client = suivant(suivant(client, Some(147)), Some(147));
        assert_ne!(hote, client);
        hote = suivant(hote, Some(148));
        client = suivant(client, Some(148));
        assert_eq!(hote, client);
        for _ in 0..5 {
            hote = suivant(hote, Some(148));
            client = suivant(client, Some(148));
        }
        assert_eq!(hote, client);
        // Croissants dans le temps.
        assert!(suivant(hote, Some(149)) > hote);
    }

    /// Le relais appelle `numero` par `[rip+6]` (l'adresse suit le `ret`) ; le site garde le `or`.
    #[test]
    fn stub_and_site_bytes() {
        let r = relais(0x1122_3344_5566_7788);
        let call = r.windows(2).position(|w| w == [0xFF, 0x15]).unwrap();
        let apres = call + 6;
        let disp = i32::from_le_bytes(r[call + 2..call + 6].try_into().unwrap()) as usize;
        assert_eq!(u64::from_le_bytes(r[apres + disp..apres + disp + 8].try_into().unwrap()), 0x1122_3344_5566_7788);
        assert_eq!(r[apres + disp - 1], 0xC3);
        let s = remplacement(0x10);
        assert_eq!(s, [0xE8, 0x10, 0, 0, 0, 0x0F, 0x1F, 0x44, 0x00, 0x00]);
        assert_eq!(&PRISE[REMPLACES..], &[0x0B, 0xC7]);
    }

    /// Le GameCore installé a les quinze prises et la lecture du tour (globale du jeu, tour +C0h) ;
    /// un autre aussi, nommé par `CIV6_GAMECORE_AUTRE`.
    #[test]
    fn sites_and_turn_in_installed_gamecores() {
        let mut vus = 0;
        let autre = std::env::var("CIV6_GAMECORE_AUTRE").ok();
        for chemin in std::iter::once(crate::patch::tests::installed_gamecore()).chain(autre) {
            let Ok(octets) = std::fs::read(&chemin) else { continue };
            let image = pe::Image::file(&octets).unwrap();
            assert_eq!(image.find(".text", &PRISE).len(), SITES, "{chemin}");
            let (jeu, champ) = lecture_du_tour(&image).unwrap_or_else(|e| panic!("{chemin}: {e}"));
            assert!(jeu != 0 && champ == 0xc0, "{chemin}: {jeu:#x} +{champ:#x}");
            vus += 1;
        }
        if vus == 0 {
            eprintln!("GameCore missing, test skipped");
        }
    }
}
