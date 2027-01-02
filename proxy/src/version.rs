//! Version de BetterGameDLLs, annoncée aux autres joueurs dans le salon multijoueur par le proxy de
//! démarrage (`startup_proxy/src/salon.rs`). Les correctifs POL (« proxy-only lobbies »), ceux qui
//! changent la simulation, ne s'activeront que si tous les humains de la partie annoncent exactement
//! la même : l'augmenter à chaque version qui change la simulation ou l'échange du salon.

pub const VERSION: &str = "0.18.2-fork";

/// Niveau de la protection des départs : un joueur qui part garde un emplacement humain, et depuis
/// le niveau 2 un joueur exclu aussi (proxy/src/drop_slot.rs), l'hôte finit ses tours (startup_proxy/src/absent_turn.rs) et chaque
/// machine exécute cette fin de tour de la même façon (proxy/src/absent_reactivation.rs), et
/// Multiplayer Helper n'immobilise plus ses unités (proxy/src/ui_mph_pm.lua). Annoncé dans le salon
/// à côté de la version (startup_proxy/src/salon.lua) : cette protection s'applique aussi entre
/// versions différentes, si tous les humains annoncent le même niveau. L'augmenter à chaque
/// changement de ce que font ces modules, comme `VERSION` pour les correctifs POL.
pub const NIVEAU_DEPARTS: u32 = 2;

/// Correctifs POL que tous les portages n'ont pas : un bit chacun. Chaque machine annonce dans le
/// salon les bits de son portage (`POL_BITS`), l'hôte ne garde que ceux que tous les humains
/// annoncent (startup_proxy/src/salon.lua), et un tel correctif ne s'applique qu'avec les correctifs
/// POL et son bit (`pol::bit` dans le proxy de GameCore, `salon::pol_bit` dans le proxy de
/// démarrage). Les correctifs POL exigent la même `VERSION` partout : les bits ne se comparent
/// qu'entre portages de la même version, qui les lisent tous dans ce fichier. Un nouveau correctif de
/// ce genre prend le bit suivant ; un portage qui en reçoit un l'ajoute à son `POL_BITS`.
pub const POL_BIT_PLACES_LIBRES: u32 = 1 << 0; // proxy/src/places_libres.rs
pub const POL_BIT_NUMEROS_SERIE: u32 = 1 << 1; // proxy/src/numeros_serie.rs
pub const POL_BIT_ECOUTEURS_LUA: u32 = 1 << 2; // startup_proxy/src/ecouteurs_lua.rs
/// startup_proxy/src/attente_ecouteurs.rs, et proxy/src/messages_retenus.rs qui suit son choix.
pub const POL_BIT_ATTENTE_ECOUTEURS: u32 = 1 << 3;
pub const POL_BIT_ANALYSE_VILLES: u32 = 1 << 4; // proxy/src/analyse_villes.rs
pub const POL_BIT_CLEARING_BAN: u32 = 1 << 5; // proxy/src/clearing_ban.rs, clearing_ban_mac.rs
/// proxy/src/remembered_map.rs and raid_trigger.rs (macOS: `*_mac.rs`): a loaded game holds what the running one holds.
pub const POL_BIT_LOADED_GAME: u32 = 1 << 6;
/// startup_proxy/src/macos_lua_numbers.rs: the Mac answers as Windows, which needs nothing for it.
pub const POL_BIT_LUA_NUMBERS: u32 = 1 << 7;
/// proxy/src/razed_city.rs, razed_city_mac.rs: a loaded game still knows that a city was razed.
pub const POL_BIT_RAZED_CITY: u32 = 1 << 8;
/// proxy/src/gouverneur_parti.rs, gouverneur_parti_mac.rs : un gouverneur qui change de ville garde les effets
/// qui portent sur tous les gouverneurs.
pub const POL_BIT_GOUVERNEUR_PARTI: u32 = 1 << 15;
/// proxy/src/free_city_pressure.rs: Windows does as the Mac, which needs nothing for it.
pub const POL_BIT_FREE_CITY_PRESSURE: u32 = 1 << 9;
/// proxy/src/shared_sight.rs, shared_sight_mac.rs: a war takes back all the sight that was shared.
pub const POL_BIT_SHARED_SIGHT: u32 = 1 << 10;
/// proxy/src/arithmetic_mac.rs: Apple silicon calculates as a PC, which needs nothing for it.
pub const POL_BIT_ARITHMETIC: u32 = 1 << 11;
/// proxy/src/on_improvement.rs, on_improvement_mac.rs: a unit on a city-state's improvement gets its effect at once.
pub const POL_BIT_ON_IMPROVEMENT: u32 = 1 << 12;
/// proxy/src/leftover_plans.rs, leftover_plans_mac.rs: an AI's plans in a human's seat go on alike after a load.
pub const POL_BIT_LEFTOVER_PLANS: u32 = 1 << 13;
/// proxy/src/free_cities_raid.rs, free_cities_raid_mac.rs: the free cities' raid starts alike after a load.
pub const POL_BIT_FREE_CITIES_RAID: u32 = 1 << 14;

/// Les bits de ce portage. Windows a tous ces correctifs. Le Mac a ceux de ses portages (`*_mac.rs` du
/// proxy, `macos_*.rs` du proxy de démarrage) ; il pose et annonce ceux de `MAC_SANS_ESSAI`
/// (startup_proxy/src/macos_pol.rs).
#[cfg(not(target_os = "macos"))]
pub const POL_BITS: u32 =
    POL_BIT_PLACES_LIBRES | POL_BIT_NUMEROS_SERIE | POL_BIT_ECOUTEURS_LUA | POL_BIT_ATTENTE_ECOUTEURS | POL_BIT_ANALYSE_VILLES
    | POL_BIT_CLEARING_BAN
    | POL_BIT_LOADED_GAME
    | POL_BIT_LUA_NUMBERS
    | POL_BIT_RAZED_CITY
    | POL_BIT_GOUVERNEUR_PARTI
    | POL_BIT_FREE_CITY_PRESSURE
    | POL_BIT_SHARED_SIGHT
    | POL_BIT_ARITHMETIC
    | POL_BIT_ON_IMPROVEMENT
    | POL_BIT_LEFTOVER_PLANS
    | POL_BIT_FREE_CITIES_RAID;

/// The bits a PC installs and announces with this version of the game. The functions of the newer
/// fixes, except the governor one, were only looked for in 1.0.12.74: another version keeps the older
/// fixes and does without these. `BGE_GAMECORE_TEST=<its GameCore> cargo test installed_gamecore` in
/// `proxy` says whether it has them.
#[cfg(not(target_os = "macos"))]
pub fn pol_bits_for(game: Option<&str>) -> u32 {
    if game == Some("1.0.12.74") { POL_BITS } else { POL_BITS & !(POL_BIT_CLEARING_BAN | POL_BIT_LOADED_GAME | POL_BIT_RAZED_CITY | POL_BIT_FREE_CITY_PRESSURE | POL_BIT_SHARED_SIGHT | POL_BIT_ON_IMPROVEMENT | POL_BIT_LEFTOVER_PLANS | POL_BIT_FREE_CITIES_RAID) }
}

#[cfg(target_os = "macos")]
pub const POL_BITS: u32 = MAC_PLACES_LIBRES | MAC_NUMEROS_SERIE | MAC_ECOUTEURS_LUA | MAC_ATTENTE_ECOUTEURS | MAC_ANALYSE_VILLES
    | POL_BIT_CLEARING_BAN
    | POL_BIT_LOADED_GAME
    | POL_BIT_LUA_NUMBERS
    | POL_BIT_RAZED_CITY
    | POL_BIT_GOUVERNEUR_PARTI
    | POL_BIT_FREE_CITY_PRESSURE
    | POL_BIT_SHARED_SIGHT
    | POL_BIT_ARITHMETIC
    | POL_BIT_ON_IMPROVEMENT
    | POL_BIT_LEFTOVER_PLANS
    | POL_BIT_FREE_CITIES_RAID;

/// L'interrupteur des portages Mac : les bits des correctifs que le Mac pose et annonce sans réglage.
/// En arm64, tous depuis le 2026-12-29, après des parties entre Mac, pas encore avec un PC
/// (analyses/macos/TESTS.md, section 4 bis). En x86_64 (Mac Intel, Rosetta), aucun : ces portages n'ont
/// jamais tourné dans le jeu, seul `macos_essai=on` les pose. Pour en couper un, retirer son bit
/// (`POL_BITS & !POL_BIT_…`) : seul `macos_essai=on` le pose alors, et l'hôte le coupe pour tous dans
/// une partie avec un Mac qui ne l'a pas.
#[cfg(target_os = "macos")]
pub const MAC_SANS_ESSAI: u32 = if cfg!(target_arch = "aarch64") { POL_BITS } else { 0 };

/// Les bits des portages que ce Mac pose et annonce : tous avec `macos_essai=on`, sinon ceux de
/// `MAC_SANS_ESSAI`. Calculé une fois, au lancement du jeu, par le chargeur (`poses`,
/// startup_proxy/src/macos_pol.rs), qui le passe au proxy de GameCore (`BgdPolBitsPoses`).
#[cfg(target_os = "macos")]
pub const fn bits_mac_poses(essai: bool) -> u32 {
    if essai {
        POL_BITS
    } else {
        POL_BITS & MAC_SANS_ESSAI
    }
}

// Un portage Mac met le bit de son correctif sur sa ligne (une ligne chacun : les branches des
// portages se fusionnent sans conflit). Les cinq couvrent arm64 et x86_64.
#[cfg(target_os = "macos")]
const MAC_PLACES_LIBRES: u32 = POL_BIT_PLACES_LIBRES;
#[cfg(target_os = "macos")]
const MAC_NUMEROS_SERIE: u32 = POL_BIT_NUMEROS_SERIE;
#[cfg(target_os = "macos")]
const MAC_ECOUTEURS_LUA: u32 = POL_BIT_ECOUTEURS_LUA;
#[cfg(target_os = "macos")]
const MAC_ATTENTE_ECOUTEURS: u32 = POL_BIT_ATTENTE_ECOUTEURS;
#[cfg(target_os = "macos")]
const MAC_ANALYSE_VILLES: u32 = POL_BIT_ANALYSE_VILLES;

/// `clearing_ban=off` (last occurrence) takes this fix alone out, read once like `macos_essai`.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub fn without_ban_fix(cfg: &str) -> u32 {
    let off = cfg.lines().filter_map(|l| l.trim().strip_prefix("clearing_ban=")).last().map(str::trim) == Some("off");
    if off { !POL_BIT_CLEARING_BAN } else { !0 }
}

/// Préfixe de la marque `BgdVersion=<VERSION>` gravée dans le proxy de GameCore (export `BgdVersion`,
/// proxy/src/lib_windows.rs). Les deux DLL compilent ce fichier : le proxy de démarrage compare leur
/// `VERSION` avant de s'annoncer dans le salon, par l'export si ce proxy est chargé, sinon en
/// cherchant la marque dans le fichier.
pub const MARQUE: &str = "BgdVersion=";

/// Numéro de la release GitHub qui a produit ces DLL : `BGD_RELEASE`, posé par le workflow de release
/// (.github/workflows/release.yml). Aucun pour une compilation locale, qui ne cherche donc pas de
/// mise à jour (`startup_proxy/src/maj.rs`).
pub const RELEASE: Option<&str> = match option_env!("BGD_RELEASE") {
    Some(v) if !v.is_empty() => Some(v),
    _ => None,
};
