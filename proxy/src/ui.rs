//! Boutons d'attaque des bannières (voir ui_strike/README.md) : patch de l'interface au
//! moment où l'exe lit ses fichiers, sans mod. Rien ne part sur le réseau, chaque joueur qui a le
//! proxy change son propre affichage.
//!
//! - **Lua.** L'exe charge chaque script par `140dc30e0`, seul appelant de `luaL_loadbuffer`
//!   (HavokScript_FinalRelease.dll). On remplace l'entrée de cet import dans la table d'imports
//!   de l'exe : pour `CityBannerManager.lua`, quel que soit le mod qui le fournit, on compile un
//!   texte modifié qui appartient au proxy (luaL_loadbuffer ne garde pas le tampon).
//! - **XML.** `140a2d280` (DX12 ; `140a1f3f0` en DX11, retrouvée par la même signature) lit un
//!   fichier XML entier dans un tampon du jeu `{ptr, len, cap, allocateur}`, NUL final compris.
//!   Pour `CityBannerInstances.xml`, on réécrit ce tampon après la lecture, en l'agrandissant par
//!   l'allocateur du jeu, qui le libérera.
//!
//! Réglages dans rollover_proxy.cfg :
//! - `ui_boutons=on|off` (on) : boutons au-dessus des drapeaux d'unités (`ui_boutons.lua` et
//!   `ui_boutons.xml`), et `ConsumeMouse` sur les boutons nucléaires ;
//! - `ui_recentrage=on|off` (off) : off retire le recentrage de la caméra au clic sur ces boutons,
//!   en passant `false` en second argument de `UI.SelectCity` / `UI.SelectDistrict` ;
//! - `ui_journal=on|off` (off) : note le nom de chaque script et de chaque XML chargés ;
//! - `ui_mesure_epingles=on|off` (off) : ajoute `ui_epingles.lua` à la fin des scripts que
//!   recharge chaque `PlayerInfoChanged` (épingles, liste des épingles, bandeau des dirigeants, DMT).
//!   Les durées vont dans Lua.log (voir map_pins/README.md) ;
//! - `ui_mesure_mouvements=on|off` (off) : lignes « BGD mouvements: » dans Lua.log (coût de la
//!   zone de déplacement sur un quartier ennemi, `ui_mouvements.lua`) ;
//! - `ui_epingles=on|off` (on) : ajoute `ui_epingles_opti.lua` à MapPinManager.lua et
//!   MapPinListPanel.lua. Plus de reconstruction quand aucune épingle n'a changé, une seule lecture
//!   de GetMapPins par joueur et par reconstruction, liste fermée reconstruite à son ouverture ;
//! - `ui_merveilles=on|off` (on) : ajoute `ui_merveilles.lua` à ProductionHelper.lua. Une merveille
//!   retirée de la file par un échange (wonder_queue/README.md) est remise en tête par des commandes
//!   du jeu, rejouées à l'identique par tous les joueurs, proxy ou non ;
//! - `ui_diag_accords=on|off` (off) : ajoute `ui_diag_accords.lua` à DiplomacyDealView.lua. Écrit
//!   dans Lua.log les événements d'accord et de session, et l'état de l'écran d'accord (diagnostic
//!   des accords croisés, docs/netcode/README.md) ;
//! - `ui_avancement=on|off` (on) : ajoute `ui_avancement.lua` à WorldTracker.lua, et un libellé à
//!   WorldTrackerResearch.xml et WorldTrackerCivic.xml : « x/y (+z) » (placé / coût, excédent lu par `avancement`) à droite du nom de
//!   la technologie et du dogme en cours, dans le panneau en haut à gauche ;
//! - `ui_formations=on|off` (on) : adds `ui_formations.lua` to ProductionPanel.lua. In the
//!   production list, the main button of a unit trains the highest formation the city can train
//!   (army, else corps), and the drawer under it holds the lower ones: the reverse of the game ;
//! - `ui_logement=on|off` (on) : adds `ui_logement.lua` to CityBannerManager.lua. An orange house on
//!   the banner of a city one housing below its cap (growth -50%), the game's red one at the cap
//!   (-75%), where the game itself only shows it over the cap ;
//! - `ui_espions=on|off` (on) : adds `ui_espions.lua` to EspionageSupport.lua (mission chooser
//!   and mission popup). The displayed success chance counts the escape: success undetected +
//!   success-must-escape × escape chance, best exit, no counterspy (analyses/espions) ;
//! - `ui_accord_quantites=on|off` (on) : adds `ui_accord_quantites.lua` to DiplomacyDealView.lua.
//!   On a resource, the gold, the gold per turn or the favor of the "available" column of the deal
//!   screen, Shift+click puts as much as the deal accepts, Ctrl+click ten times what a click adds
//!   (10 of a resource, 1000 gold, 100 gold per turn, 10 favor) ;
//! - `ui_accord_luxes=on|off` (on) : adds `ui_accord_luxes.lua` to DiplomacyDealView.lua. In the
//!   "available" column of the deal screen, the luxuries a player holds but cannot trade (from
//!   another deal, a city-state) follow the tradeable ones, greyed out, on both sides ; their
//!   tooltip names the city-state, or the deal's partner and its turns left ;
//! - `ui_rendements=on|off` (on, lu par `rendements_empire`) : ajoute `ui_rendements.lua` à
//!   TopPanel.lua. Le bandeau redessine ses rendements après un gouverneur ou un personnage
//!   illustre, dont `rendements_empire` refait les instantanés (empire_yields/README.md).
//!
//! Les mods d'interface repris (`mods_ui`) passent par les mêmes accroches : leur remplacement du
//! texte entier avant les correctifs de ce module, leurs blocs après, une seule compilation.
//!
//! Dès que l'accroche Lua est posée, trois défauts du jeu sont aussi corrigés (`FIXES`) : le bouton
//! d'attaque d'une ville non sélectionnée demandait deux clics (`patch_city_panel`), un clic sur le
//! drapeau d'une unité ne tirait pas en visée d'une ville ou d'un quartier (`patch_unit_flags`), et
//! la production en cours du panneau de production ne se montrait pas en passant d'une ville sans
//! production à une ville qui en a une (`patch_production_panel`).
//!
//! Toujours aussi, sans accroche de plus : le bouton d'or disponible de l'écran d'accord, repris
//! d'une icône désactivée, restait désactivé (`patch_accord_or`, `ui_accord_or.lua`).

use crate::exe::{self, is_file, iat_slot, replace_buffer, write_slot, GameBuf, ReadXml, XmlHook};
use crate::{log, win};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

static BOUTONS: AtomicBool = AtomicBool::new(true);
static RECENTRAGE: AtomicBool = AtomicBool::new(false);
static JOURNAL: AtomicBool = AtomicBool::new(false);
static MESURE: AtomicBool = AtomicBool::new(false);
static OPTI: AtomicBool = AtomicBool::new(true);
static MERVEILLES: AtomicBool = AtomicBool::new(true);
static DIAG_ACCORDS: AtomicBool = AtomicBool::new(false);
static ANNULER: AtomicBool = AtomicBool::new(true);
static QUARTIERS: AtomicBool = AtomicBool::new(true);
static AVANCEMENT: AtomicBool = AtomicBool::new(true);
static FORMATIONS: AtomicBool = AtomicBool::new(true);
static LOGEMENT: AtomicBool = AtomicBool::new(true);
static ESPIONS: AtomicBool = AtomicBool::new(true);
static ACCORD_QUANTITES: AtomicBool = AtomicBool::new(true);
static ACCORD_LUXES: AtomicBool = AtomicBool::new(true);
/// Les calques sont définis dans le dernier CityBannerInstances.xml lu : le bloc Lua, qui s'en
/// sert, n'est ajouté qu'à cette condition.
static XML_PATCHED: AtomicBool = AtomicBool::new(false);

static IAT_SLOT: AtomicUsize = AtomicUsize::new(0);
static REAL_LOADBUFFER: AtomicUsize = AtomicUsize::new(0);
static XML_HOOK: Mutex<Option<XmlHook>> = Mutex::new(None);
static XML_TRAMP: AtomicUsize = AtomicUsize::new(0);

pub fn set_boutons(on: bool) {
    BOUTONS.store(on, Ordering::Relaxed);
}

pub fn set_recentrage(on: bool) {
    RECENTRAGE.store(on, Ordering::Relaxed);
}

#[cfg(feature = "diag")]
pub fn set_journal(on: bool) {
    JOURNAL.store(on, Ordering::Relaxed);
}

#[cfg(feature = "diag")]
pub fn set_mesure_epingles(on: bool) {
    MESURE.store(on, Ordering::Relaxed);
}

pub fn set_mesure_mouvements(on: bool) {
    MESURE_MOUVEMENTS.store(on, Ordering::Relaxed);
}

pub fn set_epingles(on: bool) {
    OPTI.store(on, Ordering::Relaxed);
}

pub fn set_banniere_annuler(on: bool) {
    ANNULER.store(on, Ordering::Relaxed);
}

pub fn set_reduction_quartiers(on: bool) {
    QUARTIERS.store(on, Ordering::Relaxed);
}

pub fn set_avancement(on: bool) {
    AVANCEMENT.store(on, Ordering::Relaxed);
}

pub fn set_formations(on: bool) {
    FORMATIONS.store(on, Ordering::Relaxed);
}

pub fn set_logement(on: bool) {
    LOGEMENT.store(on, Ordering::Relaxed);
}

pub fn set_espions(on: bool) {
    ESPIONS.store(on, Ordering::Relaxed);
}

pub fn set_accord_quantites(on: bool) {
    ACCORD_QUANTITES.store(on, Ordering::Relaxed);
}

pub fn set_accord_luxes(on: bool) {
    ACCORD_LUXES.store(on, Ordering::Relaxed);
}

pub fn set_merveilles(on: bool) {
    MERVEILLES.store(on, Ordering::Relaxed);
}

#[cfg(feature = "diag")]
pub fn set_diag_accords(on: bool) {
    DIAG_ACCORDS.store(on, Ordering::Relaxed);
}

fn active() -> bool {
    BOUTONS.load(Ordering::Relaxed)
        || !RECENTRAGE.load(Ordering::Relaxed)
        || JOURNAL.load(Ordering::Relaxed)
        || MESURE.load(Ordering::Relaxed)
        || OPTI.load(Ordering::Relaxed)
        || MERVEILLES.load(Ordering::Relaxed)
        || DIAG_ACCORDS.load(Ordering::Relaxed)
        || ANNULER.load(Ordering::Relaxed)
        || QUARTIERS.load(Ordering::Relaxed)
        || AVANCEMENT.load(Ordering::Relaxed)
        || FORMATIONS.load(Ordering::Relaxed)
        || LOGEMENT.load(Ordering::Relaxed)
        || ESPIONS.load(Ordering::Relaxed)
        || ACCORD_QUANTITES.load(Ordering::Relaxed)
        || ACCORD_LUXES.load(Ordering::Relaxed)
        || crate::debordement::pose()
        || crate::rendements_empire::enabled()
        || crate::mods_ui::any()
        || crate::spectateurs::poses()
        // MP_helper.lua de MPH : la même décision chez tous les joueurs (ui_mph_pm.lua).
        || crate::drop_slot::pose()
        || crate::depart::interface_requise()
}

/// Nom du fichier d'un script, en minuscules.
fn script_name(chunk: &str) -> String {
    chunk.rsplit(['/', '\\']).next().unwrap_or("").trim_start_matches('@').to_ascii_lowercase()
}


/// Nom du script, en minuscules, s'il fait partie de ceux que mesure `ui_epingles.lua` : ceux qui
/// reconstruisent quelque chose à chaque `PlayerInfoChanged`, et le calcul des rendements de DMT.
fn measured(chunk: &str) -> Option<String> {
    let name = script_name(chunk);
    // DiplomacyRibbonSupport.lua est une bibliothèque incluse ailleurs (LeaderIcon.lua), pas le bandeau.
    let ribbon = name == "diplomacyribbon.lua" || (name.starts_with("diplomacyribbon_") && name.ends_with(".lua"));
    (OPTIMIZED.contains(&name.as_str()) || name == "dmt_yieldcalculator.lua" || ribbon).then_some(name)
}

/// HavokScript : `os.clock` n'y avance que par secondes entières. Le bloc de mesure lit donc
/// `Civ6RolloverProxy_Clock()` (secondes, résolution QueryPerformanceCounter), posée dans la table
/// globale (`LUA_GLOBALSINDEX`, -10002, celle où l'exe pose `PlayerConfiguration`) avant chaque
/// script mesuré. La pose passe par `lua_cpcall` : si la table refuse l'écriture, l'erreur reste
/// dans Lua (d'où `C-unwind`) et le bloc se rabat sur `os.clock`.
const CLOCK_NAME: &[u8] = b"Civ6RolloverProxy_Clock\0";
const LUA_GLOBALSINDEX: i32 = -10002;

type LuaCFn = unsafe extern "C-unwind" fn(*mut c_void) -> i32;

struct Hks {
    push_number: unsafe extern "C-unwind" fn(*mut c_void, f64),
    push_closure: unsafe extern "C-unwind" fn(*mut c_void, LuaCFn, i32, *const c_char, i32),
    set_field: unsafe extern "C-unwind" fn(*mut c_void, i32, *const c_char),
    cpcall: unsafe extern "C-unwind" fn(*mut c_void, LuaCFn, *mut c_void) -> i32,
    set_top: unsafe extern "C-unwind" fn(*mut c_void, i32),
}

static HKS: std::sync::OnceLock<Option<Hks>> = std::sync::OnceLock::new();
static CLOCK_LOGGED: AtomicBool = AtomicBool::new(false);

unsafe fn hks() -> Option<&'static Hks> {
    HKS.get_or_init(|| {
        let m = win::GetModuleHandleW(win::wide("HavokScript_FinalRelease.dll").as_ptr());
        if m.is_null() {
            return None;
        }
        let get = |name: &[u8]| {
            let p = win::GetProcAddress(m, name.as_ptr());
            (!p.is_null()).then_some(p)
        };
        Some(Hks {
            push_number: std::mem::transmute(get(b"?lua_pushnumber@@YAXPEAUlua_State@@N@Z\0")?),
            push_closure: std::mem::transmute(get(b"?hks_pushnamedcclosure@@YAXPEAUlua_State@@P6AH0@ZHPEBDH@Z\0")?),
            set_field: std::mem::transmute(get(b"?lua_setfield@@YAXPEAUlua_State@@HPEBD@Z\0")?),
            cpcall: std::mem::transmute(get(b"?lua_cpcall@@YAHPEAUlua_State@@P6AH0@ZPEAX@Z\0")?),
            set_top: std::mem::transmute(get(b"?lua_settop@@YAXPEAUlua_State@@H@Z\0")?),
        })
    })
    .as_ref()
}

unsafe extern "C-unwind" fn lua_clock(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_number)(l, win::qpc_ms(win::qpc()) / 1000.0);
        return 1;
    }
    0
}

unsafe extern "C-unwind" fn install_clock(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_closure)(l, lua_clock, 0, CLOCK_NAME.as_ptr() as *const c_char, 0);
        (h.set_field)(l, LUA_GLOBALSINDEX, CLOCK_NAME.as_ptr() as *const c_char);
    }
    0
}

unsafe fn publish_clock(l: *mut c_void) {
    let Some(h) = hks() else {
        if !CLOCK_LOGGED.swap(true, Ordering::Relaxed) {
            log("ui : fonctions HavokScript introuvables, mesure des épingles avec os.clock (à la seconde)");
        }
        return;
    };
    let r = (h.cpcall)(l, install_clock, std::ptr::null_mut());
    if r != 0 {
        // lua_cpcall laisse l'erreur sur la pile.
        (h.set_top)(l, -2);
    }
    if !CLOCK_LOGGED.swap(true, Ordering::Relaxed) {
        log(&if r == 0 { "ui : horloge Civ6RolloverProxy_Clock posée".to_string() } else { format!("ui : horloge non posée ({r}), mesure avec os.clock") });
    }
}

/// `Civ6RolloverProxy_Pol()` → 1 si les scripts du congrès doivent écarter les spectateurs, sinon 0
/// (`spectateurs::lua_actif`). Relu à chaque appel : l'état POL n'est fixé qu'au chargement.
const POL_NAME: &[u8] = b"Civ6RolloverProxy_Pol\0";
static POL_LOGGED: AtomicBool = AtomicBool::new(false);

unsafe extern "C-unwind" fn lua_pol(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_number)(l, if crate::spectateurs::lua_actif() { 1.0 } else { 0.0 });
        return 1;
    }
    0
}

unsafe extern "C-unwind" fn install_pol(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_closure)(l, lua_pol, 0, POL_NAME.as_ptr() as *const c_char, 0);
        (h.set_field)(l, LUA_GLOBALSINDEX, POL_NAME.as_ptr() as *const c_char);
    }
    0
}

/// Pose `Civ6RolloverProxy_Pol` dans la table globale de l'état qui compile le script. Absente, les
/// blocs du congrès ne font rien.
unsafe fn publish_pol(l: *mut c_void) {
    let r = match hks() {
        Some(h) => {
            let r = (h.cpcall)(l, install_pol, std::ptr::null_mut());
            if r != 0 {
                (h.set_top)(l, -2);
            }
            r
        }
        None => -1,
    };
    if r != 0 || !POL_LOGGED.swap(true, Ordering::Relaxed) {
        log(&if r == 0 { "ui : Civ6RolloverProxy_Pol posée".to_string() } else { format!("ui : Civ6RolloverProxy_Pol non posée ({r}), congrès inchangé") });
    }
}

/// `Civ6RolloverProxy_Revote()` → 1 si un joueur peut revenir au vote après avoir fini son tour
/// pendant le congrès (`congres::actif` : détour posé, correctifs POL actifs), sinon 0.
const REVOTE_NAME: &[u8] = b"Civ6RolloverProxy_Revote\0";
static REVOTE_LOGGED: AtomicBool = AtomicBool::new(false);

unsafe extern "C-unwind" fn lua_revote(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_number)(l, if crate::congres::actif() { 1.0 } else { 0.0 });
        return 1;
    }
    0
}

unsafe extern "C-unwind" fn install_revote(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_closure)(l, lua_revote, 0, REVOTE_NAME.as_ptr() as *const c_char, 0);
        (h.set_field)(l, LUA_GLOBALSINDEX, REVOTE_NAME.as_ptr() as *const c_char);
    }
    0
}

/// Pose `Civ6RolloverProxy_Revote` dans la table globale de l'état qui compile le script. Absente,
/// l'écran d'attente du congrès n'a pas de bouton de retour au vote.
unsafe fn publish_revote(l: *mut c_void) {
    let r = match hks() {
        Some(h) => {
            let r = (h.cpcall)(l, install_revote, std::ptr::null_mut());
            if r != 0 {
                (h.set_top)(l, -2);
            }
            r
        }
        None => -1,
    };
    if r != 0 || !REVOTE_LOGGED.swap(true, Ordering::Relaxed) {
        log(&if r == 0 { "ui : Civ6RolloverProxy_Revote posée".to_string() } else { format!("ui : Civ6RolloverProxy_Revote non posée ({r}), pas de retour au vote") });
    }
}

/// `Civ6RolloverProxy_SlotGarde()` → 1 si le slot d'un joueur parti reste humain
/// (`drop_slot::garde` : détours posés, protection des départs active), sinon 0. Relu à chaque départ.
const SLOT_GARDE_NAME: &[u8] = b"Civ6RolloverProxy_SlotGarde\0";

unsafe extern "C-unwind" fn lua_slot_garde(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_number)(l, if crate::drop_slot::garde() { 1.0 } else { 0.0 });
        return 1;
    }
    0
}

unsafe extern "C-unwind" fn install_slot_garde(l: *mut c_void) -> i32 {
    if let Some(h) = hks() {
        (h.push_closure)(l, lua_slot_garde, 0, SLOT_GARDE_NAME.as_ptr() as *const c_char, 0);
        (h.set_field)(l, LUA_GLOBALSINDEX, SLOT_GARDE_NAME.as_ptr() as *const c_char);
    }
    0
}

/// Pose `Civ6RolloverProxy_SlotGarde` dans la table globale de MP_helper.lua. Absente, MPH
/// immobilise et rend les unités comme avant : faux. Vrai si elle est posée.
unsafe fn publish_slot_garde(l: *mut c_void) -> bool {
    let r = match hks() {
        Some(h) => {
            let r = (h.cpcall)(l, install_slot_garde, std::ptr::null_mut());
            if r != 0 {
                (h.set_top)(l, -2);
            }
            r
        }
        None => -1,
    };
    if r != 0 {
        log(&format!("ui : Civ6RolloverProxy_SlotGarde non posée ({r}), mouvements des absents laissés à MPH"));
    }
    r == 0
}

pub(crate) use crate::ui_texte::*;
pub(crate) use crate::mph_texte::patch_mph_pm;
#[cfg(test)]
use crate::mph_texte::MPH_PM_BLOCK;
pub(crate) use crate::congres_texte::{patch_congres, patch_congres_attente, patch_congres_attente_xml, patch_congres_cibles, patch_congres_intro};
#[cfg(test)]
use crate::congres_texte::{ATTENTE_BLOCK, CIBLES_BLOCK, CONGRES_BLOCK, INTRO_BLOCK, VOTE_BLOCK};

// ---------------------------------------------------------------------------------------------
// Accroches.

pub(crate) type LoadBuffer = unsafe extern "C" fn(*mut c_void, *const u8, usize, *const c_char) -> i32;

/// Le vrai `luaL_loadbuffer`, une fois l'accroche posée : `mods_ui` y compile ses fichiers embarqués.
pub(crate) unsafe fn real_loadbuffer() -> Option<LoadBuffer> {
    let p = REAL_LOADBUFFER.load(Ordering::Relaxed);
    (p != 0).then(|| std::mem::transmute(p))
}

/// Correctifs de `ui` (sans les reprises de mods) : le texte modifié, ou None. Ce qui est fait va
/// dans `what`, ce qui ne l'est pas va au journal.
unsafe fn patch_ui(l: *mut c_void, chunk: &str, src: &[u8], what: &mut Vec<String>) -> Option<Vec<u8>> {
    let ctx = script_name(chunk);
    let opti = OPTI.load(Ordering::Relaxed) && OPTIMIZED.contains(&ctx.as_str());
    let mesure = MESURE.load(Ordering::Relaxed) && measured(chunk).is_some();
    if opti || mesure {
        if mesure {
            publish_clock(l);
        }
        what.push(
            match (opti, mesure) {
                (true, true) => "épingles allégées et mesurées",
                (true, false) => "épingles allégées",
                _ => "mesure des épingles ajoutée",
            }
            .into(),
        );
        return Some(patch_epingles(src, &ctx, opti, mesure));
    }
    if ESPIONS.load(Ordering::Relaxed) && ctx == "espionagesupport.lua" {
        what.push("taux de succès des espions avec l'évasion".into());
        return Some(patch_espions(src));
    }
    if MERVEILLES.load(Ordering::Relaxed) && ctx == "productionhelper.lua" {
        what.push("rattrapage des merveilles ajouté".into());
        return Some(patch_merveilles(src));
    }
    if is_file(chunk, "WorldCongressPopup.lua") {
        publish_pol(l);
        publish_revote(l);
        let spectateurs = crate::spectateurs::poses();
        return match patch_congres(src, spectateurs) {
            Ok(text) => {
                if spectateurs {
                    what.push("fenêtre du congrès en lecture seule pour les spectateurs".into());
                }
                what.push("retour au vote".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if is_file(chunk, "WorldCongressIntro.lua") {
        return match patch_congres_intro(src) {
            Ok(text) => {
                what.push("intro du congrès une seule fois par tour et par session".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if is_file(chunk, "PausePanel.lua") {
        return match patch_pause(src) {
            Ok(text) => {
                what.push("fenêtre de pause mise en file une seule fois".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if is_file(chunk, "WorldCongressBetweenTurns.lua") {
        publish_revote(l);
        return match patch_congres_attente(src) {
            Ok(text) => {
                what.push("bouton de retour au vote".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if crate::drop_slot::pose() && is_file(chunk, "MP_helper.lua") {
        return match patch_mph_pm(src) {
            Ok(text) if publish_slot_garde(l) => {
                what.push(MPH_PM_DONE.into());
                Some(text)
            }
            Ok(_) => None,
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if crate::spectateurs::poses() && is_file(chunk, "WorldCongress.lua") {
        publish_pol(l);
        return match patch_congres_cibles(src) {
            Ok(text) => {
                what.push("spectateurs retirés des cibles des résolutions, luxes recalculés à chaque session".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if AVANCEMENT.load(Ordering::Relaxed) && is_file(chunk, "WorldTracker.lua") {
        return match patch_avancement(src) {
            Ok(text) => {
                what.push("avancement de la technologie et du dogme en cours".into());
                if crate::avancement::publier(l) {
                    what.push("excédents de science et de culture".into());
                }
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if crate::rendements_empire::enabled() && is_file(chunk, "TopPanel.lua") {
        return match patch_top_panel(src) {
            Ok(text) => {
                what.push("rendements redessinés après gouverneur ou personnage illustre".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
    }
    if is_file(chunk, "DiplomacyDealView.lua") {
        let fixed = match patch_accord_or(src) {
            Ok(text) => {
                what.push("bouton d'or disponible réactivé".into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} : bouton d'or laissé tel quel : {e}"));
                None
            }
        };
        let fixed = if ACCORD_QUANTITES.load(Ordering::Relaxed) {
            match patch_accord_quantites(fixed.as_deref().unwrap_or(src)) {
                Ok(text) => {
                    what.push("Maj+clic et Ctrl+clic sur les ressources, l'or et la faveur disponibles".into());
                    Some(text)
                }
                Err(e) => {
                    log(&format!("ui : {chunk} : quantités de l'écran d'accord laissées telles quelles : {e}"));
                    fixed
                }
            }
        } else {
            fixed
        };
        let fixed = if ACCORD_LUXES.load(Ordering::Relaxed) {
            match patch_accord_luxes(fixed.as_deref().unwrap_or(src)) {
                Ok(text) => {
                    what.push("luxes non échangeables grisés dans la colonne disponible".into());
                    Some(text)
                }
                Err(e) => {
                    log(&format!("ui : {chunk} : luxes non échangeables de l'écran d'accord laissés tels quels : {e}"));
                    fixed
                }
            }
        } else {
            fixed
        };
        let fixed = match patch_accord_fin(fixed.as_deref().unwrap_or(src)) {
            Ok(text) => {
                what.push("pas d'accord vers un humain pendant le passage de tour".into());
                if !crate::depart::publier_accords(l) {
                    log(&format!("ui : {chunk} : porte de la fin de tour automatique non posée, accords bloqués au minuteur écoulé seul"));
                }
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} : accords en fin de tour laissés tels quels : {e}"));
                fixed
            }
        };
        if DIAG_ACCORDS.load(Ordering::Relaxed) {
            what.push("diagnostic des accords ajouté".into());
            return Some(patch_diag_accords(fixed.as_deref().unwrap_or(src)));
        }
        return fixed;
    }
    if let Some((text, done)) = crate::depart::patch_lua(l, chunk, src) {
        what.push(done.into());
        // InGame.lua et ActionPanel.lua reçoivent toujours le bloc du départ : leur correctif
        // (raccourcis, touche Entrée) s'y ajoute.
        for (file, patch, fix_done) in FIXES {
            if !is_file(chunk, file) {
                continue;
            }
            return match patch(&text) {
                Ok(both) => {
                    what.push(fix_done.into());
                    Some(both)
                }
                Err(e) => {
                    log(&format!("ui : {chunk} : « {fix_done} » laissé tel quel : {e}"));
                    Some(text)
                }
            };
        }
        return Some(text);
    }
    for (file, patch, done) in FIXES {
        if !is_file(chunk, file) {
            continue;
        }
        if file == "SelectedUnit.lua" {
            // Mesure de ui_mouvements.lua : horloge à la milliseconde (os.clock est à la seconde).
            publish_clock(l);
        }
        let fixed = match patch(src) {
            Ok(text) => {
                what.push(done.into());
                Some(text)
            }
            Err(e) => {
                log(&format!("ui : {chunk} laissé tel quel : {e}"));
                None
            }
        };
        if file == "ProductionPanel.lua" {
            return production_extras(l, fixed.as_deref().unwrap_or(src), what).or(fixed);
        }
        if file == "DiplomacyActionView.lua" {
            return match patch_delegations(fixed.as_deref().unwrap_or(src)) {
                Ok(text) => {
                    what.push(DELEGATIONS_DONE.into());
                    Some(text)
                }
                Err(e) => {
                    log(&format!("ui : {chunk} : délégations des coéquipiers laissées telles quelles : {e}"));
                    fixed
                }
            };
        }
        if file == "CityPanel.lua" && crate::debordement::pose() && crate::debordement::publier(l) {
            what.push("production en réserve".into());
            return Some(append_blocks(fixed.as_deref().unwrap_or(src), &[DEBORDEMENT_BLOCK]));
        }
        return fixed;
    }
    if !is_file(chunk, "CityBannerManager.lua") {
        return None;
    }
    let boutons = BOUTONS.load(Ordering::Relaxed) && XML_PATCHED.load(Ordering::Relaxed);
    if BOUTONS.load(Ordering::Relaxed) && !boutons {
        log("ui : calques absents de CityBannerInstances.xml, boutons laissés dans les bannières");
    }
    let (new, notes) = patch_lua(src, boutons, RECENTRAGE.load(Ordering::Relaxed));
    for n in &notes {
        log(&format!("ui : {chunk} : {n}"));
    }
    if new.is_some() {
        what.push(format!(
            "modifié (boutons {}, recentrage {})",
            if boutons { "au-dessus" } else { "inchangés" },
            if RECENTRAGE.load(Ordering::Relaxed) { "gardé" } else { "retiré" }
        ));
    }
    let mut blocks: Vec<&str> = Vec::new();
    if ANNULER.load(Ordering::Relaxed) {
        blocks.push(ANNULER_BLOCK);
        what.push("clic droit sur la production du bandeau : retrait".into());
    }
    if crate::debordement::pose() && crate::debordement::publier(l) {
        blocks.push(DEBORDEMENT_BLOCK);
        what.push("production en réserve sur le bandeau".into());
    }
    if LOGEMENT.load(Ordering::Relaxed) {
        blocks.push(LOGEMENT_BLOCK);
        what.push("alerte de logement sur le bandeau".into());
    }
    if blocks.is_empty() {
        return new;
    }
    Some(append_blocks(new.as_deref().unwrap_or(src), &blocks))
}

/// Le texte suivi des blocs, chacun sur sa ligne. Octets laissés tels quels.
/// ProductionPanel.lua : blocs des réglages `ui_reduction_quartiers` (badge des quartiers en
/// réduction), `ui_formations` (highest formation on the main button of a unit) et `ui_debordement`
/// (production en réserve), après `ui_production.lua`. None si aucun.
unsafe fn production_extras(l: *mut c_void, src: &[u8], what: &mut Vec<String>) -> Option<Vec<u8>> {
    let mut blocks: Vec<&str> = Vec::new();
    if crate::debordement::diag() {
        // Réglage `diag_production` : lignes `BGD diag quartiers` du badge dans Lua.log.
        blocks.push("BGD_DIAG_PRODUCTION = true;");
        what.push("diagnostic de la production".into());
    }
    if QUARTIERS.load(Ordering::Relaxed) {
        // Coût lu en direct dans GameCore : le cache de la ville peut être périmé (BGE-36E0D7).
        crate::debordement::publier_cout(l);
        blocks.push(QUARTIERS_BLOCK);
        what.push("badge des quartiers en réduction".into());
    }
    if FORMATIONS.load(Ordering::Relaxed) {
        blocks.push(FORMATIONS_BLOCK);
        what.push("formation la plus haute sur le bouton principal".into());
    }
    if crate::debordement::pose() && crate::debordement::publier(l) {
        blocks.push(DEBORDEMENT_BLOCK);
        what.push("production en réserve".into());
    }
    (!blocks.is_empty()).then(|| append_blocks(src, &blocks))
}

/// Trois étapes : le texte entier remplacé par une reprise de mod (`mods_ui::remplacer`), les
/// correctifs de `ui`, puis les blocs des reprises (`mods_ui::ajouter`). Une seule compilation.
unsafe extern "C" fn hook_loadbuffer(l: *mut c_void, buf: *const u8, size: usize, name: *const c_char) -> i32 {
    let real: LoadBuffer = std::mem::transmute(REAL_LOADBUFFER.load(Ordering::Relaxed));
    if name.is_null() || buf.is_null() {
        return real(l, buf, size, name);
    }
    let chunk = CStr::from_ptr(name).to_string_lossy();
    if JOURNAL.load(Ordering::Relaxed) {
        log(&format!("ui : script {chunk} ({size} octets)"));
    }
    let src = std::slice::from_raw_parts(buf, size);
    let entree_bandeau = crate::mods_ui::prendre_entree_bandeau();
    let mut what: Vec<String> = Vec::new();
    let mut mods = false;
    let mut text: Option<Vec<u8>> = None;
    match crate::mods_ui::remplacer(&chunk, src) {
        Some(Ok((t, w))) => {
            text = Some(t);
            what.push(w);
            mods = true;
        }
        Some(Err(e)) => log(&format!("ui : {chunk} : reprise de mod impossible : {e}")),
        None => {}
    }
    if let Some(t) = patch_ui(l, &chunk, text.as_deref().unwrap_or(src), &mut what) {
        text = Some(t);
    }
    match crate::mods_ui::ajouter(&chunk, text.as_deref().unwrap_or(src), entree_bandeau) {
        Some(Ok((t, w))) => {
            text = Some(t);
            what.push(w);
            mods = true;
        }
        Some(Err(e)) => log(&format!("ui : {chunk} : reprise de mod laissée de côté : {e}")),
        None => {}
    }
    if let Some(t) = patch_equipes(text.as_deref().unwrap_or(src)) {
        text = Some(t);
        what.push("équipes absentes de Teams tolérées".into());
    }
    let Some(text) = text else { return real(l, buf, size, name) };
    if mods {
        crate::mods_ui::publier(l);
    }
    let r = real(l, text.as_ptr(), text.len(), name);
    log(&format!(
        "ui : {chunk} : {}, compilation {}",
        what.join(" ; "),
        if r == 0 { "réussie".to_string() } else { format!("en échec ({r})") }
    ));
    r
}

unsafe extern "C" fn hook_read_xml(path: *const u16, buf: *mut GameBuf) -> i32 {
    let real: ReadXml = std::mem::transmute(XML_TRAMP.load(Ordering::Relaxed));
    let r = real(path, buf);
    if r != 0 || path.is_null() || buf.is_null() {
        return r;
    }
    let n = (0..).take_while(|&i| *path.add(i) != 0).count();
    let name = String::from_utf16_lossy(std::slice::from_raw_parts(path, n));
    if JOURNAL.load(Ordering::Relaxed) {
        log(&format!("ui : XML {name}"));
    }
    crate::mods_ui::xml_lu(&name);
    if let Some(res) = crate::mods_ui::xml(&name, (*buf).text().unwrap_or(&[])) {
        match res {
            Ok((text, what)) if replace_buffer(&mut *buf, &text) => log(&format!("ui : {name} : {what}")),
            Ok(_) => log(&format!("ui : {name} : allocation impossible, laissé tel quel")),
            Err(e) => log(&format!("ui : {name} laissé tel quel : {e}")),
        }
        return r;
    }
    if crate::congres::pose() && is_file(&name, "WorldCongressBetweenTurns.xml") {
        let b = &mut *buf;
        let Some(src) = b.text() else { return r };
        match patch_congres_attente_xml(src) {
            Ok(text) if replace_buffer(b, &text) => log(&format!("ui : {name} : bouton de retour au vote ajouté")),
            Ok(_) => log(&format!("ui : {name} : allocation impossible, laissé tel quel")),
            Err(e) => log(&format!("ui : {name} laissé tel quel : {e}")),
        }
        return r;
    }
    if AVANCEMENT.load(Ordering::Relaxed)
        && (is_file(&name, "WorldTrackerResearch.xml") || is_file(&name, "WorldTrackerCivic.xml"))
    {
        let b = &mut *buf;
        let Some(src) = b.text() else { return r };
        match patch_avancement_xml(src) {
            Ok(text) if replace_buffer(b, &text) => log(&format!("ui : {name} : libellé d'avancement ajouté")),
            Ok(_) => log(&format!("ui : {name} : allocation impossible, laissé tel quel")),
            Err(e) => log(&format!("ui : {name} laissé tel quel : {e}")),
        }
        return r;
    }
    if !BOUTONS.load(Ordering::Relaxed) || !is_file(&name, "CityBannerInstances.xml") {
        return r;
    }
    let b = &mut *buf;
    XML_PATCHED.store(false, Ordering::Relaxed);
    let Some(src) = b.text() else { return r };
    match patch_xml(src) {
        Ok(text) if replace_buffer(b, &text) => {
            XML_PATCHED.store(true, Ordering::Relaxed);
            log(&format!("ui : {name} : calques ajoutés"));
        }
        Ok(_) => log(&format!("ui : {name} : allocation impossible, laissé tel quel")),
        Err(e) => log(&format!("ui : {name} laissé tel quel : {e}")),
    }
    r
}

pub unsafe fn on_gamecore_loaded() {
    if !active() || IAT_SLOT.load(Ordering::Relaxed) != 0 {
        return;
    }
    let exe = win::GetModuleHandleW(std::ptr::null()) as usize;

    // GenVFX needs XML even with every local UI option off. The lobby verdict is read per context.
    // Si le proxy de démarrage est installé, la lecture est déjà détournée : on s'enchaîne.
    match exe::hook_read_xml(exe, hook_read_xml as *const () as usize) {
        Ok(h) => {
            XML_TRAMP.store(h.tramp, Ordering::Relaxed);
            if h.chained {
                log("ui : lecture XML déjà détournée (proxy de démarrage), détour enchaîné");
            }
            *XML_HOOK.lock().unwrap() = Some(h);
        }
        Err(e) => log(&format!("ui : {e}, pas de calques")),
    }

    let Some(slot) = iat_slot(exe, "HavokScript_FinalRelease.dll", "luaL_loadbuffer") else {
        log("ui : import luaL_loadbuffer introuvable dans l'exe, interface inchangée");
        return;
    };
    REAL_LOADBUFFER.store(*(slot as *const usize), Ordering::Relaxed);
    if !write_slot(slot, hook_loadbuffer as *const () as usize) {
        log("ui : VirtualProtect a échoué sur la table d'imports");
        return;
    }
    IAT_SLOT.store(slot, Ordering::Relaxed);
    log(&format!(
        "ui : accroches posées (lecture XML {}), boutons {}, recentrage {}, journal {}, mesure des épingles {}, épingles allégées {}, merveilles {}, rendements {}",
        if XML_TRAMP.load(Ordering::Relaxed) != 0 { "oui" } else { "non" },
        if BOUTONS.load(Ordering::Relaxed) { "on" } else { "off" },
        if RECENTRAGE.load(Ordering::Relaxed) { "on" } else { "off" },
        if JOURNAL.load(Ordering::Relaxed) { "on" } else { "off" },
        if MESURE.load(Ordering::Relaxed) { "on" } else { "off" },
        if OPTI.load(Ordering::Relaxed) { "on" } else { "off" },
        if MERVEILLES.load(Ordering::Relaxed) { "on" } else { "off" },
        if crate::rendements_empire::enabled() { "on" } else { "off" },
    ));
    if crate::mods_ui::any() {
        log(&format!("ui : mods repris : {}", crate::mods_ui::journal_reglages()));
    }
}

/// Le proxy est déchargé alors que l'exe reste en mémoire : on rend l'import et la lecture XML.
pub unsafe fn on_proxy_unload() {
    let slot = IAT_SLOT.swap(0, Ordering::Relaxed);
    if slot != 0 && *(slot as *const usize) == hook_loadbuffer as *const () as usize {
        write_slot(slot, REAL_LOADBUFFER.load(Ordering::Relaxed));
    }
    if let Some(h) = XML_HOOK.lock().ok().and_then(|mut g| g.take()) {
        exe::unhook_read_xml(&h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exe::{find_sig, is_import, rd};

    const GAME: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI";
    const BSM: &str = r"C:\Program Files (x86)\Steam\steamapps\workshop\content\289070\1916397407";
    const MPH: &str = r"C:\Program Files (x86)\Steam\steamapps\workshop\content\289070\3307282026";

    fn read(path: String) -> Option<Vec<u8>> {
        let r = std::fs::read(&path).ok();
        if r.is_none() {
            eprintln!("absent, test sauté : {path}");
        }
        r
    }

    #[test]
    fn noms_de_fichiers() {
        assert!(is_file("C:/x/UI/Replacements/CityBannerManager.lua", "CityBannerManager.lua"));
        assert!(is_file(r"..\..\DLC\citybannermanager.lua", "CityBannerManager.lua"));
        assert!(!is_file("C:/x/CityBannerManager_Expansion2.lua", "CityBannerManager.lua"));
        assert!(!is_file("C:/x/MyCityBannerManager.lua", "CityBannerManager.lua"));
    }

    #[test]
    fn bouton_d_or_reactive_dans_l_ecran_d_accord() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Replacements\DiplomacyDealView.lua")) else { return };
        let new = patch_accord_or(&src).unwrap();
        assert!(new.starts_with(&src));
        assert!(new.ends_with(ACCORD_OR_BLOCK.as_bytes()));
        assert!(patch_accord_or(&new).is_err(), "pas deux fois");
        assert!(patch_accord_or(b"function OnShow() end").is_err());
    }

    #[test]
    fn quantites_de_ressources_dans_l_ecran_d_accord() {
        let src = b"function OnClickAvailableResource(player, resourceType) end function InputHandler( pInputStruct ) end \
            function UpdateDealPanel(player) end function UpdateProposedWorkingDeal() end ContextPtr:SetInputHandler( InputHandler, true );";
        let out = patch_accord_quantites(src).unwrap();
        assert!(out.starts_with(src));
        assert!(out.ends_with(ACCORD_QUANTITES_BLOCK.as_bytes()));
        assert!(patch_accord_quantites(&out).is_err(), "pas deux fois");
        assert!(patch_accord_quantites(b"function OnShow() end").is_err());
        // Bouton d'or, quantités, accords en fin de tour : les trois blocs se suivent.
        if let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Replacements\DiplomacyDealView.lua")) {
            let or = patch_accord_or(&src).unwrap();
            let quantites = patch_accord_quantites(&or).unwrap();
            assert!(quantites.starts_with(&or));
            assert!(patch_accord_fin(&quantites).is_ok());
        }
    }

    #[test]
    fn luxes_non_echangeables_dans_l_ecran_d_accord() {
        let src = b"g_IconOnlyIM = nil; function SetIconToSize(iconControl, iconName, iconSize) end \
            function GetOtherPlayer(player) end function PopulateAvailableResources(player, iconList, className) end";
        let out = patch_accord_luxes(src).unwrap();
        assert!(out.starts_with(src));
        assert!(out.ends_with(ACCORD_LUXES_BLOCK.as_bytes()));
        assert!(patch_accord_luxes(&out).is_err(), "pas deux fois");
        assert!(patch_accord_luxes(b"function OnShow() end").is_err());
        // The tooltip's text travels with the block.
        assert!(ACCORD_LUXES_BLOCK.contains("LOC_BGD_ACCORD_LUXE_NON_CESSIBLE = {"));
        // Gold button, quantities, luxuries, deals at the end of the turn: the four blocks follow each other.
        if let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Replacements\DiplomacyDealView.lua")) {
            let or = patch_accord_or(&src).unwrap();
            let quantites = patch_accord_quantites(&or).unwrap();
            let luxes = patch_accord_luxes(&quantites).unwrap();
            assert!(luxes.starts_with(&quantites));
            assert!(patch_accord_fin(&luxes).is_ok());
        }
    }

    #[test]
    fn accords_retenus_en_fin_de_tour() {
        let src = b"function OnPropose() DealManager.SendWorkingDeal(1, 0, 1); end";
        let out = patch_accord_fin(src).unwrap();
        assert!(out.starts_with(src));
        assert!(out.ends_with(ACCORD_FIN_BLOCK.as_bytes()));
        assert!(patch_accord_fin(&out).is_err(), "pas deux fois");
        assert!(patch_accord_fin(b"function OnShow() end").is_err());
        if let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Replacements\DiplomacyDealView.lua")) {
            assert!(patch_accord_fin(&src).is_ok());
        }
    }

    #[test]
    fn diagnostic_des_accords_ajoute_a_l_ecran_d_accord() {
        let out = String::from_utf8(patch_diag_accords(b"Initialize();")).unwrap();
        assert!(out.starts_with("Initialize();\r\n-- ====="));
        assert!(out.ends_with(DIAG_ACCORDS_BLOCK));
        assert!(is_file(r"C:\x\DLC\Expansion2\UI\Replacements\DiplomacyDealView.lua", "DiplomacyDealView.lua"));
        assert!(!is_file(r"C:\x\ui\Replacements\diplomacydealview_MPH.lua", "DiplomacyDealView.lua"));
    }

    #[test]
    fn espions_ajoutes_a_espionage_support() {
        assert_eq!(script_name(r"C:\x\Base\Assets\UI\EspionageSupport.lua"), "espionagesupport.lua");
        let out = String::from_utf8(patch_espions(b"x = 1")).unwrap();
        assert!(out.starts_with("x = 1\r\n-- ====="));
        assert!(out.ends_with(ESPIONS_BLOCK));
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\EspionageSupport.lua")) else { return };
        let src = String::from_utf8_lossy(&src);
        assert!(src.contains("UnitManager.GetResultProbability(eOperation, spy, targetPlot)"));
        assert!(src.contains("ESPIONAGE_SUCCESS_MUST_ESCAPE"));
    }

    #[test]
    fn merveilles_ajoutees_a_production_helper() {
        assert_eq!(script_name(r"C:\x\Base\Assets\UI\ProductionHelper.lua"), "productionhelper.lua");
        let out = String::from_utf8(patch_merveilles(b"x = 1")).unwrap();
        assert!(out.starts_with("x = 1\r\n-- ====="));
        assert!(out.ends_with(MERVEILLES_BLOCK));
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\ProductionHelper.lua")) else { return };
        assert!(String::from_utf8_lossy(&src).contains("function SwapQueueItem(sourceIndex, destIndex)"));
    }

    #[test]
    fn scripts_mesures() {
        assert_eq!(measured(r"C:\x\Base\Assets\UI\MapPinManager.lua").as_deref(), Some("mappinmanager.lua"));
        assert_eq!(measured("ui/mappinmanager_dmt.lua").as_deref(), Some("mappinmanager_dmt.lua"));
        assert_eq!(measured(r"..\DLC\Expansion2\UI\Replacements\DiplomacyRibbon_Expansion2.lua").as_deref(), Some("diplomacyribbon_expansion2.lua"));
        assert_eq!(measured("@MapPinListPanel.lua").as_deref(), Some("mappinlistpanel.lua"));
        assert!(measured("C:/x/MapPinPopup.lua").is_none());
        assert!(measured("C:/x/DiplomacyRibbon.xml").is_none());
        assert!(measured(r"C:\x\Base\Assets\UI\DiplomacyRibbonSupport.lua").is_none());
        assert_eq!(measured(r"C:\x\diplomacyribbon_spec.lua").as_deref(), Some("diplomacyribbon_spec.lua"));
        let out = patch_epingles(b"x = 1", "mappinmanager.lua", false, true);
        assert!(out.starts_with(b"x = 1\r\nlocal MesureEpingles_Ctx = \"mappinmanager.lua\";\r\n"));
        assert!(out.ends_with(MESURE_BLOCK.as_bytes()));
        // Optimisation d'abord, mesure ensuite : la mesure enveloppe les fonctions optimisées.
        let both = String::from_utf8(patch_epingles(b"x = 1", "mappinlistpanel.lua", true, true)).unwrap();
        let (o, m) = (both.find("local EpinglesOpti_Ctx = \"mappinlistpanel.lua\";").unwrap(), both.find("local MesureEpingles_Ctx").unwrap());
        assert!(o < m && both.ends_with(MESURE_BLOCK));
        assert_eq!(patch_epingles(b"x = 1", "a.lua", false, false), b"x = 1");
        assert!(!OPTIMIZED.contains(&script_name(r"C:\x\DiplomacyRibbon.lua").as_str()));
    }

    #[test]
    fn recentrage() {
        let src = "function OnICBMStrikeButtonClick( iPlotID, eWMD )\n\tUI.SelectCity(pCity);\nend\nfunction X()\n\tUI.SelectCity(a);\nend\n";
        let mut t = src.to_string();
        no_recenter(&mut t, "OnICBMStrikeButtonClick", "UI.SelectCity(").unwrap();
        assert!(t.contains("UI.SelectCity( pCity, false );"));
        assert!(t.contains("UI.SelectCity(a);"), "seule la fonction visée change");
        let mut t2 = t.clone();
        assert!(no_recenter(&mut t2, "OnICBMStrikeButtonClick", "UI.SelectCity(").is_err(), "pas deux fois");
        assert!(no_recenter(&mut t2, "Absente", "UI.SelectCity(").is_err());
    }

    fn check_lua(path: String) {
        let Some(src) = read(path) else { return };
        let (new, notes) = patch_lua(&src, true, false);
        assert!(notes.is_empty(), "{notes:?}");
        let new = String::from_utf8(new.unwrap()).unwrap();
        assert!(new.contains("UI.SelectCity( pCity, false )"));
        assert!(new.contains("UI.SelectDistrict( pDistrict, false )"));
        // Le fichier en contient déjà une, en commentaire : « Don't auto center ».
        let before = String::from_utf8_lossy(&src).matches(", false )").count();
        assert_eq!(new.matches(", false )").count(), before + 3);
        assert!(new.ends_with(LUA_BLOCK));
        // Les noms dont le bloc a besoin existent dans ce fichier.
        for name in ["local m_CityBannerIM", "local m_EncampmentBannerIM", "local m_WMDBannerIM", "local YOFFSET_2DVIEW",
            "local ZOFFSET_3DVIEW", "function CityBanner:UpdatePosition", "function CityBanner:UpdateVisibility",
            "function CityBanner:UpdateRangeStrike", "function CityBanner:UpdateWMDBanner", "function CityBanner:Uninitialize",
            "function OnShutdown"] {
            assert!(new.contains(name), "{name} absent");
        }
    }

    #[test]
    fn lua_du_jeu() {
        check_lua(format!(r"{GAME}\DLC\Expansion2\UI\CityBanners\CityBannerManager.lua"));
    }

    #[test]
    fn lua_de_bsm() {
        check_lua(format!(r"{BSM}\UI\Replacements\CityBannerManager.lua"));
    }

    #[test]
    fn xml_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\CityBanners\CityBannerInstances.xml")) else { return };
        let new = String::from_utf8(patch_xml(&src).unwrap()).unwrap();
        assert!(new.contains(r#"<Button ID="NukeBombButton" ConsumeMouse="1" Anchor="C,C""#));
        assert!(new.contains(r#"<Button ID="ThermoNukeBombButton" ConsumeMouse="1" Anchor="C,C""#));
        assert!(new.contains(r#"<Instance Name="ProxyStrikeWMD">"#));
        assert!(new.trim_end().ends_with("</Include>"));
        // Trois instances ajoutées, chacune fermée.
        let old = String::from_utf8_lossy(&src);
        for (open, close) in [("<Instance ", "</Instance>"), ("<ZoomAnchor", "</ZoomAnchor>")] {
            assert_eq!(new.matches(open).count(), old.matches(open).count() + 3, "{open}");
            assert_eq!(new.matches(close).count(), old.matches(close).count() + 3, "{close}");
        }
        assert!(patch_xml(b"<Include></Include>").is_err());
    }

    /// La table d'imports du binaire de test : son entrée pour GetModuleHandleW pointe sur la
    /// fonction que rend GetProcAddress.
    #[test]
    fn table_d_imports() {
        unsafe {
            let exe = win::GetModuleHandleW(std::ptr::null()) as usize;
            let slot = iat_slot(exe, "kernel32.dll", "GetModuleHandleW").expect("import introuvable");
            let k32 = win::GetModuleHandleW(win::wide("kernel32.dll").as_ptr());
            assert_eq!(*(slot as *const usize), win::GetProcAddress(k32, b"GetModuleHandleW\0".as_ptr()) as usize);
            assert!(iat_slot(exe, "kernel32.dll", "PasUneFonction").is_none());
            assert!(iat_slot(exe, "HavokScript_FinalRelease.dll", "luaL_loadbuffer").is_none());
        }
    }

    #[test]
    fn city_panel_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\Panels\CityPanel.lua")) else { return };
        let new = String::from_utf8(patch_city_panel(&src).unwrap()).unwrap();
        assert!(!new.contains("owningPlayerID"));
        assert_eq!(new.len(), src.len() - 1, "owning → owner, rien d'autre");
        assert!(patch_city_panel(new.as_bytes()).is_err(), "pas deux fois");
        let complet = patch_city_panel_complet(&src).unwrap();
        assert!(complet.starts_with(new.as_bytes()), "faute corrigée, puis le bloc");
        assert!(complet.ends_with(PANNEAU_VILLE_BLOCK.as_bytes()));
        assert!(patch_city_panel_complet(&complet).is_err(), "bloc pas deux fois");
    }

    fn check_flags(path: String) {
        let Some(src) = read(path) else { return };
        let bytes = patch_unit_flags(&src).unwrap();
        // Rien d'autre ne change : le bloc, plus deux noms de fonction plus longs.
        let longer = "Civ6RolloverProxy_OnUnitFlagLClick".len() - "OnUnitFlagClick".len();
        assert_eq!(bytes.len(), src.len() + FLAG_BLOCK.len() + 2 * longer);
        let new = String::from_utf8_lossy(&bytes);
        assert_eq!(new.matches("RegisterCallback( Mouse.eLClick, Civ6RolloverProxy_OnUnitFlagLClick )").count(), 2);
        assert_eq!(new.matches("RegisterCallback( Mouse.eRClick, OnUnitFlagClick )").count(), 2, "clic droit inchangé");
        // Le gestionnaire est défini avant OnUnitFlagClick, donc avant tout branchement.
        assert!(new.find("function Civ6RolloverProxy_OnUnitFlagLClick").unwrap() < new.find("\nfunction OnUnitFlagClick(").unwrap());
        assert!(patch_unit_flags(&bytes).is_err(), "pas deux fois");
    }

    #[test]
    fn action_panel_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\ActionPanel.lua")) else { return };
        let bytes = patch_action_panel(&src).unwrap();
        let ajout = " and (pInputStruct:IsShiftDown() or BGD_EntreeEstActionSuivante())".len();
        assert_eq!(bytes.len(), src.len() + ENTREE_BLOCK.len() + ajout);
        let new = String::from_utf8_lossy(&bytes);
        assert!(new.find("function BGD_EntreeEstActionSuivante").unwrap() < new.find("\nfunction OnInputHandler(").unwrap());
        assert!(new.contains("Keys.VK_RETURN and (pInputStruct:IsShiftDown() or BGD_EntreeEstActionSuivante()) then"));
        assert!(patch_action_panel(&bytes).is_err(), "pas deux fois");
        assert!(is_file(r"C:\x\Base\Assets\UI\ActionPanel.lua", "ActionPanel.lua"));
        assert!(!is_file(r"C:\x\DLC\Expansion2\UI\Replacements\ActionPanel_Expansion2.lua", "ActionPanel.lua"));
    }

    #[test]
    fn cites_etats_de_bsm() {
        let bloc = 2 + EMISSAIRES_BLOCK.len();
        if let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\PartialScreens\CityStates.lua")) {
            let bytes = patch_city_states(&src).unwrap();
            assert_eq!(bytes.len(), src.len() + bloc, "Échap déjà correct dans le jeu : le bloc seul");
            assert!(bytes.ends_with(EMISSAIRES_BLOCK.as_bytes()));
            assert!(patch_city_states(&bytes).is_err(), "pas deux fois");
        }
        let Some(src) = read(format!(r"{BSM}\UI\CityStates.lua")) else { return };
        let bytes = patch_city_states(&src).unwrap();
        assert_eq!(bytes.len(), src.len() + ", OnClose".len() + bloc);
        assert!(String::from_utf8_lossy(&bytes).contains("m_kScreenSlideAnim.OnInputHandler( input, OnClose );"));
        assert!(patch_city_states(&bytes).is_err(), "pas deux fois");
        assert!(!is_file(r"C:\x\CityStates_Expansion2.lua", "CityStates.lua"));
    }

    #[test]
    fn diplomatie_refermee_si_l_ouverture_echoue() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\DiplomacyActionView.lua")) else { return };
        let bytes = patch_diplomacy_action_view(&src).unwrap();
        assert!(bytes.starts_with(&src) && bytes.ends_with(DIPLOMATIE_BLOCK.as_bytes()));
        assert!(patch_diplomacy_action_view(&bytes).is_err(), "pas deux fois");
        assert!(!is_file(r"C:\x\DiplomacyActionView_Expansion2.lua", "DiplomacyActionView.lua"));
        assert!(!is_file(r"C:\x\diplomacyactionview_MPH.lua", "DiplomacyActionView.lua"));
    }

    #[test]
    fn delegations_des_coequipiers_acceptees() {
        let src = b"local ms_bIsViewInitialized = false;\r\nfunction OnDiplomacyStatement(fromPlayer, toPlayer, kVariants) end";
        let out = patch_delegations(src).unwrap();
        assert!(out.starts_with(src) && out.ends_with(DELEGATIONS_BLOCK.as_bytes()));
        assert!(patch_delegations(&out).is_err(), "pas deux fois");
        assert!(patch_delegations(b"function OnShow() end").is_err());
        // Après le correctif de l'écran diplomatique, sur le vrai fichier : les deux blocs se suivent.
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\DiplomacyActionView.lua")) else { return };
        let fixed = patch_diplomacy_action_view(&src).unwrap();
        let both = patch_delegations(&fixed).unwrap();
        assert!(both.starts_with(&fixed) && both.ends_with(DELEGATIONS_BLOCK.as_bytes()));
    }

    #[test]
    fn equipes_absentes_de_teams() {
        assert!(patch_equipes(b"local n = #Players;").is_none());
        let out = patch_equipes(b"\xEF\xBB\xBFlocal a = 1\nif #Teams[t] > 1 then end\nx = #Teams[Teams[1][1]]").unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(out.starts_with(b"\xEF\xBB\xBFBGD_EquipesSures = "));
        assert!(!text.contains("#Teams["));
        assert!(text.contains("if #BGD_EquipesSures[t] > 1 then") && text.contains("#BGD_EquipesSures[Teams[1][1]]"));
        assert_eq!(text.matches('\n').count(), 2, "numéros de ligne gardés");
        for path in [
            format!(r"{GAME}\Base\Assets\UI\Instances\LeaderIcon.lua"),
            format!(r"{GAME}\Base\Assets\UI\DiplomacyActionView.lua"),
            format!(r"{GAME}\DLC\Expansion2\UI\Additions\EraProgressPanel.lua"),
            format!(r"{BSM}\UI\Replacements\leadericon.lua"),
        ] {
            let Some(src) = read(path) else { continue };
            let out = patch_equipes(&src).unwrap();
            assert!(!out.windows(7).any(|w| w == b"#Teams["));
            assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), src.iter().filter(|&&b| b == b'\n').count());
        }
    }

    #[test]
    fn panneaux_de_mph_en_popup() {
        for file in ["MPHOptions.lua", "VotePanel.lua"] {
            let Some(src) = read(format!(r"{MPH}\ui\Additions\{file}")) else { continue };
            let out = patch_popup_mph(&src).unwrap();
            let text = String::from_utf8_lossy(&out);
            assert_eq!(text.matches("ContextPtr:SetHide(").count(), 2, "{file} : seulement dans la définition");
            assert!(text.matches("BGD_PopupMPH(").count() >= 3, "{file}");
            assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), src.iter().filter(|&&b| b == b'\n').count());
            assert!(patch_popup_mph(&out).is_err(), "pas deux fois");
            assert!(is_file(&format!(r"{MPH}\ui\Additions\{file}"), file));
        }
        assert!(patch_popup_mph(b"ContextPtr:SetHide(true)").is_err(), "VotePanel.lua d'un autre mod");
    }

    #[test]
    fn in_game_du_jeu_et_de_mph() {
        for path in [format!(r"{GAME}\DLC\Expansion2\UI\Replacements\InGame.lua"), format!(r"{MPH}\ui\ingame.lua")] {
            let Some(src) = read(path) else { continue };
            let bytes = patch_in_game(&src).unwrap();
            assert!(bytes.starts_with(&src) && bytes.ends_with(RACCOURCIS_BLOCK.as_bytes()));
            assert!(patch_in_game(&bytes).is_err(), "pas deux fois");
            // Ce que patch_ui compile : le bloc du départ, puis celui des raccourcis.
            let (depart, _) = crate::depart::patch(r"C:\x\InGame.lua", &src).unwrap();
            let both = patch_in_game(&depart).unwrap();
            assert!(both.starts_with(&depart) && both.ends_with(RACCOURCIS_BLOCK.as_bytes()));
        }
        assert!(is_file(r"C:\x\ui\ingame.lua", "InGame.lua"));
        assert!(!is_file(r"C:\x\InGameTopOptionsMenu.lua", "InGame.lua"));
    }

    #[test]
    fn action_panel_recoit_le_depart_et_la_touche_entree() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\ActionPanel.lua")) else { return };
        let (depart, _) = crate::depart::patch(r"C:\x\Base\Assets\UI\ActionPanel.lua", &src).unwrap();
        let seul = patch_action_panel(&src).unwrap();
        let both = patch_action_panel(&depart).unwrap();
        assert!(both.len() == seul.len() + (depart.len() - src.len()), "les deux blocs");
    }

    #[test]
    fn selected_unit_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\WorldView\SelectedUnit.lua")) else { return };
        let bytes = patch_selected_unit(&src).unwrap();
        assert!(bytes.starts_with(&src) && bytes.ends_with(MOUVEMENTS_BLOCK.as_bytes()));
        assert!(String::from_utf8_lossy(&bytes).contains("\r\nlocal BGD_MOUV_MESURE = false;\r\n"), "mesure coupée par défaut");
        assert!(patch_selected_unit(&bytes).is_err(), "pas deux fois");
        assert!(!is_file(r"C:\x\SelectedUnit_Expansion2.lua", "SelectedUnit.lua"));
    }

    #[test]
    fn minimap_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\MinimapPanel.lua")) else { return };
        let bytes = patch_minimap_panel(&src).unwrap();
        let new = String::from_utf8_lossy(&bytes);
        assert!(new.find("function BGD_FiltrerColon").unwrap() < new.find("\nfunction SetWaterHexes()").unwrap());
        assert!(new.contains("GetContinentPlotsWaterAvailability();\r\n\tdo local ok, a, b, c, d = pcall(BGD_FiltrerColon,"));
        let city = new.find("\nfunction OnCityAddedToMap(").unwrap();
        assert!(new[city..].contains("UILens.ClearLayerHexes(m_HexColoringWaterAvail); m_refreshLens = true;"));
        let flush = new.find("\nfunction OnFlushChanges(").unwrap();
        assert!(new[flush..].contains("if(m_WaterAvailabilityLensOn or UILens.IsLayerOn(m_HexColoringWaterAvail))then"));
        assert!(new.ends_with(COLON_FIN));
        assert!(patch_minimap_panel(&bytes).is_err(), "pas deux fois");
        assert!(!is_file(r"C:\x\MinimapPanel_Expansion2.lua", "MinimapPanel.lua"));
    }

    #[test]
    fn drapeaux_du_jeu() {
        check_flags(format!(r"{GAME}\Base\Assets\UI\UnitFlagManager.lua"));
    }

    #[test]
    fn top_panel_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Replacements\TopPanel.lua")) else { return };
        let new = patch_top_panel(&src).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(RENDEMENTS_BLOCK.as_bytes()));
        assert!(patch_top_panel(&new).is_err(), "pas deux fois");
        assert!(patch_top_panel(b"function RefreshYields() end").is_err());
        assert!(is_file(r"C:\x\DLC\Expansion2\UI\Replacements\TopPanel.lua", "TopPanel.lua"));
        assert!(!is_file("ui/topPanel_spectator.lua", "TopPanel.lua"));
    }

    #[test]
    fn congres_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Additions\WorldCongressPopup.lua")) else { return };
        let new = patch_congres(&src, true).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(VOTE_BLOCK.as_bytes()));
        let n = new.len() - VOTE_BLOCK.len() - 2;
        assert!(new[..n].ends_with(CONGRES_BLOCK.as_bytes()));
        assert!(patch_congres(&new, true).is_err(), "pas deux fois");
        let seul = patch_congres(&src, false).unwrap();
        assert_eq!(seul.len(), src.len() + 2 + VOTE_BLOCK.len(), "sans spectateurs, le bloc du vote seul");
        assert!(patch_congres(&seul, false).is_err(), "pas deux fois");
        assert!(patch_congres(b"function SetPhase() end", false).is_err());
        assert!(is_file(r"C:\x\DLC\Expansion2\UI\Additions\WorldCongressPopup.lua", "WorldCongressPopup.lua"));
        assert!(!is_file(r"C:\x\DLC\Expansion2\UI\Additions\WorldCongressPopup.lua", "WorldCongress.lua"));
    }

    #[test]
    fn cibles_du_congres_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\Scripts\WorldCongress.lua")) else { return };
        let new = patch_congres_cibles(&src).unwrap();
        let text = String::from_utf8_lossy(&new);
        assert!(text.starts_with(CIBLES_BLOCK));
        // Les cinq validateurs à cible joueur ; le reste vient du bloc lui-même.
        let corps = &text[CIBLES_BLOCK.len()..];
        assert_eq!(corps.matches("BGD_MajorsCibles()").count(), 5);
        assert_eq!(corps.matches("PlayerManager.GetAliveMajors()").count(), 0);
        // Le cache des luxes, recalculé si POL : un seul test dans le jeu.
        let luxes = "(cachedLuxuryResources == nil or BGD_LuxesARecalculer())";
        assert_eq!(corps.matches(luxes).count(), 1);
        assert_eq!(corps.matches("cachedLuxuryResources == nil)").count(), 0);
        assert_eq!(
            new.len() + 5 * "PlayerManager.GetAliveMajors()".len() + "(cachedLuxuryResources == nil)".len(),
            src.len() + CIBLES_BLOCK.len() + 2 + 5 * "BGD_MajorsCibles()".len() + luxes.len()
        );
        assert!(patch_congres_cibles(&new).is_err(), "pas deux fois");
        assert!(patch_congres_cibles(b"local x = 1").is_err());
    }

    #[test]
    fn avancement_du_jeu_et_de_bsm() {
        assert!(is_file(r"C:\x\Base\Assets\UI\WorldTracker.lua", "WorldTracker.lua"));
        assert!(is_file(r"C:\x\UI\Replacements\worldtracker.lua", "WorldTracker.lua"));
        assert!(!is_file(r"C:\x\WorldTracker_Expansion1.lua", "WorldTracker.lua"));
        let bsm = r"C:\Program Files (x86)\Steam\steamapps\workshop\content\289070\1916397407\UI\Replacements\worldtracker.lua";
        for path in [format!(r"{GAME}\Base\Assets\UI\WorldTracker.lua"), bsm.to_string()] {
            let Some(src) = read(path) else { continue };
            let new = patch_avancement(&src).unwrap();
            assert!(new.starts_with(&src) && new.ends_with(AVANCEMENT_BLOCK.as_bytes()));
            assert!(patch_avancement(&new).is_err(), "pas deux fois");
        }
        assert!(patch_avancement(b"local x = 1").is_err());
        for path in [
            format!(r"{GAME}\Base\Assets\UI\WorldTrackerResearch.xml"),
            format!(r"{GAME}\Base\Assets\UI\WorldTrackerCivic.xml"),
            format!(r"{GAME}\DLC\Expansion2\UI\Replacements\WorldTrackerResearch.xml"),
        ] {
            let Some(xml) = read(path) else { continue };
            let new = String::from_utf8(patch_avancement_xml(&xml).unwrap()).unwrap();
            // Le libellé, juste après le bouton du nom, dans la même instance.
            let titre = new.find(r#"ID="TitleButton""#).unwrap();
            let label = new.find(r#"<Label ID="BGD_Avancement""#).unwrap();
            assert!(titre < label && label < new.find("</Instance>").unwrap());
            assert_eq!(new.len(), xml.len() + 6 + AVANCEMENT_XML.len());
            assert!(patch_avancement_xml(new.as_bytes()).is_err(), "pas deux fois");
        }
    }

    #[test]
    fn attente_du_congres_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Additions\WorldCongressBetweenTurns.lua")) else { return };
        let new = patch_congres_attente(&src).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(ATTENTE_BLOCK.as_bytes()));
        assert!(patch_congres_attente(&new).is_err(), "pas deux fois");
        assert!(is_file(r"C:\x\WorldCongressBetweenTurns.lua", "WorldCongressBetweenTurns.lua"));
        let Some(xml) = read(format!(r"{GAME}\DLC\Expansion2\UI\Additions\WorldCongressBetweenTurns.xml")) else { return };
        let new = String::from_utf8(patch_congres_attente_xml(&xml).unwrap()).unwrap();
        // Le bouton, dans la grille de la description, juste après celle-ci.
        let bouton = new.find(r#"<GridButton ID="BGD_Revoter""#).unwrap();
        let description = new.find("LOC_WORLD_CONGRESS_BETWEEN_TURNS_DESCRIPTION").unwrap();
        assert!(description < bouton && bouton < new[description..].find("</Grid>").unwrap() + description);
        assert!(patch_congres_attente_xml(new.as_bytes()).is_err(), "pas deux fois");
    }

    #[test]
    fn intro_du_congres_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\DLC\Expansion2\UI\Additions\WorldCongressIntro.lua")) else { return };
        let new = patch_congres_intro(&src).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(INTRO_BLOCK.as_bytes()));
        assert!(patch_congres_intro(&new).is_err(), "pas deux fois");
        assert!(is_file(r"C:\x\DLC\Expansion2\UI\Additions\WorldCongressIntro.lua", "WorldCongressIntro.lua"));
    }

    #[test]
    fn pause_mise_en_file_une_fois() {
        for f in [
            "C:/Program Files (x86)/Steam/steamapps/common/Sid Meier's Civilization VI/Base/Assets/UI/Panels/PausePanel.lua",
            "C:/Program Files (x86)/Steam/steamapps/workshop/content/289070/3307282026/ui/Replacements/pausepanel.lua",
        ] {
            let Ok(src) = std::fs::read(f) else { continue };
            let new = patch_pause(&src).unwrap();
            assert!(new.starts_with(&src) && new.ends_with(PAUSE_BLOCK.as_bytes()));
            assert!(patch_pause(&new).is_err(), "pas deux fois");
        }
        assert!(patch_pause(b"function Autre() end").is_err());
    }

    #[test]
    fn mph_sans_immobilisation_des_absents_sous_pol() {
        let Some(src) = read(format!(r"{MPH}\data\MP_helper.lua")) else { return };
        let new = patch_mph_pm(&src).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(MPH_PM_BLOCK.as_bytes()));
        assert!(patch_mph_pm(&new).is_err(), "pas deux fois");
        assert!(patch_mph_pm(b"function OnDrop(playerID) end").is_err(), "pas le script de MPH");
        assert!(is_file(r"C:\x\3307282026\data\MP_helper.lua", "MP_helper.lua"));
    }

    #[test]
    fn production_panel_du_jeu() {
        let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\Panels\ProductionPanel.lua")) else { return };
        let new = patch_production_panel(&src).unwrap();
        assert!(new.starts_with(&src) && new.ends_with(PRODUCTION_BLOCK.as_bytes()));
        assert!(patch_production_panel(&new).is_err(), "pas deux fois");
        assert!(patch_production_panel(b"function View(data) end").is_err());
        assert!(is_file(r"C:\x\Base\Assets\UI\Panels\ProductionPanel.lua", "ProductionPanel.lua"));
        assert!(!is_file("ui/replacements/productionpanel_bbg.lua", "ProductionPanel.lua"));
    }

    #[test]
    fn imhotep() {
        let popup = b"function GetDisplayPlayerID()\r\nend\r\nfunction PopulateData( data:table, isPast:boolean )\r\nend";
        let new = patch_great_people(popup).unwrap();
        assert!(new.starts_with(popup) && new.ends_with(IMHOTEP_BLOCK.as_bytes()));
        assert!(patch_great_people(&new).is_err(), "pas deux fois");
        assert!(patch_great_people(b"function View(data) end").is_err());
        let pedia = b"include(\"GameEffectsText\")\r\nlocal text = GetModifierText(row.ModifierId, \"Summary\");";
        assert!(patch_pedia_great_person(pedia).unwrap().ends_with(IMHOTEP_BLOCK.as_bytes()));
        assert!(is_file(r"C:\x\Base\Assets\UI\Popups\GreatPeoplePopup.lua", "GreatPeoplePopup.lua"));
        assert!(!is_file(r"C:\x\DLC\Babylon\UI\Replacements\GreatPeoplePopup_Babylon_Heroes.lua", "GreatPeoplePopup.lua"));
        assert!(is_file(r"C:\x\Base\Assets\UI\Civilopedia\CivilopediaPage_GreatPerson.lua", "CivilopediaPage_GreatPerson.lua"));
        if let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\Popups\GreatPeoplePopup.lua")) {
            assert!(patch_great_people(&src).is_ok());
        }
        if let Some(src) = read(format!(r"{GAME}\Base\Assets\UI\Civilopedia\CivilopediaPage_GreatPerson.lua")) {
            assert!(patch_pedia_great_person(&src).is_ok());
        }
    }

    #[test]
    fn drapeaux_de_bsm() {
        check_flags(format!(r"{BSM}\UI\Replacements\unitflagmanager.lua"));
    }

    #[test]
    fn noms_decores() {
        let mangled = b"?luaL_loadbuffer@@YAHPEAUlua_State@@PEBD_K1@Z";
        assert!(is_import(mangled, "luaL_loadbuffer"));
        assert!(is_import(b"luaL_loadbuffer", "luaL_loadbuffer"));
        assert!(!is_import(b"?luaL_loadbufferx@@YAHPEAUlua_State@@PEBD_K1@Z", "luaL_loadbuffer"));
        assert!(!is_import(b"?luaL_loadstring@@YAHPEAUlua_State@@PEBD@Z", "luaL_loadbuffer"));
    }

    /// L'entrée luaL_loadbuffer des vrais exe, projetés comme images sans être exécutés : celle que
    /// Ghidra montre en DX12 (`140fa54e8` au build 15296837, `140fa62e0` au build 26407122).
    #[test]
    fn import_havokscript_des_exe() {
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> win::HMODULE;
            fn FreeLibrary(module: win::HMODULE) -> i32;
        }
        const LOAD_LIBRARY_AS_IMAGE_RESOURCE: u32 = 0x20;
        for exe in ["CivilizationVI_DX12.exe", "CivilizationVI.exe"] {
            let path = format!(r"{GAME}\Base\Binaries\Win64Steam\{exe}");
            if !std::path::Path::new(&path).exists() {
                eprintln!("absent, test sauté : {path}");
                continue;
            }
            unsafe {
                let h = LoadLibraryExW(win::wide(&path).as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_AS_IMAGE_RESOURCE);
                assert!(!h.is_null(), "{exe}");
                // Les bits bas du handle signalent une image projetée en ressource.
                let base = h as usize & !3;
                let slot = iat_slot(base, "HavokScript_FinalRelease.dll", "luaL_loadbuffer").unwrap_or_else(|| panic!("{exe}"));
                if exe == "CivilizationVI_DX12.exe" {
                    assert!([0xfa54e8, 0xfa62e0].contains(&(slot - base)), "{:#x}", slot - base);
                }
                FreeLibrary(h);
            }
        }
    }

    #[test]
    fn signature_xml() {
        // Address in each known build: 15296837, 26407122 (exe of 2026-11-02), 26595377 (1.0.12.74),
        // and Epic's 1.0.12.54 (951533), kept in `binaires_jeu`.
        let dirs = [format!(r"{GAME}\Base\Binaries\Win64Steam"), concat!(env!("CARGO_MANIFEST_DIR"), r"\..\binaires_jeu\1.0.12.54").to_string()];
        let exes = [("CivilizationVI_DX12.exe", [0xa2d280usize, 0xa2d700, 0xa2df50, 0x9e8820]), ("CivilizationVI.exe", [0xa1f3f0, 0xa1fc80, 0xa1f770, 0x9d9ba0])];
        for (dir, (exe, expected)) in dirs.iter().flat_map(|d| exes.map(|e| (d, e))) {
            let Some(bytes) = read(format!(r"{dir}\{exe}")) else { continue };
            // Adresse virtuelle relative de chaque occurrence, par les en-têtes de sections.
            let base = bytes.as_ptr() as usize;
            let (nt, hits) = unsafe { (base + rd::<u32>(base + 0x3c) as usize, find_sig(&bytes, false)) };
            assert_eq!(hits.len(), 1, "{exe}");
            let rva = unsafe {
                let count = rd::<u16>(nt + 6) as usize;
                let first = nt + 24 + rd::<u16>(nt + 20) as usize;
                (0..count)
                    .map(|i| first + 40 * i)
                    .find_map(|s| {
                        let (va, raw, rawsize) = (rd::<u32>(s + 12) as usize, rd::<u32>(s + 20) as usize, rd::<u32>(s + 16) as usize);
                        (raw..raw + rawsize).contains(&hits[0]).then(|| hits[0] - raw + va)
                    })
                    .unwrap()
            };
            assert!(expected.contains(&rva), "{exe} : {rva:#x}");
        }
    }
}
