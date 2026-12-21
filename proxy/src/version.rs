//! Version de BetterGameDLLs, annoncée aux autres joueurs dans le salon multijoueur par le proxy de
//! démarrage (`startup_proxy/src/salon.rs`). Les correctifs POL (« proxy-only lobbies »), ceux qui
//! changent la simulation, ne s'activeront que si tous les humains de la partie annoncent exactement
//! la même : l'augmenter à chaque version qui change la simulation ou l'échange du salon.

pub const VERSION: &str = "0.17.1-fork";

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

/// Les bits de ce portage. Windows a tous ces correctifs. Le Mac a ceux de ses portages (`*_mac.rs` du
/// proxy, `macos_*.rs` du proxy de démarrage),
/// pas encore essayés avec un PC : il ne les pose et ne les annonce qu'avec `macos_essai=on` dans le
/// fichier de réglages (startup_proxy/src/macos_pol.rs, analyses/macos/TESTS.md), aucun sinon, sauf
/// ceux de `MAC_SANS_ESSAI`.
#[cfg(not(target_os = "macos"))]
pub const POL_BITS: u32 =
    POL_BIT_PLACES_LIBRES | POL_BIT_NUMEROS_SERIE | POL_BIT_ECOUTEURS_LUA | POL_BIT_ATTENTE_ECOUTEURS | POL_BIT_ANALYSE_VILLES;
#[cfg(target_os = "macos")]
pub const POL_BITS: u32 = MAC_PLACES_LIBRES | MAC_NUMEROS_SERIE | MAC_ECOUTEURS_LUA | MAC_ATTENTE_ECOUTEURS | MAC_ANALYSE_VILLES;

/// L'interrupteur des portages Mac : les bits des correctifs confirmés avec un PC, que le Mac pose et
/// annonce sans `macos_essai=on`. Aucun pour l'instant. Un correctif vérifié (analyses/macos/TESTS.md,
/// section 4 bis) y met son bit (`POL_BIT_…`) ; `POL_BITS` y met tous les portages, et
/// `macos_essai` ne sert plus.
#[cfg(target_os = "macos")]
pub const MAC_SANS_ESSAI: u32 = 0;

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

// Un portage Mac met le bit de son correctif sur sa ligne, pour l'architecture qu'il couvre (une
// ligne chacun : les branches des portages se fusionnent sans conflit).
#[cfg(target_os = "macos")]
const MAC_PLACES_LIBRES: u32 = if cfg!(target_arch = "aarch64") { POL_BIT_PLACES_LIBRES } else { 0 };
#[cfg(target_os = "macos")]
const MAC_NUMEROS_SERIE: u32 = if cfg!(target_arch = "aarch64") { POL_BIT_NUMEROS_SERIE } else { 0 };
#[cfg(target_os = "macos")]
const MAC_ECOUTEURS_LUA: u32 = if cfg!(target_arch = "aarch64") { POL_BIT_ECOUTEURS_LUA } else { 0 };
#[cfg(target_os = "macos")]
const MAC_ATTENTE_ECOUTEURS: u32 = if cfg!(target_arch = "aarch64") { POL_BIT_ATTENTE_ECOUTEURS } else { 0 };
#[cfg(target_os = "macos")]
const MAC_ANALYSE_VILLES: u32 = if cfg!(target_arch = "aarch64") { POL_BIT_ANALYSE_VILLES } else { 0 };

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
