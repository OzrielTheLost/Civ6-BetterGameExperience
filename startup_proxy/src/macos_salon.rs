//! Salon multijoueur sous macOS, le pendant de salon.rs (voir son en-tête pour l'annonce, le verdict
//! et le BGE Check). Les textes sont communs (salon_texte.rs) : `salon.lua` à la fin de
//! `StagingRoom.lua`, le bouton du BGE Check et le minuteur dans `StagingRoom.xml` (macos_xml.rs),
//! `partie.lua` à la fin d'`InGame.lua`.
//!
//! Les natives rendent une seule chaîne (macos_options.rs dit pourquoi) ; une cale Lua devant chaque
//! bloc rend les fonctions qu'il attend : `Civ6Proxy_Version()` (la version, ou nil et la raison),
//! `Civ6Proxy_PolActifs()`, et pour la protection des départs `Civ6Proxy_NiveauDeparts()` et
//! `Civ6Proxy_DepartsActifs()` (des nombres, cale de macos_pol.rs). Pas de `Civ6Proxy_MediasPings`,
//! ni de garde des messages ni de relais réseau : ces fonctions-là ne sont pas portées, les blocs
//! s'en passent.
//!
//! **Version annoncée.** Les correctifs POL sont portés (analyses/macos/TESTS.md) : le Mac annonce la
//! même version que le PC, et avec un PC de cette version le verdict est 1 et les correctifs POL
//! s'appliquent partout, sauf ceux à bit (`POL_BIT_*`, version.rs) : sans `macos_essai=on` (ni bit
//! confirmé dans `MAC_SANS_ESSAI`), le Mac ne pose pas `Civ6Proxy_MacPolBits`, n'annonce donc aucun bit (`BGD_POL_BITS`), et l'hôte les coupe
//! pour tous (`salon.lua`) ; avec, il annonce ceux qu'il a portés (macos_pol.rs). `macos_pol=off`
//! dans le fichier de réglages lui fait annoncer
//! `<version>-macos-partiel`, comme avant le portage : avec un joueur Windows, les versions
//! diffèrent, le verdict est 0 pour tous et le BGE Check le montre ; seul dans le salon (ou avec
//! d'autres Mac réglés de même), le verdict reste 1.
//!
//! **Protection des départs.** Elle a son propre niveau (`NIVEAU_DEPARTS`), que le Mac annonce comme
//! le PC (`BGD_DEPARTS`) : avec un PC du même niveau, le verdict des départs de l'hôte est 1, et la
//! protection (`drop_slot`, `absent_reactivation`, fins de tour des absents) est active sur toutes
//! les machines, POL coupé ou non (macos_pol.rs).

use super::journal::log;
use super::options::{argument_n, lire, publier, rendre, LuaCFn};
use super::salon_texte::{
    actif_off, corriger_criteres, new_token, patch_in_game_lua, patch_setup_parameters_lua, patch_staging_lua, version_marquee, version_valide,
};
use super::version::VERSION;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub(crate) use super::salon_texte::{SCRIPT, SCRIPT_OPTION, SCRIPT_PARTIE, XML};

/// Suffixe de la version annoncée avec `macos_pol=off` : le Mac se tient à l'écart des correctifs POL
/// dans une partie avec un PC.
const PARTIEL: &str = "-macos-partiel";

/// Bits de `RolloverProxyStatus` du proxy de GameCore (proxy/src/macos.rs).
const ST_ORIGINAL: u32 = 2;
const ST_POL: u32 = 16;

/// Le proxy de GameCore ouvert par le chargeur (macos.rs), 0 tant qu'il ne l'est pas.
pub(crate) static PROXY: AtomicUsize = AtomicUsize::new(0);

extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// La version que cette machine annonce, d'après le fichier de réglages (`version_pour`).
pub fn annonce() -> String {
    version_pour(&lire().unwrap_or_default())
}

/// La version annoncée avec ce fichier de réglages : `VERSION`, suivie de `-macos-partiel` si
/// `macos_pol=off`, puis du suffixe du débit.
fn version_pour(cfg: &str) -> String {
    let partiel = if pol_mac(cfg) { "" } else { PARTIEL };
    format!("{VERSION}{partiel}{}", super::debit::announced_suffix())
}

/// `macos_pol` : on par défaut ; seul `macos_pol=off` le coupe.
fn pol_mac(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("macos_pol=")).last().map(str::trim) != Some("off")
}

/// Pourquoi cette machine n'appliquerait pas les correctifs POL, ou None. Proxy de GameCore déjà
/// chargé : il le dit lui-même (bit `ST_POL`) ; sinon il le sera au lancement, avec les réglages et
/// le fichier tels qu'ils sont. Dans les deux cas, sa version doit être celle de ce chargeur.
fn indisponible() -> Option<String> {
    if lire().is_ok_and(|cfg| actif_off(&cfg)) {
        return Some("proxys désactivés (actif=off)".into());
    }
    let h = PROXY.load(Ordering::Relaxed) as *mut c_void;
    if !h.is_null() {
        unsafe {
            let p = dlsym(h, c"RolloverProxyStatus".as_ptr());
            let st = if p.is_null() { 0 } else { std::mem::transmute::<*mut c_void, extern "C" fn() -> u32>(p)() };
            if st & ST_ORIGINAL != 0 && st & ST_POL == 0 {
                return Some("le proxy de GameCore chargé n'a pas posé les correctifs POL (actif=off, ou jeu d'une autre version)".into());
            }
            let p = dlsym(h, c"BgdVersion".as_ptr());
            let v = if p.is_null() {
                None
            } else {
                let s = std::mem::transmute::<*mut c_void, extern "C" fn() -> *const u8>(p)();
                (!s.is_null()).then(|| version_valide(&(0..64).map(|i| *s.add(i)).take_while(|&b| b != 0).collect::<Vec<u8>>())).flatten()
            };
            return version_differente(v.as_deref());
        }
    }
    let Some(chemin) = super::dossier_dylibs().map(|d| d.join(super::noms::MAC_GAMECORE_PROXY)) else {
        return Some("dossier des dylibs introuvable".into());
    };
    match std::fs::read(&chemin) {
        Ok(data) => version_differente(version_marquee(&data).as_deref()),
        Err(_) => Some("proxy de GameCore non installé".into()),
    }
}

/// None si le proxy de GameCore a la version de ce chargeur ; sinon la raison, journalisée une fois.
fn version_differente(gamecore: Option<&str>) -> Option<String> {
    let nom = super::noms::MAC_GAMECORE_PROXY;
    let raison = match gamecore {
        Some(v) if v == VERSION => return None,
        Some(v) => format!("versions différentes : chargeur {VERSION}, {nom} {v} (installation partielle ?)"),
        None => format!("versions différentes : chargeur {VERSION}, {nom} sans version"),
    };
    static DERNIERE: Mutex<String> = Mutex::new(String::new());
    let mut d = DERNIERE.lock().unwrap_or_else(|e| e.into_inner());
    if *d != raison {
        log(&format!("salon : {raison}"));
        raison.clone_into(&mut d);
    }
    Some(raison)
}

/// `Civ6Proxy_MacVersion()` → `1\n<version annoncée>`, ou `0\n<raison>`.
unsafe extern "C-unwind" fn mac_version(l: *mut c_void) -> c_int {
    match indisponible() {
        None => rendre(l, &format!("1\n{}", annonce())),
        Some(r) => rendre(l, &format!("0\n{r}")),
    }
}

/// `Civ6Proxy_Jeton()` → une chaîne neuve à chaque appel.
unsafe extern "C-unwind" fn jeton(l: *mut c_void) -> c_int {
    rendre(l, &new_token())
}

/// `Civ6Proxy_VersionInstallee()` → la version de cette machine, qu'elle s'annonce ou non.
unsafe extern "C-unwind" fn version_installee(l: *mut c_void) -> c_int {
    rendre(l, &annonce())
}

/// `Civ6Proxy_MacPolActifs()` → `1` ou `0`.
unsafe extern "C-unwind" fn pol_actifs(l: *mut c_void) -> c_int {
    rendre(l, if super::pol::BgdPolActifs() != 0 { "1" } else { "0" })
}

/// `Civ6Proxy_Journal(texte)`.
pub(crate) unsafe extern "C-unwind" fn journal(l: *mut c_void) -> c_int {
    log(&argument_n(l, 1));
    0
}

const NATIVES_SALON: [(LuaCFn, &str); 8] = [
    (super::remap::mac_oublier, "Civ6Proxy_RemapOublier\0"),
    (mac_version, "Civ6Proxy_MacVersion\0"),
    (jeton, "Civ6Proxy_Jeton\0"),
    (journal, "Civ6Proxy_Journal\0"),
    (super::pol::fixer_pol, "Civ6Proxy_FixerPol\0"),
    (super::pol::fixer_departs, "Civ6Proxy_FixerDeparts\0"),
    (super::pol::niveau_departs, "Civ6Proxy_MacNiveauDeparts\0"),
    (version_installee, "Civ6Proxy_VersionInstallee\0"),
];
const NATIVES_PARTIE: [(LuaCFn, &str); 20] = [
    (journal, "Civ6Proxy_Journal\0"),
    (pol_actifs, "Civ6Proxy_MacPolActifs\0"),
    (super::pol::departs_actifs, "Civ6Proxy_MacDepartsActifs\0"),
    (super::pol::niveau_departs, "Civ6Proxy_MacNiveauDeparts\0"),
    super::absent::NATIVES_PARTIE[0],
    super::debit::NATIVES_PARTIE[0],
    super::reload::NATIVES_PARTIE[0],
    super::reload::NATIVES_PARTIE[1],
    super::reload::NATIVES_PARTIE[2],
    super::reload::NATIVES_PARTIE[3],
    super::reload::NATIVES_PARTIE[4],
    super::reload::NATIVES_PARTIE[5],
    super::messages::NATIVES_PARTIE[0],
    super::messages::NATIVES_PARTIE[1],
    super::resynchro_volume::NATIVES_PARTIE[0],
    super::relink::NATIVES_PARTIE[0],
    super::relink::NATIVES_PARTIE[1],
    super::relink::NATIVES_PARTIE[2],
    super::relink::NATIVES_PARTIE[3],
    super::relink::NATIVES_PARTIE[4],
];

/// `Civ6Proxy_MacActif()` → `1` si BetterGameExperience est actif sur cette machine (proxy de
/// GameCore installé et pas `actif=off`), sinon `0`, comme `bge_actif` sous Windows. Fichier de
/// réglages illisible : actif.
unsafe extern "C-unwind" fn actif(l: *mut c_void) -> c_int {
    let installe = || super::dossier_dylibs().is_some_and(|d| d.join(super::noms::MAC_GAMECORE_PROXY).exists());
    let oui = match lire() {
        Ok(cfg) => !actif_off(&cfg) && installe(),
        Err(_) => true,
    };
    rendre(l, if oui { "1" } else { "0" })
}

/// Natives de SetupParameters.lua (`option_partie.lua`), comme `OPTION_NATIVES` sous Windows.
const NATIVES_OPTION: [(LuaCFn, &str); 4] = [
    (journal, "Civ6Proxy_Journal\0"),
    (actif, "Civ6Proxy_MacActif\0"),
    (pol_actifs, "Civ6Proxy_MacPolActifs\0"),
    (mac_version, "Civ6Proxy_MacVersion\0"),
];
const CALE_OPTION: &str = r#"
-- macOS : natives à une seule chaîne (startup_proxy/src/macos_salon.rs).
if Civ6Proxy_MacActif ~= nil then
	Civ6Proxy_Actif = function() return tonumber(Civ6Proxy_MacActif()) or 0; end
end
"#;

const CALE_SALON: &str = r#"
-- macOS : natives à une seule chaîne (startup_proxy/src/macos_salon.rs).
if Civ6Proxy_MacVersion ~= nil then
	Civ6Proxy_Version = function()
		local ok, reste = string.match(tostring(Civ6Proxy_MacVersion()), "^(%d)\n(.*)$");
		if ok == "1" then return reste; end
		return nil, reste or "?";
	end
end
"#;
const CALE_PARTIE: &str = r#"
-- macOS : natives à une seule chaîne (startup_proxy/src/macos_salon.rs).
if Civ6Proxy_MacPolActifs ~= nil then
	Civ6Proxy_PolActifs = function() return tonumber(Civ6Proxy_MacPolActifs()) or 0; end
end
"#;

/// Le bloc ajouté à la fin du script, précédé de la cale (`script` finit par le bloc).
fn avec_cale(src: &[u8], script: Vec<u8>, cale: &str) -> Vec<u8> {
    let mut out = script;
    out.splice(src.len()..src.len(), cale.bytes());
    out
}

/// StagingRoom.lua avec le bloc du salon, si les natives sont posées.
pub unsafe fn staging_lua(l: *mut c_void, src: &[u8]) -> Vec<u8> {
    if !publier(l, &NATIVES_SALON) {
        log("salon : natives non posées, pas d'annonce");
        return src.to_vec();
    }
    super::pol::publier_bits(l, &super::pol::NATIVES_BITS);
    avec_cale(src, patch_staging_lua(src), &format!("{CALE_SALON}{}{}", super::pol::CALE_DEPARTS, super::pol::CALE_BITS))
}

/// SetupParameters.lua, inclus par chaque écran de réglage de partie : fuite des critères corrigée,
/// puis `option_partie.lua` (options de partie de BGE, presets PPL de MPH), si les natives sont
/// posées.
pub unsafe fn option_lua(l: *mut c_void, src: &[u8]) -> Vec<u8> {
    let corrige = corriger_criteres(src).unwrap_or_else(|| {
        log("option : rangement des ParameterQueries introuvable, fuite des critères non corrigée");
        src.to_vec()
    });
    if !publier(l, &NATIVES_OPTION) {
        log("option : natives non posées, options de partie de BGE non ajoutées");
        return corrige;
    }
    avec_cale(&corrige, patch_setup_parameters_lua(&corrige), &format!("{CALE_OPTION}{CALE_SALON}{CALE_PARTIE}"))
}

/// InGame.lua avec le relais du verdict, si les natives sont posées.
pub unsafe fn partie_lua(l: *mut c_void, src: &[u8]) -> Vec<u8> {
    super::reload::new_game();
    super::relink::new_game();
    if !publier(l, &NATIVES_PARTIE) {
        log("partie : natives non posées, pas de relais du verdict");
        return src.to_vec();
    }
    super::pol::publier_bits(l, &super::pol::NATIVES_BITS_PARTIE);
    avec_cale(
        src,
        patch_in_game_lua(src),
        &format!(
            "{CALE_PARTIE}{}{}{}{}{}{}",
            super::pol::CALE_DEPARTS,
            super::pol::CALE_BITS,
            super::absent::CALE_PARTIE,
            super::reload::CALE_PARTIE,
            super::messages::CALE_PARTIE,
            super::relink::CALE_PARTIE
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::super::salon_texte::{LUA_BLOCK, PARTIE_BLOCK};
    use super::*;

    #[test]
    fn reglage_pol() {
        assert!(pol_mac(""), "on par défaut");
        assert!(pol_mac("macos_pol=on\n"));
        assert!(!pol_mac("macos_pol=off\n"));
        assert!(!pol_mac("macos_pol=on\nmacos_pol=off\n"));
        assert!(pol_mac("macos_pol=off\n macos_pol=on \n"));
    }

    #[test]
    fn version_annoncee() {
        let complete = version_pour("");
        let partielle = version_pour("macos_pol=off\n");
        assert!(complete.starts_with(VERSION) && !complete.contains(PARTIEL), "{complete}");
        assert!(partielle.starts_with(&format!("{VERSION}{PARTIEL}")), "{partielle}");
        for v in [complete, partielle, annonce()] {
            assert_eq!(version_valide(v.as_bytes()).as_deref(), Some(v.as_str()), "lisible par le BGE Check");
            assert!(!v.contains(['@', '#', ':', ',']), "{v}");
        }
    }

    /// Le BGE Check s'ajoute aux salons installés (jeu de base, et MPH s'il est là).
    #[test]
    fn salons_installes() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let steam = std::path::Path::new(&home).join("Library/Application Support/Steam/steamapps");
        let base = steam.join("common/Sid Meier's Civilization VI/Civ6.app/Contents/Assets/Base/Assets/UI/FrontEnd/Multiplayer/StagingRoom.xml");
        let mut vus = 0;
        let mods = std::fs::read_dir(steam.join("workshop/content/289070")).into_iter().flatten().flatten().map(|e| e.path().join("ui/stagingroom.xml"));
        for chemin in std::iter::once(base).chain(mods) {
            let Ok(src) = std::fs::read(&chemin) else { continue };
            let out = super::super::salon_texte::patch_staging_xml(&src).unwrap_or_else(|e| panic!("{} : {e}", chemin.display()));
            assert!(String::from_utf8(out).unwrap().contains("BGD_CheckButton"));
            vus += 1;
        }
        eprintln!("{vus} salon(s) vérifié(s)");
    }

    #[test]
    fn cales() {
        let s = avec_cale(b"Initialize();", patch_staging_lua(b"Initialize();"), &format!("{CALE_SALON}{}", super::super::pol::CALE_DEPARTS));
        let t = String::from_utf8(s).unwrap();
        let (cale, bloc) = (t.find("Civ6Proxy_MacVersion").unwrap(), t.find("(function()").unwrap());
        assert!(t.starts_with("Initialize();") && cale < bloc, "cale entre le script et le bloc");
        // Chaque native qu'attend un bloc est posée, ou rendue par la cale, ou absente à dessein.
        // Celles des bits sont posées si le Mac pose des bits (macos_pol.rs, `publier_bits`).
        let bits = super::super::pol::NATIVES_BITS.iter().chain(&super::super::pol::NATIVES_BITS_PARTIE);
        let posees: Vec<&str> = NATIVES_SALON.iter().chain(&NATIVES_PARTIE).chain(bits).map(|(_, n)| n.trim_end_matches('\0')).collect();
        // Fonctions du chargeur Windows pas encore portées : le Lua teste leur présence avant de les
        // appeler (`ReloadAllState` après `ReloadAllReady`). La machine s'annonce `-macos-partiel`
        // tant que `reload_all` et `rejoin` manquent.
        let sans = [
            "Civ6Proxy_MediasPings", "Civ6Proxy_ExeInconnu", "Civ6Proxy_DoubleLoadRefused", "Civ6Proxy_LaunchGuarded",
            // Bits des correctifs POL baissés pour un nouveau venu (baisse_bits.rs) : pas porté. Hôte, le Mac
            // le note seulement au journal.
            "Civ6Proxy_BaisserBitsPol",
            // Niveau de synchro (synchro_commune.rs) : pas porté. Un Mac n'en annonce pas : la création sur
            // place et la loyauté comparée sont inactives chez lui, et pour ses clients quand il est l'hôte.
            "Civ6Proxy_FixerSynchro", "Civ6Proxy_NiveauSynchro",
            // Contrôle compact et réparations compressées (synchro_compacte.rs) : pas portés. Un Mac n'annonce
            // pas le protocole : il envoie et reçoit les contrôles et réparations du jeu, hôte ou client.
            "Civ6Proxy_SynchroCompacteProtocole", "Civ6Proxy_SynchroCompacte",
        ];
        for bloc in [LUA_BLOCK, PARTIE_BLOCK] {
            for (i, _) in bloc.match_indices("Civ6Proxy_") {
                let nom: String = bloc[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                let par_cale = nom == "Civ6Proxy_Version" || nom == "Civ6Proxy_PolActifs" || super::super::absent::CALE_PARTIE.contains(&format!("{nom} = function"))
                    || super::super::pol::CALE_DEPARTS.contains(&format!("{nom} = function"))
                    || super::super::pol::CALE_BITS.contains(&format!("{nom} = function"))
                    || super::super::reload::CALE_PARTIE.contains(&format!("{nom} = function"))
                    || super::super::messages::CALE_PARTIE.contains(&format!("{nom} = function"))
                    || super::super::relink::CALE_PARTIE.contains(&format!("{nom} = function"));
                assert!(posees.contains(&nom.as_str()) || par_cale || sans.contains(&nom.as_str()), "{nom} attendue mais ni posée ni rendue");
            }
        }
    }

    /// SetupParameters.lua : cale entre le script corrigé et `option_partie.lua`, et chaque native
    /// que le bloc attend posée ou rendue par la cale.
    #[test]
    fn cales_option() {
        use super::super::salon_texte::OPTION_BLOCK;
        let cales = format!("{CALE_OPTION}{CALE_SALON}{CALE_PARTIE}");
        let src = b"parameter_queries[row.ParameterQueryId] = row;";
        let corrige = corriger_criteres(src).unwrap();
        let t = String::from_utf8(avec_cale(&corrige, patch_setup_parameters_lua(&corrige), &cales)).unwrap();
        assert!(t.starts_with("row.Criteria = nil;") && t.find("Civ6Proxy_Actif = function").unwrap() < t.find("BGD_OptionOk").unwrap());
        let posees: Vec<&str> = NATIVES_OPTION.iter().map(|(_, n)| n.trim_end_matches('\0')).collect();
        for (i, _) in OPTION_BLOCK.match_indices("Civ6Proxy_") {
            let nom: String = OPTION_BLOCK[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            assert!(posees.contains(&nom.as_str()) || cales.contains(&format!("{nom} = function")), "{nom} attendue mais ni posée ni rendue");
        }
        for n in &posees {
            assert!(OPTION_BLOCK.contains(n) || cales.contains(n), "{n} posée mais pas utilisée");
        }
    }
}
