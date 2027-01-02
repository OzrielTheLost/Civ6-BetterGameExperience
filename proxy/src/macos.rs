//! Proxy de GameCore macOS : `BGD_GameCore_XP2.dylib`, ouvert par le chargeur
//! (startup_proxy/src/macos.rs) à la place de `Civ6.app/Contents/MacOS/GameCore_XP2.dll`.
//!
//! Le GameCore macOS n'exporte que `DllCreateGameContext` et `DllDestroyGameContext`, que l'exe
//! cherche par `dlsym` (contre 157 exports sous Windows). Le constructeur charge l'original, dont le
//! chemin vient du chargeur (`BGE_GAMECORE_ORIGINAL`), et chaque export saute à la fonction de
//! l'original : un saut, pas un appel, qui garde tous les registres et la pile de l'appelant, quelle
//! que soit la signature de la fonction (inconnue). Comme sous Windows, l'original reste chargé
//! ensuite.
//!
//! Une fois l'original chargé, les correctifs portés sont posés dans son code (`poser_correctifs`,
//! analyses/macos/README.md). Le bit `ST_POL`, sans lequel le salon n'annonce pas la machine, n'est levé
//! que si les correctifs POL qui en dépendent sont tous posés, `priorites` compris (`conversions`, POL
//! lui aussi, n'en dépend pas, comme sous Windows).

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::atomic::{AtomicU32, Ordering};

#[path = "noms.rs"]
#[allow(dead_code)]
mod noms;
#[path = "version.rs"]
#[allow(dead_code)]
mod version;
#[path = "journal_mac.rs"]
#[allow(dead_code)]
mod journal;
#[path = "macho.rs"]
#[allow(dead_code)]
mod macho;
#[path = "patch_mac.rs"]
#[allow(dead_code)]
mod patch;
#[path = "pol_mac.rs"]
mod pol;
#[path = "fin_tour_mac.rs"]
mod fin_tour;
#[path = "ports_mac.rs"]
mod ports;
#[path = "production_mac.rs"]
mod production;
#[path = "production_calcul.rs"]
mod production_calcul;
#[path = "empilement_mac.rs"]
mod empilement;
#[path = "empilement_regle.rs"]
mod empilement_regle;
#[path = "spectateurs_mac.rs"]
mod spectateurs;
#[path = "congres_mac.rs"]
mod congres;
#[path = "congres_regle.rs"]
mod congres_regle;
#[path = "citoyens_mac.rs"]
mod citoyens;
#[path = "citoyens_regle.rs"]
mod citoyens_regle;
#[path = "echange_mac.rs"]
mod echange;
#[path = "vision_guerre_mac.rs"]
mod vision_guerre;
#[path = "drop_slot_mac.rs"]
mod drop_slot;
#[path = "depart_mac.rs"]
mod depart;
#[path = "absent_reactivation_mac.rs"]
mod absent_reactivation;
#[path = "unites_promises_mac.rs"]
mod unites_promises;
#[path = "unites_promises_regle.rs"]
mod unites_promises_regle;
#[path = "progression_unites_mac.rs"]
mod progression_unites;
#[path = "progression_unites_regle.rs"]
mod progression_unites_regle;
#[path = "priorites_mac.rs"]
mod priorites;
#[cfg(feature = "diag")]
#[path = "priorites_diag.rs"]
mod priorites_diag;
#[path = "priorites_culture.rs"]
mod priorites_culture;
#[path = "priorites_regle.rs"]
mod priorites_regle;
#[path = "duree_guerre_mac.rs"]
mod duree_guerre;
#[path = "duree_guerre_regle.rs"]
mod duree_guerre_regle;
#[path = "remembered_map_mac.rs"]
mod remembered_map;
#[path = "remembered_map_rules.rs"]
mod remembered_map_rules;
#[path = "raid_trigger_mac.rs"]
mod raid_trigger;
#[path = "razed_city_mac.rs"]
mod razed_city;
#[path = "gouverneur_parti_mac.rs"]
mod gouverneur_parti;
#[path = "shared_sight_mac.rs"]
mod shared_sight;
#[path = "arithmetic_mac.rs"]
mod arithmetic;
#[path = "on_improvement_mac.rs"]
mod on_improvement;
#[path = "leftover_plans_mac.rs"]
mod leftover_plans;
#[path = "free_cities_raid_mac.rs"]
mod free_cities_raid;
#[path = "partie_chargee_mac.rs"]
mod partie_chargee;
#[path = "conversions_mac.rs"]
mod conversions;
#[path = "diag_settle_mac.rs"]
mod diag_settle;
#[path = "hachage_mac.rs"]
mod hachage;
#[path = "improvements_mac.rs"]
mod improvements;
#[path = "rendements_mac.rs"]
mod rendements;
#[path = "delaunay_mac.rs"]
mod delaunay;
#[path = "tours_mac.rs"]
mod tours;
#[path = "coalesce_mac.rs"]
mod coalesce;
#[path = "rendements_empire_mac.rs"]
mod rendements_empire;
#[path = "wmd_mac.rs"]
mod wmd;
#[path = "hachage_sites.rs"]
mod hachage_sites;
#[path = "avancement_mac.rs"]
mod avancement;
#[path = "executions_mac.rs"]
mod executions;
#[path = "relecture_carte_mac.rs"]
mod relecture_carte;
#[path = "relecture_carte_regle.rs"]
mod relecture_carte_regle;
#[path = "relecture_mac.rs"]
mod relecture;
#[path = "relecture_ia_mac.rs"]
mod relecture_ia;
#[path = "relecture_ia_regle.rs"]
mod relecture_ia_regle;
#[path = "spectateurs_calcul.rs"]
mod spectateurs_calcul;
#[path = "trade_window.rs"]
mod trade_window;
#[path = "trade_window_mac.rs"]
mod trade_window_mac;
// Correctifs à bit (version.rs) : `poser_essais`.
#[path = "places_libres_mac.rs"]
mod places_libres;
#[path = "places_libres_regle.rs"]
#[allow(dead_code)]
mod places_libres_regle;

#[path = "numeros_serie_mac.rs"]
mod numeros_serie;
#[path = "numeros_serie_regle.rs"]
#[allow(dead_code)]
mod numeros_serie_regle;

#[path = "clearing_ban_mac.rs"]
mod clearing_ban;
#[path = "messages_retenus_mac.rs"]
mod messages_retenus;

#[path = "analyse_villes_regle.rs"]
#[allow(dead_code)]
mod analyse_villes_regle;
#[path = "analyse_villes_mac.rs"]
mod analyse_villes;

#[cfg(test)]
#[path = "cibles_mac.rs"]
mod cibles;

use journal::log;

static STATUS: AtomicU32 = AtomicU32::new(0);
const ST_CHARGE: u32 = 1;
const ST_ORIGINAL: u32 = 2;
/// Les correctifs POL portés sont posés : le salon peut annoncer la machine (startup_proxy/src/macos_salon.rs).
const ST_POL: u32 = 16;

/// Export de diagnostic, marque que le lanceur cherche dans le fichier, et réponse au chargeur :
/// chargé (1), original chargé et exports relayés (2), correctifs POL portés posés (16). Sans le bit 2, le chargeur ouvre l'original
/// lui-même.
#[no_mangle]
pub extern "C" fn RolloverProxyStatus() -> u32 {
    STATUS.load(Ordering::Relaxed)
}

/// `BgdVersion=<VERSION>` terminée par un NUL, comme sous Windows (lib_windows.rs).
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

/// Lu par le chargeur pour les écrans du congrès : bit 0, détours des spectateurs posés ; bit 1,
/// retour au vote posé ; bit 2, spectateurs actifs (`Civ6RolloverProxy_Pol`) ; bit 3, retour au vote
/// actif (`Civ6RolloverProxy_Revote`).
#[no_mangle]
pub extern "C" fn BgdCongres() -> u32 {
    spectateurs::poses() as u32
        | (congres::pose() as u32) << 1
        | (spectateurs::lua_actif() as u32) << 2
        | (congres::actif() as u32) << 3
}

/// Lu par le chargeur pour MP_helper.lua de MPH (startup_proxy/src/macos_mph.rs) : bit 0, détours
/// de `drop_slot` posés ; bit 1, slot d'un joueur parti gardé humain (`drop_slot::garde`, la
/// décision de Windows, `Civ6RolloverProxy_SlotGarde`).
#[no_mangle]
pub extern "C" fn BgdSlotGarde() -> u32 {
    drop_slot::pose() as u32 | (drop_slot::garde() as u32) << 1
}

#[no_mangle]
pub extern "C" fn BgdVersion() -> *const u8 {
    MARQUE_VERSION[version::MARQUE.len()..].as_ptr()
}

/// Adresses des deux exports dans l'original, remplies par le constructeur.
static mut CREATE: usize = 0;
static mut DESTROY: usize = 0;

/// Saut vers la fonction dont l'adresse est dans `$slot`.
macro_rules! relais {
    ($name:ident, $slot:ident) => {
        #[no_mangle]
        #[unsafe(naked)]
        pub unsafe extern "C" fn $name() {
            #[cfg(target_arch = "aarch64")]
            core::arch::naked_asm!(
                "adrp x16, {slot}@PAGE",
                "ldr x16, [x16, {slot}@PAGEOFF]",
                "br x16",
                slot = sym $slot,
            );
            #[cfg(target_arch = "x86_64")]
            core::arch::naked_asm!("jmp qword ptr [rip + {slot}]", slot = sym $slot);
        }
    };
}
relais!(DllCreateGameContext, CREATE);
relais!(DllDestroyGameContext, DESTROY);

extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
    fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
}

#[repr(C)]
struct DlInfo {
    fname: *const c_char,
    fbase: *mut c_void,
    sname: *const c_char,
    saddr: *mut c_void,
}

/// Adresse de chargement de l'original (son en-tête Mach-O : `__TEXT` commence en 0).
unsafe fn base_original() -> Option<usize> {
    let mut info: DlInfo = std::mem::zeroed();
    (dladdr(CREATE as *const c_void, &mut info) != 0 && !info.fbase.is_null()).then_some(info.fbase as usize)
}

/// `actif=off` dans le fichier de réglages (dernière occurrence) : aucun correctif.
fn desactive() -> bool {
    let Some(cfg) = journal::data_dir().and_then(|d| std::fs::read_to_string(d.join("rollover_proxy.cfg")).ok()) else {
        return false;
    };
    cfg.lines().filter_map(|l| l.trim().strip_prefix("actif=")).last().is_some_and(|v| v.trim() == "off")
}

/// Pose les correctifs portés dans l'original.
unsafe fn poser_correctifs() {
    if desactive() {
        log("correctifs : actif=off, aucun posé");
        return;
    }
    let Some(base) = base_original() else {
        log("correctifs : adresse de l'original introuvable, aucun posé");
        return;
    };
    // Le bit ST_POL n'est levé que si tous les correctifs portés sont posés, ceux de ce tableau et
    // `priorites` plus bas : sinon la machine annoncerait des règles qu'elle n'applique pas.
    let correctifs: [(&str, unsafe fn(usize) -> Result<String, String>); 16] = [
        ("citoyens", citoyens::installer),
        ("fin de tour", fin_tour::installer),
        ("ports", ports::installer),
        ("production", production::installer),
        ("empilement", empilement::installer),
        ("spectateurs", spectateurs::installer),
        // Après les spectateurs : leurs détours de vote rendent la faveur d'un second vote.
        ("congrès", congres::installer),
        ("départs", drop_slot::installer),
        // Après le congrès : la porte de réactivation est sa fonction ANNULABLE, réécrite ou non.
        ("absents", absent_reactivation::installer),
        ("échange d'unités", echange::installer),
        ("vision après une guerre", vision_guerre::installer),
        ("durée de guerre", duree_guerre::installer),
        ("unités promises", unites_promises::installer),
        ("progression des unités", progression_unites::installer),
        ("partie chargée", partie_chargee::installer),
        ("départ simultané", depart::installer),
    ];
    let mut tous = true;
    for (nom, installer) in correctifs {
        match installer(base) {
            Ok(m) => log(&format!("{nom} : {m}")),
            Err(e) => {
                log(&format!("{nom} : {e}"));
                tous = false;
            }
        }
    }
    let cfg = journal::data_dir().and_then(|d| std::fs::read_to_string(d.join("rollover_proxy.cfg")).ok()).unwrap_or_default();
    // Le client relit fidèlement ce que l'hôte renvoie (deltas, données de création) : pas POL. Mais
    // ses détours gardent aussi les analyseurs d'une partie chargée (partie_chargee_mac.rs, POL).
    match relecture::installer(base, &cfg) {
        Ok(m) => log(&format!("relecture : {m}")),
        Err(e) => {
            log(&format!("relecture : {e}"));
            tous = false;
        }
    }
    poser_essais(base);
    // La suite, pour la carte et les joueurs, avec sa propre vérification : pas POL. Après
    // `poser_essais` : en x86_64, `analyse_villes` vérifie en entier une fonction dont elle détourne l'entrée.
    match relecture_carte::installer(base, &cfg) {
        Ok(m) => log(&format!("relecture de la carte : {m}")),
        Err(e) => log(&format!("relecture de la carte : {e}")),
    }
    // Correctif POL hors du compte de ST_POL, comme sous Windows (conversions.rs) : non posé, la
    // machine garde le calcul d'origine et l'hôte répare comme avant.
    match conversions::installer(base) {
        Ok(m) => log(&format!("conversions : {m}")),
        Err(e) => log(&format!("conversions : {e}")),
    }
    // Suite de `relecture` pour l'IA, avec sa propre vérification ; après `conversions`, qui vérifie en
    // entier une fonction où elle écrit.
    match relecture_ia::installer(base, &cfg) {
        Ok(m) => log(&format!("relecture de l'IA : {m}")),
        Err(e) => log(&format!("relecture de l'IA : {e}")),
    }
    // No bit: it only keeps this machine equal to the others (trade_window_mac.rs).
    match trade_window_mac::installer(base, &cfg) {
        Ok(m) => log(&format!("trade window: {m}")),
        Err(e) => log(&format!("trade window: {e}")),
    }
    // Propre au Mac, hors correctifs POL : posé sauf `hachage_pc=off`.
    if hachage::demande(&cfg) {
        match hachage::installer(base) {
            Ok(m) => log(&format!("hachage : {m}")),
            Err(e) => log(&format!("hachage : {e}")),
        }
    } else {
        log("hachage : hachage_pc=off, hachage du Mac laissé tel quel");
    }
    // Optimisations de l'IA, même réponse que l'originale : hors correctifs POL, comme sous Windows.
    match improvements::installer(base, &cfg) {
        Ok(m) => log(&format!("ameliorations : {m}")),
        Err(e) => log(&format!("ameliorations : {e}")),
    }
    match rendements::installer(base, &cfg) {
        Ok(m) => log(&format!("rendements : {m}")),
        Err(e) => log(&format!("rendements : {e}")),
    }
    // Triangulation des goulets : allocations de la fermeture seulement, même résultat.
    match delaunay::installer(base, &cfg) {
        Ok(m) => log(&format!("delaunay : {m}")),
        Err(e) => log(&format!("delaunay : {e}")),
    }
    // Interface : tours de production affichés (lecture seule pour la partie).
    match tours::installer(base, &cfg) {
        Ok(m) => log(&format!("tours : {m}")),
        Err(e) => log(&format!("tours : {e}")),
    }
    // Interface : instantanés des villes et de la diplomatie regroupés (mode=, portee=).
    // Le détour de la passe sert aussi aux rendements d'empire (ui_rendements) et aux priorités du
    // tour (POL) : il est posé même en mode=off.
    let ui_rendements = rendements_empire::demande(&cfg);
    let passe = match coalesce::installer(base, &cfg) {
        Ok(m) => {
            log(&format!("coalesce : {m}"));
            true
        }
        Err(e) => {
            log(&format!("coalesce : {e}"));
            false
        }
    };
    // Correctif POL, après `coalesce`, dont la passe lui sert. Dernier à pouvoir priver de ST_POL.
    match priorites::installer(base) {
        Ok(m) => log(&format!("priorités du tour : {m}")),
        Err(e) => {
            log(&format!("priorités du tour : {e}"));
            tous = false;
        }
    }
    // Après tous ceux qui vérifient en entier une fonction où il réécrit des instructions (`delaunay`,
    // `priorites`) : posé avant eux, il les faisait refuser, et ST_POL avec. Avant ST_POL, qui dit que les
    // refus sont connus.
    poser_essai(base, bits_du_chargeur(), "arithmetic", version::POL_BIT_ARITHMETIC, arithmetic::install);
    if tous {
        STATUS.fetch_or(ST_POL, Ordering::Relaxed);
    }
    if passe {
        match rendements_empire::installer(base, &cfg) {
            Ok(m) => log(&format!("rendements d'empire : {m}")),
            Err(e) => log(&format!("rendements d'empire : {e}")),
        }
    } else if ui_rendements {
        log("rendements d'empire : passe non détournée, aucun détour");
    }
    // Affichage : visualisation d'une frappe WMD accélérée (wmd_accel), exe et GameCore.
    match wmd::installer(base, &cfg) {
        Ok(m) => log(&format!("wmd : {m}")),
        Err(e) => log(&format!("wmd : {e}")),
    }
    // Compteur des messages exécutés, pour le cache des contrôles de synchro de l'hôte (chargeur) :
    // ne change rien au jeu, hors correctifs POL.
    match executions::installer(base) {
        Ok(m) => log(&format!("executions : {m}")),
        Err(e) => log(&format!("executions : {e}")),
    }
    // Lecture seule, pour l'interface (compteur d'avancement) : hors correctifs POL.
    match avancement::installer(base) {
        Ok(m) => log(&format!("avancement : {m}")),
        Err(e) => log(&format!("avancement : {e}")),
    }
    // Diagnostic, hors correctifs POL : seulement sur demande.
    if diag_settle::demande(&cfg) {
        match diag_settle::installer(base) {
            Ok(m) => log(&format!("diagnostic : {m}")),
            Err(e) => log(&format!("diagnostic : {e}")),
        }
    }
}

/// Les bits des correctifs portés que le chargeur pose et annonce pour cette session (export
/// `BgdPolBitsPoses`, startup_proxy/src/macos_pol.rs : tous avec `macos_essai=on`, sinon ceux de
/// `MAC_SANS_ESSAI`). Le chargeur lit le réglage une fois, au lancement du jeu : ce proxy, chargé plus
/// tard, pose les mêmes. Chargeur absent ou sans cet export : aucun.
fn bits_du_chargeur() -> u32 {
    let f = unsafe { dlsym(RTLD_DEFAULT, c"BgdPolBitsPoses".as_ptr()) };
    if f.is_null() {
        return 0;
    }
    let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(f) };
    f() & version::POL_BITS
}

/// Bits des correctifs à bit portés que `poser_essais` n'a pas pu poser.
static REFUSES: AtomicU32 = AtomicU32::new(0);

/// Lu par le chargeur (startup_proxy/src/macos_pol.rs) : les bits des correctifs portés (`POL_BITS`)
/// que ce proxy n'a pas posés. Le Mac ne les annonce pas.
#[no_mangle]
pub extern "C" fn BgdPolBitsRefuses() -> u32 {
    REFUSES.load(Ordering::Relaxed)
}

/// Pose les correctifs à bit portés sur le Mac (`POL_BITS`, version.rs) que le chargeur annonce
/// (`bits_du_chargeur`) : ceux de `MAC_SANS_ESSAI`, et tous avec `macos_essai=on`. Chacun ne
/// s'applique qu'avec les correctifs POL et son bit
/// (`pol::bit`). Un correctif qui ne se pose pas ne retire pas `ST_POL` : son bit est refusé
/// (`BgdPolBitsRefuses`), le Mac ne l'annonce plus aux salons suivants, et l'hôte le coupe pour tous.
/// Ce proxy n'étant chargé qu'au lancement de la première partie, le premier salon de la session a
/// déjà annoncé ce bit : dans cette partie, le Mac s'en passe et les PC l'appliquent, comme pour un
/// `ST_POL` manqué.
unsafe fn poser_essais(base: usize) {
    if version::POL_BITS == 0 {
        return;
    }
    let poses = bits_du_chargeur();
    if poses == 0 {
        log(&format!("correctifs à bit : macos_essai=off, aucun posé (portés : {})", version::POL_BITS));
        return;
    }
    if poses != version::POL_BITS {
        log(&format!("fixes with a bit: {poses} of {} installed (clearing_ban=off, or macos_essai=off on an Intel Mac)", version::POL_BITS));
    }
    // Une ligne par correctif, séparées : les branches des portages se fusionnent sans conflit.
    let essais: [(&str, u32, unsafe fn(usize) -> Result<String, String>); 13] = [
        ("places libres", version::POL_BIT_PLACES_LIBRES, places_libres::installer),

        ("numéros de série", version::POL_BIT_NUMEROS_SERIE, numeros_serie::installer),

        ("messages retenus", version::POL_BIT_ATTENTE_ECOUTEURS, messages_retenus::installer),

        ("analyse des villes", version::POL_BIT_ANALYSE_VILLES, analyse_villes::installer),

        ("ban on clearing", version::POL_BIT_CLEARING_BAN, clearing_ban::install),

        ("remembered map", version::POL_BIT_LOADED_GAME, remembered_map::install),

        ("trigger of a raid", version::POL_BIT_LOADED_GAME, raid_trigger::install),

        ("razed city", version::POL_BIT_RAZED_CITY, razed_city::install),

        ("governor", version::POL_BIT_GOUVERNEUR_PARTI, gouverneur_parti::install),

        ("shared sight", version::POL_BIT_SHARED_SIGHT, shared_sight::install),

        ("on improvement", version::POL_BIT_ON_IMPROVEMENT, on_improvement::install),

        ("leftover plans", version::POL_BIT_LEFTOVER_PLANS, leftover_plans::install),
        ("raid of the free cities", version::POL_BIT_FREE_CITIES_RAID, free_cities_raid::install),
    ];
    // Sans `arithmetic`, posé plus tard (`poser_correctifs`).
    for (nom, bit, installer) in essais {
        poser_essai(base, poses, nom, bit, installer);
    }
}

/// Un correctif de `poser_essais`, si `poses` a son bit ; non posé, son bit est refusé.
unsafe fn poser_essai(base: usize, poses: u32, nom: &str, bit: u32, installer: unsafe fn(usize) -> Result<String, String>) {
    if poses & bit == 0 {
        return;
    }
    // Un correctif confirmé (`MAC_SANS_ESSAI`) ne se dit plus à l'essai.
    let nom = if version::MAC_SANS_ESSAI & bit != 0 { nom.to_string() } else { format!("{nom} (macos_essai)") };
    match installer(base) {
        Ok(m) => log(&format!("{nom} : {m}")),
        Err(e) => {
            log(&format!("{nom} : {e}, bit {bit} refusé"));
            REFUSES.fetch_or(bit, Ordering::Relaxed);
        }
    }
}

const RTLD_NOW: c_int = 0x2;
const RTLD_LOCAL: c_int = 0x4;
/// Recherche dans toutes les images chargées (le chargeur compris).
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

fn derniere_erreur() -> String {
    let e = unsafe { dlerror() };
    if e.is_null() {
        "?".into()
    } else {
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

/// L'original : le chemin donné par le chargeur, sinon `GameCore_XP2.dll` à côté de l'exe.
fn chemin_original() -> Option<String> {
    if let Some(p) = std::env::var_os("BGE_GAMECORE_ORIGINAL").filter(|p| !p.is_empty()) {
        return Some(p.to_string_lossy().into_owned());
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.with_file_name(noms::MAC_GAMECORE).to_string_lossy().into_owned())
}

/// Charge l'original et remplit les relais.
unsafe fn charger_original() -> Result<String, String> {
    let chemin = chemin_original().ok_or("chemin de l'original introuvable")?;
    if chemin.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(noms::MAC_GAMECORE_PROXY)) {
        return Err(format!("l'original désigne le proxy lui-même ({chemin})"));
    }
    let c = CString::new(chemin.as_str()).map_err(|e| e.to_string())?;
    let h = dlopen(c.as_ptr(), RTLD_NOW | RTLD_LOCAL);
    if h.is_null() {
        return Err(format!("ouverture de {chemin} impossible : {}", derniere_erreur()));
    }
    let create = dlsym(h, c"DllCreateGameContext".as_ptr()) as usize;
    let destroy = dlsym(h, c"DllDestroyGameContext".as_ptr()) as usize;
    if create == 0 || destroy == 0 {
        return Err(format!("{chemin} n'exporte pas DllCreateGameContext et DllDestroyGameContext"));
    }
    CREATE = create;
    DESTROY = destroy;
    Ok(chemin)
}

extern "C" fn demarrage() {
    STATUS.fetch_or(ST_CHARGE, Ordering::Relaxed);
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    log(&format!("proxy chargé dans {exe}, BetterGameExperience {}", version::VERSION));
    match unsafe { charger_original() } {
        Ok(chemin) => {
            STATUS.fetch_or(ST_ORIGINAL, Ordering::Relaxed);
            log(&format!("original chargé : {chemin}, DllCreateGameContext et DllDestroyGameContext relayés"));
            unsafe { poser_correctifs() };
        }
        Err(e) => log(&format!("proxy : {e}")),
    }
}

/// Constructeur de la dylib, appelé par dyld au chargement (dans le `dlopen` du chargeur).
#[used]
#[link_section = "__DATA,__mod_init_func"]
static CONSTRUCTEUR: extern "C" fn() = demarrage;
