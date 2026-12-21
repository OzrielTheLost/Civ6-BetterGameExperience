# Installe (ou retire avec -Uninstall) le proxy de GameCore_XP2_FinalRelease.dll, posé à côté de
# l'original sous le nom BGD_GameCore_XP2.dll, et écrit ses réglages (rollover_proxy.cfg).
#   powershell -ExecutionPolicy Bypass -File proxy\install.ps1 -Mode count
#   powershell -ExecutionPolicy Bypass -File proxy\install.ps1 -Ameliorations verify
#   powershell -ExecutionPolicy Bypass -File proxy\install.ps1 -Actif off   (installé, mais inactif)
#   powershell -ExecutionPolicy Bypass -File proxy\install.ps1 -Uninstall
# Aucun fichier du jeu n'est remplacé : une vérification des fichiers ou une mise à jour par Steam ne
# retire pas le proxy. Il est chargé par le proxy de démarrage (startup_proxy\install.ps1), à
# installer aussi. Une installation de la v0.3.0 ou d'avant (proxy à la place de l'original, original
# sous GameCore_XP2_FinalRelease_orig.dll) est d'abord remise en place, comme le fait l'installeur.
param(
    # Interrupteur général : off, le proxy reste installé mais ne pose aucun détour (GameCore
    # d'origine). Aussi réglable dans l'onglet BetterGameDLLs des options du jeu.
    [ValidateSet("on", "off")]
    [string]$Actif = "on",
    [ValidateSet("coalesce", "count", "off")]
    [string]$Mode = "coalesce",
    # Portée du regroupement des instantanés : cascade de guerres seulement, ou chaque passe de message.
    [ValidateSet("cascade", "message")]
    [string]$Portee = "message",
    # Détour de 180260720 (amélioration constructible) : voir src/improvements.rs.
    [ValidateSet("off", "count", "verify", "fast", "quiet")]
    [string]$Ameliorations = "quiet",
    # Mémoire de 18037ec60 (rendement d'une case) pendant les attentes de l'IA : voir src/rendements.rs.
    [ValidateSet("off", "count", "verify", "fast", "quiet")]
    [string]$Rendements = "quiet",
    # Accélération de l'affichage pendant la visualisation d'un nuke, si le combat rapide est
    # activé : facteur, ou off. Voir src/wmd.rs.
    [string]$WmdAccel = "20",
    # Boutons d'attaque et de frappe nucléaire des bannières au-dessus des drapeaux d'unités, recentrage
    # de la caméra au clic sur ces boutons, journal des scripts et XML lus. Voir src/ui.rs.
    [ValidateSet("on", "off")]
    [string]$UiBoutons = "on",
    [ValidateSet("on", "off")]
    [string]$UiRecentrage = "off",
    [ValidateSet("on", "off")]
    [string]$UiJournal = "off",
    # Mesure du coût des épingles de carte dans Lua.log (voir map_pins/README.md).
    [ValidateSet("on", "off")]
    [string]$UiMesureEpingles = "off",
    # Mesure du coût de la zone de déplacement sur un quartier ennemi dans Lua.log (voir
    # analyses/quartier_capture_mouvements/README.md).
    [ValidateSet("on", "off")]
    [string]$UiMesureMouvements = "off",
    # Diagnostic des accords croisés entre humains dans Lua.log (voir docs/netcode/README.md).
    [ValidateSet("on", "off")]
    [string]$UiDiagAccords = "off",
    # Signaux du chat caché du départ de tour simultané laissés visibles (voir depart_tour/README.md).
    [ValidateSet("on", "off")]
    [string]$DepartSignaux = "off",
    # Épingles de carte : plus de reconstruction inutile à chaque PlayerInfoChanged (voir map_pins/README.md).
    [ValidateSet("on", "off")]
    [string]$UiEpingles = "on",
    # Minimap et caméra sur la carte entière dès le début, sans épingles aux bords (voir minimap/README.md).
    [ValidateSet("on", "off")]
    [string]$UiCarteEntiere = "on",
    # Merveille retirée de la file par un échange : remise en tête par des commandes du jeu, sans
    # désynchro (voir wonder_queue/README.md).
    [ValidateSet("on", "off")]
    [string]$UiMerveilles = "on",
    # Clic droit sur l'icône de production du bandeau de ville : retire l'élément en tête (BET-12).
    [ValidateSet("on", "off")]
    [string]$UiBanniereAnnuler = "on",
    # Badge des quartiers dont le coût est réduit, dans la liste de production (BET-22).
    [ValidateSet("on", "off")]
    [string]$UiReductionQuartiers = "on",
    # Highest formation the city can train (army, else corps) on the main button of a unit, in the
    # production list; the lower ones in the drawer.
    [ValidateSet("on", "off")]
    [string]$UiFormations = "on",
    # Production en réserve (débordement) sur le bandeau d'une ville sans production (BET-21).
    [ValidateSet("on", "off")]
    [string]$UiDebordement = "on",
    # Diagnostic de la réserve et du badge des quartiers (rapports BGE-E6DF54, BGE-36E0D7) :
    # lignes « debordement diag » dans RolloverProxy.log, « BGD diag quartiers » dans Lua.log.
    [ValidateSet("on", "off")]
    [string]$DiagProduction = "off",
    # Ajouts d'interface des mises à jour suivantes coupés tant qu'ils manquent au fichier. Ce
    # script écrit toutes les clés : il ne coupe donc rien tant qu'il est relancé à chaque version.
    [ValidateSet("on", "off")]
    [string]$UiNouveautes = "on",
    # Early housing warning on the city banner: orange house at -50% growth, red at -75%.
    [ValidateSet("on", "off")]
    [string]$UiLogement = "on",
    # Spy mission success chance that counts the escape (best exit, no counterspy).
    [ValidateSet("on", "off")]
    [string]$UiEspions = "on",
    # Deal screen: Shift+click on an available resource, gold or favor puts as much as the deal accepts,
    # Ctrl+click ten times what a click adds.
    [ValidateSet("on", "off")]
    [string]$UiAccordQuantites = "on",
    # Deal screen: the luxuries a player holds but cannot trade (another deal, a city-state), greyed out
    # after the tradeable ones, on both sides.
    [ValidateSet("on", "off")]
    [string]$UiAccordLuxes = "on",
    # Science (culture) placée / coût de la technologie et du dogme en cours, en haut à gauche.
    [ValidateSet("on", "off")]
    [string]$UiAvancement = "on",
    # Rendements d'empire de l'interface rafraîchis après un gouverneur ou un personnage illustre
    # (voir empire_yields/README.md).
    [ValidateSet("on", "off")]
    [string]$UiRendements = "on",
    # Compteur de tours de production qui inclut les bonus plats de gouvernement (fascisme,
    # autocratie, république marchande). Voir src/tours.rs.
    [ValidateSet("on", "off")]
    [string]$ToursProduction = "on",
    # Mods d'interface repris dans le proxy, prioritaires sur le mod s'il est actif (voir
    # mods_ui/README.md) : charges des bâtisseurs et tours des routes commerciales sur les drapeaux,
    # effacement des notifications, bandeau étendu, effet des cartes de politique, écran des rapports.
    [ValidateSet("on", "off")]
    [string]$UiCharges = "on",
    [ValidateSet("on", "off")]
    [string]$UiRoutes = "on",
    [ValidateSet("on", "off")]
    [string]$UiNotifications = "on",
    [ValidateSet("on", "off")]
    [string]$UiBandeau = "on",
    [ValidateSet("on", "off")]
    [string]$UiPolitiques = "on",
    [ValidateSet("on", "off")]
    [string]$UiRapports = "on",
    [string]$UiRessourcesEquipe = "on",
    # Équipes posées par l'hôte pour les presets d'équipe de MPH (lu par le proxy de démarrage).
    [ValidateSet("on", "off")]
    [string]$EquipesPresets = "on",
    # Profil des zones chronométrées de l'exe (diagnostic, lu par le proxy de démarrage).
    [ValidateSet("on", "off")]
    [string]$ProfilZones = "off",
    # Garde des messages réseau (diagnostic, lu par le proxy de démarrage ; la release l'a toujours).
    [ValidateSet("on", "off", "test")]
    [string]$GardeMessages = "on",
    # Chargement des parties (analyses/chargement/README.md). Lus par le proxy de démarrage :
    # existence des fichiers SHARED_DATA servie par un listage des dossiers, un seul ramasse-miettes
    # Lua par fermeture de l'interface, base de gameplay et textes des mods gardés d'un chargement
    # à l'autre quand les mods sont les mêmes.
    [ValidateSet("on", "off")]
    [string]$CacheAssets = "on",
    [ValidateSet("on", "off")]
    [string]$GcEnLot = "on",
    [ValidateSet("on", "off")]
    [string]$BddGardee = "on",
    [ValidateSet("on", "off")]
    [string]$TextesGardes = "on",
    # Lu par le proxy de démarrage : VSync levée pendant l'écran de chargement si le jeu la demande
    # (voir startup_proxy/src/vsync.rs).
    [ValidateSet("on", "off")]
    [string]$VsyncChargement = "on",
    # Lus par le proxy de démarrage : étape de configuration gardée aux rechargements, phase de
    # fin de chargement sans pause (voir startup_proxy/src/config_gardee.rs et fin_chargement.rs).
    [ValidateSet("on", "off")]
    [string]$ConfigGardee = "on",
    [ValidateSet("on", "off")]
    [string]$PauseFinChargement = "on",
    # Lus par le proxy de démarrage : premier chargement de l'hôte au remap sans terrain, pool de
    # tâches (voir startup_proxy/src/remap_leger.rs et startup_proxy/src/pool.rs).
    [ValidateSet("on", "off")]
    [string]$RemapLeger = "on",
    [ValidateSet("100", "16", "8", "4")]
    [string]$PoolCessions = "16",
    [ValidateSet("0", "8", "4", "2")]
    [string]$PoolPauses = "0",
    [ValidateSet("on", "off")]
    [string]$PoolAttenteFin = "on",
    # Lus par ce proxy : journal AI_ChokePoint.csv à la génération de la carte, triangulation
    # rapide de l'analyse des goulets (voir src/journal_chokepoints.rs et src/delaunay.rs).
    [ValidateSet("on", "off")]
    [string]$JournalChokepoints = "off",
    [ValidateSet("on", "off", "verifier")]
    [string]$DelaunayRapide = "on",
    # Correctif de désynchronisation côté client, pas POL (relecture, relecture_sur_place).
    [ValidateSet("on", "off")]
    [string]$RelectureFidele = "on",
    # Lu par le proxy de démarrage, côté client, pas POL (creation_sur_place).
    [ValidateSet("on", "off")]
    [string]$CreationSurPlace = "on",
    # Lus par le proxy de démarrage : contrôle de synchro compact et réparations compressées, avec
    # les joueurs de la même version (startup_proxy/src/synchro_compacte.rs).
    [ValidateSet("on", "off")]
    [string]$ControleCompact = "on",
    [ValidateSet("on", "off")]
    [string]$ReparationsCompressees = "on",
    [switch]$Uninstall,
    [string]$GameDir = "C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI"
)
$ErrorActionPreference = "Stop"

$bin = Join-Path $GameDir "DLC\Expansion2\Binaries\Win64"
$dll = Join-Path $bin "GameCore_XP2_FinalRelease.dll"
$orig = Join-Path $bin "GameCore_XP2_FinalRelease_orig.dll"
$proxy = Join-Path $bin "BGD_GameCore_XP2.dll"
$cfg = Join-Path $bin "rollover_proxy.cfg"
if (-not (Test-Path $dll)) { throw "GameCore_XP2_FinalRelease.dll introuvable dans $bin" }
if (Get-Process | Where-Object { $_.Name -like "CivilizationVI*" }) { throw "Ferme Civilization VI d'abord." }

function Test-Ours($path) {
    if (-not (Test-Path $path)) { return $false }
    [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($path)).Contains("RolloverProxyStatus")
}

# Prototypes précédents, posés à côté de l'exe : on les retire s'ils sont encore là.
$exeDir = Join-Path $GameDir "Base\Binaries\Win64Steam"
foreach ($old in "version.dll", "dxgi.dll") {
    $p = Join-Path $exeDir $old
    if (Test-Ours $p) { Remove-Item $p; Write-Host "Ancien proxy $old retiré." }
}
Remove-Item (Join-Path $exeDir "rollover_proxy.cfg") -ErrorAction SilentlyContinue

# Ancienne installation : l'original revient ; un _orig à côté d'un original remis par Steam est périmé.
if (Test-Ours $dll) {
    if (-not (Test-Path $orig)) { throw "Un ancien proxy est à la place de l'original mais $orig manque : vérifie les fichiers du jeu dans Steam." }
    Remove-Item $dll
    Rename-Item $orig (Split-Path $dll -Leaf)
    Write-Host "Ancienne installation retirée : GameCore_XP2_FinalRelease.dll est de nouveau l'original."
} elseif (Test-Path $orig) {
    Remove-Item $orig
    Write-Host "$orig périmé retiré."
}

if ($Uninstall) {
    if (Test-Ours $proxy) { Remove-Item $proxy }
    Remove-Item $cfg -ErrorAction SilentlyContinue
    Write-Host "Proxy retiré."
    return
}

$built = Join-Path $PSScriptRoot "target\release\BGD_GameCore_XP2.dll"
if (-not (Test-Path $built)) { throw "Compile d'abord : cargo build --release dans $PSScriptRoot" }
Copy-Item $built $proxy -Force
Set-Content -Encoding ascii $cfg "actif=$Actif", "mode=$Mode", "portee=$Portee", "ameliorations=$Ameliorations", "rendements=$Rendements", "wmd_accel=$WmdAccel", "ui_nouveautes=$UiNouveautes", "ui_boutons=$UiBoutons", "ui_recentrage=$UiRecentrage", "ui_journal=$UiJournal", "ui_mesure_epingles=$UiMesureEpingles", "ui_mesure_mouvements=$UiMesureMouvements", "ui_diag_accords=$UiDiagAccords", "depart_signaux=$DepartSignaux", "ui_epingles=$UiEpingles", "ui_carte_entiere=$UiCarteEntiere", "ui_merveilles=$UiMerveilles", "ui_banniere_annuler=$UiBanniereAnnuler", "ui_reduction_quartiers=$UiReductionQuartiers", "ui_formations=$UiFormations", "ui_debordement=$UiDebordement", "diag_production=$DiagProduction", "ui_logement=$UiLogement", "ui_espions=$UiEspions", "ui_accord_quantites=$UiAccordQuantites", "ui_accord_luxes=$UiAccordLuxes", "ui_avancement=$UiAvancement", "ui_rendements=$UiRendements", "tours_production=$ToursProduction", "ui_charges=$UiCharges", "ui_routes=$UiRoutes", "ui_notifications=$UiNotifications", "ui_bandeau=$UiBandeau", "ui_politiques=$UiPolitiques", "ui_rapports=$UiRapports", "ui_ressources_equipe=$UiRessourcesEquipe", "equipes_presets=$EquipesPresets", "profil_zones=$ProfilZones", "garde_messages=$GardeMessages", "cache_assets=$CacheAssets", "gc_en_lot=$GcEnLot", "bdd_gardee=$BddGardee", "textes_gardes=$TextesGardes", "vsync_chargement=$VsyncChargement", "remap_leger=$RemapLeger", "pool_cessions=$PoolCessions", "pool_pauses=$PoolPauses", "pool_attente_fin=$PoolAttenteFin", "journal_chokepoints=$JournalChokepoints", "delaunay_rapide=$DelaunayRapide", "relecture_fidele=$RelectureFidele", "creation_sur_place=$CreationSurPlace", "config_gardee=$ConfigGardee", "pause_fin_chargement=$PauseFinChargement", "controle_compact=$ControleCompact", "reparations_compressees=$ReparationsCompressees"
Write-Host "Proxy installé dans $bin (actif $Actif, mode $Mode, portée $Portee, ameliorations $Ameliorations, rendements $Rendements, wmd_accel $WmdAccel, ui_nouveautes $UiNouveautes, ui_boutons $UiBoutons, ui_recentrage $UiRecentrage, ui_journal $UiJournal, ui_mesure_epingles $UiMesureEpingles, ui_mesure_mouvements $UiMesureMouvements, ui_diag_accords $UiDiagAccords, depart_signaux $DepartSignaux, ui_epingles $UiEpingles, ui_carte_entiere $UiCarteEntiere, ui_merveilles $UiMerveilles, ui_banniere_annuler $UiBanniereAnnuler, ui_reduction_quartiers $UiReductionQuartiers, ui_formations $UiFormations, ui_debordement $UiDebordement, diag_production $DiagProduction, ui_logement $UiLogement, ui_espions $UiEspions, ui_accord_quantites $UiAccordQuantites, ui_accord_luxes $UiAccordLuxes, ui_avancement $UiAvancement, ui_rendements $UiRendements, tours_production $ToursProduction, ui_charges $UiCharges, ui_routes $UiRoutes, ui_notifications $UiNotifications, ui_bandeau $UiBandeau, ui_politiques $UiPolitiques, ui_rapports $UiRapports, ui_ressources_equipe $UiRessourcesEquipe, equipes_presets $EquipesPresets, profil_zones $ProfilZones, garde_messages $GardeMessages, cache_assets $CacheAssets, gc_en_lot $GcEnLot, bdd_gardee $BddGardee, textes_gardes $TextesGardes, vsync_chargement $VsyncChargement, remap_leger $RemapLeger, pool_cessions $PoolCessions, pool_pauses $PoolPauses, pool_attente_fin $PoolAttenteFin, journal_chokepoints $JournalChokepoints, delaunay_rapide $DelaunayRapide, relecture_fidele $RelectureFidele, creation_sur_place $CreationSurPlace, config_gardee $ConfigGardee, pause_fin_chargement $PauseFinChargement, controle_compact $ControleCompact, reparations_compressees $ReparationsCompressees) ; chargé par le proxy de démarrage (startup_proxy/install.ps1)."
Write-Host "Journal : $env:LOCALAPPDATA\Civ6RolloverProxy\RolloverProxy.log"
