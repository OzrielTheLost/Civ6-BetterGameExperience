# Sommaire technique

Index du dépôt pour les développeurs : les proxys, leurs détours et les analyses qui les ont motivés.
Pour les joueurs : [README.md](README.md) (anglais) ou [README.fr.md](README.fr.md) (français).
Changements : [CHANGELOG.md](CHANGELOG.md) et ses traductions dans [changelog/](changelog/fr.md).

Modding de Civilization VI par DLL : un proxy de `GameCore_XP2_FinalRelease.dll` qui pose des
détours dans GameCore et dans l'exe, et les analyses qui l'ont motivé. Séparé de Civ6SimSolver
(le solveur hors partie) le 2026-10-30, avec l'historique des fichiers concernés.

Aucun fichier du jeu n'est remplacé, et Steam ne retire donc pas les proxys :
- le proxy de démarrage est posé à côté de l'exe sous le nom `winmm.dll`, une DLL de Windows que
  l'exe importe ;
- il fait charger le proxy de GameCore, `BGD_GameCore_XP2.dll`, à la place de l'original.

- [proxy](proxy/README.md) : la DLL proxy (Rust), son installation et ses réglages
  (`rollover_proxy.cfg`) ;
- [startup_proxy](startup_proxy/README.md) : le proxy de démarrage (`winmm.dll`) : chargement du
  proxy de GameCore, onglet d'options, salon multijoueur, notification de mise à jour, bouton
  « Signaler un bug » du menu Échap, garde des messages réseau contre le gel à la déconnexion
  d'un joueur ; [rapport_worker](rapport_worker/README.md) : le relais
  Cloudflare qui reçoit les rapports et les publie dans le forum Discord, et
  [ANALYSE.md](rapport_worker/ANALYSE.md) : récupérer un rapport (`rapports.ps1`) et l'analyser ;
- [updater](updater/README.md) : l'installeur `BetterGameExperience_V<version>.exe` et l'installeur
  Linux (même crate, [Linux](updater/README.md#linux-proton), [install.sh](install.sh)), et [release](release/README.md) :
  le manifeste signé des releases ;
- [rollover](rollover/README.md) : mesure du passage de tour (capture WPR, lecteur ETL, analyse) et
  [cascade d'une déclaration de guerre](rollover/cascade_guerre.md) ;
- [nuke](nuke/README.md) : animation des WMD (trace Frida, mod artdef, accélération dans le proxy) ;
- [ui_strike](ui_strike/README.md) : boutons d'attaque des bannières, patchés depuis le proxy ;
- [production_turns](production_turns/README.md) : compteur de tours de production qui ignore les
  bonus plats de gouvernement (fascisme), corrigé dans le proxy ;
- [modificateurs_production](modificateurs_production/README.md) : bonus de production d'unités en
  pourcentage (Ilkum, bonus de ville) qui retirent plus qu'ils n'ajoutaient, corrigé dans le proxy
  (correctif POL, contribution de Serianol étendue aux villes), et progression négative laissée à
  une unité que la file remplace par son amélioration (rapport BGE-FB6F10, correctif POL
  `progression_unites`, pas encore essayé en partie) ;
- [wonder_queue](wonder_queue/README.md) : merveille retirée de la file de production après deux
  échanges, rattrapée par l'interface du proxy sans désynchro ;
- production dans l'interface du proxy (voir [proxy/README.md](proxy/README.md)) : clic droit
  sur la production en cours (onglet Production) et sur l'icône du bandeau de ville pour la
  retirer, badge des quartiers en réduction, production en réserve (débordement) sur le bandeau,
  régiment ou armée sur le bouton principal d'une unité quand la ville peut les former ;
- [empire_yields](empire_yields/README.md) : rendements d'empire du bandeau figés après un gouverneur ou
  un personnage illustre, rafraîchis par le proxy sans désynchro ;
- [map_pins](map_pins/README.md) : lag des épingles de carte en multijoueur, reconstructions inutiles
  retirées par l'interface du proxy ;
- [minimap](minimap/README.md) : minimap et caméra bornées aux cases révélées (d'où les épingles aux
  bords de la carte), étendues à la carte entière dès le début par le proxy ;
- [citoyens](citoyens/README.md) : choix des cases travaillées qui préfère une 2/1 à une 2/2,
  corrigé dans le proxy (premier correctif POL, actif si tous les joueurs ont le proxy) ;
- [mods_ui](mods_ui/README.md) : mods d'interface du Workshop (Better Report Screen, Extended Policy
  Cards, TopPanel Extension Pro, NotificationClear, Better Builder Charges Tracking, Team Resource
  Visibility Sharing) repris dans le
  proxy, corrigés (RMA) et prioritaires sur le mod ; tours restants des routes commerciales
  et or de Poundmaker dans l'écran de choix des routes ;
- [pantheon](analyses/pantheon/README.md) : joueur désigné pour le panthéon, égalités et restriction d'un tour
  (analyse statique) ;
- [cites_etats_production](analyses/cites_etats_production/README.md) : bonus de production des
  cités-États (−50 % partout, +200 % bâtisseurs, murailles et unités militaires sous 10 unités,
  +500 % port et quartier de spécialité) relevés dans les données du jeu ;
- [congres](congres/README.md) : congrès mondial en multijoueur, triplets divergents, tours passés et
  votes ignorés ; retour au vote après la fin de tour (correctif POL, pas encore essayé en
  partie) ;
- [espions](analyses/espions/README.md) : chances de succès annoncées sans le contre-espion du défenseur, et
  succès avec fuite comptés comme des succès (analyse statique) ; [plan](analyses/espions/plan_affichage.md),
  implémenté par `ui_espions` (chance affichée qui compte l'évasion)
  d'un affichage qui compte la fuite réussie (pas encore implémenté) ;
- [lobby](analyses/lobby/README.md) : création du salon multijoueur, format de la config, presets MPH
  réappliqués par chaque machine, et swaps d'emplacement (réseau compris, courses pendant une arrivée) ;
  hook Frida et décodeur de config (analyse statique) ; créer et rejoindre un salon depuis un site
  de draft par des liens `civ6bge://` ([hook_externe](analyses/lobby/hook_externe.md), conception),
  et la sonde Steam qui doit en fournir le lien du salon ([sonde_steam](analyses/lobby/sonde_steam.md),
  conception) ;
- [chargement](analyses/chargement/README.md) : temps de chargement d'une partie (salon, reprise,
  remap de MPH), ventilé par phases et par piles CPU (capture du 2026-11-16) : reconstruction de la
  base, test d'existence des assets, génération de carte, terrain 3D ; leviers classés ; étape de
  configuration gardée et fin de chargement sans pause aux rechargements (`config_gardee`,
  `fin_chargement`, voir [startup_proxy](startup_proxy/README.md)) ;
- [personnages_illustres](analyses/personnages_illustres/README.md) : ville d'arrivée d'un personnage
  illustre (ville la plus peuplée avec le district de la classe, port pour l'amiral) (analyse statique) ;
- [teleportation](analyses/teleportation/README.md) : téléportation vers une ville au départ d'un district
  pour une unité navale (correctif POL) ;
- [littoral](analyses/littoral/README.md) : ville côtière qui ne peut plus produire ni acheter de
  navire jusqu'au rechargement, et correctif POL proposé (analyse statique) ;
- [garde_messages](analyses/garde_messages/README.md) : revue de la garde des messages réseau contre
  le gel à la déconnexion d'un joueur (branche `yodha-desync-issue`, corrigée et mergée), points
  Ghidra vérifiés (lecture des drapeaux juste), reste à essayer en partie ;
- [passage_de_tour_reseau](analyses/passage_de_tour_reseau/README.md) : passages de tour longs
  après le retour d'un joueur qui ne se resynchronise jamais, débit réseau fixé par la couche P2P
  de Steam (pas de limiteur dans le jeu), et quatre pistes : cache des hachages de l'hôte au
  contrôle de synchro, resynchro générale au-delà d'un seuil, morceaux plus gros (POL), nouvelle
  pile Steam (analyse statique et journaux) ;
- défauts d'interface corrigés dans le proxy (émissaires, Entrée et zone de déplacement confirmés en
  partie ; raccourcis et colon encore à confirmer) :
  [raccourcis](analyses/raccourcis/README.md) coupés en cours de partie,
  [Échap sur l'écran des émissaires](analyses/emissaires_echap/README.md),
  [émissaires en attente](analyses/emissaires_reinit/README.md) effacés par un rafraîchissement,
  [lentille du colon](analyses/filtre_colon/README.md) vidée par une ville fondée,
  [Entrée](analyses/raccourci_entree/README.md) active une fois retirée des touches,
  [zone de déplacement](analyses/quartier_capture_mouvements/README.md) sur un quartier ennemi ;
- [unites_superposees](analyses/unites_superposees/README.md) : deux unités sur la même case après
  un déplacement (analyse statique, détour POL proposé, pas encore corrigé) ou un échange d'unités
  (rapport BGE-DAA7E7, correctif POL, pas encore essayé en partie) ;
- [huttes_invisibles](analyses/huttes_invisibles/README.md) : villages tribaux invisibles après un
  rechargement, causés par le correctif « améliorations mémorisées » de la 0.14.0 (rapports
  BGE-2C7D19, BGE-E8B107, BGE-93D8D4 ; analyse statique, fonctions retrouvées sur .58 et .74, pas
  encore corrigé) ;
- [gamecore_2024](analyses/gamecore_2024/README.md) : GameCore du 2024-06-26 refusé avec l'exe
  1.0.12.58 depuis la 0.14.0 (aucun correctif posé, signaux `.bgd_` visibles dans le chat), et
  correctifs POL annoncés à tort à la première partie ; même code que celui de la .58, accepté et
  prédit par le salon (corrigé en local, pas encore publié) ;
- [empilement_combat](empilement_combat/README.md) : unités empilées en excédent retirées du soutien
  et du contournement (correctif POL, essayé en partie avec des unités terrestres) ;
- [vision_cites_etats](vision_cites_etats/README.md) : vision des unités d'une cité-État perdue quand
  on en reprend la suzeraineté après une guerre (surtout en Teamer), listes de partage suspendu
  laissées par la paix (correctif POL, essayé sur une sauvegarde) ;
- [spectateurs](spectateurs/README.md) : spectateurs de BSM hors du tourisme et du vote du congrès,
  qu'ils peuvent toujours consulter (correctif POL) ;
- [depart_tour](depart_tour/README.md) : départ de tour simultané pour tous (anti first/last move),
  option de partie « No First/Last moves (BGE) » (départ simultané, fin de tour donnée par
  l'hôte, essayés en partie), synchro de tour de MPH coupée ;
- [textes](textes/README.md) : textes en jeu et de l'installeur, traduits dans les 11 langues de BBG
  (un fichier XML par langue, au format de Civ6), et messages du chat affichés dans la langue de
  chacun ;
- [netcode](netcode/README.md) : reconnexions et boucles de désynchro (hooks Frida, empreintes), analyse dans
  [docs/netcode](docs/netcode/README.md) ; archives désynchronisées réparées sur place par l'hôte
  (`reparation_synchro`), données renvoyées par l'hôte relues à l'identique chez le client
  (`relecture`, `relecture_sur_place`), objets présents d'un seul côté créés ou retirés sur place
  (`creation_sur_place`, avec `places_libres` et `numeros_serie`), loyauté des villes comparée (`loyaute`), partie rechargée identique à la
  partie en cours (`unites_promises`, `partie_chargee`, correctifs POL) ;
- [macos](analyses/macos/README.md) : portage macOS, binaires du jeu inspectés (Mach-O universels,
  hardened runtime, GameCore chargé par `dlopen`) et essai de patch du code sur les machines macOS
  de la CI (passe, mais SIP y est désactivé : à refaire sur un Mac ordinaire) ;
- [epic](analyses/epic/README.md) : version Epic Games (1.0.12.54, transport EOS seul), correctifs
  réseau qui s'y retrouvent ou non, tables d'adresses de ce build et détection d'une installation
  Epic par l'installeur ;
- [docs/gamecore_xp2](docs/gamecore_xp2/README.md) : carte des fichiers source de GameCore_XP2.

## Installation

Prérequis : Rust (`stable-x86_64-pc-windows-gnu` suffit ; l'installeur de la release est compilé
par `stable-x86_64-pc-windows-msvc`, voir [updater/README.md](updater/README.md)), Python 3.10+.

```bash
python -m venv .venv
.venv/Scripts/python.exe -m pip install frida capstone numpy
```

Les commandes des README se lancent depuis la racine du dépôt.

## Tests continus

[ci.yml](.github/workflows/ci.yml), à chaque push et pull request, sans secret : `cargo test` des
trois crates sur Windows (proxy et startup_proxy avec et sans la feature `diag`), les tests Lua
(`lua5.4 proxy/tests/test_*.lua`, `startup_proxy/tests/test_*.lua`, `textes/test_textes.lua`,
depuis la racine), ceux du [relais des rapports](rapport_worker/README.md#tests) et
`textes/gen_textes.py --check --strict`. Les tests Lua qui lisent des fichiers du jeu les cherchent
dans le dossier Steam par défaut (ou le chemin passé en argument) et sont sautés sans eux
(« test sauté ») : la CI ne les exécute pas, ils restent à lancer sur une machine qui a le jeu.

## Binaires des versions prises en charge

`binaires_jeu/<version>/` (ignoré par git, à garder en local) : les exe DX11/DX12, les DLL de
`Base\Binaries\Win64Steam` et `GameCore_XP2_FinalRelease.dll` de chaque version du jeu prise en
charge, pour vérifier une nouvelle fonctionnalité sur toutes. Au 2026-11-23 : 1.0.12.58 (complet),
`1.0.12.58_gamecore_2024-06-26` (le GameCore du 2024-06-26, même code que celui de la .58, voir
[gamecore_2024](analyses/gamecore_2024/README.md)), 1.0.12.72 (exe DX12 seul, gardé pour
mémoire : version plus prise en charge depuis le 2026-11-23), 1.0.12.74 (complet, copié du jeu
installé). Les tests Rust des deux
proxys lisent les exe par `CIV6_EXE_58_DIR` et `CIV6_EXE_74_DIR` (par défaut, le
jeu installé pour la 1.0.12.74) et sautent une version absente ; `check_hooks.py` prend le GameCore
en argument :

```powershell
$env:CIV6_EXE_58_DIR = "$PWD\binaires_jeu\1.0.12.58"
cargo test --release --manifest-path startup_proxy\Cargo.toml
python proxy\tests\check_hooks.py proxy\target\release\BGD_GameCore_XP2.dll binaires_jeu\1.0.12.58\GameCore_XP2_FinalRelease.dll $env:TEMP\ch58
```
