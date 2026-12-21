//! Correctifs d'interface en texte seul (Lua et XML du jeu), communs à Windows (ui.rs, proxy de
//! GameCore) et macOS (startup_proxy/src/macos_ui.rs, chargeur). Les natives qu'ils appellent sont
//! posées par chaque système.

use super::log;
use std::sync::atomic::{AtomicBool, Ordering};

/// Réglage `ui_mesure_mouvements` (off) : lignes de mesure de `ui_mouvements.lua` dans Lua.log.
pub(crate) static MESURE_MOUVEMENTS: AtomicBool = AtomicBool::new(false);

/// Bloc du réglage `ui_avancement` (WorldTracker.lua), et son libellé (WorldTrackerResearch.xml,
/// WorldTrackerCivic.xml).
pub(crate) const AVANCEMENT_BLOCK: &str = include_str!("ui_avancement.lua");
pub(crate) const AVANCEMENT_XML: &str = "<Label ID=\"BGD_Avancement\" Anchor=\"R,T\" Offset=\"0,6\" Style=\"FontNormal14\" String=\"\" Hidden=\"1\" />";

pub(crate) fn append_blocks(src: &[u8], blocks: &[&str]) -> Vec<u8> {
    let mut out = src.to_vec();
    for b in blocks {
        out.extend_from_slice(b"
");
        out.extend_from_slice(b.as_bytes());
    }
    out
}

/// WorldTrackerResearch.xml / WorldTrackerCivic.xml : libellé `BGD_Avancement` dans l'en-tête du
/// panneau, après le bouton du nom (`ui_avancement.lua` le remplit).
pub fn patch_avancement_xml(src: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(src).map_err(|_| "texte non UTF-8".to_string())?;
    if text.contains("BGD_Avancement") {
        return Err("déjà corrigé".into());
    }
    let at = text.find("ID=\"TitleButton\"").ok_or("TitleButton introuvable")?;
    let end = text[at..].find("/>").ok_or("TitleButton non fermé")? + at + 2;
    let mut out = String::with_capacity(text.len() + AVANCEMENT_XML.len() + 8);
    out.push_str(&text[..end]);
    out.push_str("\r\n\t\t\t\t");
    out.push_str(AVANCEMENT_XML);
    out.push_str(&text[end..]);
    Ok(out.into_bytes())
}

/// WorldTracker.lua (jeu ou BSM) suivi de `ui_avancement.lua`.
pub fn patch_avancement(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if has("Civ6RolloverProxy (src/ui_avancement.lua)") {
        return Err("déjà corrigé".into());
    }
    for pat in ["function UpdateResearchPanel(", "function UpdateCivicsPanel(", "m_researchInstance", "m_civicsInstance"] {
        if !has(pat) {
            return Err(format!("{pat} introuvable"));
        }
    }
    Ok(append_blocks(src, &[AVANCEMENT_BLOCK]))
}

pub(crate) const LUA_BLOCK: &str = include_str!("ui_boutons.lua");
pub(crate) const XML_BLOCK: &str = include_str!("ui_boutons.xml");
pub(crate) const MESURE_BLOCK: &str = include_str!("ui_epingles.lua");
pub(crate) const OPTI_BLOCK: &str = include_str!("ui_epingles_opti.lua");
pub(crate) const MERVEILLES_BLOCK: &str = include_str!("ui_merveilles.lua");
pub(crate) const RENDEMENTS_BLOCK: &str = include_str!("ui_rendements.lua");
pub(crate) const PAUSE_BLOCK: &str = include_str!("ui_pause.lua");
pub(crate) const MPH_PM_DONE: &str = "mouvements des absents laissés au jeu quand leur slot reste humain (protection des départs)";
pub(crate) const DIAG_ACCORDS_BLOCK: &str = include_str!("ui_diag_accords.lua");
pub(crate) const ACCORD_OR_BLOCK: &str = include_str!("ui_accord_or.lua");
/// Block of the `ui_accord_quantites` setting (DiplomacyDealView.lua). It shows no text.
pub(crate) const ACCORD_QUANTITES_BLOCK: &str = include_str!("ui_accord_quantites.lua");
/// Block of the `ui_accord_luxes` setting (DiplomacyDealView.lua), and the text of its tooltip.
pub(crate) const ACCORD_LUXES_BLOCK: &str =
    concat!(include_str!("../../textes/bgd_textes.lua"), include_str!("../../textes/bgd_texte.lua"), include_str!("ui_accord_luxes.lua"));
/// Blocs des réglages `ui_banniere_annuler`, `ui_reduction_quartiers` et `ui_debordement`.
pub(crate) const ANNULER_BLOCK: &str = include_str!("ui_banniere_annuler.lua");
pub(crate) const QUARTIERS_BLOCK: &str =
    concat!(include_str!("../../textes/bgd_textes.lua"), include_str!("../../textes/bgd_texte.lua"), include_str!("ui_quartiers.lua"));
pub(crate) const DEBORDEMENT_BLOCK: &str =
    concat!(include_str!("../../textes/bgd_textes.lua"), include_str!("../../textes/bgd_texte.lua"), include_str!("ui_debordement.lua"));
/// Block of the `ui_formations` setting (ProductionPanel.lua). Its texts are the game's own.
pub(crate) const FORMATIONS_BLOCK: &str = include_str!("ui_formations.lua");
/// Block of the `ui_logement` setting (CityBannerManager.lua). Its texts are the game's own.
pub(crate) const LOGEMENT_BLOCK: &str = include_str!("ui_logement.lua");
/// Block of the `ui_espions` setting (EspionageSupport.lua). No text of ours.
pub(crate) const ESPIONS_BLOCK: &str = include_str!("ui_espions.lua");
pub(crate) const ACCORD_FIN_BLOCK: &str =
    concat!(include_str!("../../textes/bgd_textes.lua"), include_str!("../../textes/bgd_texte.lua"), include_str!("ui_accord_fin.lua"));


// ---------------------------------------------------------------------------------------------
// Remplacements de texte, sans état : testés sur les vrais fichiers (voir les tests en bas).

/// Les fonctions de clic et l'appel qui sélectionne, donc recentre.
pub(crate) const CLICKS: [(&str, &str); 3] = [
    ("OnCityStrikeButtonClick", "UI.SelectCity("),
    ("OnDistrictRangeStrikeButtonClick", "UI.SelectDistrict("),
    ("OnICBMStrikeButtonClick", "UI.SelectCity("),
];

/// Ajoute `false` en second argument du premier `call` du corps de la fonction `func`.
pub(crate) fn no_recenter(text: &mut String, func: &str, call: &str) -> Result<(), String> {
    let header = format!("function {func}");
    let start = text
        .match_indices(&header)
        .map(|(i, _)| i)
        .find(|&i| text[i + header.len()..].trim_start().starts_with('('))
        .ok_or_else(|| format!("{func} introuvable"))?;
    let body_end = text[start + header.len()..].find("\nfunction ").map_or(text.len(), |i| start + header.len() + i);
    let at = text[start..body_end].find(call).ok_or_else(|| format!("{func} : {call}…) introuvable"))? + start + call.len();
    let close = text[at..body_end].find(')').ok_or_else(|| format!("{func} : parenthèse fermante introuvable"))? + at;
    let args = text[at..close].trim();
    if args.is_empty() || args.contains(',') {
        return Err(format!("{func} : arguments inattendus ({args})"));
    }
    let new = format!(" {args}, false ");
    text.replace_range(at..close, &new);
    Ok(())
}

/// Texte modifié de CityBannerManager.lua, et ce qui a été fait ou pas, pour le journal.
pub fn patch_lua(src: &[u8], boutons: bool, recentrage: bool) -> (Option<Vec<u8>>, Vec<String>) {
    let mut notes = Vec::new();
    let Ok(text) = std::str::from_utf8(src) else {
        return (None, vec!["texte non UTF-8, laissé tel quel".into()]);
    };
    let mut text = text.to_owned();
    let mut changed = false;
    if !recentrage {
        for (func, call) in CLICKS {
            match no_recenter(&mut text, func, call) {
                Ok(()) => changed = true,
                Err(e) => notes.push(format!("recentrage gardé : {e}")),
            }
        }
    }
    if boutons {
        text.push_str("\r\n");
        text.push_str(LUA_BLOCK);
        changed = true;
    }
    (changed.then(|| text.into_bytes()), notes)
}

/// Corrige la faute de `CityPanel.lua` (OnCitySelectionChanged) qui coûte un second clic au bouton
/// d'attaque d'une ville non sélectionnée. Le clic sélectionne la ville puis passe en
/// CITY_RANGE_ATTACK ; l'événement CitySelectionChanged arrive ensuite et doit garder ce mode si la
/// ville peut tirer, mais teste `CityManager.GetCity(owningPlayerID, cityID)`, alors que le
/// paramètre s'appelle `ownerPlayerID`. Avec un joueur nil, le test échoue toujours et l'interface
/// repasse en SELECTION.
pub fn patch_city_panel(src: &[u8]) -> Result<Vec<u8>, String> {
    const HEADER: &str = "function OnCitySelectionChanged( ownerPlayerID";
    const WRONG: &str = "CityManager.GetCity(owningPlayerID, cityID)";
    let text = std::str::from_utf8(src).map_err(|_| "texte non UTF-8".to_string())?;
    let start = text.find(HEADER).ok_or("OnCitySelectionChanged( ownerPlayerID… introuvable")?;
    let end = text[start + HEADER.len()..].find("\nfunction ").map_or(text.len(), |i| start + HEADER.len() + i);
    let body = &text[start..end];
    if body.contains("local owningPlayerID") {
        return Err("owningPlayerID est défini dans la fonction".into());
    }
    let at = body.find(WRONG).ok_or("appel fautif introuvable (déjà corrigé ?)")? + start;
    let mut out = text.to_owned();
    out.replace_range(at..at + WRONG.len(), "CityManager.GetCity(ownerPlayerID, cityID)");
    Ok(out.into_bytes())
}

pub(crate) const PANNEAU_VILLE_BLOCK: &str = include_str!("ui_panneau_ville.lua");

/// CityPanel.lua : la faute d'`owningPlayerID` (`patch_city_panel`), puis `ui_panneau_ville.lua`,
/// qui redessine le panneau quand la file change (production retirée, file vidée). La faute peut
/// manquer (corrigée par un mod) : le bloc est ajouté quand même.
pub fn patch_city_panel_complet(src: &[u8]) -> Result<Vec<u8>, String> {
    const MARQUE: &[u8] = b"Civ6RolloverProxy (src/ui_panneau_ville.lua)";
    if src.windows(MARQUE.len()).any(|w| w == MARQUE) {
        return Err("déjà corrigé".into());
    }
    let mut out = match patch_city_panel(src) {
        Ok(t) => t,
        Err(e) => {
            log(&format!("ui : CityPanel.lua : owningPlayerID laissé tel quel : {e}"));
            src.to_vec()
        }
    };
    out.extend_from_slice(b"
");
    out.extend_from_slice(PANNEAU_VILLE_BLOCK.as_bytes());
    Ok(out)
}

pub(crate) const FLAG_BLOCK: &str = include_str!("ui_drapeaux.lua");

/// En visée d'une ville ou d'un quartier, un clic gauche sur le drapeau d'une unité étrangère ne
/// tirait pas : `OnUnitFlagClick` ne sait faire attaquer que l'unité sélectionnée, et le drapeau
/// prend le clic avant WorldInput. Les deux clics gauches des drapeaux passent par
/// `Civ6RolloverProxy_OnUnitFlagLClick` (ui_drapeaux.lua), inséré avant `OnUnitFlagClick` : il
/// tire sur la case de l'unité, sinon il appelle `OnUnitFlagClick`. Le clic droit ne change pas.
///
/// Travaille sur les octets : le fichier du jeu n'est pas en UTF-8 (celui de BSM l'est).
pub fn patch_unit_flags(src: &[u8]) -> Result<Vec<u8>, String> {
    const CLICK: &[u8] = b"RegisterCallback( Mouse.eLClick, OnUnitFlagClick )";
    const NEW_CLICK: &[u8] = b"RegisterCallback( Mouse.eLClick, Civ6RolloverProxy_OnUnitFlagLClick )";
    const HEADER: &[u8] = b"\nfunction OnUnitFlagClick(";
    let find_from = |from: usize, pat: &[u8]| src[from..].windows(pat.len()).position(|w| w == pat).map(|i| from + i);
    let mut clicks = Vec::new();
    while let Some(i) = find_from(clicks.last().map_or(0, |&i: &usize| i + CLICK.len()), CLICK) {
        clicks.push(i);
    }
    if clicks.len() != 2 {
        return Err(format!("{} clics gauches branchés sur OnUnitFlagClick au lieu de 2", clicks.len()));
    }
    let header = find_from(0, HEADER).ok_or("OnUnitFlagClick introuvable")? + 1;
    // (position, texte inséré, octets remplacés), dans l'ordre du fichier.
    let mut edits = vec![(header, FLAG_BLOCK.as_bytes(), 0)];
    edits.extend(clicks.iter().map(|&c| (c, NEW_CLICK, CLICK.len())));
    edits.sort_by_key(|e| e.0);
    let mut out = Vec::with_capacity(src.len() + FLAG_BLOCK.len() + 64);
    let mut pos = 0;
    for (at, insert, skip) in edits {
        out.extend_from_slice(&src[pos..at]);
        out.extend_from_slice(insert);
        pos = at + skip;
    }
    out.extend_from_slice(&src[pos..]);
    Ok(out)
}

pub(crate) const PRODUCTION_BLOCK: &str = include_str!("ui_production.lua");

/// Les variables locales de ProductionPanel.lua que lit `ui_production.lua`, et la fonction qu'il
/// enveloppe.
pub(crate) const PRODUCTION_NAMES: [&str; 6] = [
    "local LISTMODE",
    "local m_isQueueOpen",
    "local m_hasProductionToShow",
    "local m_CurrentListMode",
    "local m_productionTab",
    "\nfunction View(",
];

/// Deux défauts du panneau de production, corrigés par `ui_production.lua`, ajouté à la fin du
/// fichier pour lire ses variables locales :
/// - en changeant de ville, la production en cours gardait la visibilité de la ville précédente
///   (cachée après une ville sans production) : on enveloppe `View` et applique la règle des onglets ;
/// - onglet Production, le clic droit sur la production en cours ne la retirait pas (bouton
///   désactivé par l'onglet, BET-13) : on le réactive après chaque passage sur l'onglet.
/// Octets laissés tels quels, comme pour les drapeaux.
pub fn patch_production_panel(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = PRODUCTION_NAMES.iter().find(|n| !has(n)) {
        return Err(format!("{} introuvable", missing.trim_start()));
    }
    if has("Civ6RolloverProxy (src/ui_production.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(PRODUCTION_BLOCK.as_bytes());
    Ok(out)
}

pub(crate) const IMHOTEP_BLOCK: &str =
    concat!(include_str!("../../textes/bgd_textes.lua"), include_str!("../../textes/bgd_texte.lua"), include_str!("ui_imhotep.lua"));

/// Ajoute `ui_imhotep.lua` à la fin du fichier, si `needle` (la fonction qu'il enveloppe) y est.
pub(crate) fn patch_imhotep(src: &[u8], needle: &str) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if !has(needle) {
        return Err(format!("{} introuvable", needle.trim_start()));
    }
    if has("Civ6RolloverProxy (src/ui_imhotep.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(IMHOTEP_BLOCK.as_bytes());
    Ok(out)
}

/// L'effet d'Imhotep écrit 175 en dur, quelle que soit la vitesse (87 en vitesse en ligne) :
/// `ui_imhotep.lua` enveloppe `PopulateData` de l'écran des personnages illustres. Octets laissés
/// tels quels.
pub fn patch_great_people(src: &[u8]) -> Result<Vec<u8>, String> {
    patch_imhotep(src, "\nfunction PopulateData(")
}

/// Même texte dans la Civilopédie : `ui_imhotep.lua` enveloppe `GetModifierText`, que la page
/// inclut (GameEffectsText.lua).
pub fn patch_pedia_great_person(src: &[u8]) -> Result<Vec<u8>, String> {
    patch_imhotep(src, "GetModifierText(")
}

pub(crate) const ENTREE_BLOCK: &str = include_str!("ui_entree.lua");

/// `OnInputHandler` d'ActionPanel.lua lance « Action suivante » sur Entrée codée en dur, même quand
/// le joueur a retiré Entrée de l'action `EndTurn`. Le test de la touche passe par
/// `BGD_EntreeEstActionSuivante` (ui_entree.lua), inséré avant le gestionnaire. Octets laissés tels
/// quels.
pub fn patch_action_panel(src: &[u8]) -> Result<Vec<u8>, String> {
    const KEY: &[u8] = b"if pInputStruct:GetKey() == Keys.VK_RETURN then";
    const NEW_KEY: &[u8] = b"if pInputStruct:GetKey() == Keys.VK_RETURN and (pInputStruct:IsShiftDown() or BGD_EntreeEstActionSuivante()) then";
    const HEADER: &[u8] = b"\nfunction OnInputHandler(";
    let find = |pat: &[u8]| src.windows(pat.len()).position(|w| w == pat);
    if find(b"BGD_EntreeEstActionSuivante").is_some() {
        return Err("déjà corrigé".into());
    }
    let header = find(HEADER).ok_or("OnInputHandler introuvable")? + 1;
    let key = find(KEY).ok_or("test d'Entrée introuvable")?;
    if key < header || src[key + 1..].windows(KEY.len()).any(|w| w == KEY) {
        return Err("test d'Entrée hors d'OnInputHandler ou en double".into());
    }
    let mut out = Vec::with_capacity(src.len() + ENTREE_BLOCK.len() + 64);
    out.extend_from_slice(&src[..header]);
    out.extend_from_slice(ENTREE_BLOCK.as_bytes());
    out.extend_from_slice(&src[header..key]);
    out.extend_from_slice(NEW_KEY);
    out.extend_from_slice(&src[key + KEY.len()..]);
    Ok(out)
}

pub(crate) const EMISSAIRES_BLOCK: &str = include_str!("ui_emissaires.lua");
pub(crate) const EMISSAIRES_DONE: &str = "émissaires en attente gardés au rafraîchissement de l'écran des cités-États";

/// Deux correctifs de CityStates.lua (jeu ou Better Spectator Mod) :
/// - la copie de BSM passe Échap à `OnInputHandler` de l'animation sans `OnClose` : le panneau
///   glisse hors de l'écran sans `Close()`, qui vide les émissaires en attente et lève le blocage de
///   fin de tour. On remet `OnClose`, comme dans le fichier du jeu. Voir analyses/emissaires_echap ;
/// - `ui_emissaires.lua`, ajouté à la fin : les émissaires en attente ne sont plus effacés à chaque
///   rafraîchissement (émissaire, quête, guerre d'un autre joueur). Voir analyses/emissaires_reinit.
pub fn patch_city_states(src: &[u8]) -> Result<Vec<u8>, String> {
    const WRONG: &[u8] = b"m_kScreenSlideAnim.OnInputHandler( input );";
    const RIGHT: &[u8] = b"m_kScreenSlideAnim.OnInputHandler( input, OnClose );";
    let find = |pat: &[u8]| src.windows(pat.len()).position(|w| w == pat);
    for needed in ["\nfunction OnClose(", "\nfunction GetData(", "\nfunction ViewList(", "\nfunction OnConfirmPlacement(", "\nInitialize();"] {
        if find(needed.as_bytes()).is_none() {
            return Err(format!("{} introuvable", needed.trim()));
        }
    }
    if find(b"Civ6RolloverProxy (src/ui_emissaires.lua)").is_some() {
        return Err("déjà corrigé".into());
    }
    let mut out = Vec::with_capacity(src.len() + EMISSAIRES_BLOCK.len() + 16);
    match find(WRONG) {
        Some(at) => {
            out.extend_from_slice(&src[..at]);
            out.extend_from_slice(RIGHT);
            out.extend_from_slice(&src[at + WRONG.len()..]);
        }
        None => out.extend_from_slice(src),
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(EMISSAIRES_BLOCK.as_bytes());
    Ok(out)
}

pub(crate) const RACCOURCIS_BLOCK: &str = include_str!("ui_raccourcis.lua");
pub(crate) const RACCOURCIS_DONE: &str = "contextes d'entrée orphelins retirés (raccourcis)";

/// Raccourcis coupés en cours de partie : un contexte d'entrée (menu Échap, congrès) resté sur la
/// pile après la fermeture de son écran bloque les actions du contexte World. `ui_raccourcis.lua`,
/// ajouté à la fin d'InGame.lua (XP2 ou MPH), le retire. Voir analyses/raccourcis.
pub fn patch_in_game(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if !has("local DefaultMessageHandler") {
        return Err("local DefaultMessageHandler introuvable".into());
    }
    if has("Civ6RolloverProxy (src/ui_raccourcis.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(RACCOURCIS_BLOCK.as_bytes());
    Ok(out)
}

pub(crate) const DIPLOMATIE_BLOCK: &str = include_str!("ui_diplomatie.lua");
pub(crate) const DIPLOMATIE_DONE: &str = "écran diplomatique refermé si son ouverture échoue";
/// Bloc de l'option de partie `BGD_DELEGATIONS_EQUIPE` (DiplomacyActionView.lua, après
/// `ui_diplomatie.lua`).
pub(crate) const DELEGATIONS_BLOCK: &str = include_str!("ui_delegations.lua");
pub(crate) const DELEGATIONS_DONE: &str = "délégations des coéquipiers humains acceptées si l'option de partie est cochée";

/// Interface masquée pour toujours après une erreur à l'ouverture de l'écran diplomatique (rapport
/// BGE-DB5687). `ui_diplomatie.lua`, ajouté à la fin de DiplomacyActionView.lua, referme l'écran.
pub fn patch_diplomacy_action_view(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = ["local ms_bIsViewInitialized", "\nfunction OnOpenDiplomacyActionView(", "\nfunction Close("].iter().find(|n| !has(n)) {
        return Err(format!("{} introuvable", missing.trim_start()));
    }
    if has("Civ6RolloverProxy (src/ui_diplomatie.lua)") {
        return Err("déjà corrigé".into());
    }
    Ok(append_blocks(src, &[DIPLOMATIE_BLOCK]))
}

/// DiplomacyActionView.lua suivi de `ui_delegations.lua` : avec l'option de partie
/// `BGD_DELEGATIONS_EQUIPE` (option_partie.lua, proxy de démarrage), lue par le bloc à chaque demande,
/// la délégation d'un coéquipier humain est acceptée sans ouvrir l'écran du dirigeant. Le bloc active
/// la notification de la demande, enveloppe `OnDiplomacyStatement` et répond par
/// `DiplomacyManager.AddResponse`.
pub fn patch_delegations(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if !has("\nfunction OnDiplomacyStatement(") {
        return Err("function OnDiplomacyStatement( introuvable".into());
    }
    if has("Civ6RolloverProxy (src/ui_delegations.lua)") {
        return Err("déjà ajouté".into());
    }
    Ok(append_blocks(src, &[DELEGATIONS_BLOCK]))
}

/// Table qui remplace `Teams` devant `#` : une équipe absente rend une liste vide au lieu de nil.
pub(crate) const EQUIPES_DEF: &[u8] = b"BGD_EquipesSures = BGD_EquipesSures or setmetatable({}, { __index = function(_, k) return (Teams ~= nil and Teams[k]) or {}; end }); ";

/// `#Teams[id]` plante quand l'équipe de la configuration du joueur n'est pas dans `Teams` (rapport
/// BGE-DB5687 : LeaderIcon.lua:143, bandeau des dirigeants arrêté et écran diplomatique bloqué).
/// Dans tout script, `#Teams[` devient `#BGD_EquipesSures[` ; la définition est ajoutée sur la
/// première ligne (après un BOM), sans saut de ligne : les numéros de ligne ne changent pas.
pub fn patch_equipes(src: &[u8]) -> Option<Vec<u8>> {
    const PAT: &[u8] = b"#Teams[";
    const NEW: &[u8] = b"#BGD_EquipesSures[";
    if !src.windows(PAT.len()).any(|w| w == PAT) {
        return None;
    }
    let bom = if src.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    let mut out = Vec::with_capacity(src.len() + EQUIPES_DEF.len() + 256);
    out.extend_from_slice(&src[..bom]);
    out.extend_from_slice(EQUIPES_DEF);
    let mut i = bom;
    while i < src.len() {
        if src[i..].starts_with(PAT) {
            out.extend_from_slice(NEW);
            i += PAT.len();
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    Some(out)
}

/// Remplace `ContextPtr:SetHide(` dans les panneaux de MPH : afficher met le contexte dans la file
/// des popups, masquer l'en retire. Écrit sur une seule ligne, en tête : les numéros de ligne restent.
pub(crate) const POPUP_MPH_DEF: &[u8] = b"include(\"PopupPriorityLoader_\", true); BGD_PopupMPH = function(h) if h then if UIManager:IsInPopupQueue(ContextPtr) then UIManager:DequeuePopup(ContextPtr); end; ContextPtr:SetHide(true); elseif UIManager:IsInPopupQueue(ContextPtr) then ContextPtr:SetHide(false); else UIManager:QueuePopup(ContextPtr, PopupPriority.InGameTopOptionsMenu or ((PopupPriority.PausePanel or PopupPriority.Utmost) + 3)); end end; ";
pub(crate) const POPUP_MPH_DONE: &str = "panneau de MPH affiché au-dessus de la pause";

/// La pause de MPH (PausePanel) est une popup de priorité `PausePanel` (Utmost + 2) ; le menu
/// MULTIPLAYER HELPER (MPHOptions.lua) et le vote de remap (VotePanel.lua) sont de simples contextes
/// ajoutés à InGame, affichés par `ContextPtr:SetHide(false)` : toute popup passe au-dessus, et le
/// cadre de la pause (ConsumeMouse) cache leurs boutons. Leurs `ContextPtr:SetHide(` passent par la
/// file des popups, à la priorité du menu Échap (`InGameTopOptionsMenu`, Utmost + 5).
pub fn patch_popup_mph(src: &[u8]) -> Result<Vec<u8>, String> {
    const PAT: &[u8] = b"ContextPtr:SetHide(";
    const NEW: &[u8] = b"BGD_PopupMPH(";
    let has = |pat: &[u8]| src.windows(pat.len()).any(|w| w == pat);
    if !has(b"MPH Remap Panel") && !has(b"MPH very own In Game option menu") {
        return Err("pas le panneau de MPH".into());
    }
    if has(b"BGD_PopupMPH") {
        return Err("déjà corrigé".into());
    }
    if !has(PAT) {
        return Err("ContextPtr:SetHide introuvable".into());
    }
    let bom = if src.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    let mut out = Vec::with_capacity(src.len() + POPUP_MPH_DEF.len() + 64);
    out.extend_from_slice(&src[..bom]);
    out.extend_from_slice(POPUP_MPH_DEF);
    let mut i = bom;
    while i < src.len() {
        if src[i..].starts_with(PAT) {
            out.extend_from_slice(NEW);
            i += PAT.len();
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    Ok(out)
}

pub(crate) const MOUVEMENTS_BLOCK: &str = include_str!("ui_mouvements.lua");

/// Pas de zone de déplacement pour une unité posée sur un quartier défendable ennemi : le parcours de
/// GameCore lui donne 0 PM au départ. `ui_mouvements.lua`, ajouté à la fin de SelectedUnit.lua,
/// enveloppe `RealizeMoveRadius` et refait la zone avec les chemins du survol. Il est précédé de
/// `local BGD_MOUV_MESURE = true|false;` (`ui_mesure_mouvements`) : les lignes « BGD mouvements: »
/// de Lua.log ne sont écrites qu'avec true. Voir analyses/quartier_capture_mouvements.
pub fn patch_selected_unit(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = ["local m_MovementRange", "\nfunction RealizeMoveRadius("].iter().find(|n| !has(n)) {
        return Err(format!("{} introuvable", missing.trim_start()));
    }
    if has("Civ6RolloverProxy (src/ui_mouvements.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    let mesure = MESURE_MOUVEMENTS.load(Ordering::Relaxed);
    out.extend_from_slice(format!("\r\nlocal BGD_MOUV_MESURE = {mesure};\r\n").as_bytes());
    out.extend_from_slice(MOUVEMENTS_BLOCK.as_bytes());
    Ok(out)
}

pub(crate) const COLON_BLOCK: &str = include_str!("ui_colon.lua");
pub(crate) const COLON_FIN: &str = include_str!("ui_colon_fin.lua");

/// Lentille du colon : les cases proches d'une ville fondée hors des terres du joueur restaient
/// coloriées comme fondables (cache de GameCore périmé). `BGD_FiltrerColon` (ui_colon.lua), inséré
/// avant `SetWaterHexes`, les repasse en interdites ; `OnCityAddedToMap` demande en plus un
/// recoloriage au lieu de vider la couche. Octets laissés tels quels. Voir analyses/filtre_colon.
pub fn patch_minimap_panel(src: &[u8]) -> Result<Vec<u8>, String> {
    const HEADER: &[u8] = b"\nfunction SetWaterHexes()";
    const CALL: &[u8] = b"= Map.GetContinentPlotsWaterAvailability();";
    // Sous pcall : le filtre passe entre l'effacement de la couche et son coloriage, une erreur
    // laisserait la lentille vide.
    const FILTRE: &[u8] = b"\r\n\tdo local ok, a, b, c, d = pcall(BGD_FiltrerColon, FullWaterPlots, CoastalWaterPlots, NoWaterPlots, NoSettlePlots); if ok and a ~= nil then FullWaterPlots, CoastalWaterPlots, NoWaterPlots, NoSettlePlots = a, b, c, d; end end";
    const CITY: &[u8] = b"\nfunction OnCityAddedToMap(";
    const CLEAR: &[u8] = b"UILens.ClearLayerHexes(m_HexColoringWaterAvail);";
    const REFRESH: &[u8] = b" m_refreshLens = true;";
    const FLUSH: &[u8] = b"if(m_WaterAvailabilityLensOn)then";
    const NEW_FLUSH: &[u8] = b"if(m_WaterAvailabilityLensOn or UILens.IsLayerOn(m_HexColoringWaterAvail))then";
    let all = |pat: &[u8]| src.windows(pat.len()).enumerate().filter(|(_, w)| *w == pat).map(|(i, _)| i).collect::<Vec<_>>();
    if !all(b"BGD_FiltrerColon").is_empty() {
        return Err("déjà corrigé".into());
    }
    if all(b"local m_refreshLens").is_empty() {
        return Err("m_refreshLens introuvable".into());
    }
    let one = |pat: &[u8], what: &str| match all(pat).as_slice() {
        [i] => Ok(*i),
        v => Err(format!("{what} : {} occurrences au lieu d'une", v.len())),
    };
    let header = one(HEADER, "SetWaterHexes")? + 1;
    let call = one(CALL, "GetContinentPlotsWaterAvailability")? + CALL.len();
    let city = one(CITY, "OnCityAddedToMap")?;
    let clear = all(CLEAR).into_iter().find(|&i| i > city).ok_or("ClearLayerHexes d'OnCityAddedToMap introuvable")?;
    let next = src[city + 1..].windows(10).position(|w| w == b"\nfunction ").map_or(src.len(), |i| city + 1 + i);
    let flush = one(FLUSH, "test de m_WaterAvailabilityLensOn")?;
    let flush_fn = one(b"\nfunction OnFlushChanges(", "OnFlushChanges")?;
    if !(header < call && clear < next && flush_fn < flush) {
        return Err("ancres dans un ordre inattendu".into());
    }
    let clear = clear + CLEAR.len();
    // (position, texte inséré, octets remplacés), dans l'ordre du fichier.
    let mut edits = vec![(header, COLON_BLOCK.as_bytes(), 0), (call, FILTRE, 0), (clear, REFRESH, 0), (flush, NEW_FLUSH, FLUSH.len())];
    edits.sort_by_key(|e| e.0);
    let mut out = Vec::with_capacity(src.len() + COLON_BLOCK.len() + COLON_FIN.len() + 512);
    let mut pos = 0;
    for (at, insert, skip) in edits {
        out.extend_from_slice(&src[pos..at]);
        out.extend_from_slice(insert);
        pos = at + skip;
    }
    out.extend_from_slice(&src[pos..]);
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(COLON_FIN.as_bytes());
    Ok(out)
}


/// Scripts que `ui_epingles_opti.lua` allège : les drapeaux des épingles et leur liste.
pub(crate) const OPTIMIZED: [&str; 4] = ["mappinmanager.lua", "mappinmanager_dmt.lua", "mappinmanager_cqui.lua", "mappinlistpanel.lua"];

/// Le script suivi du bloc d'optimisation (`opti`), puis du bloc de mesure (`mesure`), chacun
/// précédé de son contexte (`EpinglesOpti_Ctx`, `MesureEpingles_Ctx`). La mesure vient en dernier :
/// elle enveloppe les fonctions déjà optimisées. Octets laissés tels quels : les fichiers du jeu ne
/// sont pas tous en UTF-8.
pub fn patch_epingles(src: &[u8], ctx: &str, opti: bool, mesure: bool) -> Vec<u8> {
    let mut out = src.to_vec();
    if opti {
        out.extend_from_slice(format!("\r\nlocal EpinglesOpti_Ctx = \"{ctx}\";\r\n").as_bytes());
        out.extend_from_slice(OPTI_BLOCK.as_bytes());
    }
    if mesure {
        out.extend_from_slice(format!("\r\nlocal MesureEpingles_Ctx = \"{ctx}\";\r\n").as_bytes());
        out.extend_from_slice(MESURE_BLOCK.as_bytes());
    }
    out
}

/// Ce que `ui_accord_or.lua` attend de DiplomacyDealView.lua.
pub(crate) const ACCORD_OR_NAMES: [&str; 3] = ["function PopulateAvailableGold(", "g_IconOnlyIM", "g_IconAndTextIM"];

/// DiplomacyDealView.lua suivi de `ui_accord_or.lua` : le bouton d'or disponible, repris d'une
/// icône désactivée, est réactivé.
pub fn patch_accord_or(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = ACCORD_OR_NAMES.iter().find(|n| !has(n)) {
        return Err(format!("{missing} introuvable"));
    }
    if has("Civ6RolloverProxy (src/ui_accord_or.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"
");
    out.extend_from_slice(ACCORD_OR_BLOCK.as_bytes());
    Ok(out)
}

/// What `ui_accord_quantites.lua` wraps in DiplomacyDealView.lua.
pub(crate) const ACCORD_QUANTITES_NAMES: [&str; 5] = [
    "function OnClickAvailableResource(",
    "function InputHandler(",
    "function UpdateDealPanel(",
    "function UpdateProposedWorkingDeal(",
    "ContextPtr:SetInputHandler(",
];

/// DiplomacyDealView.lua followed by `ui_accord_quantites.lua`: Shift+click and Ctrl+click on an
/// available resource, gold or favor of the deal screen (`ui_accord_quantites` setting).
pub fn patch_accord_quantites(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = ACCORD_QUANTITES_NAMES.iter().find(|n| !has(n)) {
        return Err(format!("{missing} introuvable"));
    }
    if has("Civ6RolloverProxy (src/ui_accord_quantites.lua)") {
        return Err("déjà ajouté".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(ACCORD_QUANTITES_BLOCK.as_bytes());
    Ok(out)
}

/// What `ui_accord_luxes.lua` wraps and uses in DiplomacyDealView.lua.
pub(crate) const ACCORD_LUXES_NAMES: [&str; 4] =
    ["function PopulateAvailableResources(", "function GetOtherPlayer(", "function SetIconToSize(", "g_IconOnlyIM"];

/// DiplomacyDealView.lua followed by `ui_accord_luxes.lua`: the luxuries a player holds but cannot
/// trade, greyed out in the "available" column of the deal screen (`ui_accord_luxes` setting).
pub fn patch_accord_luxes(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if let Some(missing) = ACCORD_LUXES_NAMES.iter().find(|n| !has(n)) {
        return Err(format!("{missing} introuvable"));
    }
    if has("Civ6RolloverProxy (src/ui_accord_luxes.lua)") {
        return Err("déjà ajouté".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(ACCORD_LUXES_BLOCK.as_bytes());
    Ok(out)
}

/// DiplomacyDealView.lua suivi de `ui_accord_fin.lua` : pas d'accord envoyé à un humain pendant le
/// passage de tour (tours passés en boucle chez l'hôte, depart_tour/README.md).
pub fn patch_accord_fin(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if !has("DealManager.SendWorkingDeal") {
        return Err("DealManager.SendWorkingDeal introuvable".into());
    }
    if has("Civ6RolloverProxy (src/ui_accord_fin.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(ACCORD_FIN_BLOCK.as_bytes());
    Ok(out)
}

/// DiplomacyDealView.lua suivi de `ui_diag_accords.lua`, qui ne fait qu'écrire dans Lua.log.
pub fn patch_diag_accords(src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(DIAG_ACCORDS_BLOCK.as_bytes());
    out
}

/// EspionageSupport.lua suivi de `ui_espions.lua`.
pub fn patch_espions(src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(ESPIONS_BLOCK.as_bytes());
    out
}

/// ProductionHelper.lua suivi de `ui_merveilles.lua`.
pub fn patch_merveilles(src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(MERVEILLES_BLOCK.as_bytes());
    out
}

/// TopPanel.lua suivi de `ui_rendements.lua`, qui appelle `OnRefreshYields` : le fichier doit la
/// définir. BSM (TopPanel_Spectator.lua) et les extensions incluent ce fichier, ils en profitent.
pub fn patch_top_panel(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if !has("function OnRefreshYields(") {
        return Err("OnRefreshYields introuvable".into());
    }
    if has("Civ6RolloverProxy (src/ui_rendements.lua)") {
        return Err("déjà corrigé".into());
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(RENDEMENTS_BLOCK.as_bytes());
    Ok(out)
}


/// PausePanel.lua (du jeu ou de Multiplayer Helper) suivi de `ui_pause.lua` : la fenêtre « Partie
/// en pause » n'est plus remise dans la file des popups tant qu'elle y est, ce qui l'empilait
/// pendant les chargements en multijoueur. Correctif de bug, sans réglage.
pub fn patch_pause(src: &[u8]) -> Result<Vec<u8>, String> {
    let has = |pat: &str| src.windows(pat.len()).any(|w| w == pat.as_bytes());
    if has("Civ6RolloverProxy (src/ui_pause.lua)") {
        return Err("déjà corrigé".into());
    }
    for pat in ["function OpenPausePanel(", "function ClosePausePanel(", "OpenPausePanel()"] {
        if !has(pat) {
            return Err(format!("{pat} introuvable"));
        }
    }
    let mut out = src.to_vec();
    out.extend_from_slice(b"
");
    out.extend_from_slice(PAUSE_BLOCK.as_bytes());
    Ok(out)
}


pub(crate) type Fix = fn(&[u8]) -> Result<Vec<u8>, String>;

/// Corrections appliquées dès que l'accroche Lua est posée : fichier, correction, journal.
pub(crate) const FIXES: [(&str, Fix, &str); 13] = [
    ("MPHOptions.lua", patch_popup_mph, POPUP_MPH_DONE),
    ("VotePanel.lua", patch_popup_mph, POPUP_MPH_DONE),
    ("DiplomacyActionView.lua", patch_diplomacy_action_view, DIPLOMATIE_DONE),
    ("MinimapPanel.lua", patch_minimap_panel, "lentille du colon : cases proches d'une ville interdites"),
    ("SelectedUnit.lua", patch_selected_unit, "zone de déplacement sur un quartier ennemi défendable"),
    ("InGame.lua", patch_in_game, RACCOURCIS_DONE),
    ("CityStates.lua", patch_city_states, EMISSAIRES_DONE),
    ("ActionPanel.lua", patch_action_panel, "Entrée suit la touche de « Action suivante »"),
    ("CityPanel.lua", patch_city_panel_complet, "owningPlayerID corrigé, panneau redessiné quand la file change"),
    ("UnitFlagManager.lua", patch_unit_flags, "clic sur un drapeau en visée d'une ville ou d'un quartier"),
    ("ProductionPanel.lua", patch_production_panel, "production en cours affichée au changement de ville, retirée au clic droit"),
    ("GreatPeoplePopup.lua", patch_great_people, "effet d'Imhotep à la vitesse de la partie"),
    ("CivilopediaPage_GreatPerson.lua", patch_pedia_great_person, "effet d'Imhotep à la vitesse de la partie"),
];

/// Les cadres que les calques de ui_boutons.xml reproduisent : sans eux, les boutons déplacés ne
/// seraient plus à leur place, et on ne patche rien.
pub(crate) const FRAMES: [&str; 6] = [
    r#"<ZoomAnchor ID="Anchor" ZoomOffsetNear="0,0,0" ZoomOffsetFar="0,0,-20">"#,
    r#"<Container ID="Container" Anchor="C,C" Offset="0,-20" Size="200,41">"#,
    r#"<Container ID="EncampmentBannerContainer" Anchor="C,C" Size="106,34">"#,
    r#"<Container ID="WMDBannerContainer" Anchor="C,C" Size="88,34">"#,
    r#"<Container Anchor="L,C" Offset="25,0">"#,
    r#"<Container Anchor="R,C" Offset="25,0">"#,
];

/// Texte modifié de CityBannerInstances.xml : calques ajoutés, `ConsumeMouse` sur les boutons
/// nucléaires (le bouton d'attaque l'a déjà).
pub fn patch_xml(src: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(src).map_err(|_| "texte non UTF-8".to_string())?;
    if let Some(missing) = FRAMES.iter().find(|f| !text.contains(*f)) {
        return Err(format!("cadre introuvable : {missing}"));
    }
    let end = text.rfind("</Include>").ok_or("balise </Include> introuvable")?;
    let mut out = String::with_capacity(text.len() + XML_BLOCK.len() + 64);
    out.push_str(&text[..end]);
    out.push_str(XML_BLOCK);
    out.push_str(&text[end..]);
    for id in ["NukeBombButton", "ThermoNukeBombButton"] {
        let open = format!(r#"<Button ID="{id}""#);
        let at = out.find(&open).ok_or_else(|| format!("{id} introuvable"))?;
        let tag_end = out[at..].find('>').ok_or_else(|| format!("{id} : balise non fermée"))? + at;
        if !out[at..tag_end].contains("ConsumeMouse") {
            out.insert_str(at + open.len(), r#" ConsumeMouse="1""#);
        }
    }
    Ok(out.into_bytes())
}
