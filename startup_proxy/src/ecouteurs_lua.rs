//! Les listes d'écouteurs d'un événement `LuaEvents` (`LuaEvents.X`, et les événements faits par
//! `LuaEvent()`) appelées dans l'ordre où elles ont été créées, le même sur toutes les machines, tant
//! que les correctifs POL sont actifs en partie réseau (`ecouteurs_lua=on`, par défaut). Exe
//! 1.0.12.74, DX11 et DX12 : sites trouvés par motif (test `sites_in_installed_exes`) ; les adresses
//! citées ici sont celles de l'exe DX11.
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
//! Correctif POL : il change l'ordre dans lequel des scripts agissent sur la partie, donc seulement
//! quand `salon::pol_actifs()` en partie réseau (tous les humains ont cette version). En solo, en
//! hotseat et en PlayByCloud, les deux appels vont à l'original, comme hors POL. Une machine où il ne
//! se pose pas (exe inconnu, appel non redirigé, `ecouteurs_lua=off`) garderait l'ordre du jeu
//! pendant que les autres suivent celui-ci : elle n'annonce pas les correctifs POL
//! (`salon::retirer_pol`). Pas de réglage joueur : seuls les builds de diagnostic (feature `diag`)
//! lisent `ecouteurs_lua=on|off` dans `rollover_proxy.cfg`. Journal : `Lua listeners: ...`.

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

/// Valeur Lua de HavokScript (`HksObject`) : type dans les 4 bits bas, puis la valeur.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Objet {
    genre: u32,
    _r: u32,
    valeur: u64,
}

impl Objet {
    const NIL: Objet = Objet { genre: 0, _r: 0, valeur: 0 };
}

const GENRE: u32 = 0xf;
const NIL: u32 = 0;
/// Un nombre : un double.
const NOMBRE: u32 = 3;
/// Au-delà, la table n'est pas celle d'un événement : chemin d'origine.
const MAX_ENTREES: usize = 1 << 16;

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

/// L'indice d'une clé : un entier de 1 à 2^53.
fn indice(o: &Objet) -> Option<f64> {
    if o.genre & GENRE != NOMBRE {
        return None;
    }
    let v = f64::from_bits(o.valeur);
    (v >= 1.0 && v <= 9_007_199_254_740_992.0 && v.fract() == 0.0).then_some(v)
}

/// Une entrée de la table : (indice, clé, valeur).
type Entree = (f64, Objet, Objet);

/// Les entrées de la table, par le `next` d'origine ; None si une clé n'est pas un indice.
unsafe fn entrees(l: usize, t: *const Objet, next: Suivant) -> Option<Vec<Entree>> {
    let (mut k, mut v) = (Objet::NIL, Objet::NIL);
    let mut out = Vec::new();
    loop {
        next(l, t, &mut k, &mut v);
        if k.genre & GENRE == NIL {
            return Some(out);
        }
        if out.len() == MAX_ENTREES {
            return None;
        }
        out.push((indice(&k)?, k, v));
    }
}

/// Le plus grand indice (0 si la table est vide) : la création range la nouvelle liste juste après.
fn plus_grand(e: &[Entree]) -> usize {
    e.iter().map(|x| x.0).fold(0.0, f64::max) as usize
}

/// L'entrée de plus petit indice après `seuil`.
fn apres(e: &[Entree], seuil: f64) -> Option<&Entree> {
    e.iter().filter(|x| x.0 > seuil).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Le `next` d'origine les donne-t-il dans l'ordre des indices ?
fn dans_l_ordre(e: &[Entree]) -> bool {
    e.windows(2).all(|w| w[0].0 < w[1].0)
}

fn actif() -> bool {
    crate::salon::pol_actifs() && crate::salon::partie_reseau()
}

/// Remplace `#t` quand la création range une nouvelle liste.
unsafe extern "system-unwind" fn taille(l: usize, t: *const Objet) -> usize {
    let origine: Taille = std::mem::transmute::<usize, Taille>(TAILLE.load(Ordering::Relaxed));
    let n = origine(l, t);
    if actif() {
        let next: Suivant = std::mem::transmute::<usize, Suivant>(SUIVANT.load(Ordering::Relaxed));
        if let Some(e) = entrees(l, t, next) {
            let m = plus_grand(&e);
            if m != n {
                log_limited(&format!("a context's new list for an event goes to index {} after the last one, not to a hole at {} ({} lists)", m + 1, n + 1, e.len()));
            }
            return m;
        }
    }
    n
}

/// Remplace `next` dans le parcours des listes d'un événement.
unsafe extern "system-unwind" fn suivant(l: usize, t: *const Objet, k: *mut Objet, v: *mut Objet) {
    let origine: Suivant = std::mem::transmute::<usize, Suivant>(SUIVANT.load(Ordering::Relaxed));
    if actif() {
        let seuil = if (*k).genre & GENRE == NIL { Some(0.0) } else { indice(&*k) };
        if let Some(seuil) = seuil {
            if let Some(e) = entrees(l, t, origine) {
                if seuil == 0.0 && !dans_l_ordre(&e) {
                    log_limited(&format!("an event's {} lists called in the order they were made, not the table's", e.len()));
                }
                match apres(&e, seuil) {
                    Some(&(_, cle, valeur)) => {
                        *k = cle;
                        *v = valeur;
                    }
                    None => *k = Objet::NIL,
                }
                return;
            }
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

    fn nombre(v: f64) -> Objet {
        Objet { genre: NOMBRE, _r: 0, valeur: v.to_bits() }
    }

    /// Une table factice : ses entrées dans l'ordre de « la mémoire ».
    struct Table(Vec<(Objet, Objet)>);

    /// Le `next` de la table factice : l'entrée qui suit la clé, dans l'ordre de la table.
    unsafe extern "system-unwind" fn next_factice(_: usize, t: *const Objet, k: *mut Objet, v: *mut Objet) {
        let t = &*(t as *const Table);
        let i = if (*k).genre & GENRE == NIL { 0 } else { t.0.iter().position(|e| e.0 == *k).unwrap() + 1 };
        match t.0.get(i) {
            Some(&(cle, valeur)) => {
                *k = cle;
                *v = valeur;
            }
            None => *k = Objet::NIL,
        }
    }

    /// Les valeurs d'un parcours avec `suivant_de`, à partir de la clé nil.
    fn parcours(t: &Table) -> Vec<u64> {
        let p = t as *const Table as *const Objet;
        let (mut k, mut vus) = (Objet::NIL, Vec::new());
        unsafe {
            loop {
                let e = entrees(0, p, next_factice).unwrap();
                let seuil = if k.genre & GENRE == NIL { 0.0 } else { indice(&k).unwrap() };
                let Some(&(_, cle, valeur)) = apres(&e, seuil) else { break };
                k = cle;
                vus.push(valeur.valeur);
            }
        }
        vus
    }

    /// Indices dans le désordre de la mémoire, avec un trou : parcourus dans l'ordre croissant ;
    /// la création suivante va après le plus grand.
    #[test]
    fn lists_in_creation_order() {
        let table = Table(vec![(nombre(3.0), nombre(30.0)), (nombre(1.0), nombre(10.0)), (nombre(5.0), nombre(50.0))]);
        assert_eq!(parcours(&table), [10f64.to_bits(), 30f64.to_bits(), 50f64.to_bits()]);
        let e = unsafe { entrees(0, &table as *const Table as *const Objet, next_factice) }.unwrap();
        assert_eq!(plus_grand(&e), 5);
        assert!(!dans_l_ordre(&e));
        assert_eq!(plus_grand(&[]), 0);
    }

    /// Une clé qui n'est pas un entier positif : chemin d'origine.
    #[test]
    fn other_keys_keep_the_game_order() {
        for cle in [nombre(1.5), nombre(0.0), nombre(-2.0), Objet { genre: 4, _r: 0, valeur: 0x1234 }] {
            let table = Table(vec![(nombre(1.0), nombre(10.0)), (cle, nombre(20.0))]);
            assert_eq!(unsafe { entrees(0, &table as *const Table as *const Objet, next_factice) }, None);
        }
        assert_eq!(indice(&nombre(2.0)), Some(2.0));
        assert_eq!(indice(&nombre(9_007_199_254_740_994.0)), None);
    }

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    /// Sites attendus, dans l'ordre de `crate::test_exe` (1.0.12.74 puis 1.0.12.58, DX12 puis DX11) ;
    /// `None` : non relevés.
    const EXPECTED: [(&str, Option<Sites>); 4] = [
        ("CivilizationVI_DX12.exe", Some(Sites { creation: 0x98_6120, inscription: 0x98_6143, objlen: 0xfa_6430, parcours: 0x98_636c, next: 0xfa_63d8 })),
        ("CivilizationVI.exe", Some(Sites { creation: 0x97_7660, inscription: 0x97_7683, objlen: 0xf9_7430, parcours: 0x97_78ac, next: 0xf9_73d8 })),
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
            eprintln!("{path}: {found:x?}");
            if let Some(sites) = sites {
                assert_eq!(&found, sites, "{path}");
            }
        }
        if seen == 0 {
            eprintln!("no game exe found, test skipped");
        }
    }
}
