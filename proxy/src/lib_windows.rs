// Racine du crate sous Windows, incluse par lib.rs (voir lib.rs pour la description).

mod absent_reactivation;
mod analyse_villes;
mod analyse_villes_regle;
mod avancement;
mod carte;
mod citoyens;
mod citoyens_regle;
mod clearing_ban;
mod coalesce;
mod congres;
mod congres_regle;
mod congres_texte;
mod conversions;
mod shared_sight;
mod ui_texte;
mod mods_texte;
mod debordement;
mod delaunay;
mod depart;
mod detours;
mod drop_slot;
mod duree_guerre;
mod duree_guerre_regle;
mod echange;
mod empilement;
mod empilement_regle;
mod unites_promises;
mod partie_chargee;
mod exe;
mod executions;
mod fin_tour;
mod forward;
mod free_city_pressure;
mod on_improvement;
mod leftover_plans;
mod free_cities_raid;
mod improvements;
mod journal_chokepoints;
mod bsm_texte;
mod messages_retenus;
mod mods_ui;
mod mph_texte;
mod noms;
mod numeros_serie;
mod numeros_serie_regle;
mod patch;
mod pe;
mod places_libres;
mod places_libres_regle;
mod pings;
mod pings_texte;
mod pol;
mod ports;
mod production_calcul;
mod production_modifiers;
mod priorites;
mod priorites_culture;
#[cfg(feature = "diag")]
mod priorites_diag;
mod priorites_regle;
mod progression_unites;
mod progression_unites_regle;
mod raid_trigger;
mod razed_city;
mod gouverneur_parti;
mod relecture;
mod relecture_carte_regle;
mod relecture_ia_regle;
mod remembered_map;
mod remembered_map_rules;
mod rendements;
mod rendements_empire;
mod spectateurs;
mod spectateurs_calcul;
mod tours;
mod trade_window;
mod trade_window_windows;
mod ui;
#[allow(dead_code)] // RELEASE ne sert qu'au proxy de démarrage.
mod version;
mod vision_guerre;
mod win;
mod wmd;

use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

pub(crate) static SELF_MODULE: AtomicUsize = AtomicUsize::new(0);

/// Interrupteur général (`actif=on|off`, on par défaut) : off, le proxy charge l'originale et relaie
/// ses exports sans poser aucun détour, sans qu'il faille le désinstaller.
pub(crate) static ENABLED: AtomicBool = AtomicBool::new(true);

/// Étapes franchies, pour les tests : voir `RolloverProxyStatus`.
pub(crate) static STATUS: AtomicU32 = AtomicU32::new(0);
pub(crate) const ST_DLLMAIN: u32 = 1;
pub(crate) const ST_ORIGINAL: u32 = 2;
pub(crate) const ST_HOOKED: u32 = 8;
/// Correctifs POL posés (`citoyens`, `spectateurs`) : le proxy de démarrage ne s'annonce dans le salon que si ce
/// bit est là, une fois ce proxy chargé.
pub(crate) const ST_POL: u32 = 16;

/// Export de diagnostic : DllMain appelée (1), originale chargée (2), détours posés (8), correctifs
/// POL posés (16).
#[no_mangle]
pub extern "system" fn RolloverProxyStatus() -> u32 {
    STATUS.load(Ordering::Relaxed)
}

/// `BgdVersion=<VERSION>` terminée par un NUL : la marque que le proxy de démarrage cherche dans ce
/// fichier tant qu'il n'est pas chargé (premier salon d'une session). `BgdVersion` en rend la fin.
const LONGUEUR_MARQUE: usize = version::MARQUE.len() + version::VERSION.len() + 1;
#[used]
static MARQUE_VERSION: [u8; LONGUEUR_MARQUE] = {
    let (m, v) = (version::MARQUE.as_bytes(), version::VERSION.as_bytes());
    let mut out = [0u8; LONGUEUR_MARQUE];
    let mut i = 0;
    while i < m.len() {
        out[i] = m[i];
        i += 1;
    }
    let mut j = 0;
    while j < v.len() {
        out[i + j] = v[j];
        j += 1;
    }
    out
};

/// Export lu par le proxy de démarrage avant de s'annoncer dans le salon : `version::VERSION`, en
/// chaîne terminée par un NUL. Les correctifs POL sont ceux de ce proxy-ci : une version différente
/// de celle de `winmm.dll` (installation partielle), ou un proxy plus ancien sans cet export, et la
/// machine ne s'annonce pas (startup_proxy/src/salon.rs).
#[no_mangle]
pub extern "system" fn BgdVersion() -> *const u8 {
    MARQUE_VERSION[version::MARQUE.len()..].as_ptr()
}

/// Export de test : charge l'originale et pose les détours sans appeler aucune fonction du jeu.
#[no_mangle]
pub extern "system" fn RolloverProxyLoadOriginal() -> usize {
    forward::real_module()
}

/// Chemin du journal, calculé une fois : le dossier n'est pas recréé à chaque ligne.
fn log_path() -> Option<&'static std::path::Path> {
    static CHEMIN: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    CHEMIN
        .get_or_init(|| {
            let dir = std::path::Path::new(&std::env::var_os("LOCALAPPDATA")?).join("Civ6RolloverProxy");
            std::fs::create_dir_all(&dir).ok()?;
            Some(dir.join("RolloverProxy.log"))
        })
        .as_deref()
}

pub(crate) fn log(msg: &str) {
    let Some(path) = log_path() else { return };
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

pub(crate) fn self_dir() -> Option<std::path::PathBuf> {
    self_path()?.parent().map(|p| p.to_path_buf())
}

/// Chemin complet du proxy.
pub(crate) fn self_path() -> Option<std::path::PathBuf> {
    let mut buf = [0u16; 1024];
    let n = unsafe {
        win::GetModuleFileNameW(SELF_MODULE.load(Ordering::Relaxed) as win::HMODULE, buf.as_mut_ptr(), buf.len() as u32)
    } as usize;
    (n > 0).then(|| std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

pub(crate) fn read_config() {
    let Some(text) = self_dir().and_then(|d| std::fs::read_to_string(d.join("rollover_proxy.cfg")).ok()) else {
        return;
    };
    for line in text.lines() {
        if let Some(v) = line.trim().strip_prefix("actif=") {
            ENABLED.store(v.trim() != "off", Ordering::Relaxed);
        }
        if let Some(v) = line.trim().strip_prefix("mode=") {
            coalesce::set_mode(match v.trim() {
                "off" => coalesce::Mode::Off,
                "count" => coalesce::Mode::Count,
                _ => coalesce::Mode::Coalesce,
            });
        }
        if let Some(v) = line.trim().strip_prefix("portee=") {
            coalesce::set_scope(match v.trim() {
                "cascade" => coalesce::Scope::Cascade,
                _ => coalesce::Scope::Message,
            });
        }
        if let Some(v) = line.trim().strip_prefix("ameliorations=") {
            improvements::set_mode(match v.trim() {
                "count" => improvements::Mode::Count,
                "verify" => improvements::Mode::Verify,
                "fast" => improvements::Mode::Fast,
                "off" => improvements::Mode::Off,
                _ => improvements::Mode::Quiet,
            });
        }
        if let Some(v) = line.trim().strip_prefix("rendements=") {
            rendements::set_mode(match v.trim() {
                "count" => rendements::Mode::Count,
                "verify" => rendements::Mode::Verify,
                "fast" => rendements::Mode::Fast,
                "off" => rendements::Mode::Off,
                _ => rendements::Mode::Quiet,
            });
        }
        if let Some(v) = line.trim().strip_prefix("wmd_accel=") {
            // `off`, 1 ou une valeur illisible : pas d'accélération.
            wmd::set_factor(v.trim().parse::<f32>().ok().filter(|f| f.is_finite() && *f >= 1.0).unwrap_or(1.0));
        }
        if let Some(v) = line.trim().strip_prefix("trade_window=") {
            trade_window_windows::set_enabled(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("tours_production=") {
            tours::set_enabled(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_boutons=") {
            ui::set_boutons(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_recentrage=") {
            ui::set_recentrage(v.trim() == "on");
        }
        #[cfg(feature = "diag")]
        if let Some(v) = line.trim().strip_prefix("ui_journal=") {
            ui::set_journal(v.trim() == "on");
        }
        #[cfg(feature = "diag")]
        if let Some(v) = line.trim().strip_prefix("ui_mesure_epingles=") {
            ui::set_mesure_epingles(v.trim() == "on");
        }
        if let Some(v) = line.trim().strip_prefix("ui_mesure_mouvements=") {
            ui::set_mesure_mouvements(v.trim() == "on");
        }
        if let Some(v) = line.trim().strip_prefix("ui_epingles=") {
            ui::set_epingles(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_epingles_touches=") {
            ui::set_epingles_touches(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_carte_entiere=") {
            carte::set_enabled(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_banniere_annuler=") {
            ui::set_banniere_annuler(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_reduction_quartiers=") {
            ui::set_reduction_quartiers(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_formations=") {
            ui::set_formations(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_logement=") {
            ui::set_logement(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_espions=") {
            ui::set_espions(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_accord_quantites=") {
            ui::set_accord_quantites(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_accord_luxes=") {
            ui::set_accord_luxes(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_avancement=") {
            ui::set_avancement(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_debordement=") {
            debordement::set_enabled(v.trim() != "off");
        }
        #[cfg(feature = "diag")]
        if let Some(v) = line.trim().strip_prefix("diag_production=") {
            debordement::set_diag(v.trim() == "on");
        }
        if let Some(v) = line.trim().strip_prefix("ui_merveilles=") {
            ui::set_merveilles(v.trim() != "off");
        }
        #[cfg(feature = "diag")]
        if let Some(v) = line.trim().strip_prefix("ui_diag_accords=") {
            ui::set_diag_accords(v.trim() == "on");
        }
        if let Some(v) = line.trim().strip_prefix("ui_rendements=") {
            rendements_empire::set_enabled(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_charges=") {
            mods_ui::set_charges(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_routes=") {
            mods_ui::set_routes(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_notifications=") {
            mods_ui::set_notifications(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_bandeau=") {
            mods_ui::set_bandeau(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_politiques=") {
            mods_ui::set_politiques(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_rapports=") {
            mods_ui::set_rapports(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("ui_ressources_equipe=") {
            mods_ui::set_ressources_equipe(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("journal_chokepoints=") {
            journal_chokepoints::set_journal(v.trim() == "on");
        }
        if let Some(v) = line.trim().strip_prefix("delaunay_rapide=") {
            delaunay::set_mode(match v.trim() {
                "off" => delaunay::Mode::Off,
                "verifier" => delaunay::Mode::Verifier,
                _ => delaunay::Mode::On,
            });
        }
        // Correctifs POL : pas de réglage joueur. Les clés ne servent qu'aux builds de diagnostic,
        // pour comparer avec le jeu d'origine (off) ou mesurer (count) ; la release les ignore.
        if cfg!(feature = "diag") {
            if let Some(v) = line.trim().strip_prefix("unites_promises=") {
                unites_promises::set_mode(match v.trim() {
                    "off" => unites_promises::Mode::Off,
                    "count" => unites_promises::Mode::Count,
                    _ => unites_promises::Mode::On,
                });
            }
            if let Some(v) = line.trim().strip_prefix("visibilite_chargee=") {
                partie_chargee::set_visibility(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("ecouteurs_charges=") {
                partie_chargee::set_listeners(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("preferences_chargees=") {
                partie_chargee::set_preferences(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("vision_guerre=") {
                vision_guerre::set_enabled(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("progression_unites=") {
                progression_unites::set_enabled(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("priorites_tour=") {
                priorites::set_enabled(v.trim() != "off");
            }
            if let Some(v) = line.trim().strip_prefix("duree_guerre=") {
                duree_guerre::set_enabled(v.trim() != "off");
            }
        }
        if let Some(v) = line.trim().strip_prefix("relecture_fidele=") {
            relecture::set_enabled(v.trim() != "off");
        }
        if let Some(v) = line.trim().strip_prefix("depart_signaux=") {
            depart::set_signaux(v.trim() == "on");
        }
    }
    let coupees = nouveautes_coupees(&text);
    if !coupees.is_empty() {
        for (_, couper) in &coupees {
            couper();
        }
        let cles: Vec<&str> = coupees.iter().map(|(k, _)| *k).collect();
        log(&format!("ui_nouveautes=off : nouveautés coupées ({})", cles.join(", ")));
    }
}

/// Ajouts d'interface, marqués `nouveaute_ui` dans l'onglet (startup_proxy/src/options_proxy.lua),
/// et ce qui coupe chacun. La valeur « off » de chacun doit être le jeu sans l'ajout. Un test
/// (startup_proxy, `nouveautes_ui_communes_avec_le_proxy`) vérifie que les deux listes concordent.
/// Chaque nouvel ajout d'interface réglable va ici et porte `nouveaute_ui = true` dans l'onglet.
#[rustfmt::skip]
const NOUVEAUTES_UI: &[(&str, fn())] = &[
    ("wmd_accel", || wmd::set_factor(1.0)),
    ("ui_boutons", || ui::set_boutons(false)),
    ("ui_epingles_touches", || ui::set_epingles_touches(false)),
    ("ui_carte_entiere", || carte::set_enabled(false)),
    ("ui_banniere_annuler", || ui::set_banniere_annuler(false)),
    ("ui_reduction_quartiers", || ui::set_reduction_quartiers(false)),
    ("ui_formations", || ui::set_formations(false)),
    ("ui_debordement", || debordement::set_enabled(false)),
    ("ui_logement", || ui::set_logement(false)),
    ("ui_espions", || ui::set_espions(false)),
    ("ui_accord_quantites", || ui::set_accord_quantites(false)),
    ("ui_accord_luxes", || ui::set_accord_luxes(false)),
    ("ui_avancement", || ui::set_avancement(false)),
    ("ui_charges", || mods_ui::set_charges(false)),
    ("ui_routes", || mods_ui::set_routes(false)),
    ("ui_notifications", || mods_ui::set_notifications(false)),
    ("ui_bandeau", || mods_ui::set_bandeau(false)),
    ("ui_politiques", || mods_ui::set_politiques(false)),
    ("ui_rapports", || mods_ui::set_rapports(false)),
    ("ui_ressources_equipe", || mods_ui::set_ressources_equipe(false)),
];

/// `ui_nouveautes=off` : les ajouts d'interface absents du fichier sont coupés. Quand le joueur
/// choisit ce réglage, l'onglet écrit la valeur de chaque ajout déjà présent ; un ajout absent du
/// fichier est donc arrivé depuis, avec une mise à jour. Comme pour les autres clés, la dernière
/// ligne de `ui_nouveautes` l'emporte.
fn nouveautes_coupees(text: &str) -> Vec<(&'static str, fn())> {
    let mut coupees = false;
    let mut lues: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.trim().strip_prefix("ui_nouveautes=") {
            coupees = v.trim() == "off";
        }
        if let Some((k, _)) = line.split_once('=') {
            lues.push(k.trim());
        }
    }
    if !coupees {
        return Vec::new();
    }
    NOUVEAUTES_UI.iter().filter(|(k, _)| !lues.contains(k)).copied().collect()
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: win::HMODULE, reason: u32, reserved: *mut c_void) -> i32 {
    match reason {
        win::DLL_PROCESS_ATTACH => {
            SELF_MODULE.store(module as usize, Ordering::Relaxed);
            STATUS.fetch_or(ST_DLLMAIN, Ordering::Relaxed);
            win::DisableThreadLibraryCalls(module);
        }
        // Déchargement par FreeLibrary (reserved nul), pas fin du processus : l'originale reste
        // chargée, on y remet les octets d'origine pour qu'aucun saut ne vise ce proxy déchargé.
        win::DLL_PROCESS_DETACH if reserved.is_null() => {
            coalesce::on_proxy_unload();
            citoyens::on_proxy_unload();
            unites_promises::on_proxy_unload();
            partie_chargee::on_proxy_unload();
            relecture::on_proxy_unload();
            congres::on_proxy_unload();
            spectateurs::on_proxy_unload();
            ports::on_proxy_unload();
            production_modifiers::on_proxy_unload();
            progression_unites::on_proxy_unload();
            priorites::on_proxy_unload();
            duree_guerre::on_proxy_unload();
            fin_tour::on_proxy_unload();
            drop_slot::on_proxy_unload();
            absent_reactivation::on_proxy_unload();
            conversions::on_proxy_unload();
            empilement::on_proxy_unload();
            vision_guerre::on_proxy_unload();
            echange::on_proxy_unload();
            depart::on_proxy_unload();
            carte::on_proxy_unload();
            improvements::on_proxy_unload();
            rendements::on_proxy_unload();
            rendements_empire::on_proxy_unload();
            tours::on_proxy_unload();
            debordement::on_proxy_unload();
            avancement::on_proxy_unload();
            wmd::on_proxy_unload();
            ui::on_proxy_unload();
            journal_chokepoints::on_proxy_unload();
            analyse_villes::on_proxy_unload();
            delaunay::on_proxy_unload();
            executions::on_proxy_unload();
            messages_retenus::on_proxy_unload();
            places_libres::on_proxy_unload();
            numeros_serie::on_proxy_unload();
            remembered_map::on_proxy_unload();
            detours::on_proxy_unload();
        }
        _ => {}
    }
    1
}

#[cfg(test)]
mod tests {
    /// Ce que lit le proxy de démarrage (startup_proxy/src/salon.rs) : l'export, et la marque du fichier.
    #[test]
    fn version_exportee() {
        let v = unsafe { std::ffi::CStr::from_ptr(super::BgdVersion() as *const std::ffi::c_char) };
        assert_eq!(v.to_str().unwrap(), super::version::VERSION);
        let marque = format!("{}{}\0", super::version::MARQUE, super::version::VERSION);
        assert_eq!(&super::MARQUE_VERSION[..], marque.as_bytes());
    }

    fn coupees(text: &str) -> Vec<&'static str> {
        super::nouveautes_coupees(text).into_iter().map(|(k, _)| k).collect()
    }

    /// Réglage absent ou `on` : rien de coupé. `off` : seuls les ajouts absents du fichier.
    #[test]
    fn nouveautes_ui() {
        assert!(coupees("").is_empty());
        assert!(coupees("ui_nouveautes=on\nui_boutons=on").is_empty());
        let toutes = coupees("ui_nouveautes=off");
        assert_eq!(toutes.len(), super::NOUVEAUTES_UI.len());
        let c = coupees("ui_boutons=on\r\n ui_logement = off\r\nui_nouveautes=off\r\nwmd_accel=20\r\n");
        assert!(!c.contains(&"ui_boutons") && !c.contains(&"ui_logement") && !c.contains(&"wmd_accel"));
        assert!(c.contains(&"ui_formations") && c.contains(&"ui_rapports"));
        assert_eq!(c.len(), super::NOUVEAUTES_UI.len() - 3);
        // La dernière ligne l'emporte.
        assert!(coupees("ui_nouveautes=off\nui_nouveautes=on").is_empty());
    }
}
