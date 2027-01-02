//! Salon multijoueur : chaque joueur annonce sa version de BetterGameDLLs, et l'hôte établit si tous
//! les humains ont la même (voir `salon.lua`).
//!
//! L'accroche `luaL_loadbuffer` d'`options` ajoute `salon.lua` à la fin de `StagingRoom.lua`, ou de
//! son remplaçant par un mod (MPH en a un, du même nom), après avoir posé dans la table globale du
//! contexte ses fonctions natives (`NATIVES`) : `Civ6Proxy_Version()`, `Civ6Proxy_Jeton()`,
//! `Civ6Proxy_Journal(texte)`, `Civ6Proxy_FixerPol(actif, raison)`,
//! `Civ6Proxy_FixerDeparts(actif, raison)`, `Civ6Proxy_NiveauDeparts()`,
//! `Civ6Proxy_FixerSynchro(joueur)`, `Civ6Proxy_NiveauSynchro()`,
//! `Civ6Proxy_VersionInstallee()` et d'autres.
//!
//! **Le BGE Check.** Après la lecture de `StagingRoom.xml` (ou de celui de MPH), `patch_staging_xml`
//! ajoute juste après le bouton `BackButton` de la barre du haut un bouton `BGD_CheckButton`, placé
//! comme le « MOD CHECK » de MPH (`Anchor="R,C" Offset="180,0"`) mais à gauche (`Anchor="L,C"`) :
//! symétrique par rapport à l'axe vertical du centre de l'écran. À la fin du contexte, un minuteur
//! `BGD_SalonMinuteur` (environ 0,5 s) rythme l'annonce d'arrivée et le délai des réponses.
//!
//! **Les correctifs POL** (« proxy-only lobbies ») changent la simulation : le proxy de GameCore ne
//! les applique que si `BgdPolActifs` (export de ce proxy, voir lib_windows.rs) rend 1. Cet état est tenu
//! par l'interface :
//! - dans le salon, `salon.lua` le met à 0 à chaque ouverture, puis au verdict de l'hôte ;
//! - au chargement d'une partie locale (solo, hotseat), `chargement.lua`, ajouté à la fin de
//!   `LoadScreen.lua`, le met à 1 : une seule machine, rien à désynchroniser ;
//! - en cours de partie, l'hôte relaie le verdict à qui rejoint ou se reconnecte : `partie.lua`,
//!   ajouté à la fin de `InGame.lua`, y ajoute son jeton sans changer l'état.
//!
//! **La protection des départs** (`drop_slot`, `absent_reactivation` du proxy de GameCore, et
//! `absent_turn`) change aussi la simulation. Elle suit les correctifs POL, et s'applique aussi entre
//! versions différentes quand tous les humains annoncent le même `NIVEAU_DEPARTS` (version.rs) :
//! export `BgdDepartsActifs`, tenu par l'interface aux mêmes moments que `BgdPolActifs`, d'après un
//! second verdict de l'hôte (`salon.lua`).
//!
//! **Les bits des correctifs POL** : les correctifs POL que tous les portages n'ont pas ont un bit
//! chacun (`POL_BITS`, version.rs). Chaque machine annonce ceux de son portage (`BGD_POL_BITS`, rien
//! sur un Mac qui n'en pose aucun, sans `Civ6Proxy_PolBits`), l'hôte ne garde que ceux de tous les
//! humains, et chacun de ces correctifs ne s'applique qu'avec les correctifs POL et son bit
//! (`salon.lua`). Export `BgdPolBits`, tenu par l'interface aux mêmes moments que `BgdPolActifs`.
//!
//! **L'option de partie `BGD_PRIORITES_TOUR`** (« Fair Wonders & Great People (BGE) ») change aussi la
//! simulation : export `BgdPrioritesTour`, à 0 à chaque ouverture du salon, puis à la valeur de la
//! configuration de la partie à chaque écran de chargement (`chargement.lua`). Sans les correctifs
//! POL, elle n'a pas d'effet (`priorites` du proxy de GameCore).
//!
//! **L'option de partie `BGD_DUREE_GUERRE`** (« Minimum War Duration (BGE) ») de même : export
//! `BgdDureeGuerre`, un entier, posé aux mêmes moments, et remis à 0 quand LoadScreen.lua est compilé
//! (`oublier_duree_guerre`). Une valeur hors du menu compte pour 0 (`duree_guerre_regle`), ce qui laisse la durée du jeu (`duree_guerre` du proxy de GameCore).
//!
//! Une machine qui n'appliquerait pas ces correctifs ne doit pas s'annoncer : `Civ6Proxy_Version()`
//! rend alors nil et la raison (proxy de GameCore absent, désactivé, d'une autre version que ce
//! proxy, ou correctifs non posés, ceux de GameCore comme ceux de ce proxy : `retirer_pol`).
//!
//! La version annoncée est celle de ce proxy, mais les correctifs POL sont ceux du proxy de GameCore :
//! après une installation partielle (une seule des deux DLL mise à jour), deux machines annonceraient
//! la même version sans appliquer les mêmes règles. Les deux DLL compilent `proxy/src/version.rs` ;
//! leurs `VERSION` doivent être égales, lues par l'export `BgdVersion` du proxy de GameCore s'il est
//! chargé, sinon par sa marque `BgdVersion=<version>` dans le fichier (`version_du_fichier`).

use crate::options::{hks, publish_natives, push_str, Natives};
use crate::version::{NIVEAU_DEPARTS, POL_BITS, VERSION};
pub(crate) use crate::salon_texte::*;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::Mutex;

/// Correctifs POL actifs pour la partie en cours (voir l'en-tête). Désactivés tant que l'interface
/// n'a rien dit.
static POL: AtomicBool = AtomicBool::new(false);

pub fn pol_actifs() -> bool {
    POL.load(Ordering::Relaxed)
}

/// Protection des départs active pour la partie en cours : avec les correctifs POL, ou parce que tous
/// les humains annoncent le même `NIVEAU_DEPARTS` (voir l'en-tête). Désactivée tant que l'interface
/// n'a rien dit.
static DEPARTS: AtomicBool = AtomicBool::new(false);

pub fn departs_actifs() -> bool {
    DEPARTS.load(Ordering::Relaxed)
}

/// Bits des correctifs POL du verdict de l'hôte pour la partie en cours, limités à ceux de ce portage
/// (voir l'en-tête). Aucun tant que l'interface n'a rien dit.
static BITS: AtomicU32 = AtomicU32::new(0);

/// Bits des correctifs POL actifs : aucun sans les correctifs POL.
pub fn pol_bits() -> u32 {
    if pol_actifs() { BITS.load(Ordering::Relaxed) } else { 0 }
}

/// Le correctif POL du bit `bit` (`POL_BIT_*`, version.rs) est-il actif ?
pub fn pol_bit(bit: u32) -> bool {
    pol_bits() & bit != 0
}

/// La partie chargée est en réseau, en direct : ni solo, ni hotseat, ni PlayByCloud. Posé par
/// `chargement.lua` à chaque écran de chargement, sur chaque machine (la configuration de la partie
/// est la même pour toutes). Non tant que l'interface n'a rien dit.
static RESEAU: AtomicBool = AtomicBool::new(false);

pub fn partie_reseau() -> bool {
    RESEAU.load(Ordering::Relaxed)
}

/// Le premier correctif POL de ce proxy qui ne s'est pas posé, et pourquoi : sans lui, cette machine
/// n'appliquerait pas les mêmes règles que les autres (voir l'en-tête). Le pendant du bit `ST_POL`
/// que retirent les modules du proxy de GameCore quand leur site manque.
static RETRAIT: Mutex<Option<String>> = Mutex::new(None);

/// Un correctif POL de ce proxy ne s'est pas posé : cette machine n'annonce plus les correctifs POL.
/// La première raison est gardée.
pub fn retirer_pol(raison: &str) {
    let mut r = RETRAIT.lock().unwrap_or_else(|e| e.into_inner());
    if r.is_none() {
        *r = Some(raison.to_string());
    }
}

/// Option de partie « Fair Wonders & Great People (BGE) » (`BGD_PRIORITES_TOUR`, option_partie.lua)
/// cochée pour la partie chargée. Posé par `chargement.lua` à chaque écran de chargement, à 0 par
/// `salon.lua` à chaque ouverture du salon. Décochée tant que l'interface n'a rien dit.
static PRIORITES: AtomicBool = AtomicBool::new(false);

pub fn priorites_tour() -> bool {
    PRIORITES.load(Ordering::Relaxed)
}

/// Option de partie « Minimum War Duration (BGE) » (`BGD_DUREE_GUERRE`, option_partie.lua) pour la
/// partie chargée : une valeur du menu, ou 0 pour ne rien changer. Posée comme `PRIORITES`.
static GUERRE: AtomicI32 = AtomicI32::new(0);

pub fn duree_guerre() -> i32 {
    GUERRE.load(Ordering::Relaxed)
}

/// Oublie la durée de la partie précédente. Appelé quand LoadScreen.lua est compilé, une fois par partie,
/// avant le chargement de GameCore : le détour écrit la durée dans un champ du jeu qui dure toute la
/// partie, donc un appel fait avant `LoadScreenContentReady` ne doit pas voir l'ancienne valeur (une
/// partie solo ne passe pas par le salon). `chargement.lua` pose ensuite la vraie valeur, qui est
/// journalisée. Analyse : analyses/duree_guerre/README.md.
fn oublier_duree_guerre() {
    GUERRE.store(0, Ordering::Relaxed);
}

/// Bits de `RolloverProxyStatus`, l'export d'état du proxy de GameCore (proxy/src/lib_windows.rs).
const ST_ORIGINAL: u32 = 2;
const ST_POL: u32 = 16;

/// Pourquoi cette machine n'appliquerait pas les correctifs POL, ou None si elle les appliquera.
/// Un correctif de ce proxy non posé (`retirer_pol`) l'emporte. Proxy de GameCore déjà chargé : il
/// le dit lui-même (bit ST_POL). Sinon, il le sera au lancement de la partie, avec le fichier de
/// réglages tel qu'il est.
/// Ensuite, dans les deux cas, sa version doit être celle de ce proxy (`version_differente`).
fn pol_indisponible() -> Option<String> {
    if let Some(raison) = RETRAIT.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(raison);
    }
    let m = unsafe { crate::win::GetModuleHandleW(crate::win::wide(crate::noms::GAMECORE_PROXY).as_ptr()) };
    unsafe {
        let p = if m.is_null() { std::ptr::null_mut() } else { crate::win::GetProcAddress(m, b"RolloverProxyStatus\0".as_ptr()) };
        if !p.is_null() {
            let status: extern "system" fn() -> u32 = std::mem::transmute(p);
            let st = status();
            if st & ST_ORIGINAL != 0 {
                if st & ST_POL == 0 {
                    return Some("le proxy de GameCore chargé n'a pas posé les correctifs POL (actif=off, ou jeu d'une autre version)".to_string());
                }
                return version_differente(version_chargee(m).as_deref());
            }
        }
    }
    match crate::options::read_config() {
        Ok((_, false)) => Some("proxy de GameCore non installé".into()),
        Ok((cfg, true)) if actif_off(&cfg) => Some("proxys désactivés (actif=off)".into()),
        Ok(_) => {
            if let Some(raison) = gamecore_refuse() {
                return version_differente_raison(raison);
            }
            if !m.is_null() {
                version_differente(unsafe { version_chargee(m) }.as_deref())
            } else {
                version_differente(version_du_fichier().as_deref())
            }
        }
        Err(e) => Some(e),
    }
}

/// Raison du refus que le proxy de GameCore opposera au GameCore du disque (`patch::known_build`,
/// la même table), lue avant qu'il ne soit chargé : sans elle, la première partie après le
/// lancement annoncerait des correctifs POL que ce proxy ne posera pas (`analyses/gamecore_2024`).
/// None : reconnu, ou illisible (le proxy de GameCore tranchera, comme avant).
fn gamecore_refuse() -> Option<String> {
    let version = crate::exe::game_version()?;
    let link_time = date_edition_gamecore()?;
    crate::patch::known_build(version, link_time).err()
}

/// Date d'édition de liens de `GameCore_XP2_FinalRelease.dll` sur le disque, relue si le fichier
/// change.
fn date_edition_gamecore() -> Option<u32> {
    type Cache = Option<((u64, Option<std::time::SystemTime>), u32)>;
    static CACHE: Mutex<Cache> = Mutex::new(None);
    let chemin = crate::options::gamecore_dir()?.join(crate::noms::GAMECORE);
    let meta = std::fs::metadata(&chemin).ok()?;
    let cle = (meta.len(), meta.modified().ok());
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = c.as_ref() {
        if *k == cle {
            return Some(*v);
        }
    }
    let mut tete = [0u8; 0x400];
    std::io::Read::read_exact(&mut std::fs::File::open(&chemin).ok()?, &mut tete).ok()?;
    let v = date_edition(&tete)?;
    *c = Some((cle, v));
    Some(v)
}

/// Date d'édition de liens d'un en-tête PE (ses 0x400 premiers octets).
fn date_edition(tete: &[u8]) -> Option<u32> {
    let nt = u32::from_le_bytes(tete.get(0x3c..0x40)?.try_into().ok()?) as usize;
    if tete.get(nt..nt + 4)? != b"PE\0\0" {
        return None;
    }
    Some(u32::from_le_bytes(tete.get(nt + 8..nt + 12)?.try_into().ok()?))
}

/// Comme `version_differente`, pour une raison déjà formée : journalisée une fois.
fn version_differente_raison(raison: String) -> Option<String> {
    static DERNIERE: Mutex<String> = Mutex::new(String::new());
    let mut d = DERNIERE.lock().unwrap_or_else(|e| e.into_inner());
    if *d != raison {
        crate::log(&format!("salon : {raison}"));
        raison.clone_into(&mut d);
    }
    Some(raison)
}

/// None si le proxy de GameCore a la version de ce proxy ; sinon la raison, journalisée avec les
/// deux versions (une fois par raison). `gamecore` : sa version, None s'il n'en dit pas (proxy plus
/// ancien que l'export `BgdVersion`, compté comme une autre version).
fn version_differente(gamecore: Option<&str>) -> Option<String> {
    let raison = raison_version(gamecore)?;
    static DERNIERE: Mutex<String> = Mutex::new(String::new());
    let mut d = DERNIERE.lock().unwrap_or_else(|e| e.into_inner());
    if *d != raison {
        crate::log(&format!("salon : {raison}"));
        raison.clone_into(&mut d);
    }
    Some(raison)
}

pub fn raison_version(gamecore: Option<&str>) -> Option<String> {
    let nom = crate::noms::GAMECORE_PROXY;
    match gamecore {
        Some(v) if v == VERSION => None,
        Some(v) => Some(format!("versions différentes : winmm.dll {VERSION}, {nom} {v} (installation partielle ?)")),
        None => Some(format!("versions différentes : winmm.dll {VERSION}, {nom} sans version (antérieur à l'export BgdVersion)")),
    }
}

/// Version du proxy de GameCore chargé, par son export `BgdVersion` (chaîne terminée par un NUL).
unsafe fn version_chargee(m: crate::win::HMODULE) -> Option<String> {
    let p = crate::win::GetProcAddress(m, b"BgdVersion\0".as_ptr());
    if p.is_null() {
        return None;
    }
    let f: extern "system" fn() -> *const u8 = std::mem::transmute(p);
    let s = f();
    if s.is_null() {
        return None;
    }
    // 64 octets au plus : une version tient en quelques-uns.
    let octets: Vec<u8> = (0..64).map(|i| *s.add(i)).take_while(|&b| b != 0).collect();
    version_valide(&octets)
}

/// Version du proxy de GameCore pas encore chargé (premier salon d'une session) : sa marque dans le
/// fichier. Relue seulement si le fichier change (taille ou date).
fn version_du_fichier() -> Option<String> {
    type Cache = Option<((u64, Option<std::time::SystemTime>), Option<String>)>;
    static CACHE: Mutex<Cache> = Mutex::new(None);
    let chemin = crate::options::gamecore_dir()?.join(crate::noms::GAMECORE_PROXY);
    let meta = std::fs::metadata(&chemin).ok()?;
    let cle = (meta.len(), meta.modified().ok());
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = c.as_ref() {
        if *k == cle {
            return v.clone();
        }
    }
    // Une lecture ratée (fichier verrouillé un instant) n'est pas retenue : le salon suivant réessaie.
    let data = std::fs::read(&chemin).ok()?;
    let v = version_marquee(&data);
    *c = Some((cle, v.clone()));
    v
}

/// Version annoncée dans le salon. Un build de diagnostic (feature `diag`) annonce `<version>-diag`,
/// suivi de `-m<taille>` avec `morceaux_reseau` : il peut contenir des changements de simulation pas
/// encore publiés. Une machine dont le tampon de réception n'a pas pu être agrandi (`debit_steam`)
/// ajoute `-t0` : elle planterait sur les gros morceaux réseau des autres. Une autre machine n'est
/// donc comptée, pour les correctifs POL comme pour les gros morceaux, que si elle annonce la même
/// chose. Le contrôle compact ne change pas cette version : il est annoncé à part
/// (`Civ6Proxy_SynchroCompacteProtocole`, `BGD_SYNCHRO_COMPACTE` dans salon.lua).
pub fn version_annoncee() -> String {
    #[cfg(feature = "diag")]
    return format!("{VERSION}-diag{}", crate::debit_steam::announced_suffix());
    #[cfg(not(feature = "diag"))]
    format!("{VERSION}{}", crate::debit_steam::announced_suffix())
}

/// `Civ6Proxy_Version()` → la version ; ou nil et la raison si cette machine n'appliquerait pas les
/// correctifs POL.
unsafe extern "C-unwind" fn lua_version(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    match pol_indisponible() {
        None => {
            push_str(h, l, &version_annoncee());
            1
        }
        Some(raison) => {
            (h.push_nil)(l);
            push_str(h, l, &raison);
            2
        }
    }
}

/// BetterGameExperience actif sur cette machine : proxy de GameCore installé et pas `actif=off`.
/// Fichier de réglages illisible : compté comme actif, comme `read_config` du proxy de GameCore qui
/// garde alors ses valeurs par défaut.
pub fn bge_actif(config: Result<(String, bool), String>) -> bool {
    match config {
        Ok((cfg, installe)) => installe && !actif_off(&cfg),
        Err(_) => true,
    }
}

/// `Civ6Proxy_Actif()` → 1 si BetterGameExperience est actif sur cette machine, sinon 0 (options de
/// partie de BGE grisées chez un hôte qui l'a désactivé, `option_partie.lua`).
unsafe extern "C-unwind" fn lua_actif(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, bge_actif(crate::options::read_config()) as i32);
    1
}

/// `Civ6Proxy_VersionInstallee()` → la version de ce proxy, qu'il s'annonce ou non (BGE Check).
unsafe extern "C-unwind" fn lua_version_installee(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    push_str(h, l, VERSION);
    1
}

/// `Civ6Proxy_MediasPings()` → 1 si les images et sons des signaux sont en place (`medias`), sinon 0.
unsafe extern "C-unwind" fn lua_medias(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::medias::presents() as i32);
    1
}

/// `Civ6Proxy_ExeInconnu()` → 1 if the game version is not supported (fixes not installed),
/// else 0.
unsafe extern "C-unwind" fn lua_unknown_exe(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::messages::unknown_exe() as i32);
    1
}

/// L'avertissement du menu a été montré dans ce lancement du jeu.
static AVERTI: AtomicBool = AtomicBool::new(false);

/// `Civ6Proxy_VersionNonPriseEnCharge()` → nil si la version du jeu est prise en charge ; sinon la
/// version (« ? » illisible) et 1 si l'avertissement du menu a déjà été montré dans ce lancement.
/// `Civ6Proxy_VersionNonPriseEnCharge("vu")` le note montré. Menu principal (`maj.lua`) et rapport
/// de bug (`rapport.lua`).
pub unsafe extern "C-unwind" fn lua_version_non_prise_en_charge(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    if arg_str(l, 1).as_deref() == Some("vu") {
        AVERTI.store(true, Ordering::Relaxed);
        return 0;
    }
    match crate::patch::unsupported_game() {
        None => {
            (h.push_nil)(l);
            1
        }
        Some(v) => {
            push_str(h, l, &v);
            (h.push_integer)(l, AVERTI.load(Ordering::Relaxed) as i32);
            2
        }
    }
}

pub(crate) unsafe fn arg_str(l: *mut std::ffi::c_void, i: i32) -> Option<String> {
    let h = hks()?;
    let mut len = 0usize;
    let p = (h.to_lstring)(l, i, &mut len);
    (!p.is_null()).then(|| String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, len)).into_owned())
}

/// `Civ6Proxy_FixerPol(actif, raison)`, actif 1 ou 0 : l'état lu par le proxy de GameCore. Journalisé
/// quand il change.
unsafe extern "C-unwind" fn lua_fix_pol(l: *mut std::ffi::c_void) -> i32 {
    let actif = arg_str(l, 1).is_some_and(|v| v.trim() == "1");
    if POL.swap(actif, Ordering::Relaxed) != actif {
        let raison = arg_str(l, 2).unwrap_or_default();
        crate::log(&format!("pol : correctifs POL {} ({raison})", if actif { "actifs" } else { "désactivés" }));
    }
    // Une seule voie de calcul flottant, POL actif ou non (`maths_communes`) : posée au premier appel,
    // avant toute simulation.
    crate::maths_communes::appliquer();
    // Gros morceaux réseau : jamais sans les correctifs POL.
    if !actif {
        crate::debit_steam::pol_off();
    }
    0
}

/// `Civ6Proxy_FixerDeparts(actif, raison)`, actif 1 ou 0 : l'état de la protection des départs lu
/// par le proxy de GameCore. Journalisé quand il change.
unsafe extern "C-unwind" fn lua_fix_departs(l: *mut std::ffi::c_void) -> i32 {
    let actif = arg_str(l, 1).is_some_and(|v| v.trim() == "1");
    if DEPARTS.swap(actif, Ordering::Relaxed) != actif {
        let raison = arg_str(l, 2).unwrap_or_default();
        crate::log(&format!("drops: drop protection level {NIVEAU_DEPARTS} {} ({raison})", if actif { "on" } else { "off" }));
    }
    0
}

/// Bits passés par l'interface ("31", "31.0" : un nombre Lua), limités à ceux de ce portage.
fn bits_du_texte(texte: &str) -> u32 {
    texte.trim().parse::<f64>().ok().filter(|b| b.is_finite() && *b >= 0.0 && *b <= f64::from(u32::MAX)).map_or(0, |b| b as u32) & POL_BITS
}

/// `Civ6Proxy_FixerPolBits(bits, raison)` : les bits du verdict de l'hôte, lus par le proxy de
/// GameCore avec l'état POL (`pol_bits`). Ceux que ce portage n'a pas sont ignorés. Journalisé quand
/// ils changent.
unsafe extern "C-unwind" fn lua_fix_pol_bits(l: *mut std::ffi::c_void) -> i32 {
    let bits = arg_str(l, 1).map_or(0, |v| bits_du_texte(&v));
    if BITS.swap(bits, Ordering::Relaxed) != bits {
        let raison = arg_str(l, 2).unwrap_or_default();
        crate::log(&format!("pol: POL bits verdict {bits} of {POL_BITS} ({raison})"));
    }
    0
}

/// `Civ6Proxy_PolBits()` → les bits des correctifs POL de ce portage, for this version of the game
/// (`pol_bits_for`). Sa présence dit au
/// salon que cette machine les annonce : le Mac ne la pose pas.
unsafe extern "C-unwind" fn lua_pol_bits(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::version::pol_bits_for(crate::exe::game_version()) as i32);
    1
}

/// `Civ6Proxy_PolBitsActifs()` → les bits des correctifs POL actifs sur cette machine (0 sans POL).
unsafe extern "C-unwind" fn lua_pol_bits_state(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, pol_bits() as i32);
    1
}

/// `Civ6Proxy_NiveauDeparts()` → `NIVEAU_DEPARTS`, le niveau de la protection des départs de ce
/// proxy.
unsafe extern "C-unwind" fn lua_niveau_departs(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, NIVEAU_DEPARTS as i32);
    1
}

/// `Civ6Proxy_DepartsActifs()` → 1 si la protection des départs est active sur cette machine, sinon 0.
unsafe extern "C-unwind" fn lua_departs_state(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, departs_actifs() as i32);
    1
}

/// `Civ6Proxy_PartieReseau(actif)`, actif 1 ou 0 : la partie chargée est en réseau, en direct.
/// Journalisé quand il change.
unsafe extern "C-unwind" fn lua_partie_reseau(l: *mut std::ffi::c_void) -> i32 {
    let actif = arg_str(l, 1).is_some_and(|v| v.trim() == "1");
    if RESEAU.swap(actif, Ordering::Relaxed) != actif {
        crate::log(&format!("chargement : partie {}", if actif { "en réseau" } else { "locale ou PlayByCloud" }));
    }
    0
}

/// `Civ6Proxy_PrioritesTour(actif)`, actif 1 ou 0 : l'option de partie `BGD_PRIORITES_TOUR`. Journalisé
/// quand elle change.
unsafe extern "C-unwind" fn lua_priorites_tour(l: *mut std::ffi::c_void) -> i32 {
    let actif = arg_str(l, 1).is_some_and(|v| v.trim() == "1");
    if PRIORITES.swap(actif, Ordering::Relaxed) != actif {
        crate::log(&format!("option : merveilles et personnages au plus méritant {}", if actif { "cochée" } else { "décochée" }));
    }
    0
}

/// `Civ6Proxy_DureeGuerre(valeur)`, un entier en texte : l'option de partie `BGD_DUREE_GUERRE`. Une valeur
/// hors du menu compte pour 0. Journalisé quand elle change.
unsafe extern "C-unwind" fn lua_duree_guerre(l: *mut std::ffi::c_void) -> i32 {
    let texte = arg_str(l, 1).unwrap_or_default();
    let valeur = crate::duree_guerre_regle::lire(&texte);
    if GUERRE.swap(valeur, Ordering::Relaxed) != valeur {
        crate::log(&format!("option : durée minimale de guerre {valeur} (0 : celle du jeu ou du mod)"));
    }
    if valeur == 0 && !matches!(texte.trim(), "0" | "0.0") {
        crate::log(&format!("option : durée minimale de guerre {texte:?} refusée, celle du jeu ou du mod"));
    }
    0
}

/// `Civ6Proxy_PolActifs()` → 1 si les correctifs POL sont actifs sur cette machine, sinon 0.
unsafe extern "C-unwind" fn lua_pol_state(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, pol_actifs() as i32);
    1
}

/// `Civ6Proxy_GardeMessages()` → le nombre de lectures que la garde des messages réseau a corrigées
/// depuis le dernier appel (messages.rs), remis à 0.
unsafe extern "C-unwind" fn lua_garde(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::messages::a_annoncer().min(i32::MAX as u32) as i32);
    1
}

/// `Civ6Proxy_GardeWipes()` → configuration wipes the network message guard refused since the
/// last call (messages.rs), reset to 0.
unsafe extern "C-unwind" fn lua_wipes(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::messages::wipes_to_announce().min(i32::MAX as u32) as i32);
    1
}

/// `Civ6Proxy_DoubleLoadRefused()` → second snapshots refused since the last call (snapshots.rs).
unsafe extern "C-unwind" fn lua_double_load_refused(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    (h.push_integer)(l, crate::snapshots::refused_to_announce().min(i32::MAX as u32) as i32);
    1
}

/// `Civ6Proxy_LaunchGuarded()` → "1,3": host, players the launch guard marked at the last saved-game
/// launch (snapshots.rs), once.
unsafe extern "C-unwind" fn lua_launch_guarded(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    let ids = crate::snapshots::take_marked().iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    push_str(h, l, &ids);
    1
}

unsafe extern "C-unwind" fn lua_token(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = hks() else { return 0 };
    push_str(h, l, &new_token());
    1
}

pub(crate) unsafe extern "C-unwind" fn lua_log(l: *mut std::ffi::c_void) -> i32 {
    if let Some(t) = arg_str(l, 1) {
        crate::log(&t);
    }
    0
}

pub const NATIVES: Natives = &[
    (lua_version, b"Civ6Proxy_Version\0"),
    (lua_token, b"Civ6Proxy_Jeton\0"),
    (lua_log, b"Civ6Proxy_Journal\0"),
    (lua_fix_pol, b"Civ6Proxy_FixerPol\0"),
    (lua_fix_departs, b"Civ6Proxy_FixerDeparts\0"),
    (lua_priorites_tour, b"Civ6Proxy_PrioritesTour\0"),
    (lua_duree_guerre, b"Civ6Proxy_DureeGuerre\0"),
    (lua_niveau_departs, b"Civ6Proxy_NiveauDeparts\0"),
    (crate::synchro_commune::lua_niveau, b"Civ6Proxy_NiveauSynchro\0"),
    (crate::synchro_commune::lua_fixer, b"Civ6Proxy_FixerSynchro\0"),
    (lua_pol_bits, b"Civ6Proxy_PolBits\0"),
    (lua_fix_pol_bits, b"Civ6Proxy_FixerPolBits\0"),
    (lua_version_installee, b"Civ6Proxy_VersionInstallee\0"),
    (lua_medias, b"Civ6Proxy_MediasPings\0"),
    (crate::synchro_compacte::lua_protocole, b"Civ6Proxy_SynchroCompacteProtocole\0"),
    (lua_unknown_exe, b"Civ6Proxy_ExeInconnu\0"),
    (crate::remap::lua_forget, b"Civ6Proxy_RemapOublier\0"),
];

const CHARGEMENT_NATIVES: Natives = &[
    (lua_log, b"Civ6Proxy_Journal\0"),
    (lua_fix_pol, b"Civ6Proxy_FixerPol\0"),
    (lua_fix_departs, b"Civ6Proxy_FixerDeparts\0"),
    (lua_niveau_departs, b"Civ6Proxy_NiveauDeparts\0"),
    (lua_pol_bits, b"Civ6Proxy_PolBits\0"),
    (lua_fix_pol_bits, b"Civ6Proxy_FixerPolBits\0"),
    (lua_partie_reseau, b"Civ6Proxy_PartieReseau\0"),
    (lua_priorites_tour, b"Civ6Proxy_PrioritesTour\0"),
    (lua_duree_guerre, b"Civ6Proxy_DureeGuerre\0"),
];
const PARTIE_NATIVES: Natives = &[
    (lua_log, b"Civ6Proxy_Journal\0"),
    (lua_pol_state, b"Civ6Proxy_PolActifs\0"),
    (lua_departs_state, b"Civ6Proxy_DepartsActifs\0"),
    (lua_niveau_departs, b"Civ6Proxy_NiveauDeparts\0"),
    (crate::synchro_commune::lua_niveau, b"Civ6Proxy_NiveauSynchro\0"),
    (crate::synchro_commune::lua_fixer, b"Civ6Proxy_FixerSynchro\0"),
    (lua_pol_bits_state, b"Civ6Proxy_PolBitsActifs\0"),
    (lua_garde, b"Civ6Proxy_GardeMessages\0"),
    (lua_wipes, b"Civ6Proxy_GardeWipes\0"),
    (lua_double_load_refused, b"Civ6Proxy_DoubleLoadRefused\0"),
    (lua_launch_guarded, b"Civ6Proxy_LaunchGuarded\0"),
    (crate::relink::lua_pairs, b"Civ6Proxy_RelayedPairs\0"),
    (crate::relink::lua_start, b"Civ6Proxy_RelinkStart\0"),
    (crate::relink::lua_state, b"Civ6Proxy_RelinkState\0"),
    (crate::relink::lua_forget, b"Civ6Proxy_RelayForgetPair\0"),
    (crate::relink::lua_drop_test, b"Civ6Proxy_RelinkDropTest\0"),
    (crate::sync_notes::lua_notes, b"Civ6Proxy_SyncNotes\0"),
    (crate::reload_all::lua_ready, b"Civ6Proxy_ReloadAllReady\0"),
    (crate::baisse_bits::lua_baisser, b"Civ6Proxy_BaisserBitsPol\0"),
    (crate::reload_all::lua_state, b"Civ6Proxy_ReloadAllState\0"),
    (crate::reload_all::lua_start, b"Civ6Proxy_ReloadAllStart\0"),
    (crate::reload_all::lua_recheck, b"Civ6Proxy_ReloadAllRecheck\0"),
    (crate::reload_all::lua_timer, b"Civ6Proxy_ReloadAllTimer\0"),
    (crate::resynchro_volume::lua_resync, b"Civ6Proxy_ResyncVolume\0"),
    (crate::rejoin::lua_keep_check, b"Civ6Proxy_RejoinKeepCheck\0"),
    (crate::absent_turn::lua_end_turn, b"Civ6Proxy_EndTurnFor\0"),
    (crate::debit_steam::lua_set_peers, b"Civ6Proxy_MorceauxReseau\0"),
    (crate::synchro_compacte::lua_joueurs, b"Civ6Proxy_SynchroCompacte\0"),
];
const OPTION_NATIVES: Natives = &[
    (lua_log, b"Civ6Proxy_Journal\0"),
    (lua_actif, b"Civ6Proxy_Actif\0"),
    (lua_pol_state, b"Civ6Proxy_PolActifs\0"),
    (lua_version, b"Civ6Proxy_Version\0"),
];

/// Appelée par l'accroche sur StagingRoom.lua : pose les natives, puis rend le texte à compiler.
pub unsafe fn prepare(l: *mut std::ffi::c_void, src: &[u8]) -> Vec<u8> {
    publish_natives(l, NATIVES, "salon");
    #[allow(unused_mut)]
    let mut texte = patch_staging_lua(src);
    // Diagnostic : chronométrage du salon avec le profil des zones (zones.rs).
    #[cfg(feature = "diag")]
    if crate::zones::actif() && publish_natives(l, crate::zones::NATIVES, "profil salon") {
        texte.extend_from_slice(crate::zones::bloc_profil(src).as_bytes());
        crate::log("profil salon : chronométrage ajouté au salon");
    }
    texte
}

/// Appelée par l'accroche sur LoadScreen.lua.
pub unsafe fn prepare_chargement(l: *mut std::ffi::c_void, src: &[u8]) -> Vec<u8> {
    oublier_duree_guerre();
    publish_natives(l, CHARGEMENT_NATIVES, "chargement");
    patch_load_screen_lua(src)
}

/// Appelée par l'accroche sur InGame.lua.
pub unsafe fn prepare_partie(l: *mut std::ffi::c_void, src: &[u8]) -> Vec<u8> {
    crate::relink::new_game();
    crate::rejoin::new_game();
    crate::sync_notes::new_game();
    crate::creation_sur_place::nouvelle_partie();
    crate::baisse_bits::nouvelle_partie();
    crate::synchro_compacte::new_game();
    publish_natives(l, PARTIE_NATIVES, "partie");
    patch_in_game_lua(src)
}

/// Appelée par l'accroche sur SetupParameters.lua, inclus par chaque écran de réglage de partie.
pub unsafe fn prepare_option(l: *mut std::ffi::c_void, src: &[u8]) -> Vec<u8> {
    publish_natives(l, OPTION_NATIVES, "option");
    match corriger_criteres(src) {
        Some(corrige) => patch_setup_parameters_lua(&corrige),
        None => {
            crate::log("option : rangement des ParameterQueries introuvable, fuite des critères non corrigée");
            patch_setup_parameters_lua(src)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::MARQUE;

    /// Les GameCore de `binaires_jeu` présents : leur date d'édition de liens est lue, et la table
    /// partagée les reconnaît avec leur version d'exe.
    #[test]
    fn gamecores_connus() {
        let racine = concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/");
        for (dossier, version, date) in [
            ("1.0.12.58", "1.0.12.58", 0x654e_cd4e),
            ("1.0.12.58_gamecore_2024-06-26", "1.0.12.58", 0x667c_6f5b),
            ("1.0.12.74", "1.0.12.74", 0x6af3_bcb5),
            ("1.0.12.54", "1.0.12.54", 0x64ef_b90c),
        ] {
            let Ok(data) = std::fs::read(format!("{racine}{dossier}/{}", crate::noms::GAMECORE)) else { continue };
            assert_eq!(date_edition(&data[..0x400]), Some(date), "{dossier}");
            assert!(crate::patch::known_build(version, date).is_ok(), "{dossier}");
        }
        assert_eq!(date_edition(&[0u8; 0x400]), None, "pas un en-tête PE");
    }

    #[test]
    fn bits_des_correctifs_pol() {
        use crate::version::*;
        let tous = [POL_BIT_PLACES_LIBRES, POL_BIT_NUMEROS_SERIE, POL_BIT_ECOUTEURS_LUA, POL_BIT_ATTENTE_ECOUTEURS, POL_BIT_ANALYSE_VILLES, POL_BIT_CLEARING_BAN, POL_BIT_LOADED_GAME, POL_BIT_LUA_NUMBERS, POL_BIT_RAZED_CITY, POL_BIT_FREE_CITY_PRESSURE, POL_BIT_SHARED_SIGHT, POL_BIT_ARITHMETIC, POL_BIT_ON_IMPROVEMENT, POL_BIT_LEFTOVER_PLANS, POL_BIT_FREE_CITIES_RAID, POL_BIT_GOUVERNEUR_PARTI];
        assert!(tous.iter().all(|b| b.is_power_of_two()), "un bit chacun");
        assert_eq!(tous.iter().fold(0, |a, b| a | b).count_ones() as usize, tous.len(), "aucun bit partagé");
        // Windows a tous ces correctifs ; un nombre Lua passe intact (entier ou flottant).
        assert_eq!(POL_BITS, tous.iter().fold(0, |a, b| a | b));
        assert!(POL_BITS < 1 << 24, "exact dans un nombre Lua même flottant simple");
        assert_eq!(pol_bits_for(Some("1.0.12.74")), POL_BITS);
        for older in [Some("1.0.12.54"), Some("1.0.12.58"), None] {
            assert_eq!(pol_bits_for(older), POL_BITS & !(POL_BIT_CLEARING_BAN | POL_BIT_LOADED_GAME | POL_BIT_RAZED_CITY | POL_BIT_FREE_CITY_PRESSURE | POL_BIT_SHARED_SIGHT | POL_BIT_ON_IMPROVEMENT | POL_BIT_LEFTOVER_PLANS | POL_BIT_FREE_CITIES_RAID), "{older:?}");
        }
        assert_eq!(bits_du_texte("31"), 31 & POL_BITS);
        assert_eq!(bits_du_texte(" 5.0 "), 5);
        assert_eq!(bits_du_texte("1048576"), 0, "bit inconnu de ce portage");
        for faux in ["", "-1", "abc", "1e40", "nan"] {
            assert_eq!(bits_du_texte(faux), 0, "{faux}");
        }
    }

    #[test]
    fn jetons_distincts() {
        let (a, b) = (new_token(), new_token());
        assert_ne!(a, b);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()), "{a}");
    }

    #[test]
    fn bloc_ajoute() {
        let out = patch_staging_lua(b"Initialize();");
        assert!(out.starts_with(b"Initialize();\r\n(function()\r\n-- "));
        assert!(out.ends_with(b"\r\nend)();\r\n"), "bloc dans sa propre fonction");
        assert!(LUA_BLOCK.contains("BGE - "));
        for &(_, name) in NATIVES {
            let name = std::str::from_utf8(&name[..name.len() - 1]).unwrap();
            assert!(LUA_BLOCK.contains(name), "{name} posée mais pas utilisée par le bloc");
        }
    }

    #[test]
    fn bouton_du_check() {
        let src = "<Context>\r\n  <Container ID=\"TopPanel\">\r\n    <Grid>\r\n      <GridButton ID=\"BackButton\" Anchor=\"R,C\" Offset=\"1,0\"/>\r\n      <Stack ID=\"LeftTopButtonStack\"/>\r\n    </Grid>\r\n  </Container>\r\n</Context>\r\n";
        let out = String::from_utf8(patch_staging_xml(src.as_bytes()).unwrap()).unwrap();
        let (back, bouton, pile) = (out.find("BackButton").unwrap(), out.find(BOUTON_CHECK).unwrap(), out.find("LeftTopButtonStack").unwrap());
        assert!(back < bouton && bouton < pile, "{out}");
        assert!(out.contains(&format!("\r\n      {BOUTON_CHECK}")), "même retrait que BackButton : {out}");
        let (minuteur, fin) = (out.find("BGD_SalonMinuteur").unwrap(), out.rfind("</Context>").unwrap());
        assert!(pile < minuteur && minuteur < fin);
        assert!(BOUTON_CHECK.contains(r#"Anchor="L,C" Offset="180,0" Size="150,38""#), "symétrique du MOD CHECK de MPH");
        assert!(patch_staging_xml(out.as_bytes()).is_err(), "pas deux fois");
        assert!(patch_staging_xml(b"<Context></Context>").is_err(), "sans BackButton");
        assert!(LUA_BLOCK.contains("BGD_CheckButton") && LUA_BLOCK.contains("BGD_SalonMinuteur"));
    }

    #[test]
    fn version_du_proxy_de_gamecore() {
        assert_eq!(raison_version(Some(VERSION)), None);
        let r = raison_version(Some("0.0.1")).unwrap();
        assert!(r.contains(&format!("winmm.dll {VERSION}")) && r.contains("BGD_GameCore_XP2.dll 0.0.1"), "{r}");
        let r = raison_version(None).unwrap();
        assert!(r.contains(&format!("winmm.dll {VERSION}")) && r.contains("sans version"), "{r}");
        // La marque dans le fichier, telle que la grave proxy/src/lib_windows.rs.
        let mut dll = b"MZ\0\0BgdVersion\0BgdVersion=\x01\0".to_vec();
        dll.extend_from_slice(format!("xx{MARQUE}0.9.1-rc.2\0yy").as_bytes());
        assert_eq!(version_marquee(&dll).as_deref(), Some("0.9.1-rc.2"));
        assert_eq!(version_marquee(b"MZ RolloverProxyStatus BgdVersion\0"), None, "proxy plus ancien : pas de marque");
        assert_eq!(version_marquee(format!("{MARQUE}0.8.0").as_bytes()), None, "sans NUL final");
        assert_eq!(version_valide(b"0.8.0"), Some("0.8.0".into()));
        assert_eq!(version_valide(b""), None);
        assert_eq!(version_valide(b"0.8 0"), None);
    }

    #[test]
    fn interrupteur_general() {
        assert!(actif_off("mode=coalesce\r\nactif=off\r\n"));
        assert!(!actif_off("actif=off\nactif=on\n"), "la dernière occurrence compte");
        assert!(!actif_off("mode=coalesce\n"), "absent : actif");
        assert!(bge_actif(Ok(("mode=coalesce\n".into(), true))));
        assert!(!bge_actif(Ok(("actif=off\n".into(), true))), "désactivé");
        assert!(!bge_actif(Ok((String::new(), false))), "proxy de GameCore absent");
    }

    /// Compiler LoadScreen.lua oublie la durée de guerre de la partie précédente.
    #[test]
    fn duree_guerre_oubliee_au_chargement() {
        GUERRE.store(10, Ordering::Relaxed);
        // Hors du jeu, HavokScript est absent : les natives ne sont pas posées, l'état n'est pas lu.
        unsafe { prepare_chargement(std::ptr::null_mut(), b"Initialize();") };
        assert_eq!(duree_guerre(), 0);
    }

    #[test]
    fn bloc_de_chargement() {
        assert!(patch_load_screen_lua(b"Initialize();").starts_with(b"Initialize();\r\n-- "));
        assert!(patch_in_game_lua(b"Initialize();").starts_with(b"Initialize();\r\n-- "));
        for &(_, name) in PARTIE_NATIVES {
            let name = std::str::from_utf8(&name[..name.len() - 1]).unwrap();
            // Dans le même InGame.lua, le bloc du proxy de GameCore se sert aussi de ces natives.
            let depart = include_str!("../../proxy/src/ui_depart.lua");
            assert!(PARTIE_BLOCK.contains(name) || depart.contains(name), "{name} posée mais pas utilisée");
        }
        assert!(patch_setup_parameters_lua(b"x = 1").starts_with(b"x = 1\r\n-- "));
        let src = b"for i, row in ipairs(q) do\r\n\t\tparameter_queries[row.ParameterQueryId] = row;\r\n\tend";
        assert_eq!(
            corriger_criteres(src).unwrap(),
            b"for i, row in ipairs(q) do\r\n\t\trow.Criteria = nil; row.Dependencies = nil; parameter_queries[row.ParameterQueryId] = row;\r\n\tend"
        );
        assert!(corriger_criteres(b"x = 1").is_none());
        assert!(corriger_criteres(&[&src[..], &src[..]].concat()).is_none(), "deux fois : autre version, rien");
        // Les SetupParameters.lua installés (jeu, MPH) : la ligne y est une seule fois.
        for chemin in [
            r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Assets\UI\Scripts\SetupParameters.lua",
            r"C:\Program Files (x86)\Steam\steamapps\workshop\content\289070\3307282026\ui\setupparameters.lua",
        ] {
            if let Ok(f) = std::fs::read(chemin) {
                assert!(corriger_criteres(&f).is_some(), "{chemin}");
            }
        }
        for &(_, name) in OPTION_NATIVES {
            let name = std::str::from_utf8(&name[..name.len() - 1]).unwrap();
            assert!(OPTION_BLOCK.contains(name), "{name} posée mais pas utilisée");
        }
        // Dans l'autre sens : chaque native appelée par le bloc doit être posée (sinon le bloc la
        // voit nil et se tait, comme Civ6Proxy_Actif perdue au merge des PR #7 et #9).
        let posees: Vec<&str> = OPTION_NATIVES.iter().map(|&(_, n)| std::str::from_utf8(&n[..n.len() - 1]).unwrap()).collect();
        for (i, _) in OPTION_BLOCK.match_indices("Civ6Proxy_") {
            let nom: String = OPTION_BLOCK[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            assert!(posees.contains(&nom.as_str()), "{nom} utilisée par option_partie.lua mais pas posée");
        }
        for &(_, name) in CHARGEMENT_NATIVES {
            let name = std::str::from_utf8(&name[..name.len() - 1]).unwrap();
            assert!(CHARGEMENT_BLOCK.contains(name), "{name} posée mais pas utilisée");
        }
    }

    #[test]
    fn version_lisible() {
        // Annonce « <version>@<jeton>#<jeton> », verdict « <version>@<jeton>:<1|0>:<jetons> » : la
        // version ne doit contenir aucun de ces séparateurs.
        assert!(!VERSION.is_empty() && !VERSION.contains(['@', '#', ':', ',']), "{VERSION}");
    }
}
