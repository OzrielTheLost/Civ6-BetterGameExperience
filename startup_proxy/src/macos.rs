//! Chargeur macOS : `libBGE_Chargeur.dylib`, injectée dans le jeu par `DYLD_INSERT_LIBRARIES`
//! (option de lancement Steam posée par le lanceur, voir updater/README.md, « macOS »). C'est le
//! pendant du proxy de démarrage `winmm.dll` : il fait charger le proxy de GameCore à la place de
//! l'original.
//!
//! - Son constructeur ne fait rien hors de `Civ6_Exe_Child`, le jeu : `Civ6_Exe`, le lanceur d'Aspyr
//!   qui le démarre, reçoit aussi la variable.
//! - Il remplace les pointeurs d'import `_dlopen` de l'exe (`__got`, `__la_symbol_ptr` : des données,
//!   pas du code signé), comme le chargeur Windows remplace `LoadLibraryW/A` dans sa table d'imports.
//!   Mesuré sur un Mac ordinaire, SIP actif : analyses/macos/README.md.
//! - Quand l'exe ouvre `GameCore_XP2.dll`, le chargeur ouvre `BGD_GameCore_XP2.dylib` (dans
//!   `BGE_DYLIBS`, posé par le lanceur) en lui passant le chemin de l'original
//!   (`BGE_GAMECORE_ORIGINAL`). Le proxy charge l'original par ses propres imports, qui ne passent pas
//!   par cette accroche. Si le proxy manque ou n'a pas pu charger l'original, l'original est chargé tel
//!   quel : le jeu tourne sans BetterGameExperience.
//!
//! Journal commun aux deux dylibs : `~/Library/Application Support/BetterGameExperience/RolloverProxy.log`.

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

#[path = "../../proxy/src/noms.rs"]
#[allow(dead_code)]
mod noms;
#[path = "../../proxy/src/version.rs"]
#[allow(dead_code)]
mod version;
#[path = "../../proxy/src/macho.rs"]
#[allow(dead_code)]
pub(crate) mod macho;
#[path = "../../proxy/src/journal_mac.rs"]
pub(crate) mod journal;
#[path = "../../proxy/src/patch_mac.rs"]
#[allow(dead_code)]
pub(crate) mod patch;
#[path = "macos_lua.rs"]
mod lua;
#[path = "macos_xml.rs"]
mod xml;
#[path = "options_texte.rs"]
#[allow(dead_code)]
mod options_texte;
#[path = "macos_options.rs"]
mod options;
#[path = "macos_pol.rs"]
mod pol;
#[path = "macos_salon.rs"]
mod salon;
#[path = "salon_texte.rs"]
#[allow(dead_code)]
mod salon_texte;
#[path = "recherche_dirigeants.rs"]
mod recherche_dirigeants;
#[path = "macos_presets.rs"]
mod presets;
#[path = "presets_texte.rs"]
mod presets_texte;
#[path = "xml_texte.rs"]
mod xml_texte;
#[path = "macos_absent.rs"]
mod absent;
#[path = "macos_congres.rs"]
mod congres;
#[path = "../../proxy/src/congres_texte.rs"]
mod congres_texte;
#[path = "macos_depart.rs"]
mod depart;
#[path = "macos_mph.rs"]
mod mph;
#[path = "macos_ui.rs"]
mod ui;
#[path = "macos_mods.rs"]
mod mods;
#[path = "macos_plantage.rs"]
mod plantage;
#[path = "../../proxy/src/mods_texte.rs"]
#[allow(dead_code)]
mod mods_texte;
#[path = "../../proxy/src/ui_texte.rs"]
#[allow(dead_code)]
mod ui_texte;
#[path = "macos_bsm.rs"]
mod bsm;
#[path = "../../proxy/src/bsm_texte.rs"]
mod bsm_texte;
#[path = "../../proxy/src/mph_texte.rs"]
mod mph_texte;
#[path = "macos_reload.rs"]
mod reload;
#[cfg(test)]
#[path = "../../proxy/src/cibles_mac.rs"]
mod cibles;
#[path = "macos_messages.rs"]
mod messages;
#[path = "macos_flush.rs"]
mod flush;
#[path = "macos_carte.rs"]
mod carte;
#[path = "macos_pings.rs"]
mod pings;
#[path = "macos_signaux.rs"]
mod signaux;
#[path = "macos_remap.rs"]
mod remap;
#[path = "remap_texte.rs"]
mod remap_texte;
#[path = "macos_sync_notes.rs"]
mod sync_notes;
#[path = "sync_notes_texte.rs"]
mod sync_notes_texte;
#[path = "macos_resynchro_volume.rs"]
mod resynchro_volume;
#[path = "macos_cache_synchro.rs"]
mod cache_synchro;
#[path = "macos_reparation_synchro.rs"]
mod reparation_synchro;
#[path = "../../proxy/src/pings_texte.rs"]
#[allow(dead_code)]
mod pings_texte;
#[path = "macos_debit.rs"]
mod debit;
#[path = "macos_relink.rs"]
mod relink;
#[path = "macos_logos.rs"]
mod logos;
#[path = "ecouteurs_lua_regle.rs"]
#[allow(dead_code)]
mod ecouteurs_lua_regle;
#[path = "macos_ecouteurs_lua.rs"]
mod ecouteurs_lua;
#[path = "attente_ecouteurs_regle.rs"]
mod attente_ecouteurs_regle;
#[path = "macos_attente_ecouteurs.rs"]
mod attente_ecouteurs;
#[path = "rapport_texte.rs"]
mod rapport_texte;
#[path = "macos_rapport.rs"]
mod rapport;

use journal::log;

static STATUS: AtomicU32 = AtomicU32::new(0);
const ST_CHARGE: u32 = 1;
const ST_ACCROCHE: u32 = 2;
const ST_PROXY: u32 = 4;

/// Export de diagnostic, et marque que le lanceur cherche dans le fichier : chargé (1), accroche
/// posée (2), proxy de GameCore chargé à la place de l'original (4).
#[no_mangle]
pub extern "C" fn StartupProxyStatus() -> u32 {
    STATUS.load(Ordering::Relaxed)
}

/// Nom de l'exe du jeu, que Steam lance par `%command%`.
const JEU: &str = "Civ6_Exe_Child";

extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn dlerror() -> *const c_char;
    fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
}

#[repr(C)]
struct DlInfo {
    dli_fname: *const c_char,
    dli_fbase: *mut c_void,
    dli_sname: *const c_char,
    dli_saddr: *mut c_void,
}

fn derniere_erreur() -> String {
    let e = unsafe { dlerror() };
    if e.is_null() {
        "?".into()
    } else {
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

/// Dossier des dylibs : `BGE_DYLIBS`, sinon celui de ce chargeur (essais à la main).
pub(crate) fn dossier_dylibs() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("BGE_DYLIBS").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    let mut info = DlInfo { dli_fname: std::ptr::null(), dli_fbase: std::ptr::null_mut(), dli_sname: std::ptr::null(), dli_saddr: std::ptr::null_mut() };
    if unsafe { dladdr(StartupProxyStatus as *const c_void, &mut info) } == 0 || info.dli_fname.is_null() {
        return None;
    }
    let moi = PathBuf::from(unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy().into_owned());
    moi.parent().map(Path::to_path_buf)
}

/// Le chemin désigne-t-il l'original de GameCore (`…/GameCore_XP2.dll`) ?
fn est_gamecore(chemin: &str) -> bool {
    chemin.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(noms::MAC_GAMECORE))
}

/// Adresse du vrai `dlopen`, pour les appels de l'exe qui ne concernent pas GameCore.
static VRAI_DLOPEN: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Vrai pendant que le chargeur ouvre le proxy : un `dlopen` de GameCore venu de l'exe à ce
    /// moment-là passe tel quel.
    static EN_COURS: Cell<bool> = const { Cell::new(false) };
}

/// Le `dlopen` que l'exe appelle désormais.
unsafe extern "C" fn accroche_dlopen(chemin: *const c_char, mode: c_int) -> *mut c_void {
    let vrai: unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void = std::mem::transmute(VRAI_DLOPEN.load(Ordering::Relaxed));
    if chemin.is_null() || EN_COURS.with(Cell::get) {
        return vrai(chemin, mode);
    }
    let demande = CStr::from_ptr(chemin).to_string_lossy().into_owned();
    if !est_gamecore(&demande) {
        return vrai(chemin, mode);
    }
    match ouvrir_proxy(&demande, mode) {
        Some(h) => h,
        None => vrai(chemin, mode),
    }
}

/// Ouvre le proxy de GameCore à la place de `original`. `None` (l'original sera ouvert tel quel) si
/// le proxy manque, ne s'ouvre pas, ou n'a pas pu charger l'original.
unsafe fn ouvrir_proxy(original: &str, mode: c_int) -> Option<*mut c_void> {
    let proxy = dossier_dylibs()?.join(noms::MAC_GAMECORE_PROXY);
    if !proxy.is_file() {
        log(&format!("chargeur : {original} demandé, {} absent : original chargé", proxy.display()));
        return None;
    }
    std::env::set_var("BGE_GAMECORE_ORIGINAL", original);
    let c = CString::new(proxy.as_os_str().as_encoded_bytes()).ok()?;
    EN_COURS.with(|e| e.set(true));
    let h = dlopen(c.as_ptr(), mode);
    EN_COURS.with(|e| e.set(false));
    if h.is_null() {
        log(&format!("chargeur : ouverture de {} impossible ({}) : original chargé", proxy.display(), derniere_erreur()));
        return None;
    }
    // Le proxy dit s'il a chargé l'original (bit 2 de RolloverProxyStatus) : sans lui, il ne peut
    // rien relayer.
    let status = dlsym(h, c"RolloverProxyStatus".as_ptr());
    let ok = !status.is_null() && {
        let f: extern "C" fn() -> u32 = std::mem::transmute(status);
        f() & 2 != 0
    };
    if !ok {
        log("chargeur : le proxy de GameCore n'a pas chargé l'original : original chargé");
        dlclose(h);
        return None;
    }
    STATUS.fetch_or(ST_PROXY, Ordering::Relaxed);
    salon::PROXY.store(h as usize, Ordering::Relaxed);
    log(&format!("chargeur : {original} demandé, {} chargé à sa place", noms::MAC_GAMECORE_PROXY));
    plantage::installer("au chargement de GameCore");
    Some(h)
}

/// Pose l'accroche de `dlopen` dans l'exe.
unsafe fn installer() {
    let Some((mh, slide)) = macho::executable() else {
        log("chargeur : exécutable principal introuvable parmi les images");
        return;
    };
    VRAI_DLOPEN.store(dlopen as *const () as usize, Ordering::Relaxed);
    match macho::hook_import(mh, slide, "_dlopen", accroche_dlopen as *const () as usize) {
        Ok(0) => log("chargeur : import dlopen introuvable ou non modifiable dans l'exe"),
        Ok(n) => {
            STATUS.fetch_or(ST_ACCROCHE, Ordering::Relaxed);
            log(&format!("chargeur : accroche de dlopen posée ({n} pointeur{})", if n > 1 { "s" } else { "" }));
        }
        Err(e) => log(&format!("chargeur : accroche de dlopen impossible : {e}")),
    }
    if let Err(e) = lua::installer(mh, slide) {
        log(&format!("lua : accroche impossible : {e}"));
    }
    if let Err(e) = options::installer(mh, slide) {
        log(&format!("options : natives impossibles : {e}"));
    }
    if let Err(e) = xml::installer(mh, slide) {
        log(&format!("xml : accroche impossible : {e}"));
    }
    if let Err(e) = absent::installer(mh, slide) {
        log(&format!("absent : {e}"));
    }
    if let Err(e) = messages::installer(mh, slide) {
        log(&format!("messages : {e}"));
    }
    if let Err(e) = flush::installer(mh, slide) {
        log(&format!("queue flush: {e}"));
    }
    if let Err(e) = carte::installer(mh, slide) {
        log(&format!("carte : {e}"));
    }
    if let Err(e) = pings::installer(mh, slide) {
        log(&format!("pings: {e}"));
    }
    if let Err(e) = remap::installer(mh, slide) {
        log(&format!("remap : {e}"));
    }
    // Le gestionnaire de l'hôte est vérifié avant que le cache ne réécrive son appel au hachage.
    let notes_verifiees = sync_notes::verifier(slide);
    if let Err(e) = cache_synchro::installer(mh, slide) {
        log(&format!("sync hash cache: {e}"));
    }
    if let Err(e) = sync_notes::installer(mh, slide, notes_verifiees) {
        log(&format!("sync notes: {e}"));
    }
    if let Err(e) = reload::installer(mh, slide) {
        log(&format!("reload : {e}"));
    }
    if let Err(e) = debit::installer(mh, slide) {
        log(&format!("debit steam : {e}"));
    }
    if let Err(e) = relink::installer(mh, slide) {
        log(&format!("relink: {e}"));
    }
    if let Err(e) = logos::installer(mh, slide) {
        log(&format!("logos : {e}"));
    }
    poser_essais(slide);
    if std::env::var_os("BGE_DIAG_FICHIERS").is_some() {
        lua::diag_fichiers(mh, slide);
    }
    // Le réglage `macos_essai`, lu une fois pour la session (`pol::poses`).
    if version::POL_BITS != 0 {
        log(&format!("pol : correctifs à bit posés pour cette session : {} sur {}", pol::poses(), version::POL_BITS));
    }
}

/// Les correctifs à bit de l'exe portés sur le Mac (`POL_BITS`, version.rs), posés comme ceux de
/// GameCore (`poser_essais` du proxy) : tous avec `macos_essai=on`, sinon ceux qu'un essai avec un PC
/// a confirmés (`MAC_SANS_ESSAI`, `bits_mac_poses`). Un échec refuse le bit (`pol::refuser`), que ce
/// Mac n'annonce alors pas.
unsafe fn poser_essais(slide: isize) {
    // Une ligne par correctif, séparées : les branches des portages se fusionnent sans conflit.
    let essais: [(&str, u32, unsafe fn(isize) -> Result<String, String>); 2] = [
        ("ordre des écouteurs Lua", version::POL_BIT_ECOUTEURS_LUA, ecouteurs_lua::installer),

        ("attente des écouteurs", version::POL_BIT_ATTENTE_ECOUTEURS, attente_ecouteurs::installer),
    ];
    let portes = essais.iter().fold(0, |b, e| b | e.1) & version::POL_BITS;
    if portes == 0 {
        return;
    }
    if salon_texte::actif_off(&options::lire().unwrap_or_default()) {
        log("correctifs à bit de l'exe : actif=off, aucun posé");
        return;
    }
    // Le réglage lu une fois pour la session, comme pour le proxy de GameCore (`pol::poses`).
    let poses = pol::poses() & portes;
    if poses == 0 {
        log(&format!("correctifs à bit de l'exe : macos_essai=off, aucun posé (portés : {portes})"));
        return;
    }
    if poses != portes {
        log(&format!("correctifs à bit de l'exe : macos_essai=off, seuls ceux de MAC_SANS_ESSAI posés ({poses} sur {portes})"));
    }
    for (nom, bit, installer) in essais {
        if poses & bit == 0 {
            continue;
        }
        // Un correctif confirmé (`MAC_SANS_ESSAI`) ne se dit plus à l'essai.
        let nom = if version::MAC_SANS_ESSAI & bit != 0 { nom.to_string() } else { format!("{nom} (macos_essai)") };
        match installer(slide) {
            Ok(m) => log(&format!("{nom} : {m}")),
            Err(e) => {
                log(&format!("{nom} : {e}, bit {bit} refusé"));
                pol::refuser(bit);
            }
        }
    }
}

extern "C" fn demarrage() {
    STATUS.fetch_or(ST_CHARGE, Ordering::Relaxed);
    let exe = std::env::current_exe().unwrap_or_default();
    let nom = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // BGE_CHARGEUR_PARTOUT : essais hors du jeu (updater/macos/test).
    if nom != JEU && std::env::var_os("BGE_CHARGEUR_PARTOUT").is_none() {
        return;
    }
    log(&format!("démarrage : chargeur macOS chargé dans {}, BetterGameExperience {} ({})", exe.display(), version::VERSION, std::env::consts::ARCH));
    unsafe {
        plantage::installer("au démarrage");
        installer();
    }
}

/// Constructeur de la dylib, appelé par dyld au chargement.
#[used]
#[link_section = "__DATA,__mod_init_func"]
static CONSTRUCTEUR: extern "C" fn() = demarrage;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamecore_reconnu() {
        assert!(est_gamecore("/x/Civ6.app/Contents/MacOS/GameCore_XP2.dll"));
        assert!(est_gamecore("GameCore_XP2.dll"));
        assert!(!est_gamecore("/x/Civ6.app/Contents/MacOS/GameCore_XP1.dll"));
        assert!(!est_gamecore("/x/GameCore_XP2.dll/autre"));
    }
}

/// Message en haut de la pile Lua de `l` (l'erreur d'une compilation ratée), par
/// `hks_obj_tolstring`, exportée par l'exe. Vide s'il n'est pas lisible.
pub(crate) unsafe fn lua_message(l: *mut c_void) -> String {
    const RTLD_MAIN_ONLY: *mut c_void = -5isize as *mut c_void;
    let f = dlsym(RTLD_MAIN_ONLY, c"_Z17hks_obj_tolstringP9lua_StateP9HksObjectPm".as_ptr());
    if f.is_null() {
        return String::new();
    }
    let tolstring: unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, *mut usize) -> *const c_char = std::mem::transmute(f);
    let top = *((l as *const u8).add(0x48) as *const usize);
    let mut len = 0usize;
    let p = tolstring(l, (top - 16) as *mut c_void, &mut len);
    if p.is_null() {
        return String::new();
    }
    String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, len)).into_owned()
}
