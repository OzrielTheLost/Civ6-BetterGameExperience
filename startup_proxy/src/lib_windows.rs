// Racine du crate sous Windows, incluse par lib.rs (voir lib.rs pour la description).

// Modules communs avec le proxy de GameCore, qui y trouvent `crate::win` et `crate::patch`.
#[allow(dead_code)]
#[path = "../../proxy/src/exe.rs"]
mod exe;
#[allow(dead_code)]
#[path = "../../proxy/src/patch.rs"]
mod patch;
#[allow(dead_code)]
#[path = "../../proxy/src/win.rs"]
mod win;
#[path = "../../proxy/src/noms.rs"]
mod noms;
#[path = "../../proxy/src/pe.rs"]
mod pe;

mod absent_turn;
mod baisse_bits;
mod chargeur;
mod options_texte;
mod salon_texte;
mod recherche_dirigeants;
mod xml_texte;
mod rapport_texte;
mod http;
mod wine;
mod relais;
mod options;
mod logos;
mod maj;
mod salon;
mod rapport;
mod messages;
mod relink;
mod pings;
mod snapshots;
mod reparation_synchro;
mod synchro_compacte;
mod cache_synchro;
mod relecture_sur_place;
mod archives;
mod creation_sur_place;
mod loyaute;
mod synchro_commune;
mod maths_communes;
mod ecouteurs_lua;
mod ecouteurs_lua_regle;
mod attente_ecouteurs;
mod attente_ecouteurs_regle;
mod medias;
mod rejoin;
mod flush;
mod sync_notes;
mod sync_notes_texte;
mod controles_perimes;
mod remap;
mod remap_texte;
mod reload_all;
mod resynchro_volume;
mod index_synchro;
mod motifs;
mod assets;
mod ramasse_miettes;
mod bdd;
mod config_gardee;
mod localisation;
mod vsync;
mod fin_chargement;
mod pool;
mod remap_leger;
mod presets_mph;
mod presets_texte;
#[cfg(feature = "diag")]
mod zones;
mod debit_steam;
#[path = "../../proxy/src/version.rs"]
mod version;

use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

static SELF_MODULE: AtomicUsize = AtomicUsize::new(0);
static STATUS: AtomicU32 = AtomicU32::new(0);

/// Export de diagnostic, et marque que `install.ps1` cherche dans le fichier : DllMain appelée (1).
#[no_mangle]
pub extern "system" fn StartupProxyStatus() -> u32 {
    STATUS.load(Ordering::Relaxed)
}

/// Export lu par le proxy de GameCore avant chaque correctif POL : 1 s'ils sont actifs pour la
/// partie en cours (voir `salon`).
#[no_mangle]
pub extern "system" fn BgdPolActifs() -> u32 {
    salon::pol_actifs() as u32
}

/// Export lu par le proxy de GameCore avant `drop_slot` et `absent_reactivation` : 1 si la protection
/// des départs est active pour la partie en cours (voir `salon`).
#[no_mangle]
pub extern "system" fn BgdDepartsActifs() -> u32 {
    salon::departs_actifs() as u32
}

/// Export lu par le proxy de GameCore avant chaque correctif POL à bit (`POL_BIT_*`, version.rs) : les
/// bits actifs, aucun sans les correctifs POL (voir `salon`).
#[no_mangle]
pub extern "system" fn BgdPolBits() -> u32 {
    salon::pol_bits()
}

/// Export lu par le proxy de GameCore : 1 si la partie chargée est une partie en réseau en direct
/// (ni solo, ni hotseat, ni PlayByCloud), posé à chaque écran de chargement (voir `salon`).
#[no_mangle]
pub extern "system" fn BgdPartieReseau() -> u32 {
    salon::partie_reseau() as u32
}

/// Export lu par le proxy de GameCore (`messages_retenus`) avant chaque message : 1 s'il doit arrêter
/// de vider sa file, des événements attendant leurs écouteurs Lua (voir `attente_ecouteurs`).
#[no_mangle]
pub extern "system" fn BgdEvenementsEnAttente() -> u32 {
    attente_ecouteurs::en_attente()
}

/// Export appelé par le proxy de GameCore (`messages_retenus`) à chaque nouveau contexte de partie :
/// les comptes de `attente_ecouteurs` repartent de zéro.
#[no_mangle]
pub extern "system" fn BgdEvenementsNouvellePartie() {
    attente_ecouteurs::nouvelle_partie()
}

/// Exports lus par le proxy de GameCore (`executions`) : le compteur des messages qu'il exécute, et
/// l'état de ses détours (voir `cache_synchro`).
#[no_mangle]
pub extern "system" fn BgdMessagesGameCore() -> *const std::sync::atomic::AtomicU64 {
    cache_synchro::messages_counter()
}

#[no_mangle]
pub extern "system" fn BgdSuiviMessages(on: u32) {
    cache_synchro::messages_tracked(on)
}

/// Tests: path of the exe a table index stands for, in the order of the tables: 0 and 1 the
/// 1.0.12.74 build (`CIV6_EXE_74_DIR`, or the installed game when unset), 2 and 3 the 1.0.12.58
/// build (`CIV6_EXE_58_DIR`), 4 and 5 the 1.0.12.54 build, Epic's (`CIV6_EXE_54_DIR`, or
/// `binaires_jeu/1.0.12.54` when unset). A build whose folder is not set or lacks the file is skipped.
#[cfg(test)]
pub(crate) fn test_exe(installed: &str, index: usize, name: &str) -> String {
    let var = ["CIV6_EXE_74_DIR", "CIV6_EXE_58_DIR", "CIV6_EXE_54_DIR"][index / 2];
    match std::env::var(var) {
        Ok(dir) => format!(r"{dir}\{name}"),
        Err(_) if index / 2 == 0 => format!(r"{installed}\{name}"),
        Err(_) if index / 2 == 2 => format!(concat!(env!("CARGO_MANIFEST_DIR"), r"\..\binaires_jeu\1.0.12.54\{}"), name),
        Err(_) => format!("{var} not set"),
    }
}

/// Tests: the Gathering Storm GameCore of the 1.0.12.74 game, found from `CIV6_EXE_74_DIR` like the exes
/// (or in the installed game when unset).
#[cfg(test)]
pub(crate) fn test_gamecore() -> String {
    let jeu = std::env::var("CIV6_EXE_74_DIR").map(|d| format!(r"{d}\..\..\.."));
    let jeu = jeu.unwrap_or_else(|_| r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI".into());
    format!(r"{jeu}\DLC\Expansion2\Binaries\Win64\GameCore_XP2_FinalRelease.dll")
}

pub(crate) fn log(msg: &str) {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("Civ6RolloverProxy")) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("RolloverProxy.log")) {
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

/// Dossier du proxy, celui de l'exe.
pub(crate) fn self_dir() -> Option<std::path::PathBuf> {
    let mut buf = [0u16; 1024];
    let n = unsafe {
        win::GetModuleFileNameW(SELF_MODULE.load(Ordering::Relaxed) as win::HMODULE, buf.as_mut_ptr(), buf.len() as u32)
    } as usize;
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    path.parent().map(|p| p.to_path_buf())
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: win::HMODULE, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == win::DLL_PROCESS_ATTACH {
        SELF_MODULE.store(module as usize, Ordering::Relaxed);
        STATUS.fetch_or(1, Ordering::Relaxed);
        win::DisableThreadLibraryCalls(module);
        // Sous le verrou du chargeur : des appels à kernel32, déjà initialisée, et le chargement de
        // la winmm de System32, avant tout le reste (les modules qui importent winmm passent après).
        let relais = relais::init();
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        log(&format!("démarrage : proxy winmm chargé dans {exe}, BetterGameExperience {}", version::VERSION));
        match relais {
            Ok((path, 0)) => log(&format!("démarrage : exports relayés vers {path}")),
            Ok((path, n)) => log(&format!("démarrage : exports relayés vers {path}, {n} absents de cette winmm (rendent 0)")),
            Err(e) => log(&format!("démarrage : relais de winmm impossibles : {e}")),
        }
        // Hors de l'exe du jeu (tests), on ne pose rien.
        let name = exe.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
        if name.starts_with("civilizationvi") {
            // Pour l'installeur (updater/src/windows/game.rs) : le jeu tourne. Le handle n'est jamais
            // fermé, le mutex disparaît avec le processus.
            let mutex: Vec<u16> = format!("Local\\{}", noms::MUTEX_JEU).encode_utf16().chain([0]).collect();
            win::CreateMutexW(std::ptr::null_mut(), 0, mutex.as_ptr());
            if let Some(v) = patch::unsupported_game() {
                // Version du jeu non prise en charge (1.0.12.72 depuis le 2026-11-23) : aucun
                // correctif. Restent le chargement du proxy de GameCore, qui refuse lui-même cette
                // version, et l'accroche du Lua, pour le dire au joueur (menu, salon, rapport de bug).
                log(&format!("démarrage : jeu {v} non pris en charge par BetterGameExperience, aucun correctif posé"));
                chargeur::install(win::GetModuleHandleW(std::ptr::null()) as usize);
                options::install();
                return 1;
            }
            // Avant que le jeu ne cherche ses mods (DLC\BGEPings).
            medias::installer();
            chargeur::install(win::GetModuleHandleW(std::ptr::null()) as usize);
            options::install();
            logos::install();
            messages::install();
            relink::install();
            pings::install();
            snapshots::install();
            rejoin::install();
            reload_all::install();
            absent_turn::install();
            flush::install();
            // Avant sync_notes et reparation_synchro : il reconnaît le gestionnaire comme ce dernier,
            // sur des appels encore intacts, même avec `sync_notes=off`. Ses sites ne recouvrent pas
            // les leurs.
            cache_synchro::install();
            sync_notes::install();
            // Après sync_notes : il redirige les deux mêmes appels, reparation_synchro s'enchaîne au sien.
            reparation_synchro::install();
            relecture_sur_place::install();
            creation_sur_place::install();
            // Après ces deux derniers : il redirige le même appel que reparation_synchro, et son refus passe
            // par le détour de creation_sur_place.
            loyaute::install();
            ecouteurs_lua::install();
            attente_ecouteurs::install();
            // En dernier sur deux appels qu'il enchaîne. L'appel du gestionnaire de l'hôte passe
            // ensuite par loyaute, reparation_synchro et sync_notes : ils ne voient qu'une table
            // entière, reconstruite ou envoyée telle quelle. L'entrée de traitement du contrôle passe
            // par reload_all, qui voit la ligne témoin d'une empreinte mais n'en lit que l'en-tête.
            synchro_compacte::install();
            let exe_base = win::GetModuleHandleW(std::ptr::null()) as usize;
            assets::install(exe_base);
            ramasse_miettes::install(exe_base);
            bdd::install(exe_base);
            config_gardee::install(exe_base);
            vsync::install(exe_base);
            fin_chargement::install(exe_base);
            pool::install(exe_base);
            remap_leger::install(exe_base);
            #[cfg(feature = "diag")]
            zones::install();
            // Après les modules du contrôle de synchro : leurs recherches lisent intactes les fonctions
            // dont il détourne l'entrée (construction, lecture, traitement du contrôle).
            index_synchro::install();
            debit_steam::install();
            // En dernier : il redirige l'appel de la boucle des contrôles après tous les modules qui le
            // redirigent aussi (sync_notes, reparation_synchro, loyaute…). Son détour est le premier appelé.
            controles_perimes::install();
        }
    }
    1
}
