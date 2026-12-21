//! Les listes d'écouteurs d'un événement `LuaEvents` (`LuaEvents.X`, et les événements faits par
//! `LuaEvent()`) appelées dans l'ordre où elles ont été créées, le même sur toutes les machines, tant
//! que les correctifs POL sont actifs en partie réseau (`ecouteurs_lua=on`, par défaut). Exes
//! 1.0.12.58, 1.0.12.74 et 1.0.12.54 (Epic Games), DX11 et DX12 : sites trouvés par motif (test
//! `sites_in_installed_exes`) ; les adresses citées ici sont celles de l'exe DX11 1.0.12.74.
//!
//! Un événement `LuaEvents` est une table partagée par les contextes Lua, aux valeurs faibles
//! (`__mode = "v"`). Chaque contexte qui touche l'événement y range sa propre liste : la fonction que
//! l'exe inscrit sous le nom `LuaOnlyEvent::lCreate` (`140977660`) crée cette liste et la range à
//! l'indice `#t + 1` de la table partagée (`hks_obj_objlen`). `Add` (`1409774d0`) range ensuite les
//! écouteurs du contexte dans sa liste, à `#B + 1`. L'appel de l'événement (`140977850`) parcourt la
//! table partagée avec `next` (`hks_obj_next`) et appelle les écouteurs de chaque liste.
//!
//! Quand un contexte disparaît, plus rien ne tient sa liste : le ramasse-miettes la retire de la
//! table partagée et y laisse un trou, au moment où il passe, qui n'est pas le même d'une machine à
//! l'autre. `#t` peut alors rendre n'importe quelle frontière de la table, et la liste d'un nouveau
//! contexte prendre une place libérée, avant des listes créées plus tôt. `next` suit en plus l'ordre
//! de la table en mémoire (partie tableau, puis partie de hachage), qui dépend de tout ce que la table
//! a vu. Deux machines peuvent donc appeler les listes d'un même événement dans des ordres
//! différents ; si des écouteurs de deux contextes changent la partie au même événement, elle diverge.
//!
//! Ce module redirige ces deux appels, et seulement ceux-là : `locate` part du nom
//! `LuaOnlyEvent::lCreate`, et l'appel de l'événement doit être celui des listes qu'elle crée. Les
//! `Events.X` du moteur ont leur propre inscription et ne parcourent pas de table avec `next` ; les
//! `GameEvents` rangent et parcourent les leurs comme `LuaEvents`, mais par d'autres appels, qui
//! gardent l'ordre du jeu. La création range la nouvelle liste après le plus grand indice de la
//! table, et l'appel de l'événement parcourt les indices dans l'ordre croissant : les listes sont
//! appelées dans l'ordre de leur création, et dans chaque liste les écouteurs gardent l'ordre du jeu.
//! Une table dont une clé n'est pas un entier positif garde le chemin d'origine. Chaque pas relit
//! toute la table et prend le plus petit indice après celui du pas d'avant : une liste créée pendant
//! l'appel de l'événement passe à la fin du même parcours. Une liste que le ramasse-miettes retire
//! avant son tour n'est pas appelée, à un moment propre à chaque machine, comme avant. Un appel coûte
//! n² lectures pour n listes, peu de chose pour les quelques dizaines de contextes d'une partie.
//!
//! Correctif POL à bit (`POL_BIT_ECOUTEURS_LUA`, version.rs) : il change l'ordre dans lequel des
//! scripts agissent sur la partie, donc seulement quand `salon::pol_bit` le dit en partie réseau (tous
//! les humains ont cette version et ce correctif ; sur Mac, macos_ecouteurs_lua.rs, avec la même règle,
//! ecouteurs_lua_regle.rs). En solo, en
//! hotseat et en PlayByCloud, les deux appels vont à l'original, comme hors POL. Une machine où il ne
//! se pose pas (exe inconnu, appel non redirigé, `ecouteurs_lua=off`) garderait l'ordre du jeu
//! pendant que les autres suivent celui-ci : elle n'annonce pas les correctifs POL
//! (`salon::retirer_pol`). Pas de réglage joueur : seuls les builds de diagnostic (feature `diag`)
//! lisent `ecouteurs_lua=on|off` dans `rollover_proxy.cfg`. Journal : `Lua listeners: ...`.

use crate::ecouteurs_lua_regle::{self as regle, Objet, Pas};
use crate::pe::{find_pattern, pattern, Image};
use crate::{exe, log, motifs, win};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Le nom sous lequel l'exe inscrit la création d'une liste (`lea r9,[nom]`, puis à moins de
/// `NOM_FONCTION_MAX` octets `lea rdx,[fonction]`, avant `hks_pushnamedcclosure`). Pas
/// `Image::function_of_string` : ce nom est aussi la fin de `LuaSystem::LuaOnlyEvent::lCreate`, et le
/// `lea` est dans la fonction qui inscrit, pas dans la création.
const CREATION: &[u8] = b"LuaOnlyEvent::lCreate";
const LEA_RDX: [u8; 3] = [0x48, 0x8d, 0x15];
const NOM_FONCTION_MAX: usize = 0x20;
/// Début de la création examiné : l'inscription y est (`+14h` dans l'exe DX11).
const CREATION_MAX: usize = 0x80;
/// L'inscription : `mov rax,[rcx+50h] ; mov rdi,rcx ; mov rdx,[rax-8] ; add rdx,30h ; call objlen ;
/// xor r8d,r8d ; xor edx,edx ; mov rcx,rdi ; mov rbx,rax ; call createtable`.
const INSCRIPTION: &str = "48 8B 41 50 48 8B F9 48 8B 50 F8 48 83 C2 30 E8 ?? ?? ?? ?? 45 33 C0 33 D2 48 8B CF 48 8B D8 E8";
const INSCRIPTION_APPEL: usize = 15;
/// L'appel de l'événement : clé nil poussée, `call next(L, table, [top-1], [top])`, puis le test de
/// fin (`test byte [rbx-10h],0Fh`, la clé nil).
const PARCOURS: &str = "48 8B 5E 48 48 8B CE 48 8B 46 50 4C 8B CB 4C 8D 43 F0 48 8B 50 F8 48 83 C2 30 E8 ?? ?? ?? ?? \
                        4C 8D 73 10 4C 89 76 48 F6 43 F0 0F";
const PARCOURS_APPEL: usize = 26;
const HKS: &str = "HavokScript_FinalRelease.dll";
const OBJLEN: &str = "hks_obj_objlen";
const NEXT: &str = "hks_obj_next";

type Taille = unsafe extern "system-unwind" fn(usize, *const Objet) -> usize;
type Suivant = unsafe extern "system-unwind" fn(usize, *const Objet, *mut Objet, *mut Objet);

static TAILLE: AtomicUsize = AtomicUsize::new(0);
static SUIVANT: AtomicUsize = AtomicUsize::new(0);
static LOGS: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 20;

fn log_limited(msg: &str) {
    if LOGS.fetch_add(1, Ordering::Relaxed) < MAX_LOGS {
        log(&format!("Lua listeners: {msg}"));
    }
}

/// Le réglage `ecouteurs_lua` dans le texte des réglages (dernière occurrence ; `on` par défaut).
pub fn enabled(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("ecouteurs_lua=")).last().map_or(true, |v| v.trim() != "off")
}

fn actif() -> bool {
    crate::salon::pol_bit(crate::version::POL_BIT_ECOUTEURS_LUA) && crate::salon::partie_reseau()
}

/// Remplace `#t` quand la création range une nouvelle liste (`regle::taille`).
unsafe extern "system-unwind" fn taille(l: usize, t: *const Objet) -> usize {
    let origine: Taille = std::mem::transmute::<usize, Taille>(TAILLE.load(Ordering::Relaxed));
    let n = origine(l, t);
    if actif() {
        let next: Suivant = std::mem::transmute::<usize, Suivant>(SUIVANT.load(Ordering::Relaxed));
        let (m, ecart) = regle::taille(n, |k, v| next(l, t, k, v));
        if let Some(listes) = ecart {
            log_limited(&format!("a context's new list for an event goes to index {} after the last one, not to a hole at {} ({} lists)", m + 1, n + 1, listes));
        }
        return m;
    }
    n
}

/// Remplace `next` dans le parcours des listes d'un événement (`regle::suivant`).
unsafe extern "system-unwind" fn suivant(l: usize, t: *const Objet, k: *mut Objet, v: *mut Objet) {
    let origine: Suivant = std::mem::transmute::<usize, Suivant>(SUIVANT.load(Ordering::Relaxed));
    if actif() {
        if let Pas::Fait { desordre } = regle::suivant(k, v, |a, b| origine(l, t, a, b)) {
            if let Some(listes) = desordre {
                log_limited(&format!("an event's {listes} lists called in the order they were made, not the table's"));
            }
            return;
        }
    }
    origine(l, t, k, v)
}

/// En adresses relatives : la création d'une liste, les deux appels, et l'entrée de la table
/// d'imports que vise leur saut.
#[derive(Debug, PartialEq)]
pub struct Sites {
    pub creation: u32,
    pub inscription: u32,
    pub objlen: u32,
    pub parcours: u32,
    pub next: u32,
}

/// L'appel en `at`, et l'entrée de la table d'imports qu'atteint son saut (`jmp [rip+x]`).
fn appel_import(img: &Image, at: u32, quoi: &str) -> Result<u32, String> {
    let saut = img.rel32_target(at).ok_or(format!("{quoi}: unreadable call"))?;
    let b = img.at(saut, 6).ok_or(format!("{quoi}: unreadable jump"))?;
    if b[..2] != [0xff, 0x25] {
        return Err(format!("{quoi}: the call does not go to an import"));
    }
    Ok((saut as i64 + 6 + i32::from_le_bytes(b[2..6].try_into().unwrap()) as i64) as u32)
}

/// La création d'une liste : la fonction inscrite sous le nom `CREATION`.
fn creation(img: &Image) -> Result<u32, String> {
    let mut aiguille = vec![0];
    aiguille.extend_from_slice(CREATION);
    aiguille.push(0);
    let noms = img.find(".rdata", &aiguille);
    let [nom] = noms[..] else {
        return Err(format!("LuaOnlyEvent::lCreate: {} names instead of 1", noms.len()));
    };
    let refs = img.lea_refs(nom + 1);
    let mut fonctions = Vec::new();
    for &r in &refs {
        let b = img.at(r, NOM_FONCTION_MAX + 7).ok_or("LuaOnlyEvent::lCreate: unreadable registration")?;
        let k = (0..NOM_FONCTION_MAX).find(|&k| b[k..k + 3] == LEA_RDX).ok_or("LuaOnlyEvent::lCreate: registration without a function")?;
        fonctions.push((r as i64 + k as i64 + 7 + i32::from_le_bytes(b[k + 3..k + 7].try_into().unwrap()) as i64) as u32);
    }
    fonctions.sort_unstable();
    fonctions.dedup();
    match fonctions[..] {
        [f] if img.function_start(f) == Some(f) => Ok(f),
        _ => Err(format!("LuaOnlyEvent::lCreate: {} registrations naming {} functions", refs.len(), fonctions.len())),
    }
}

/// L'appel de l'événement en `parcours` est-il celui des listes de la création ? Sa fonction n'est
/// désignée que depuis des fonctions que seule la création appelle (`140977330`, qui pose les
/// méthodes d'une liste).
fn des_listes_de(img: &Image, parcours: u32, creation: u32) -> bool {
    let Some(f) = img.function_start(parcours) else { return false };
    let refs = img.lea_refs(f);
    !refs.is_empty()
        && refs.iter().all(|&r| {
            img.function_start(r).is_some_and(|h| {
                let appels = img.rel32_sites(h);
                !appels.is_empty() && appels.iter().all(|&(s, _)| img.function_start(s) == Some(creation))
            })
        })
}

pub fn locate(img: &Image) -> Result<Sites, String> {
    let creation = creation(img)?;
    let corps = img.at(creation, CREATION_MAX).ok_or("LuaOnlyEvent::lCreate: unreadable")?;
    let inscription = match find_pattern(corps, &pattern(INSCRIPTION))[..] {
        [h] => creation + (h + INSCRIPTION_APPEL) as u32,
        ref hits => return Err(format!("list creation: {} matches in LuaOnlyEvent::lCreate instead of 1", hits.len())),
    };
    let text = img.section(".text").ok_or(".text not found")?;
    let appels: Vec<u32> = find_pattern(img.data(&text), &pattern(PARCOURS))
        .into_iter()
        .map(|h| text.rva + (h + PARCOURS_APPEL) as u32)
        .filter(|&p| des_listes_de(img, p, creation))
        .collect();
    let [parcours] = appels[..] else {
        return Err(format!("event call: {} matches for LuaOnlyEvent::lCreate's lists instead of 1", appels.len()));
    };
    Ok(Sites {
        creation,
        inscription,
        objlen: appel_import(img, inscription, "list creation")?,
        parcours,
        next: appel_import(img, parcours, "event call")?,
    })
}

/// Sans ce correctif, cette machine garderait l'ordre du jeu pendant que les autres suivent celui-ci :
/// elle n'annonce pas les correctifs POL.
fn sans_pol(raison: &str) {
    crate::salon::retirer_pol(&format!("ordre des écouteurs LuaEvents non posé ({raison})"));
    log(&format!("Lua listeners: not installed ({raison}), POL fixes not announced"));
}

/// Appelé par DllMain : aucun code de l'exe n'a encore tourné.
pub fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("Lua listeners: not installed (actif=off)");
        return;
    }
    // Correctif POL sans réglage joueur : `ecouteurs_lua=off` n'est lu que par les builds de diagnostic.
    if cfg!(feature = "diag") && !enabled(&cfg) {
        return sans_pol("ecouteurs_lua=off");
    }
    unsafe {
        let module = win::GetModuleHandleW(std::ptr::null()) as usize;
        let Some(img) = Image::mapped(module) else {
            return sans_pol("unreadable exe image");
        };
        let s = match locate(&img) {
            Ok(s) => s,
            Err(e) => return sans_pol(&format!("unknown exe: {e}")),
        };
        let at = |r: u32| module + r as usize;
        for (slot, f) in [(s.objlen, OBJLEN), (s.next, NEXT)] {
            if exe::iat_slot(module, HKS, f) != Some(at(slot)) {
                return sans_pol(&format!("the call does not go to {HKS}!{f}"));
            }
        }
        let fn_inscription = motifs::cible_rel32(at(s.inscription));
        let fn_parcours = motifs::cible_rel32(at(s.parcours));
        TAILLE.store(fn_inscription, Ordering::Relaxed);
        SUIVANT.store(fn_parcours, Ordering::Relaxed);
        if let Err(e) = motifs::rediriger_appel(at(s.inscription), taille as Taille as usize) {
            return sans_pol(&e);
        }
        if let Err(e) = motifs::rediriger_appel(at(s.parcours), suivant as Suivant as usize) {
            // Sans le parcours, l'inscription seule ne change que des indices : défaite.
            if let Some(rel) = crate::patch::rel32(at(s.inscription), fn_inscription) {
                crate::patch::write_rel32(at(s.inscription), rel);
            }
            return sans_pol(&e);
        }
        let ghidra = |r: u32| r as u64 + 0x1_4000_0000;
        log(&format!(
            "Lua listeners: LuaEvents lists called in the order they were made while the POL fixes are on in network games (list creation call {:#x}, event call {:#x})",
            ghidra(s.inscription),
            ghidra(s.parcours)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting() {
        assert!(enabled(""));
        assert!(!enabled("ecouteurs_lua=off\n"));
        assert!(enabled("ecouteurs_lua=off\necouteurs_lua=on\n"));
    }

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    /// Sites attendus, dans l'ordre de `crate::test_exe` (1.0.12.74, 1.0.12.58 puis 1.0.12.54
    /// d'Epic Games ; DX12 puis DX11).
    const EXPECTED: [(&str, Sites); 6] = [
        ("CivilizationVI_DX12.exe", Sites { creation: 0x98_6120, inscription: 0x98_6143, objlen: 0xfa_6430, parcours: 0x98_636c, next: 0xfa_63d8 }),
        ("CivilizationVI.exe", Sites { creation: 0x97_7660, inscription: 0x97_7683, objlen: 0xf9_7430, parcours: 0x97_78ac, next: 0xf9_73d8 }),
        ("CivilizationVI_DX12.exe", Sites { creation: 0x97_fd80, inscription: 0x97_fda3, objlen: 0xfa_1428, parcours: 0x97_ffcc, next: 0xfa_13d0 }),
        ("CivilizationVI.exe", Sites { creation: 0x97_2c20, inscription: 0x97_2c43, objlen: 0xf9_1428, parcours: 0x97_2e6c, next: 0xf9_13d0 }),
        ("CivilizationVI_DX12.exe", Sites { creation: 0x93_fc10, inscription: 0x93_fc33, objlen: 0xf6_15e0, parcours: 0x93_fe5c, next: 0xf6_1578 }),
        ("CivilizationVI.exe", Sites { creation: 0x93_1150, inscription: 0x93_1173, objlen: 0xf5_25e0, parcours: 0x93_139c, next: 0xf5_2578 }),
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
            eprintln!("{path}: {found:x?}");
            assert_eq!(&found, sites, "{path}");
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
