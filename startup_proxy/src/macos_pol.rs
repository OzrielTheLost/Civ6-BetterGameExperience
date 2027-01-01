//! État des correctifs POL et de la protection des départs sous macOS, le pendant des parties POL et
//! départs de salon.rs : le proxy de GameCore (proxy/src/pol_mac.rs) lit les exports `BgdPolActifs`
//! (avant chaque correctif POL) et `BgdDepartsActifs` (avant `drop_slot` et `absent_reactivation`)
//! de ce chargeur. `priorites` y lit aussi `BgdPrioritesTour`, l'option de partie `BGD_PRIORITES_TOUR`,
//! et `duree_guerre` l'export `BgdDureeGuerre`, l'option `BGD_DUREE_GUERRE` (un entier) : mises à 0 à
//! l'ouverture du salon et posées par `chargement.lua` à chaque écran de chargement. La durée de guerre est
//! aussi remise à 0 quand LoadScreen.lua est compilé (`chargement_lua`).
//!
//! Comme sous Windows : le salon (macos_salon.rs) les met à 0 à chaque ouverture puis au verdict de
//! l'hôte ; une partie locale (solo, hotseat) active les correctifs POL au chargement, par
//! `chargement.lua` ajouté à la fin de `LoadScreen.lua`, qui rattrape aussi un verdict arrivé après
//! le compte à rebours. La protection des départs a son propre niveau (`NIVEAU_DEPARTS`), annoncé
//! par le Mac comme par le PC : entre un PC et un Mac de même niveau, elle est active partout, bien
//! que les versions diffèrent (`-macos-partiel`, `macos_pol=off`) et que les correctifs POL soient
//! coupés.
//!
//! **Correctifs à bit** (`POL_BIT_*`, version.rs). De ceux qu'il a portés (`POL_BITS`), le Mac pose
//! ceux de `MAC_SANS_ESSAI` (version.rs : `bits_mac_poses`), tous en arm64 depuis le 2026-12-29, aucun en
//! x86_64 ; `macos_essai=on` dans le fichier de réglages pose aussi ceux qui n'y sont pas. Sans aucun bit
//! posé (en x86_64 sans ce réglage), le Mac ne pose pas les natives des bits, n'en annonce donc aucun, et l'hôte coupe ces
//! correctifs pour tous (`salon.lua`), comme avant leur portage ; le proxy de GameCore ne les pose pas
//! non plus. Avec, le Mac annonce ceux qu'il pose et que le proxy de GameCore n'a pas refusés
//! (`bits_mac`), et l'export `BgdPolBits` (lu par `pol::bit` du proxy de
//! GameCore) suit le verdict de l'hôte, aux mêmes moments que `BgdPolActifs`.
//! Les correctifs à bit de l'exe (`ecouteurs_lua`, `attente_ecouteurs`) sont posés par ce chargeur
//! (`poser_essais`, macos.rs) : ceux qu'il n'a pas pu poser sont refusés de même (`refuser`).

use super::journal::log;
use super::options::{argument_n, lire, publier, rendre, LuaCFn};
use super::version::{bits_mac_poses, without_ban_fix, NIVEAU_DEPARTS, POL_BITS};
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::OnceLock;

pub(crate) use super::salon_texte::SCRIPT_CHARGEMENT;
use super::salon_texte::CHARGEMENT_BLOCK;

static POL: AtomicBool = AtomicBool::new(false);
/// Protection des départs active pour la partie en cours (salon.lua, `BGD_DepartsActifs`).
/// Désactivée tant que l'interface n'a rien dit.
static DEPARTS: AtomicBool = AtomicBool::new(false);

/// Bits des correctifs POL du verdict de l'hôte pour la partie en cours, limités à ceux que ce Mac
/// pose (`bits_mac`). Aucun tant que l'interface n'a rien dit.
static BITS: AtomicU32 = AtomicU32::new(0);

/// Lu par le proxy de GameCore avant chaque correctif POL : 1 s'ils sont actifs pour la partie en
/// cours.
#[no_mangle]
pub extern "C" fn BgdPolActifs() -> u32 {
    POL.load(Ordering::Relaxed) as u32
}

/// Lu par le proxy de GameCore avant chaque correctif à bit (`pol::bit`) : les bits actifs pour la
/// partie en cours, aucun sans les correctifs POL.
#[no_mangle]
pub extern "C" fn BgdPolBits() -> u32 {
    if POL.load(Ordering::Relaxed) { BITS.load(Ordering::Relaxed) } else { 0 }
}

/// `macos_essai` : off par défaut ; seul `macos_essai=on` (dernière occurrence) fait poser (par les
/// deux dylibs) et annoncer tous les correctifs à bit portés sur le Mac, et pas seulement ceux de
/// `MAC_SANS_ESSAI`.
pub(crate) fn essai(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("macos_essai=")).last().map(str::trim) == Some("on")
}

extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Bits des correctifs de l'exe que ce chargeur n'a pas pu poser (`refuser`).
static REFUSES_CHARGEUR: AtomicU32 = AtomicU32::new(0);

/// Un correctif à bit de l'exe n'a pas pu être posé : ce Mac n'annonce pas son bit.
pub(crate) fn refuser(bit: u32) {
    REFUSES_CHARGEUR.fetch_or(bit, Ordering::Relaxed);
}

/// Bits que le proxy de GameCore, s'il est chargé, n'a pas pu poser (export `BgdPolBitsRefuses`,
/// proxy/src/macos.rs). Pas encore chargé : aucun (il les posera au lancement).
fn refuses() -> u32 {
    let h = super::salon::PROXY.load(Ordering::Relaxed) as *mut c_void;
    if h.is_null() {
        return 0;
    }
    unsafe {
        let p = dlsym(h, c"BgdPolBitsRefuses".as_ptr());
        if p.is_null() { 0 } else { std::mem::transmute::<*mut c_void, extern "C" fn() -> u32>(p)() }
    }
}

/// Les bits des portages que ce Mac pose : tous avec `macos_essai=on`, sinon ceux de `MAC_SANS_ESSAI`.
/// Le réglage est lu une fois, au lancement du jeu (`installer`, macos.rs) : le chargeur, le proxy de
/// GameCore (`BgdPolBitsPoses`) et l'annonce s'en tiennent aux mêmes bits jusqu'à la fin de la
/// session, même si le réglage change entre-temps.
pub(crate) fn poses() -> u32 {
    static POSES: OnceLock<u32> = OnceLock::new();
    *POSES.get_or_init(|| lire().map_or(bits_mac_poses(false), |cfg| bits_mac_poses(essai(&cfg)) & without_ban_fix(&cfg)))
}

/// The same as `BgdPolBits`, for code in assembly.
static ACTIVE: AtomicU32 = AtomicU32::new(0);

/// Read once by the GameCore proxy: where `ACTIVE` is (arithmetic_mac.rs).
#[no_mangle]
pub extern "C" fn BgdPolBitsAddress() -> *const AtomicU32 {
    &ACTIVE
}

/// After each change of the active fixes.
fn update() {
    ACTIVE.store(BgdPolBits(), Ordering::Relaxed);
    super::lua_numbers::update();
}

/// Lu par le proxy de GameCore avant de poser ses correctifs à bit (`poser_essais`,
/// proxy/src/macos.rs) : ceux que ce Mac pose et annonce (`poses`).
#[no_mangle]
pub extern "C" fn BgdPolBitsPoses() -> u32 {
    poses()
}

/// Les bits que ce Mac annonce et applique : ceux qu'il pose, moins ceux que le proxy de GameCore ou
/// ce chargeur ont refusés.
pub(crate) fn bits_mac() -> u32 {
    poses() & !refuses() & !REFUSES_CHARGEUR.load(Ordering::Relaxed)
}

/// Bits passés par l'interface ("31", "31.0" : un nombre Lua), limités à ceux de `masque`.
fn bits_du_texte(texte: &str, masque: u32) -> u32 {
    texte.trim().parse::<f64>().ok().filter(|b| b.is_finite() && *b >= 0.0 && *b <= f64::from(u32::MAX)).map_or(0, |b| b as u32) & masque
}

/// Lu par le proxy de GameCore avant `drop_slot` et `absent_reactivation` : 1 si la protection des
/// départs est active pour la partie en cours (`pol::departs` y ajoute les correctifs POL).
#[no_mangle]
pub extern "C" fn BgdDepartsActifs() -> u32 {
    DEPARTS.load(Ordering::Relaxed) as u32
}

/// Option de partie « Fair Wonders & Great People (BGE) » (`BGD_PRIORITES_TOUR`) cochée pour la partie
/// chargée. Décochée tant que l'interface n'a rien dit.
static PRIORITES: AtomicBool = AtomicBool::new(false);

/// Lu par le proxy de GameCore (proxy/src/priorites_mac.rs) : 1 si l'option est cochée.
#[no_mangle]
pub extern "C" fn BgdPrioritesTour() -> u32 {
    PRIORITES.load(Ordering::Relaxed) as u32
}

/// Option de partie « Minimum War Duration (BGE) » (`BGD_DUREE_GUERRE`) pour la partie chargée : une
/// valeur du menu, ou 0 pour ne rien changer.
static GUERRE: AtomicI32 = AtomicI32::new(0);

/// Lu par le proxy de GameCore (proxy/src/duree_guerre_mac.rs).
#[no_mangle]
pub extern "C" fn BgdDureeGuerre() -> i32 {
    GUERRE.load(Ordering::Relaxed)
}

/// Un booléen Lua passé en nombre : `1`, que HavokScript peut rendre `1.0` en chaîne.
fn vaut_un(v: &str) -> bool {
    v.trim().parse::<f64>().is_ok_and(|x| x == 1.0)
}

/// `Civ6Proxy_FixerPol(actif, raison)`, actif 1 ou 0. Journalisé quand il change (le salon
/// l'appelle à chaque publication).
pub(crate) unsafe extern "C-unwind" fn fixer_pol(l: *mut c_void) -> c_int {
    let actif = vaut_un(&argument_n(l, 1));
    if POL.swap(actif, Ordering::Relaxed) != actif {
        let raison = argument_n(l, 2);
        log(&format!("pol : correctifs POL {} ({raison})", if actif { "actifs" } else { "désactivés" }));
    }
    // Gros morceaux réseau : jamais sans les correctifs POL (macos_debit.rs).
    if !actif {
        super::debit::pol_off();
    }
    update();
    0
}

/// `Civ6Proxy_FixerDeparts(actif, raison)`, actif 1 ou 0 : l'état de la protection des départs lu
/// par le proxy de GameCore. Journalisé quand il change.
pub(crate) unsafe extern "C-unwind" fn fixer_departs(l: *mut c_void) -> c_int {
    let actif = vaut_un(&argument_n(l, 1));
    if DEPARTS.swap(actif, Ordering::Relaxed) != actif {
        let raison = argument_n(l, 2);
        log(&format!("départs : protection des départs (niveau {NIVEAU_DEPARTS}) {} ({raison})", if actif { "active" } else { "coupée" }));
    }
    0
}

/// `Civ6Proxy_FixerPolBits(bits, raison)` : les bits du verdict de l'hôte, limités à ceux que ce Mac
/// pose (`bits_mac`). Journalisé quand ils changent.
pub(crate) unsafe extern "C-unwind" fn fixer_pol_bits(l: *mut c_void) -> c_int {
    let bits = bits_du_texte(&argument_n(l, 1), bits_mac());
    if BITS.swap(bits, Ordering::Relaxed) != bits {
        let raison = argument_n(l, 2);
        log(&format!("pol : bits des correctifs POL {bits} sur {POL_BITS} ({raison})"));
    }
    update();
    0
}

/// `Civ6Proxy_PrioritesTour(actif)`, actif 1 ou 0 : l'option de partie `BGD_PRIORITES_TOUR`. Journalisé
/// quand elle change.
pub(crate) unsafe extern "C-unwind" fn priorites_tour(l: *mut c_void) -> c_int {
    let actif = vaut_un(&argument_n(l, 1));
    if PRIORITES.swap(actif, Ordering::Relaxed) != actif {
        log(&format!("option : merveilles et personnages au plus méritant {}", if actif { "cochée" } else { "décochée" }));
    }
    0
}

/// `Civ6Proxy_MacPolBits()` → les bits que ce Mac annonce (`bits_mac`), en texte.
pub(crate) unsafe extern "C-unwind" fn pol_bits(l: *mut c_void) -> c_int {
    rendre(l, &bits_mac().to_string())
}

/// `Civ6Proxy_MacPolBitsActifs()` → les bits actifs sur cette machine (`BgdPolBits`), en texte.
pub(crate) unsafe extern "C-unwind" fn pol_bits_actifs(l: *mut c_void) -> c_int {
    rendre(l, &BgdPolBits().to_string())
}

/// Natives des bits du salon et du chargement, posées seulement si ce Mac pose des bits (`publier_bits`).
pub(crate) const NATIVES_BITS: [(LuaCFn, &str); 2] =
    [(pol_bits, "Civ6Proxy_MacPolBits\0"), (fixer_pol_bits, "Civ6Proxy_FixerPolBits\0")];
/// Native des bits de la partie, posée de même.
pub(crate) const NATIVES_BITS_PARTIE: [(LuaCFn, &str); 1] = [(pol_bits_actifs, "Civ6Proxy_MacPolBitsActifs\0")];

/// Pose `natives` si ce Mac pose des bits (`poses`). Sans elles, les blocs n'annoncent ni
/// n'appliquent aucun bit.
pub(crate) unsafe fn publier_bits(l: *mut c_void, natives: &[(LuaCFn, &str)]) {
    if poses() != 0 && !publier(l, natives) {
        log("pol : natives des bits non posées, correctifs à bit coupés");
    }
}

/// Cale des natives des bits : les fonctions à nombre qu'attendent les blocs. Sans les natives
/// (aucun bit posé), elle ne rend rien.
pub(crate) const CALE_BITS: &str = r#"
-- macOS : natives à une seule chaîne (startup_proxy/src/macos_pol.rs), posées si le Mac pose des bits.
if Civ6Proxy_MacPolBits ~= nil then
	Civ6Proxy_PolBits = function() return tonumber(Civ6Proxy_MacPolBits()) or 0; end
end
if Civ6Proxy_MacPolBitsActifs ~= nil then
	Civ6Proxy_PolBitsActifs = function() return tonumber(Civ6Proxy_MacPolBitsActifs()) or 0; end
end
"#;

/// `Civ6Proxy_DureeGuerre(valeur)`, un entier en texte : l'option de partie `BGD_DUREE_GUERRE`. Une valeur
/// hors du menu compte pour 0. Journalisé quand elle change.
pub(crate) unsafe extern "C-unwind" fn duree_guerre(l: *mut c_void) -> c_int {
    let texte = argument_n(l, 1);
    let valeur = super::duree_guerre_regle::lire(&texte);
    if GUERRE.swap(valeur, Ordering::Relaxed) != valeur {
        log(&format!("option : durée minimale de guerre {valeur} (0 : celle du jeu ou du mod)"));
    }
    if valeur == 0 && !matches!(texte.trim(), "0" | "0.0") {
        log(&format!("option : durée minimale de guerre {texte:?} refusée, celle du jeu ou du mod"));
    }
    0
}

/// `Civ6Proxy_MacNiveauDeparts()` → `NIVEAU_DEPARTS`, en texte.
pub(crate) unsafe extern "C-unwind" fn niveau_departs(l: *mut c_void) -> c_int {
    rendre(l, &NIVEAU_DEPARTS.to_string())
}

/// `Civ6Proxy_MacDepartsActifs()` → `1` si la protection des départs est active sur cette machine,
/// sinon `0`.
pub(crate) unsafe extern "C-unwind" fn departs_actifs(l: *mut c_void) -> c_int {
    rendre(l, if BgdDepartsActifs() != 0 { "1" } else { "0" })
}

/// Cale placée devant les blocs du salon, du chargement et de la partie : les fonctions à nombre
/// qu'ils attendent, sur les natives macOS à une seule chaîne.
pub(crate) const CALE_DEPARTS: &str = r#"
-- macOS : natives à une seule chaîne (startup_proxy/src/macos_pol.rs).
if Civ6Proxy_MacNiveauDeparts ~= nil then
	Civ6Proxy_NiveauDeparts = function() return tonumber(Civ6Proxy_MacNiveauDeparts()) or 0; end
end
if Civ6Proxy_MacDepartsActifs ~= nil then
	Civ6Proxy_DepartsActifs = function() return tonumber(Civ6Proxy_MacDepartsActifs()) or 0; end
end
"#;

const NATIVES: [(LuaCFn, &str); 7] = [
    (super::salon::journal, "Civ6Proxy_Journal\0"),
    (fixer_pol, "Civ6Proxy_FixerPol\0"),
    (fixer_departs, "Civ6Proxy_FixerDeparts\0"),
    (niveau_departs, "Civ6Proxy_MacNiveauDeparts\0"),
    super::absent::NATIVES_CHARGEMENT[0],
    (priorites_tour, "Civ6Proxy_PrioritesTour\0"),
    (duree_guerre, "Civ6Proxy_DureeGuerre\0"),
];

/// LoadScreen.lua suivi de la cale et de `chargement.lua`, si les natives sont posées.
pub unsafe fn chargement_lua(l: *mut c_void, src: &[u8]) -> Vec<u8> {
    // Comme `salon::oublier_duree_guerre` sous Windows : la durée de guerre de la partie précédente ne
    // doit pas être appliquée à celle qui se charge. Même si les natives ne sont pas posées.
    GUERRE.store(0, Ordering::Relaxed);
    let mut out = src.to_vec();
    if !publier(l, &NATIVES) {
        log("chargement : natives non posées, correctifs POL coupés");
        return out;
    }
    publier_bits(l, &NATIVES_BITS);
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(CALE_DEPARTS.as_bytes());
    out.extend_from_slice(CALE_BITS.as_bytes());
    out.extend_from_slice(CHARGEMENT_BLOCK.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reglage_essai() {
        assert!(!essai(""), "off par défaut");
        assert!(!essai("macos_essai=off\n") && !essai("macos_essai=oui\n"));
        assert!(essai("macos_essai=on\n") && essai(" macos_essai= on \n"));
        assert!(!essai("macos_essai=on\nmacos_essai=off\n"), "dernière occurrence");
    }

    #[test]
    fn ban_fix_off() {
        let ban = super::super::version::POL_BIT_CLEARING_BAN;
        assert_eq!(without_ban_fix(""), !0);
        assert_eq!(without_ban_fix("macos_essai=on\n clearing_ban=off \n"), !ban);
        assert_eq!(without_ban_fix("clearing_ban=off\nclearing_ban=on\n"), !0, "last occurrence");
        assert_eq!(bits_mac_poses(true) & without_ban_fix("clearing_ban=off"), POL_BITS & !ban);
    }

    /// `macos_essai=on` pose tous les portages ; sans, seulement les confirmés.
    #[test]
    fn interrupteur() {
        assert_eq!(bits_mac_poses(true), POL_BITS);
        assert_eq!(bits_mac_poses(false), POL_BITS & super::super::version::MAC_SANS_ESSAI);
    }

    #[test]
    fn bits() {
        assert_eq!(BgdPolBits(), 0, "aucun tant que l'interface n'a rien dit");
        assert_eq!(bits_du_texte("31", 31), 31);
        assert_eq!(bits_du_texte("31.0", 3), 3);
        assert_eq!(bits_du_texte(" 5 ", 31), 5);
        for t in ["", "x", "-1", "inf", "1e20"] {
            assert_eq!(bits_du_texte(t, 31), 0, "{t}");
        }
        assert_eq!(POL_BITS & !32767, 0, "bits connus de version.rs");
    }

    #[test]
    fn booleen() {
        assert!(vaut_un("1") && vaut_un("1.0") && vaut_un(" 1 "));
        assert!(!vaut_un("0") && !vaut_un("") && !vaut_un("oui"));
    }

    /// Compiler LoadScreen.lua oublie la durée de guerre de la partie précédente.
    #[test]
    fn duree_guerre_oubliee_au_chargement() {
        GUERRE.store(10, Ordering::Relaxed);
        // Hors du jeu, les fonctions de Lua sont inconnues : natives non posées, `l` n'est pas lu.
        unsafe { chargement_lua(std::ptr::null_mut(), b"Initialize();") };
        assert_eq!(BgdDureeGuerre(), 0);
    }

    #[test]
    fn natives_utilisees() {
        for (_, nom) in NATIVES.iter().chain(&NATIVES_BITS) {
            let nom = nom.trim_end_matches('\0');
            let par_cale = CALE_DEPARTS.contains(&format!("{nom}()")) || CALE_BITS.contains(&format!("{nom}()"));
            assert!(CHARGEMENT_BLOCK.contains(nom) || par_cale, "{nom} posée mais pas utilisée");
        }
        // Chaque native qu'attend chargement.lua est posée (celles des bits si le Mac en pose) ou
        // rendue par une cale.
        for (i, _) in CHARGEMENT_BLOCK.match_indices("Civ6Proxy_") {
            let nom: String = CHARGEMENT_BLOCK[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let posee = NATIVES.iter().chain(&NATIVES_BITS).any(|(_, n)| n.trim_end_matches('\0') == nom);
            let par_cale = CALE_DEPARTS.contains(&format!("{nom} = function")) || CALE_BITS.contains(&format!("{nom} = function"));
            assert!(posee || par_cale, "{nom} attendue mais ni posée ni rendue");
        }
        assert_eq!(super::super::options_texte::script_name(r"C:\Emu\AppAssets\Base\Assets\UI\LoadScreen.lua"), SCRIPT_CHARGEMENT);
    }
}
