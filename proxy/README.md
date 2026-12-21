# Proxy de GameCore : regroupement des instantanés de villes

Prototype de la piste 1 de [cascade_guerre.md](../rollover/cascade_guerre.md). Pendant une cascade de
déclarations de guerre, le jeu refait l'instantané de toutes les villes des belligérants à chaque
déclaration : environ 2 900 instantanés pour 61 villes au tour 79, soit 2,2 s. Le proxy n'en fait plus
qu'un par couple (événement, joueur), à la fin de la cascade.

## Principe

- **À côté de l'original.** Le proxy est posé dans `DLC\Expansion2\Binaries\Win64` sous le nom
  `BGD_GameCore_XP2.dll`, à côté de `GameCore_XP2_FinalRelease.dll`, qui n'est pas touché. Le nom
  de la DLL vient de `Expansion2.modinfo`, l'exe ne le contient pas. Quand l'exe la charge, par
  `LoadLibraryW` ou `LoadLibraryA`, le proxy de démarrage (`winmm.dll`, voir
  [startup_proxy](../startup_proxy/README.md#le-chargement-du-proxy-de-gamecore)) lui donne ce
  proxy à la place. Aucun fichier du dépôt Steam n'est remplacé : une vérification des fichiers ou
  une mise à jour du jeu ne retire pas le proxy. Les noms sont dans [src/noms.rs](src/noms.rs),
  communs aux proxys et à l'installeur.
- **Jusqu'à la v0.3.0**, le proxy prenait le nom de l'original, renommé
  `GameCore_XP2_FinalRelease_orig.dll`. Steam remettait l'original à chaque vérification des
  fichiers ou mise à jour, y compris celle qu'il traite avant de télécharger un mod du Workshop en
  rejoignant un salon. L'installeur et `install.ps1` remettent ces anciennes installations en place.
- **Relais.** Le proxy relaie les 157 exports de l'original sous les mêmes noms, noms C++ décorés
  compris. La table `src/exports.rs` est générée par `gen_exports.py`. L'exe n'utilise que
  `DllCreateGameContext`, `DllDestroyGameContext` et `EXP_GetTelemetrySessionHash`, qu'il récupère
  par nom ; les 154 autres (API Lua de Havok) ne sont importés par aucun binaire du jeu. Le relais
  générique à 8 entiers ne transmet pas les arguments flottants, ce qui est sans effet pour ces 3
  fonctions.
- **Chargement de l'original.** Au premier appel relayé (`DllCreateGameContext`, hors du verrou du
  chargeur), le proxy charge l'original sous son vrai nom, à côté de lui (son propre chargement
  ne passe pas par le détour de l'exe), et vérifie octet par octet les deux sites. S'ils
  correspondent, il pose ses détours ; sinon, il ne patche rien et le note dans le journal.
- **Les deux détours :**
  - `1802a1f90` (DeclareWar) : un compteur de profondeur repère la cascade, rattachée au thread qui
    l'a ouverte. Le test `cmp edx,-1 / jz` du prologue est refait dans le détour, puisqu'un saut
    relatif ne se recopie pas.
  - `180072f80(événement, joueur)` : pendant la cascade, l'appel est noté au lieu d'être exécuté.
    À la sortie de l'appel le plus externe, chaque couple est rejoué une fois, dans l'ordre de
    première apparition, donc sur l'état final.
- **Déchargement.** Si le jeu décharge le proxy alors que l'original reste en mémoire, le proxy y
  remet les octets d'origine. Pour la même raison, l'état de cascade est un statique et non un
  `thread_local!`, dont les destructeurs survivraient au déchargement.
- **Pourquoi c'est sans risque pour la synchronisation.** L'instantané ne fait que lire l'état de jeu
  (vérifié dans la note), et sa réserve n'est lue par aucun code de règles. Différer ces instantanés
  ne change que le moment où l'interface reçoit ses mises à jour de villes.

### Pistes écartées

Les deux premiers prototypes se plaçaient à côté de l'exe, sous le nom d'une DLL système qu'il
importe :
- **`version.dll`** n'a jamais été chargé. L'exe démarre avec le moteur de compatibilité de Windows
  (`apphelp.dll`, `AcGenral.DLL`), qui importe `VERSION.dll` depuis System32 avant que l'exe ne
  résolve ses imports. Le module déjà chargé sous ce nom est réutilisé.
- **`dxgi.dll`** a bien été chargé, mais n'a pas réussi à charger la vraie `dxgi.dll` de System32.
  Le jeu a alors affiché « aucune carte graphique compatible » (`Renderer.log` :
  `Failed to create DXGI factory. Error: 0x80004001`).

Le proxy de GameCore évite toute interaction avec Windows et le graphisme. Et un échec reste
limité au lancement d'une partie Gathering Storm : le menu principal utilise `GameCore_Base`. Le
point d'entrée à côté de l'exe est désormais `winmm.dll`, que le moteur de compatibilité ne
précharge pas, et qui ne touche pas au graphisme.

## Modes

**Interrupteur général** : `actif=on|off` (`install.ps1 -Actif`, on par défaut). Avec `off`, le
proxy reste installé, charge l'original et relaie ses exports, mais ne pose aucun détour : le jeu se
comporte comme sans proxy (journal : `proxy désactivé (actif=off) : aucun détour posé`). Les autres
réglages restent dans le fichier, pour la réactivation. C'est aussi le premier réglage de l'onglet
BetterGameExperience, qui grise alors les autres.

Le mode se règle dans `rollover_proxy.cfg`, à côté de la DLL, par une ligne `mode=…` :

| mode | effet |
|---|---|
| `coalesce` (défaut) | regroupe les instantanés |
| `count` | pose les détours, ne change rien, compte et chronomètre les cascades |
| `off` | aucun détour |

Les autres réglages (`portee`, `ameliorations`, `rendements`, `wmd_accel`, `ui_*`,
`tours_production`) sont décrits plus bas, avec leur détour, et ceux des mods d'interface repris dans
[Mods d'interface repris](#mods-dinterface-repris). Ils se changent aussi en jeu, dans
l'onglet **BetterGameExperience** de l'écran d'options, qu'ajoute le proxy de démarrage
([startup_proxy](../startup_proxy/README.md)). **Tout nouveau réglage doit y figurer** : le test
`cles_communes_avec_le_proxy` (startup_proxy) le vérifie.

**Journal** : `%LOCALAPPDATA%\Civ6RolloverProxy\RolloverProxy.log`, hors du dossier `Logs` du jeu.
On y trouve :
- `proxy chargé dans <exe>`, au premier appel relayé ;
- une ligne au chargement de l'original, qui dit si les détours sont posés ;
- une ligne par cascade :

```
cascade mode=Count declarewar=358 profondeur_max=… instantanes_demandes=… uniques=… cascade_ms=… rejeu_ms=… joueurs=[…]
```

## Compiler, tester, installer

```bash
cd proxy && cargo build --release
```

**Régénérer la table des exports**, après une mise à jour du jeu :

```bash
.venv/Scripts/python.exe -I proxy/gen_exports.py "<jeu>\DLC\Expansion2\Binaries\Win64\GameCore_XP2_FinalRelease.dll" proxy/src/exports.rs
```

**Test hors jeu.** Il vérifie :
- les exports, identiques à ceux de l'original, plus les quatre du proxy (dont `BgdVersion`) ;
- le chargement de l'original et la lecture de la configuration ;
- les sauts écrits aux deux sites ;
- la remise des octets d'origine au déchargement.

L'original refuse de s'initialiser hors du jeu : le test le projette d'abord sans initialisation,
et le proxy récupère ce module tel quel.

```bash
.venv/Scripts/python.exe -I proxy/tests/check_hooks.py <proxy compilé> <GameCore_XP2_FinalRelease.dll d'origine> <dossier temporaire>
```

**Installation**, jeu fermé. Le script :
- remet en place une installation de la v0.3.0 ou d'avant (l'original sous `_orig`), et retire un
  `_orig` périmé à côté d'un original remis par Steam ;
- copie le proxy sous le nom `BGD_GameCore_XP2.dll`, et `rollover_proxy.cfg` ;
- retire les anciens prototypes posés à côté de l'exe.

Le proxy n'est chargé que si le proxy de démarrage est installé aussi
(`startup_proxy/install.ps1`). `-Uninstall` retire le proxy et ses réglages. Une vérification des
fichiers ou une mise à jour du jeu par Steam ne touche à rien.

```bash
powershell -ExecutionPolicy Bypass -File proxy/install.ps1 -Mode count
```

```bash
powershell -ExecutionPolicy Bypass -File proxy/install.ps1 -Uninstall
```

## Protocole de mesure en jeu

On part de `AutoSave_0078`, dont le passage au tour 79 déclenche la cascade, et on répète ce qui
suit pour chaque mode, en relançant le jeu entre deux modes :

1. Installer le proxy dans le mode voulu.
2. Charger `AutoSave_0078` et finir le tour sans rien jouer (en option, avec `capture.ps1` pour une
   trace WPR).
3. Au tour 79, finir encore le tour sans rien jouer. Copier de côté `AutoSave_0080.Civ6Save`, qui
   contient l'état après tout le tour 79.
4. Relever la ligne `cascade` du journal du proxy, et la durée du passage dans
   `net_message_debug.log` (`analyze.py`).

Les comparaisons à faire :

| comparaison | ce qu'elle montre |
|---|---|
| `count` contre `coalesce` | le gain : `cascade_ms`, et le nombre d'instantanés demandés pour 586 déclarations, qui dit si une déclaration rafraîchit un joueur ou deux |
| deux passages en `off` | si le jeu est reproductible : les deux `AutoSave_0080` sont-elles identiques à l'octet près ? |
| `off` contre `coalesce` | si les sauvegardes sont identiques. Ce test n'a de sens que si la comparaison précédente l'est déjà, sans quoi il faut comparer le contenu décodé, pas les octets |

## Résultats (27 octobre 2026, `AutoSave_0078` → tour 80)

**Gain.** Au passage au tour 79, la cascade compte 358 appels à DeclareWar et 1 172 instantanés
demandés, pour 17 couples (événement, joueur) différents, tous sur le même événement
`0x7dddaff1`. Une déclaration rafraîchit donc environ 3,3 joueurs, pas seulement les deux
belligérants.

| partie | mode | cascade | dont rejeu | passage de tour (à la seconde) |
|---|---|---|---|---|
| solo | count | 2 946 ms | – | 8 s |
| solo | count | 2 830 ms | – | 8 s |
| en ligne | count | 2 878 ms | – | – |
| solo | coalesce | 528 ms | 48 ms | 6 s |
| solo | coalesce | 513 ms | 48 ms | 6 s |
| en ligne | coalesce | 560 ms | 49 ms | 7 s, contrôle de synchronisation compris |

La cascade perd environ 2,4 s, soit 82 %. Un instantané coûte environ 2,1 ms pendant la cascade,
et 2,8 ms au rejeu, sur l'état final. Les petites cascades du tour 80 (1 à 4 déclarations) pèsent
quelques ms.

**État de jeu inchangé, en solo.** On a comparé les `AutoSave_0080` décompressées (29,6 Mo) de
deux parties count et de deux parties coalesce :
- **Elles se regroupent en deux familles sans rapport avec le mode**, distantes d'environ
  38 600 octets : {count 1, coalesce 2} et {count 2, coalesce 1}. Ce qui les sépare, c'est le
  hasard des IA au rechargement : un bloc de 55 Ko, et l'ordre `UNIT_SETTLER` / `UNIT_BUILDER`
  dans 6 listes.
- **Environ 2 600 octets d'écart restent dans une même famille.** Ce sont surtout des identifiants
  qui augmentent de 9 à chaque partie, quel que soit le mode.
- **Le test décisif :** aucun octet n'est identique dans les deux parties d'un même mode et
  différent entre les deux modes.

**Synchronisation en ligne.** On a joué à deux, l'hôte avec le proxy, l'invité sans. À chaque fin
de tour, l'invité envoie les sommes de contrôle de ≈ 9 350 archives d'état (`NetGameSyncCheck`).
L'hôte répond `NetSyncSnapshot : numDeltaArchives=0`, y compris à la fin du tour 79, qui couvre
l'état d'après la cascade. Aucune désynchronisation, et le salon a accepté la DLL modifiée.
**Le proxy n'a pas besoin d'être installé chez tout le monde.** Mais chaque client calcule le
passage de tour de son côté, donc seuls ceux qui ont le proxy gagnent du temps.

## Deuxième détour : `180260720`, amélioration constructible

[src/improvements.rs](src/improvements.rs). La fonction répond à « ce joueur peut-il construire
cette amélioration ? ». Pour retrouver les traits qui interdisent une amélioration, elle parcourt une
liste de la base de règles et compare chaque nom par `strcmp`. Le détour refait le même calcul en
appelant les mêmes fonctions de l'original, dans le même ordre, mais remplace ce parcours par une
table « amélioration → traits » remplie au premier appel. La table est refaite si la liste change
d'adresse ou de taille.

Réglage : une ligne `ameliorations=off|count|verify|fast|quiet` dans `rollover_proxy.cfg`
(`install.ps1 -Ameliorations …`). Le mode `verify` calcule les deux versions, rend celle de
l'original et compte les écarts. `quiet` fait comme `fast`, mais sans compteur, sans chronomètre ni
journal : c'est le mode pour jouer, et le défaut. Journal : une ligne `ameliorations …` par rafale d'appels, écrite au
premier appel qui suit une seconde de pause.

Mesures sur `AutoSave_0078` → tour 80, avec `mode=coalesce`. Les durées additionnent tous les
threads :

| mode | appels | durée cumulée | par appel | écarts | passages 79 / 80 |
|---|---:|---:|---:|---:|---|
| `verify` | 4,45 M + 4,44 M + 4,27 M | 13,2 s | 0,99 µs | **0** | 6 s / 6 s |
| `count` | 13 166 324 | 11 009 ms | 0,84 µs | – | 6 s / 6 s |
| `fast`, première version | 13 166 078 | 4 380 ms | 0,33 µs | – | 5 s / 4 s |
| `verify`, deuxième version | 13 252 977 | 11,6 s | 0,89 µs | **0** | 6 s / 6 s |
| `fast`, deuxième version | 13 166 078 | **1 609 ms** | 0,12 µs | – | **5 s / 4 s** |

- **Le gain :** 9,4 s de CPU économisées en trois passages de tour, soit environ 3,1 s par passage,
  tous threads confondus. Les passages de tour, mesurés à la seconde près, gagnent 1 à 2 s.
- **La deuxième version.** Une capture WPR en mode `quiet` montrait 417 ms dans le proxy lui-même :
  le `RwLock` de la table était en contention, et un compteur de références (`Arc`) changeait à chaque
  appel, depuis 13 threads. S'y ajoutaient 253 ms de `1802209a0`, la recherche dichotomique de la
  civilisation et du dirigeant, que l'original refait à chaque trait trouvé. La table est maintenant
  lue sans verrou : entrées jamais libérées, publiées par pointeur atomique. La civilisation et le
  dirigeant sont mémorisés par joueur, revérifiés à chaque appel par l'adresse de la configuration du
  joueur. Les mémoires sont abandonnées à chaque `DllCreateGameContext`.
- **Ce qui reste dans les 0,12 µs :** les prérequis de technologie et de dogme, les deux lectures du
  compteur de performance du mode `fast`, et l'entrée dans le détour.
- **Le volume d'appels :** environ 4,4 millions par passage de tour. Les appelants (rendements de
  quartier, évaluation de l'IA) posent sans cesse la même question. Ce serait la cible suivante,
  mais une mémorisation par (joueur, amélioration) devrait être invalidée chaque fois qu'une
  technologie ou un dogme change.

## Troisième série : instantané diplomatique, portée « message », rendements des cases

Trois chantiers menés ensemble, chacun avec son réglage et sa boucle count → verify → remplacement.

**1. Instantané diplomatique** (`1800b7630(événement, joueur)`, `Cache_Player_Diplomacy`).
- Pour un joueur, il relit une quinzaine d'accesseurs diplomatiques envers chaque autre joueur.
  Il appelle aussi `1801d02d0`, qui construit à chaque fois les infobulles traduites (jusqu'à
  9 `Localization::Lookup`).
- Coût : 355 des 480 ms qui restaient dans la cascade du tour 79 (capture quiet).
- Les 13 accesseurs décompilés ne font que lire l'état de jeu. La réserve `DAT_180b8bc10` n'est
  référencée que par `Cache_Player_Diplomacy` et par l'initialisation statique.
- Il est regroupé avec l'instantané des villes, dans la même liste, au même moment.

**2. Portée `message`** (`portee=cascade|message`, `-Portee`, `message` par défaut).
- En plus de DeclareWar, une passe de `18004afc0` (Game_Processor, appelée par `18063e2e0` pour
  chaque message `GameUpdate`) ouvre une portée.
- Les instantanés demandés hors cascade (gouverneurs, ressources, accords, fin de tour : ≈ 430 ms
  de villes) sont alors regroupés aussi.
- La portée se ferme avant `18007bbe0`, qui expédie les caches à l'interface.
- Une cascade imbriquée dans une passe est journalisée avec la passe entière.
- Les autres passes forment une ligne `passes …` par rafale (une seconde sans passe).

**3. Rendements des cases** (`18037ec60`, Rules_Yield, `rendements=off|count|verify|fast|quiet`,
`-Rendements`, `quiet` par défaut) : [src/rendements.rs](src/rendements.rs).
- **Ce que fait la fonction.** Elle lit la case, ses 6 voisines et des tables de règles, en entiers.
  C'est la feuille la plus chaude de l'évaluation des IA : ≈ 150 ms par passage, surtout dans les
  tâches parallèles de CityBuild et Homeland.
- **Quand on mémorise.** Seulement pendant `1804a16e0`, l'attente des tâches de l'IA. Le thread
  GameCore n'y fait qu'exécuter des tâches, et le moteur interdit d'y modifier l'état
  (`IsProcessingAi`).
  - Chaque attente ouvre une génération neuve.
  - Seule une vraie case de la carte sert de clé : la case doit être celle que la carte rend pour
    ses coordonnées.
- **Le remplacement de l'attente.** Le prologue de `1804a16e0` contient un `lea` relatif à RIP. Le
  détour la remplace donc entièrement : il refait l'appel à `EXP_JobManager_Wait`, la remise à zéro
  de `+0x38ac` et la notification au moteur.
- **Le journal.** Une ligne `rendements …` par rafale : appels, dont pendant l'attente, sur une vraie
  case (`cases_carte`), trouvés en mémoire, et écarts (en `verify`).

**Protocole.** Même départ qu'avant : `AutoSave_0078` → tour 80, sans rien jouer.

| étape | installation | à relever |
|---|---|---|
| mesure | `-Mode count -Portee message -Ameliorations quiet -Rendements verify` | lignes `cascade`, `passes` (demandés contre uniques) et `rendements` (`trouves`, `ecarts` = 0 ?), `AutoSave_0080` |
| remplacement | `-Mode coalesce -Portee message -Ameliorations quiet -Rendements fast` | durées de passage, `AutoSave_0080` comparée à celle de la mesure (`compare_saves.py`), puis contrôle de synchronisation en ligne |

## Quatrième détour : accélération de l'animation des WMD

[src/wmd.rs](src/wmd.rs), réglage `wmd_accel=<facteur>|off`, 20 par défaut (`-WmdAccel`). Il ne
touche pas au passage de tour. Contexte et mesures : [nuke/README.md](../nuke/README.md).

- **Le but.** La visualisation d'un nuke (`CombatVisBegin` → `CombatVisEnd`) dure 11 à 12 s et
  retient toutes les autres animations. Pendant cette seule visualisation, le proxy multiplie
  l'échelle de temps de l'affichage (App+0x559c, celle de la commande de console `timescale`) :
  ×20 la ramène à environ 0,6 s, la durée d'un combat d'unités.
- **Sans effet sur la partie.** GameCore et le minuteur de tour comptent en
  QueryPerformanceCounter et ne voient pas cette échelle. Rien ne part sur le réseau : chaque
  joueur qui a le proxy accélère son propre affichage.
- **La condition.** Une frappe a été calculée par le thread GameCore pendant la vidange de sa file
  (`180158af0` ou `180156ae0`, sous `1800372f0`), il y a moins de 3 s. La visualisation n'a qu'un
  membre, le tireur. Le joueur a activé le combat rapide (Options → Jeu, lu comme
  `UserConfiguration.IsQuickCombat` : `140119880(140118ca0())`). Sans combat rapide, le nuke garde
  sa vitesse d'origine.
- **Les détours de l'exe.** Ce sont les premiers posés hors de GameCore : les fonctions de
  diffusion de `CombatVisBegin` et `CombatVisEnd`. Leur prologue lit un pointeur relatif à RIP,
  que le trampoline relit en adressage absolu (`patch::install_at`).
- **DX12 et DX11.** Les deux exe sont compilés des mêmes sources, avec les mêmes fonctions à
  d'autres adresses. La table `EXES` donne un agencement par exe :

  | 1.0.12.74 | DX12 | DX11 |
  |---|---|---|
  | CombatVisBegin / End | `1400f0550` / `1400f05b0` | `1400ef630` / `1400ef690` |
  | configuration utilisateur, IsQuickCombat | `140118be0`, `1401197c0` | `1401180c0`, `140118ca0` |
  | objet application, échelle de temps | `[1412fb2c8]` + `0x559c` | `[1412c3c88]` + `0x557c` |

  La 1.0.12.58 est aussi dans `EXES`. Les adresses ont été retrouvées
  par les chaînes `SerialEvent::CombatVis*` (fonctions d'enregistrement), `IsQuickCombat` (sa
  closure Lua) et `timescale` (commande de console), et l'objet application par son constructeur
  (celui qui pose 1.0 à l'échelle de temps), dans [tests/wmd_sites.py](tests/wmd_sites.py). Chaque
  agencement porte le nom de sa version : le module ne garde que ceux de la version de l'exe, puis
  prend celui dont tous les octets vérifiés correspondent. Avec une autre version, il ne pose rien
  et le note dans le journal. Le test `wmd::tests::agencement_des_exe_installes` échoue alors : il
  faut relancer le script et ajouter un agencement à `EXES`.
- **Les garde-fous.** L'échelle d'origine revient à `CombatVisEnd`, ou au bout de 5 s. Elle revient
  aussi à chaque nouvelle partie et au déchargement du proxy.
- **Le journal.** Une ligne `wmd : visualisation accélérée` par frappe, puis
  `wmd : échelle rendue à 1 (fin de visualisation, … ms)`.

## Cinquième accroche : boutons d'attaque des bannières

[src/ui.rs](src/ui.rs). Analyse : [ui_strike/README.md](../ui_strike/README.md). Le proxy
modifie l'interface au moment où l'exe lit ses fichiers, sans mod ni rien à partager avec les autres
joueurs.

`ui_journal`, `ui_mesure_epingles` et `ui_diag_accords` sont des outils de diagnostic. Ils n'existent
que dans les builds locaux : la release est compilée sans la feature `diag`
(voir [release/README.md](../release/README.md#diagnostic)).

| réglage | défaut | effet |
|---|---|---|
| `ui_nouveautes=on\|off` (`-UiNouveautes`) | on | off : les ajouts d'interface absents du fichier sont coupés (`NOUVEAUTES_UI` et `nouveautes_coupees`, [src/lib.rs](src/lib.rs)). Quand le joueur confirme ce choix, l'onglet écrit la valeur de chaque ajout qui n'est pas encore dans le fichier. Seuls les ajouts livrés par les mises à jour suivantes y manquent donc, et ils arrivent désactivés. Sont des ajouts : `wmd_accel`, `ui_boutons`, `ui_carte_entiere`, `ui_banniere_annuler`, `ui_reduction_quartiers`, `ui_formations`, `ui_debordement`, `ui_logement`, `ui_accord_quantites`, `ui_accord_luxes`, `ui_avancement` et les mods d'interface repris. Les correctifs n'en sont pas (`ui_epingles`, `tours_production`, `ui_merveilles`, `ui_rendements`), ni `ui_recentrage`, dont « off » est le comportement de BGE. Un nouvel ajout d'interface réglable va dans `NOUVEAUTES_UI` et porte `nouveaute_ui = true` dans l'onglet ; sa valeur `off` doit être le jeu sans l'ajout. Un test du proxy de démarrage vérifie que les deux listes concordent |
| `ui_boutons=on\|off` (`-UiBoutons`) | on | boutons d'attaque (ville, campement) et de frappe nucléaire (silo) au-dessus des drapeaux d'unités ; `ConsumeMouse` sur les boutons nucléaires |
| `ui_recentrage=on\|off` (`-UiRecentrage`) | off | off : plus de recentrage de la caméra au clic sur ces boutons |
| `ui_journal=on\|off` (`-UiJournal`) | off | note chaque script Lua et chaque XML lus |
| `ui_epingles=on\|off` (`-UiEpingles`) | on | ajoute [src/ui_epingles_opti.lua](src/ui_epingles_opti.lua) à `MapPinManager.lua` et `MapPinListPanel.lua` : pas de reconstruction quand aucune épingle n'a changé, une lecture de `GetMapPins` par joueur et par reconstruction, liste fermée reconstruite à son ouverture (voir [map_pins](../map_pins/README.md)) ; test hors jeu : `lua proxy/tests/test_ui_epingles_opti.lua` |
| `ui_carte_entiere=on\|off` (`-UiCarteEntiere`) | on | [src/carte.rs](src/carte.rs) : minimap et caméra sur la carte entière dès le premier tour, sans épingles aux bords. Deux octets de l'exe (le `jnc` qui garde le rectangle des cases révélées devient deux `nop`), site trouvé par signature dans les exe DX12 et DX11, remis au déchargement du proxy. Purement local, sans effet en multijoueur (voir [minimap](../minimap/README.md)) ; test : `cargo test` (signature unique dans les deux exe) |
| `ui_merveilles=on\|off` (`-UiMerveilles`) | on | ajoute [src/ui_merveilles.lua](src/ui_merveilles.lua) à `ProductionHelper.lua` : une merveille retirée de la file par un échange est remise en tête par des commandes du jeu (rajout, puis échanges), rejouées à l'identique chez tous les joueurs, proxy ou non (voir [wonder_queue](../wonder_queue/README.md)) ; test hors jeu : `lua proxy/tests/test_ui_merveilles.lua` |
| `ui_banniere_annuler=on\|off` (`-UiBanniereAnnuler`) | on | ajoute [src/ui_banniere_annuler.lua](src/ui_banniere_annuler.lua) à `CityBannerManager.lua` (XP2 ou BSM) : un clic droit sur l'icône de production du bandeau d'une de ses villes retire l'élément en tête (`BUILD`, `VALUE_REMOVE_AT`, commande ordinaire du jeu) ; test hors jeu : `lua proxy/tests/test_ui_banniere.lua` |
| `ui_reduction_quartiers=on\|off` (`-UiReductionQuartiers`) | on | ajoute [src/ui_quartiers.lua](src/ui_quartiers.lua) à `ProductionPanel.lua` : badge « -40% » sur les quartiers dont le coût est réduit, modèle `COST_PROGRESSION_NUM_UNDER_AVG_PLUS_TECH`. Le badge suit le coût que le jeu a enregistré, lu en direct dans la table du joueur (`BGD_CoutQuartier`, posée par [src/debordement.rs](src/debordement.rs) : joueur `+ 0x6e8`, puis `+ 0x120`), et `BuildQueue:GetDistrictCost` à défaut. Ce dernier vient du cache de la file de la ville (`18006b860` → `1800fd620`), reconstruit seulement quand cette file change : après la pose d'un campus ailleurs, une ville déjà vue gardait l'ancien coût réduit (BGE-36E0D7). Coût lu comparé au coût plein recalculé comme `1803703c0` (escalade, avancement technos/dogmes, vitesse, `DistrictProductionRate` de l'ère de départ). GameCore ne recalcule ce coût (`1802c4f10`) que pour tous les types à une techno, un dogme ou une ville fondée, et pour le seul type concerné à la pose ou à l'achèvement d'un quartier : la règle recalculée à chaque instant annonçait des réductions que le jeu n'appliquait pas encore. Test hors jeu : `lua proxy/tests/test_ui_quartiers.lua` |
| `ui_formations=on\|off` (`-UiFormations`) | on | ajoute [src/ui_formations.lua](src/ui_formations.lua) à `ProductionPanel.lua` : dans la liste de production, le bouton principal d'une unité forme la plus haute formation que la ville peut former (armée, sinon régiment ; armada et flotte en mer), et le tiroir en dessous contient les formations inférieures, l'unité seule en dernier : l'inverse du jeu, qui demande d'ouvrir le tiroir par la petite flèche pour chaque régiment ou armée, alors qu'une ville qui les propose (École militaire, Port maritime) les forme 25 % moins cher. Le jeu remplit la ligne, puis ses contrôles sont rhabillés (nom et suffixe du jeu, tours, infobulle, progression, clic) ; les clics appellent `BuildUnit`, `BuildUnitCorps` et `BuildUnitArmy` du jeu, donc les mêmes commandes. Une formation désactivée (ressources manquantes) ne prend pas le bouton principal ; les listes d'achat (or, foi) et le tutoriel ne changent pas. Test hors jeu : `lua proxy/tests/test_ui_formations.lua` |
| `ui_logement=on\|off` (`-UiLogement`) | on | ajoute [src/ui_logement.lua](src/ui_logement.lua) à `CityBannerManager.lua` (XP2 ou BSM) : alerte d'habitations sur le bandeau des villes du joueur local, une couleur par palier du modificateur de croissance (le jeu ne montre son icône rouge qu'au-delà de la limite, `GetHousing() < GetPopulation()`). Maison orange à une habitation de la limite (croissance -50 %) : l'icône `ICON_HOUSING` du panneau de ville, à la couleur `WarningMajor`. Maison rouge dès la limite (-75 %) : l'icône du jeu elle-même (`ICON_CITY_EFFECTS_HOUSING`), la même qu'au-delà de la limite. Le niveau est lu dans `CityGrowth:GetHousingGrowthModifier`, pas recalculé ; infobulle faite des textes du jeu. Affichage seulement ; test hors jeu : `lua proxy/tests/test_ui_logement.lua` |
| `ui_espions=on\|off` (`-UiEspions`) | on | ajoute [src/ui_espions.lua](src/ui_espions.lua) à `EspionageSupport.lua`, inclus par le choix de mission et par la fenêtre de mission : la chance de succès affichée compte l'évasion, `P(succès non détecté) + P(succès, doit s'échapper) × P(évasion)`, avec la meilleure sortie et sans contre-espion ([analyses/espions](../analyses/espions/plan_affichage.md)). Dans ce contexte seulement, `UnitManager` devient une table qui renvoie tout à l'original sauf `GetResultProbability` ; la part retirée rejoint « capturé ou tué » dans la fenêtre. Affichage seulement ; test hors jeu : `lua proxy/tests/test_ui_espions.lua` |
| `ui_accord_quantites=on\|off` (`-UiAccordQuantites`) | on | ajoute [src/ui_accord_quantites.lua](src/ui_accord_quantites.lua) à `DiplomacyDealView.lua`, après le bouton d'or : dans la colonne « disponible » de l'écran d'accord, sur une ressource, l'or, l'or par tour ou la faveur diplomatique, Maj+clic en met autant que l'accord en accepte, Ctrl+clic ajoute dix fois ce qu'ajoute un clic (10 d'une ressource, 1000 d'or, 100 d'or par tour, 10 de faveur), là où le jeu ajoute 1, 100, 10 et 1 par clic (un stock entier demandait un clic, un clic sur l'icône de l'accord, un nombre saisi et une validation). **Or et faveur** : `OnClickAvailableOneTimeGold`, `OnClickAvailableMultiTurnGold` et `OnClickAvailableOneTimeFavor` (XP2) reçoivent du bouton la quantité à ajouter et la bornent elles-mêmes par `GetMaxAmount` ; le bloc les enveloppe et ne change que cette quantité (fois 10 avec Ctrl, plus qu'aucun trésor avec Maj). **Ressources** : `OnClickAvailableResource` (celle du jeu, de XP2 ou d'un mod, incluse par le joker avant le bloc) ne reçoit pas de quantité. Le clic du jeu s'exécute d'abord et décide de tout (accord non modifiable, élément qui reçoit l'unité, durée, son), puis la quantité de l'élément qu'il a créé ou augmenté est portée à la cible, bornée par `GetMaxAmount` comme la saisie du jeu ; si l'élément n'est pas valide à cette quantité (plafond de stock de l'autre joueur), la plus grande quantité valide est gardée, trouvée par dichotomie. `UpdateDealPanel` et `UpdateProposedWorkingDeal` sont retenues pendant le clic du jeu et lancées une fois ensuite : face à une IA, l'accord part en inspection avec la quantité finale, pas avec une unité. L'état de Maj et de Ctrl est lu sur chaque entrée du contexte (`InputHandler` enveloppé, `IsShiftDown`, `IsControlDown`), dont les événements du clic lui-même. Local, l'accord part par les appels du jeu ; test hors jeu : `lua proxy/tests/test_ui_accord_quantites.lua` |
| `ui_accord_luxes=on\|off` (`-UiAccordLuxes`) | on | ajoute [src/ui_accord_luxes.lua](src/ui_accord_luxes.lua) à `DiplomacyDealView.lua`, après les quantités : dans la colonne « disponible » de l'écran d'accord, des deux côtés, les ressources de luxe qu'un joueur possède sans pouvoir les échanger suivent, grisées, celles qu'il peut échanger. Le jeu ne liste que ce qu'un joueur peut mettre dans un accord (`DealManager.GetPossibleDealItems`) : les exemplaires de ses propres cases. Un exemplaire reçu d'un autre accord ou d'une cité-état n'y figure pas : dans un échange de luxes entre joueurs, on ne voit ni que l'autre a déjà le luxe qu'on lui propose, ni que l'exemplaire unique qu'on donne n'est pas le dernier. Le bloc enveloppe `PopulateAvailableResources` (celle du jeu, ou celle d'un fichier `DiplomacyDealView_` inclus par le joker avant le bloc) et, après la liste des luxes d'un joueur, ajoute une icône par luxe dont il possède plus d'exemplaires qu'il ne peut en échanger. **Exemplaires possédés** : `GetResources():GetResourceAmount`, toutes sources confondues, net des exports. **Exemplaires échangeables** : `MaxAmount` de l'élément possible ; si l'accord contient déjà ce luxe (proposition reçue), le `GetMaxAmount` de cet élément est lu aussi et le plus grand des deux est gardé. L'icône porte la différence : un luxe peut donc figurer deux fois (un exemplaire d'une case et un d'une cité-état donnent une icône échangeable « 1 » et une icône grisée « 1 »). Une colonne montre ainsi tous les luxes de son joueur : un luxe absent de la colonne d'en face manque à l'autre joueur, et un « 1 » échangeable sans jumeau grisé est un dernier exemplaire. L'icône vient de la réserve du jeu (`g_IconOnlyIM`), dans l'état que le jeu donne à une ressource qu'on ne peut pas ajouter (grise, bouton désactivé) ; l'infobulle porte le nom du luxe et l'origine de chaque exemplaire, trouvée comme `ReportScreen.lua` la trouve pour le joueur local et dite avec les textes du jeu : cité-état dont le joueur est suzerain (son `GetResourceAmount` plus son `GetExportedResourceAmount`, la somme qu'affiche l'écran des cités-états du jeu ; `ReportScreen.lua` ne lit que l'export, le plus souvent nul, et range ces exemplaires dans ses « bonus de jeu »), accord avec un autre joueur et tours restants (`DealManager.GetPlayerDeals`, durée et tour de mise en vigueur), « autre source » pour le reste (personnage illustre, bâtiment, accord illisible). Une cité-état ou un partenaire que le joueur local n'a pas rencontré n'est pas nommé. Le jeu ne demande jamais que les accords du joueur local : pour un accord entre deux autres joueurs l'appel peut ne rien rendre, et l'exemplaire compte alors comme « autre source ». Chaque recherche est sous `pcall`. La colonne « disponible » est remplie une fois, à l'ouverture de l'écran : la liste aussi. Affichage seulement, local : rien n'est ajouté à l'accord, et le nombre d'éléments disponibles que le jeu additionne ne change pas. Test hors jeu : `lua proxy/tests/test_ui_accord_luxes.lua` |
| `ui_avancement=on\|off` (`-UiAvancement`) | on | ajoute [src/ui_avancement.lua](src/ui_avancement.lua) à `WorldTracker.lua` (jeu ou BSM), et un libellé `BGD_Avancement` à `WorldTrackerResearch.xml` et `WorldTrackerCivic.xml` : « x/y (+z) » à droite du nom de la technologie et du dogme en cours, dans le panneau en haut à gauche : science ou culture placée / coût, puis l'excédent gardé par le jeu après une technologie ou un dogme terminé avec plus que son coût. L'excédent est lu dans GameCore par [src/avancement.rs](src/avancement.rs) (`m_xResearchOverflow` en `PlayerTechs + 0x108`, `m_xCulturalOverflow` en `PlayerCulture + 0x430`, 24.8), rendu au Lua par `BGD_Excedent(joueur, 0|1)`, montré dès 0,1 point. Rien pour une technologie ou un dogme terminé ; le nom est raccourci, avec infobulle, s'il chevaucherait le compteur. Rien non plus quand l'hôte a coché l'option de partie « Disable Advanced UI indicators (BGE) » (`BGD_INDICATEURS_OFF`, lue à chaque redessin : une partie suivante dans la même session du jeu suit sa propre valeur). Lecture seule ; test hors jeu : `lua proxy/tests/test_ui_avancement.lua` |
| `ui_debordement=on\|off` (`-UiDebordement`) | on | [src/debordement.rs](src/debordement.rs) relève la production en réserve de chaque ville (`file + 0x1f4`) à chaque mise à jour du cache de la file (appel `18006b8d1` redirigé), et la rend au Lua par `BGD_Debordement(joueur, ville)`, relue en direct dans la file relevée (adresse vérifiée : mémoire lisible, file qui désigne toujours la ville) : le cache n'est pas reconstruit quand le tour verse la réserve, le « +N » restait jusqu'à un changement de production (BGE-E6DF54). Les bandeaux sont redessinés au début du tour local ; [src/ui_debordement.lua](src/ui_debordement.lua), ajouté au bandeau de ville, au panneau de la ville (CityPanel) et au panneau de production, affiche la réserve dès 1 point : infobulle du bandeau (« +N » à la place des tours si la file est vide), ligne dans le panneau de la ville, « +N » après la progression du panneau de production. Rien quand l'hôte a coché l'option de partie « Disable Advanced UI indicators (BGE) » (`BGD_INDICATEURS_OFF`, lue à chaque redessin). Lecture seule ; test : `cargo test`, `lua proxy/tests/test_ui_banniere.lua` |
| `diag_production=on\|off` (`-DiagProduction`) | off | diagnostic de la réserve et du badge des quartiers (BGE-E6DF54, BGE-36E0D7) : lignes `debordement diag` dans RolloverProxy.log (objet lu, ville, valeur brute, cohérence de la file) et `BGD diag quartiers` dans Lua.log (coût du panneau, coût de GameCore, coûts plein et réduit recalculés, règle). Test : `lua proxy/tests/test_ui_quartiers.lua` |
| `ui_mesure_epingles=on\|off` (`-UiMesureEpingles`) | off | ajoute [src/ui_epingles.lua](src/ui_epingles.lua) aux scripts reconstruits à chaque `PlayerInfoChanged` (épingles, liste des épingles, bandeau des dirigeants, DMT) : durées dans `Lua.log`, voir [map_pins](../map_pins/README.md) ; test hors jeu : `lua proxy/tests/test_ui_epingles.lua` |
| `ui_diag_accords=on\|off` (`-UiDiagAccords`) | off | ajoute [src/ui_diag_accords.lua](src/ui_diag_accords.lua) à `DiplomacyDealView.lua` : événements d'accord et de session, et état de l'écran d'accord, dans `Lua.log` (lignes `BGD accords`). Diagnostic des accords croisés, voir [docs/netcode](../docs/netcode/README.md) ; test hors jeu : `lua proxy/tests/test_ui_diag_accords.lua` |

- **Lua.** L'entrée `luaL_loadbuffer` de la table d'imports de l'exe est remplacée : il suffit de
  changer un pointeur, sans réécrire d'instruction, et cela marche en DX12 comme en DX11. Pour
  `CityBannerManager.lua`, quel que soit le mod qui le fournit (Better Spectator Mod dans nos
  parties), le proxy compile un texte modifié :
  - les trois fonctions de clic passent `false` en second argument de `UI.SelectCity` /
    `UI.SelectDistrict` ;
  - [src/ui_boutons.lua](src/ui_boutons.lua) est ajouté à la fin du fichier.
- **XML.** La lecture d'un XML entier (`140a2d280` en DX12, `140a1f3f0` en DX11) est retrouvée par
  une signature de 71 octets, unique dans les deux exe. Après la lecture de
  `CityBannerInstances.xml`, le tampon du jeu est réécrit avec son propre allocateur. On y ajoute les
  calques de [src/ui_boutons.xml](src/ui_boutons.xml) et `ConsumeMouse="1"` sur `NukeBombButton` et
  `ThermoNukeBombButton`. Le patch n'est appliqué que si les cadres reproduits par les calques sont
  présents tels quels.
- **Au-dessus des drapeaux.** Chaque calque reproduit le cadre de sa bannière : même `ZoomAnchor`,
  même ancrage, même taille. Le bloc Lua y déplace le bouton (`ChangeParent`), qui garde ainsi sa
  place, ses rappels et ses mises à jour. Le calque est ensuite placé dans `SelectedUnitContainer`,
  que `InGame.xml` dessine après `BannerAndFlags`. `MapPinManager.lua` fait de même avec l'épingle
  sélectionnée.
- **Suivi des bannières.** Le bloc enveloppe les méthodes de `CityBanner` qui positionnent
  (`UpdatePosition`), masquent (`UpdateVisibility`, `UpdateRangeStrike`, `UpdateWMDBanner`) ou
  libèrent (`Uninitialize`) la bannière. Il masque aussi les calques pendant la révélation d'une
  merveille, et remet chaque bouton dans sa bannière à l'arrêt du contexte.
- **Un seul clic pour attaquer depuis une ville non sélectionnée.** C'est une faute du jeu, présente
  aussi sans mod. Le clic sélectionne la ville puis passe en `CITY_RANGE_ATTACK`. Ensuite,
  `OnCitySelectionChanged` (`CityPanel.lua`) doit garder ce mode si la ville peut tirer. Mais il
  teste `CityManager.GetCity(owningPlayerID, cityID)`, alors que le paramètre s'appelle
  `ownerPlayerID`. Le test échoue donc toujours, et l'interface repasse en `SELECTION`. Dès que
  l'accroche Lua est posée, le proxy corrige ce nom au chargement de `CityPanel.lua`
  (`patch_city_panel`).
- **Tirer en cliquant sur le drapeau de la cible.** En visée d'une ville ou d'un quartier, un clic
  sur le drapeau d'une unité étrangère ne faisait rien. Le drapeau prend le clic avant `WorldInput`,
  et `OnUnitFlagClick` (`UnitFlagManager.lua`) ne sait faire attaquer que l'unité sélectionnée.
  - Le proxy branche les deux clics gauches des drapeaux sur `Civ6RolloverProxy_OnUnitFlagLClick`
    ([src/ui_drapeaux.lua](src/ui_drapeaux.lua)), inséré avant `OnUnitFlagClick` (`patch_unit_flags`).
  - Ce gestionnaire tire sur la case de l'unité, comme un clic sur la case (`CityRangeAttack`,
    `DistrictRangeAttack`). Si la cible n'est pas valide, il appelle `OnUnitFlagClick`.
  - Le clic droit et le lancer de WMD (`ICBM_STRIKE`) ne changent pas.
  - Le correctif travaille sur les octets : le fichier du jeu n'est pas en UTF-8.
- **Production en cours au changement de ville.** Faute du jeu, présente aussi sans mod. Dans
  `ProductionPanel.lua`, la production en cours (`CurrentProductionContainer`) et le message
  « aucune production » (`NoProductionContainer`) ne sont montrés ou cachés qu'au changement
  d'onglet et, file ouverte, à `CityProductionQueueChanged`. Changer de ville passe par `Refresh`
  puis `View`, qui remplit la production en cours sans toucher à sa visibilité. Après une ville sans
  production (par exemple, production choisie puis retirée), celle de la ville suivante restait donc
  cachée.
  - Le proxy ajoute [src/ui_production.lua](src/ui_production.lua) à la fin du fichier, pour lire
    ses variables locales (`patch_production_panel`). Il enveloppe `View` et applique ensuite la
    règle des onglets : file (`OnTabChangeQueue`) ou production (`OnTabChangeProduction`).
  - BBG remplace le panneau par un fichier qui inclut `ProductionPanel.lua` : le correctif s'y
    applique aussi.
  - Interface seule : rien ne part sur le réseau.
  - Test hors jeu, sur le vrai fichier du jeu : `lua proxy/tests/test_ui_production.lua`.
- **Bouton d'or de l'écran d'accord désactivé sans raison.** Faute du jeu, présente aussi sans mod.
  Dans `DiplomacyDealView.lua`, les icônes de la colonne « disponible » viennent de deux réserves
  partagées (`g_IconOnlyIM`, `g_IconAndTextIM`) que `ResetInstances` rend à chaque ouverture sans
  remettre leur état à zéro. Une ressource stratégique sans place sous le plafond, ou l'icône
  réduite d'un accord, d'une cité ou d'une œuvre non valide, désactive son bouton.
  `PopulateAvailableGold` reprend ensuite une de ces instances pour l'or ponctuel ou par tour sans
  appeler `SetDisabled(false)` (`PopulateAvailableFavor` le fait). Si la disposition change d'une
  ouverture à l'autre (autre joueur, autres ressources), on ne peut plus demander ni offrir d'or :
  le bouton paraît normal mais ne répond pas.
  - Le proxy ajoute [src/ui_accord_or.lua](src/ui_accord_or.lua) à la fin du fichier
    (`patch_accord_or`). Il enveloppe `PopulateAvailableGold` et réactive les boutons qu'elle vient
    de prendre, ajoutés à la fin de `m_AllocatedInstances`.
  - MPH (`diplomacydealview_MPH.lua`) remplace `PopulateAvailableGold` en rappelant celle du jeu ;
    il est inclus par le joker `include("DiplomacyDealView_")` avant le bloc, qui l'enveloppe donc
    aussi.
  - Toujours actif, sans réglage. Interface seule : rien ne part sur le réseau, il suffit que le
    joueur qui ouvre l'écran ait le proxy.
  - Test hors jeu, avec le vrai `InstanceManager.lua` : `lua proxy/tests/test_ui_accord_or.lua`.
- **Accord entre humains pendant le passage de tour.** Un accord proposé ou accepté dans la
  dernière seconde arrive chez l'hôte pendant le passage de tour ; l'hôte lance alors le tour
  suivant trop tôt et des joueurs voient leur tour passer en boucle (analyse :
  [depart_tour](../depart_tour/README.md#accord-pendant-le-passage-de-tour--tours-passés-en-boucle)).
  - Le proxy ajoute [src/ui_accord_fin.lua](src/ui_accord_fin.lua) à la fin du fichier, après le
    bouton d'or (`patch_accord_fin`). Il remplace la globale `DealManager` de ce contexte par une
    table dont seule `SendWorkingDeal` change, le reste venant du jeu. Vers un humain, en
    multijoueur en réseau, l'accord ne part pas minuteur local écoulé (fin forcée comprise), ou
    quand plus aucun humain n'a son tour actif ; une ligne locale le dit au joueur.
  - Le minuteur écoulé ne compte que si l'exe va vraiment finir le tour. Le proxy pose dans ce
    contexte `Civ6RolloverProxy_FinAuto()` (`depart::publier_accords`). Elle appelle la porte de
    la fin de tour automatique de l'exe (`PORTE_SIG`, `depart.rs`), fermée au premier tour d'une
    partie et au premier tour après un chargement (rapport BGE-5CDE64). Sans réponse, la garde
    bloque comme avant.
  - Toujours actif, sans réglage. Interface seule : rien ne part sur le réseau, il suffit que le
    joueur qui envoie l'accord ait le proxy.
  - Test hors jeu : `lua proxy/tests/test_ui_accord_fin.lua`.
- **Code commun avec le proxy de démarrage.** La table d'imports, la signature et le tampon de
  la lecture XML sont dans [src/exe.rs](src/exe.rs), que `startup_proxy` inclut aussi. Le proxy de
  démarrage détourne la lecture XML le premier : on y trouve alors son `jmp [rip+0]`, qu'on recopie
  dans notre trampoline (`ui : lecture XML déjà détournée (proxy de démarrage), détour enchaîné`).
  Au déchargement, on remet ce saut, pas le prologue d'origine.
- **L'accroche Lua.** L'exe importe les fonctions HavokScript sous leur nom C++ décoré
  (`?luaL_loadbuffer@@YAHPEAUlua_State@@PEBD_K1@Z`). La recherche dans la table d'imports accepte
  donc les deux formes.
- **Le journal.** `ui : accroches posées (…)` au chargement de la partie. Puis
  `ui : …CityBannerInstances.xml : calques ajoutés`, et
  `ui : …CityBannerManager.lua modifié (…), compilation réussie`, et
  `ui : …CityPanel.lua : owningPlayerID corrigé, compilation réussie`, et
  `ui : …UnitFlagManager.lua : clic sur un drapeau en visée d'une ville ou d'un quartier, compilation réussie`, et
  `ui : …ProductionPanel.lua : production en cours affichée au changement de ville, compilation réussie`, et
  `ui : …DiplomacyDealView.lua : bouton d'or disponible réactivé, Maj+clic et Ctrl+clic sur les ressources, l'or et la faveur disponibles, pas d'accord vers un humain pendant le passage de tour, compilation réussie`.
  `Lua.log` doit contenir
  `Civ6RolloverProxy : boutons d'attaque au-dessus des drapeaux d'unités`.
- **Tests hors jeu** (`cargo test --release`) : les remplacements de texte sur les fichiers du jeu et
  sur ceux de BSM, le bon format du XML, l'adresse trouvée par la signature dans les deux exe, la
  lecture de la table d'imports. Le bloc Lua passe `luac -p`.

## Sixième accroche : compteur de tours de production

[src/tours.rs](src/tours.rs), réglage `tours_production=on|off` (`-ToursProduction`), on par défaut.
Analyse : [production_turns/README.md](../production_turns/README.md).

- **La faute du jeu.** Le nombre de tours affiché ignore les bonus plats de gouvernement, que la
  production réelle applique : fascisme (+50 % aux unités), autocratie (+10 % aux merveilles),
  république marchande (+15 % aux districts). Une unité affichée à 6 tours passe ainsi à 4 restants
  après un seul tour.
- **Interface seulement.** Les prédicteurs de tours servent aussi à l'IA, qu'on ne touche pas : cela
  désynchroniserait les joueurs sans proxy. Le proxy redirige seulement les quatre `call rel32` du
  cache de l'interface (`Cache_City_BuildQueue`) :
  - `18006b8dc` et `18006c8d3`, vers `1800fe9b0` ;
  - `18006c6ad` et `18006c7b5`, vers `1800fe300`.

  Les appels passent par un relais `jmp [rip+0]` alloué à moins de 2 Go de GameCore. Ils mènent à une
  réécriture de ces deux répartiteurs, qui passe aux prédicteurs d'origine un bonus ou un
  multiplicateur contenant le facteur `1 + 0,01 × bonus`.
- **DX11 et DX12.** Tout est dans GameCore, chargé à l'identique par les deux exe.
- **Garde-fou.** Chaque site doit être un `call` vers la fonction attendue, sinon rien n'est
  redirigé. Les appels d'origine reviennent au déchargement du proxy.
- **Le journal.** `tours : compteur de tours de production corrigé (4 appels du cache de
  l'interface)`.
- **Test hors jeu.** `check_hooks.py` vérifie la redirection des quatre appels, puis leur
  restauration. `cargo test` vérifie la conversion du facteur en virgule fixe.

## Septième détour : choix des cases travaillées (correctif POL)

[src/citoyens.rs](src/citoyens.rs). Analyse : [citoyens/README.md](../citoyens/README.md).

- **La faute du jeu.** Le sac à dos qui choisit les cases (`18010f050`) compare les combinaisons
  avec une règle qui n'est pas un ordre : avec le focus nourriture et production, une ville peut
  travailler une 2/1 à côté d'une 2/2 libre.
- **Le détour** refait le choix exactement : au plus `K` emplacements ; parmi ceux qui couvrent le
  déficit de nourriture s'il y en a, le meilleur score favori puis autre ; à égalité, le moins
  d'emplacements. Prologue recopié : 15 octets de `mov` sans adresse relative.
- **Correctif POL, sans réglage.** Il change la simulation : il ne s'applique que si l'export
  `BgdPolActifs` du proxy de démarrage rend 1 (tous les joueurs ont la même version, ou partie
  locale). Sinon, ou sans le proxy de démarrage, l'originale. Le détour posé lève le bit 16 de
  `RolloverProxyStatus` ; avec `actif=off`, il n'est pas posé, et le proxy de démarrage ne
  s'annonce pas dans le salon. Il ne s'annonce pas non plus si la version de ce proxy (export
  `BgdVersion`, ou marque `BgdVersion=<version>` du fichier tant qu'il n'est pas chargé) n'est pas
  la sienne : installation partielle, ou proxy plus ancien que cet export.
- **Le journal.** `citoyens : détour posé en 0x18010f050, BetterGameExperience 0.2.0`,
  `pol : correctifs POL actifs|coupés` (état lu par [src/pol.rs](src/pol.rs), commun aux
  correctifs POL), et les 30 premiers écarts de chaque partie avec le choix de l'originale
  (`citoyens : choix corrigé …`).
- **Tests.** `cargo test` compare le choix à une recherche exhaustive (20 000 tirages) ;
  `check_hooks.py` vérifie la pose et la restauration du détour.

## Spectateurs hors du tourisme et du vote du congrès (correctif POL)

[src/spectateurs.rs](src/spectateurs.rs), [src/ui_congres.lua](src/ui_congres.lua),
[src/ui_congres_cibles.lua](src/ui_congres_cibles.lua). Analyse :
[spectateurs/README.md](../spectateurs/README.md). Un spectateur de Better Spectator Mod est un majeur
humain vivant dont le leader est `LEADER_SPECTATOR`.

- **Tourisme.** `18027ce10` (touristes que A prend à P) et `18027e960` (demande totale sur P)
  divisent par le nombre de majeurs ayant vécu, spectateurs compris : réécrites à l'identique, ce
  nombre compté sans eux. Le prologue de `18027ce10` lit `GlobalParameters` relativement à RIP : le
  trampoline le refait en `movabs`.
- **Vote.** `1803c0ba0` et `1803c0d40` refusent le vote d'un spectateur. Au dépouillement
  (`1803c5f50`), sa voix d'office pour le choix A est retirée.
- **Scripts.** `WorldCongress.lua` (gameplay) : les cinq résolutions à cible joueur ne proposent plus
  les spectateurs. `WorldCongressPopup.lua` : pour un spectateur, fenêtre en lecture seule pendant
  toute la session, tour du congrès soumis d'office (la session ne l'attend plus), fin de tour qui
  ne ferme plus la fenêtre, bouton « Fermer ». Les deux blocs lisent `Civ6RolloverProxy_Pol()`,
  posée par le proxy dans l'état Lua qui les compile.
- **Correctif POL, sans réglage.** Même règle que le précédent (`BgdPolActifs`). Sans lui, le jeu
  d'origine partout, scripts compris.
- **Le journal.** `spectateurs : détours posés (tourisme, votes, dépouillement)`,
  `spectateurs : tourisme divisé par N' majeurs au lieu de N`, les 20 premiers votes refusés et
  dépouillements corrigés de chaque partie, et `ui : WorldCongressPopup.lua : fenêtre du congrès en
  lecture seule pour les spectateurs`, `ui : WorldCongress.lua : spectateurs retirés des cibles des
  résolutions`.
- **Tests.** `cargo test` compare la formule réécrite à celle de l'assembleur (100 000 tirages) et
  patche les vrais scripts ; `lua proxy/tests/test_congres.lua` exécute les deux blocs sur les vrais
  fichiers avec des bouchons ; `check_hooks.py` vérifie la pose et la restauration des cinq détours.

## Congrès mondial : tours passés, retour au vote

[src/congres.rs](src/congres.rs) et quatre blocs d'interface. Analyse et liste des causes :
[congres/README.md](../congres/README.md).

- **Retour au vote (correctif POL).** `18005b640` (le segment permet-il d'annuler sa fin de tour ?)
  est réécrite : elle répond « permis » pendant le vote (`TURNSEG_WORLDCONGRESS_1` et `_2`), le
  reste des conditions du jeu tenant toujours (minuteur non écoulé, au moins un autre joueur encore
  actif). Les détours de vote de `spectateurs` rendent au joueur le coût de ses voix déjà comptées
  avant un second vote sur le même sujet, et le reprennent si le jeu refuse ce vote. Posé seulement
  si les détours de `spectateurs` le sont.
- **Écran d'attente.** `WorldCongressBetweenTurns.xml` reçoit le bouton `BGD_Revoter` («
  Revenir au vote »), `WorldCongressBetweenTurns.lua` le montre quand le jeu acceptera l'annulation
  (`Civ6RolloverProxy_Revote()`, `CanUnreadyTurn`, minuteur) et remet en attente un joueur revenu
  au vote. `WorldCongressPopup.lua` se rouvre alors avec les votes envoyés, la faveur affichée
  comptant ce que GameCore rendra.
- **Retirés le 2026-11-08** : l'attente des résolutions sur un cache vide (`WorldCongressPopup.lua`),
  le blocage de la fin de tour automatique pendant le vote (`ActionPanel_Expansion2.lua`) et les 240 s
  de MPH pendant le vote (`TurnProcessing.lua` de MPH). Le minuteur et la fin de tour du jeu (et de
  MPH) reprennent la main pendant le vote.
- **Luxes (correctif POL).** `WorldCongress.lua` : la liste des luxes de l'interdiction d'un luxe est
  recalculée à chaque session, au lieu d'être gardée depuis le premier appel de l'état Lua.
- **Intro (local).** `WorldCongressIntro.lua` s'ouvrait à chaque `WorldCongressStage1` / `2` ;
  l'annulation de fin de tour d'un autre joueur relance l'événement. Elle ne s'ouvre plus qu'une
  fois par tour et par session (vérifié en partie le 2026-11-06).
- **Pas de réglage** : ce sont des corrections de bugs.
- **Le journal.** `congrès : détour posé (…)`, `congrès : annulation de fin de tour permise pendant le
  vote`, `congrès : joueur N revote sur … : X voix déjà comptées, Y de faveur rendue`, et dans
  `Lua.log` les lignes `BGE congrès : …` (retour au vote).
- **Tests.** `cargo test` (décision d'annulation, hachages, blocs ajoutés aux vrais scripts),
  `lua proxy/tests/test_congres.lua` (cache vide laissé au jeu, retour au vote et faveur, bouton,
  luxes, intro), `check_hooks.py` (pose et restauration de `18005b640`).

## Téléportation au départ d'un district (correctif POL)

[src/ports.rs](src/ports.rs). Analyse : [analyses/teleportation/README.md](../analyses/teleportation/README.md).

- **La règle du jeu.** `UNITOPERATION_TELEPORT_TO_CITY` (`18067d290`) exige que l'unité parte d'un
  centre-ville (`18005e770`), alors qu'une unité navale peut arriver dans un port (`18067d650`).
- **Le détour.** L'appel `call 18005e770` en `18067d315` est redirigé vers un relais
  (`mov rdx,r14 ; jmp [rip+0]`) : le départ est aussi accepté pour une unité navale posée sur un
  district, quel qu'il soit (port, parc aquatique, canal…), comme à l'arrivée. Une première version
  exigeait un district `DOMAIN_SEA` et refusait le parc aquatique (testé en jeu le 2026-11-05). Le
  contrôle de propriétaire, les destinations et l'interface ne changent pas.
- **Correctif POL, sans réglage.** Même règle que les précédents (`BgdPolActifs`).
- **Garde-fou.** Le site doit être `mov rcx,rax ; call 18005e770 ; test al,al`, sinon rien n'est
  redirigé. L'appel d'origine revient au déchargement du proxy.
- **Le journal.** `ports : départ de TELEPORT_TO_CITY accepté depuis un district (appel redirigé en
  0x18067d315)`, puis les 20 premiers départs acceptés de chaque partie.
- **Tests.** `check_hooks.py` vérifie la redirection et sa restauration.

## Unités empilées hors du soutien et du contournement (correctif POL)

[src/empilement.rs](src/empilement.rs). Analyse : [empilement_combat/README.md](../empilement_combat/README.md).

- **La règle du jeu.** Le contournement (`18036c2a0`) et le soutien (`18036d1d0`) donnent +2 par
  unité alliée voisine, sans regarder l'empilement : deux unités de même classe sur une case voisine
  (unité achetée dans une ville occupée, déplacement interrompu…) donnent +4.
- **Le détour.** Dans chacun, l'appel `call 1802c4360` qui retrouve l'unité de l'entrée courante
  (`18036c3e1`, `18036d301`) est redirigé vers un relais (`mov r8,rsi ; mov r9,r14 ; jmp [rip+0]`)
  qui ajoute le porteur du bonus (attaquant ou défenseur) et la liste d'unités de la case. Une unité
  en excédent est rendue nulle et ignorée : même propriétaire et même classe (`LAND_COMBAT` ou
  `NAVAL` seulement) qu'une unité vivante, avec une force, placée avant elle sur la case, ou que le
  porteur s'il est sur sa case. Le calcul, la prévisualisation et la garnison ne changent pas.
- **Correctif POL, sans réglage.** Même règle que les précédents (`BgdPolActifs`) ; `VERSION` à passer à 0.7.0
  à la prochaine release.
- **Garde-fou.** Chaque site doit être `mov edx,[rdi+4] ; mov rcx,[rax+0x6c8] ; call 1802c4360 ;
  mov rbx,rax ; test rax,rax`, sinon aucun des deux n'est redirigé. Les appels d'origine reviennent
  au déchargement du proxy.
- **Le journal.** `empilement : unités en excédent ignorées par le soutien et le contournement
  (appels redirigés en 0x18036c3e1 et 0x18036d301)`, puis les 20 premières unités ignorées de
  chaque partie (prévisualisations comprises).
- **Tests.** `cargo test` (règle d'excédent, hachages des classes) ; `check_hooks.py` vérifie les
  octets des deux sites, la redirection et sa restauration.

## Échange d'unités qui laisse une unité en chemin (correctif POL)

[src/echange.rs](src/echange.rs). Analyse :
[analyses/unites_superposees/README.md](../analyses/unites_superposees/README.md) (rapport BGE-DAA7E7).

- **Le bug.** L'exécution de `UNITOPERATION_SWAP_UNITS` (`18067c860`) ne fait qu'un pas du chemin
  A* (`1801a82a0`) pour chaque unité. Quand l'A* passe par une case voisine au lieu d'aller droit
  (zone de contrôle, rivière, route), la première unité s'arrête sur cette case, même occupée.
- **Le détour.** L'entrée de vtable `180a2ce28` (`.rdata`) mène au proxy, qui appelle l'original puis
  fait continuer, pas à pas et avec les mêmes drapeaux, chaque unité qui n'est pas sur sa case
  d'arrivée, tant qu'elle avance (deux tours, 8 pas au plus par unité). Si elle reste empilée, elle
  est placée sur sa case d'arrivée (`1803b11b0`, mode 1, comme le filet de `MoveTo` : case de repli
  si elle est prise).
- **Correctif POL, sans réglage** (`BgdPolActifs`) : bug pur.
- **Garde-fou.** Premiers octets des six fonctions appelées, et l'entrée de vtable doit pointer sur
  `18067c860` ; sinon rien n'est posé. L'entrée d'origine revient au déchargement.
- **Le journal.** `echange : exécution de SWAP_UNITS détournée (vtable 0x180a2ce28)`, puis les 30
  premières corrections de chaque partie : unité, cases, ce qui a été fait, mouvements restants.
- **Tests.** `check_hooks.py` (entrée détournée, puis restaurée). Pas encore essayé en partie.

## Diplomatie reçue pendant le passage de tour (correctif POL)

[src/fin_tour.rs](src/fin_tour.rs). Analyse : [depart_tour/README.md](../depart_tour/README.md),
« Diplomatie reçue pendant le passage de tour : la cause dans GameCore » (rapport BGE-FB5126).

- **Le défaut du jeu.** Après `EndTurn`, le prochain `Game::Processor::Update` démarre le tour
  suivant, quel qu'en soit l'appelant. `GameUpdate` attend le contrôle de synchro, mais
  `DiplomacyAction`, `DiplomacyDeal` et `DiplomacySession` lancent l'étape de mise à jour
  (`18063e2e0`) sans regarder le drapeau de fin de tour : reçus dans ce créneau, ils démarrent le
  tour chez l'hôte avant la synchro, et des joueurs commencent le tour « tour fini ».
- **Le détour.** Les trois appels (`jmp` terminal en `18003514f` et `1800353b8`, `call` en
  `1800358f2`) sont redirigés vers un relais (`mov edx,quel ; jmp [rip+0]`) qui saute l'étape quand
  le drapeau est levé (`18004ab90`), comme `GameUpdate::Execute`. L'action est appliquée ; le
  `GameUpdate` initial lance la mise à jour. Pendant le tour (joueur qui a passé son tour puis
  agit), rien ne change.
- **Correctif POL, sans réglage.** Même règle que les précédents (`BgdPolActifs`).
- **Garde-fou.** Les trois sites (instruction qui précède, opcode, cible `18063e2e0`) et les octets
  de `18004ab90` doivent correspondre, sinon rien n'est redirigé. Les appels d'origine reviennent au
  déchargement du proxy.
- **Le journal.** `fin de tour : mise à jour après DiplomacyAction/Deal/Session suspendue pendant le
  passage de tour (3 appels redirigés)`, puis les 20 premières mises à jour sautées de chaque partie.
- **Tests.** `cargo test` (octets des sites dans le GameCore installé, s'il est là),
  `check_hooks.py` (redirection et restauration).

## Modificateurs de production d'unités sans dérive au retrait (correctif POL)

[src/production_modifiers.rs](src/production_modifiers.rs). Analyse :
[modificateurs_production/README.md](../modificateurs_production/README.md). Contribution de Serianol
(PR 8) pour le joueur, étendue aux villes.

- **Le défaut du jeu.** Un pourcentage passe en 24.8 par `floorf` : un négatif est arrondi vers −∞.
  Retirer Ilkum (+30 % : 76/256) enlève 77/256, et la perte s'accumule à chaque échange.
- **Les détours.** `1809497a0` (joueur, `MODIFIER_PLAYER_UNITS_ADJUST_UNIT_PRODUCTION`), `1809444e0`
  et `180973c20` (ajout et retrait sur une ville, `MODIFIER_PLAYER_CITIES_…` et
  `MODIFIER_SINGLE_CITY_…`). Une variation négative qui dérive applique l'opposé exact de la
  positive ; tout le reste passe par l'originale, sans changement.
- **Correctif POL, sans réglage.** Même règle que les précédents (`BgdPolActifs`) ; `VERSION` 0.11.0.
- **Garde-fou.** Les corps entiers des trois fonctions doivent correspondre, sinon aucun détour et
  `ST_POL` est retiré.
- **Tests.** `cargo test`, `check_hooks.py`.

## Pas de progression négative après une amélioration d'unité (correctif POL)

[src/progression_unites.rs](src/progression_unites.rs). Analyse :
[modificateurs_production/README.md](../modificateurs_production/README.md#progression-négative-après-une-amélioration-dunité)
(rapport BGE-FB6F10).

- **Le défaut du jeu.** Quand l'unité en tête de file ne peut plus être formée, `180105850` la
  remplace par son amélioration et lui transfère sa progression, puis soustrait le total au lieu de
  l'ancienne progression (`180105d31`). L'ancienne unité garde moins la production du tour, visible
  quand on la remet en file (Hetairoi à −183,7).
- **Le détour.** À l'entrée de `180105850`, sous POL : une progression négative de l'unité de tête
  est remise à 0 avant l'appel (réparation des parties en cours), et le reste laissé par une
  conversion est remis à 0 après. La progression de la nouvelle unité reste celle du jeu.
- **Correctif POL, sans réglage.** `progression_unites=on|off` dans les seuls builds de diagnostic.
- **Garde-fou.** Le site et quatre instructions de la fonction doivent correspondre, sinon aucun
  détour et `ST_POL` est retiré. Adresses identiques en 1.0.12.58 et 1.0.12.74.
- **Tests.** `cargo test`, `check_hooks.py`.

## Analyse des villes par l'IA : notes des bâtiments (correctif POL à bit)

[src/analyse_villes.rs](src/analyse_villes.rs).

- **Le défaut du jeu.** À chaque tour, l'IA de chaque joueur lance une tâche « City Analysis » par
  ville (`1803d8fc0`), en parallèle sur les fils de travail. Chaque tâche réécrit sur place les
  fiches des cases de sa ville, dont les notes des bâtiments (`m_buildingEvaluations`). Deux notes
  lisent ce qui change pendant ce temps :
  - celle d'un bâtiment à l'effet `EFFECT_ADJUST_UNIT_BUILD_CHARGES` (pyramides, ou bâtiment qu'un
    mod dote de charges) prend le meilleur score d'aménagement de toutes les villes du joueur
    (`180481460`), dans les fiches que les autres tâches sont en train de réécrire ;
  - celle d'un bâtiment à l'effet `EFFECT_ADJUST_VALID_FEATURES_DISTRICTS` (canal de Panama d'un mod
    courant) porte sur toutes les villes du joueur : pour chacune, la meilleure case pour un quartier
    (`1803e5550`, avec les notes des quartiers que la fiche désigne en `+0x20`) et une case à une
    caractéristique (`1803e6480`), dans les fiches que leurs tâches réécrivent.

  Les deux sautent les cases réservées par un contrat vivant de l'IA de contrôle (`m_reservations`,
  sept contrôles dans l'analyse, recherche du contrat `1804019f0`), que le fil principal crée et
  termine pendant le tour. L'hôte et un client trouvent deux valeurs, réparées par delta à chaque
  contrôle, et ça recommence au tour suivant. Sur une partie standard à 150 mods, des villes l'ont
  fait vingt tours de suite (canal de Panama), jusqu'au rechargement par la limite de volume des
  réparations.

  Un octet des fiches dépend en plus de la mémoire de la machine : le constructeur d'une fiche
  (`1803ee350`, `1803ee560`) laisse `+0x51` (quartier en chantier sur la case) tel quel, et la mise à
  jour de la fiche (`1803e2aa0`) ne l'écrit pas pour une case tenue par une autre ville. La case à une
  caractéristique (`1803e6480`) saute une case où il n'est pas nul. Sur la partie de test, une case
  y gardait 112 sur l'hôte et 0 sur le client, et la ville comptait pour le canal de Panama sur le
  client seulement, tour après tour.
- **Les détours.** Remise à zéro du gestionnaire (`1803d98f0`), appelée au début de chaque tour par
  l'IA de contrôle de chaque joueur, depuis la routine de début de tour, sur le fil principal, avant
  toute tâche d'analyse : chaque ville du gestionnaire reçoit sa valeur, calculée par les fonctions du
  jeu (`1803e5750`, `1803e8000`) sur ses fiches telles que l'analyse précédente les a laissées, ses
  cases tenues par un contrat vivant, et une copie de ses fiches et des notes de ses quartiers (les
  vues des fiches recalées dans la copie). Chaque ville y est connue par son IA et son identifiant
  (`+0xa8`) : une IA de ville rendue à une autre ville pendant le tour n'est pas prise pour l'ancienne.
  Entrée du travail d'une tâche (`1803e2a40`) : le relevé de son joueur, pour son fil, et le drapeau
  du saut de la fiche (seules les tâches mènent à la mise à jour des fiches ; remis à zéro à chaque
  nouvelle partie). Entrées de `1803e5550` et `1803e6480` : appelées par une tâche pour une autre ville
  de son joueur, elles reçoivent une IA de ville de remplacement (la ville, la copie des fiches, leur
  nombre : tout ce qu'elles lisent de l'IA de ville). Mise à jour d'une fiche, case tenue par une
  autre ville : ses deux écritures (`+0x57`, `+0x55` à zéro) passent par un saut qui les refait, puis
  écrit `+0x51` à zéro.
- **Les relais.** Corps de la boucle de `180481460` : dans une tâche, la meilleure valeur du relevé,
  quelle que soit la ville du nœud (le maximum ne dépend pas des villes que la liste tient encore quand
  la tâche la parcourt ; une ville perdue pendant le tour compte jusqu'au tour suivant) ; hors des
  tâches, la valeur de la ville dans le dernier relevé de son joueur ; une ville absente du relevé
  (fondée ou prise pendant le tour) ne compte pas. Les sept contrôles de réservation : dans une tâche,
  une case est tenue si elle l'était au début du tour ; hors des tâches, la recherche du jeu. Le
  relevé ne sert qu'aux villes de son joueur et aux contrôles de son IA de contrôle : une autre tâche
  exécutée sur le même fil pendant une attente lit comme hors des tâches. Pour un joueur pas encore
  relevé (le tour d'un chargement), tout se lit comme dans le jeu. Relever au passage du gestionnaire
  qui lance les tâches ne suffisait pas : ce passage attend les tâches hors tour des IA de recherche,
  de culture et de diplomatie, il dépend donc de la machine, et les réservations changent entre deux
  passages.
- **Correctif POL à bit, réseau seulement, sans réglage.** `pol::bit(POL_BIT_ANALYSE_VILLES)`
  (correctifs POL, et ce correctif chez tous les humains : voir « Correctifs POL à bit »), et
  `BgdPartieReseau`. Sans eux, les relais appellent les mêmes fonctions que le jeu, dans le même
  ordre, le saut de la fiche fait les deux mêmes écritures, et les relevés sont effacés à chaque début
  de tour. Mac (arm64) : [analyse_villes_mac](src/analyse_villes_mac.rs), même règle, pas encore
  essayé avec un PC : posé seulement avec `macos_essai=on`, ou une fois son bit dans
  `MAC_SANS_ESSAI` ; sans, avec un Mac dans la partie, il est coupé pour tous.
- **Limites connues, par lecture.** L'évaluation de l'effet des quartiers parcourt les villes que le
  joueur a quand la tâche l'évalue : une ville prise pendant que les tâches de son joueur tournent peut
  compter sur une machine et pas sur l'autre. Un client qui rejoint en cours de tour n'a pas de relevé
  avant le début du tour suivant, alors que l'hôte en a un.
- **Garde-fou.** Les sites sont cherchés par leurs octets, aux mêmes endroits en 1.0.12.72 (même
  `.text` que 1.0.12.58) et en 1.0.12.74 (`1804814d0`, `1803d91b0`, `1803e2300`, `1803e4e10`,
  `1803e5d40`, `1803e25f4`, sept contrôles de `1803de70b` à `1803e79c3`). Le lancement d'une tâche doit placer la
  tâche en `+0x490` de l'IA de ville ; la meilleure case doit lire le joueur de la ville en `+0x90`
  puis `+0xd8`, et les fiches en `+0x4c8` (nombre en `+0x4d8`, 0x78 octets, emplacement en `+0x48`) ;
  les sept contrôles doivent appeler les deux mêmes fonctions ; les deux fonctions des quartiers sont
  trouvées par leurs appels dans l'évaluation de l'effet, leurs débuts vérifiés, et le tableau des
  notes des quartiers doit être en `+0x508` (données `+0x518`, nombre `+0x528`) ; la mise à jour d'une
  fiche doit écrire `+0x51` sur ses autres chemins, et la case à une caractéristique le lire ;
  l'écriture d'une réservation doit comparer la ville d'une case à l'identifiant en `+0xa8`. Sinon
  rien n'est posé et `ST_POL` est retiré.
- **Tests.** `cargo test` : sites et octets écrits, sites incomplets (rien n'est posé), maximum de la
  boucle, choix des valeurs (relevé du joueur, ville de la tâche comprise, meilleure valeur quelle que
  soit la ville du nœud, ville absente du relevé, IA de ville rendue à une autre ville, relevé suivant
  pendant une tâche, joueurs séparés, autre joueur sur le même fil, lecture hors des tâches, relevés
  effacés sans les correctifs POL), réservations du début du tour, fiches des autres villes lues dans
  la copie, vues des quartiers recalées dans la copie, code du saut de la fiche.

## Départ et fin de tour simultanés (option de partie « No First/Last moves (BGE) »)

[src/depart.rs](src/depart.rs), [src/ui_depart.lua](src/ui_depart.lua),
[src/ui_depart_chat.lua](src/ui_depart_chat.lua). Conception et reverse :
[depart_tour/README.md](../depart_tour/README.md).

- **Deux détours, posés à chaque partie.** L'envoi des messages de GameCore (`1800366b0`) : pendant
  l'attente, les ordres du joueur ne partent pas. La pause du minuteur de l'exe (`1400f8590` en
  DX12, retrouvée par signature dans les deux exe) : pendant l'attente, ses deux chronos restent à
  zéro ; au départ, ils repartent de zéro. Ni l'un ni l'autre ne touche la simulation.
- **Le protocole, en Lua** (`ui_depart.lua`, à la fin de `InGame.lua`) : prêt (`.bgd_pret <tour>`
  à l'hôte) quand l'interface a rattrapé le début du tour, départ (`.bgd_depart <tour>`) quand
  tous les humains équipés et connectés sont prêts, ou après 60 s. Signaux en messages privés,
  cachés par `ui_depart_chat.lua` (à la fin de `ChatPanel.lua`). Actif seulement si l'hôte a coché
  l'option (`BGD_DEPART_SIMULTANE`, ajoutée au salon par le proxy de démarrage) et que les
  correctifs POL sont actifs.
- **Synchro de tour de MPH coupée.** Le même bloc met `CPL_SYNCTURN` à faux sur chaque machine,
  option cochée ou non : elle ne synchronise rien.
- **Garde-fous.** Sans départ reçu, le proxy lève l'attente au premier ordre tenté après 120 s.
  Un joueur qui se reconnecte en plein tour reçoit le départ aussitôt ; après une migration d'hôte,
  les signaux repartent vers le nouvel hôte.
- **Fin simultanée** (même option). Quand le minuteur de l'hôte arrive à zéro, il envoie
  `.bgd_fin <tour>` à chacun ; à réception, le proxy ajoute 10⁶ s au cumul des chronos de l'exe,
  qui termine le tour du joueur à l'image suivante, puis les retire au début du tour suivant.
  Mêmes conditions que le départ, plus le minuteur détourné.
- **Réglage** `depart_signaux=on|off` (off) : les signaux restent visibles dans le chat, avec une
  ligne locale quand la fin de l'hôte termine le tour.
- **Le journal.** `depart : détours posés (envoi des ordres, minuteur en exe+0x…)`, puis
  `depart : attente`, `… retenu`, `depart : parti (…)`, et les lignes du bloc Lua (`prêt pour le
  tour N`, `tour N lancé`, `tour N : minuteur de l'hôte écoulé, fin envoyée`, `depart : fin du tour
  forcée (minuteur de l'hôte écoulé)`).
- **Tests.** `cargo test` (signature unique dans les deux exe, blocs ajoutés), `check_hooks.py`
  (site de l'envoi), et le protocole sur plusieurs machines simulées :

  ```bash
  lua proxy/tests/test_ui_depart.lua
  ```

## Délégations des coéquipiers (option de partie « Accept teammates' delegations (BGE) »)

[src/ui_delegations.lua](src/ui_delegations.lua), ajouté à `DiplomacyActionView.lua` après
`ui_diplomatie.lua`. Si l'hôte a coché l'option (`BGD_DELEGATIONS_EQUIPE`, ajoutée au salon par le proxy de
démarrage, cochée par défaut), une délégation envoyée par un coéquipier humain est acceptée sans ouvrir
l'écran du dirigeant, chez chaque joueur qui a BGE. Les correctifs POL ne sont pas nécessaires : la
réponse part sur le réseau comme un clic. Option absente (hôte Mac ou d'une version précédente) : comme
décochée.

- **La demande.** Sa notification « en attente » (`DIPLOMACY_SESSION`, valeurs `FromPlayer`, `ToPlayer`,
  `Initiator`, `StatementType`) est activée comme par un clic. Activée quand le joueur a fini son tour,
  elle ne fait rien : elle l'est de nouveau quand il le reprend, ou au début de son tour si elle est
  arrivée avant. Une demande d'un tour passé ne l'est plus : la session de l'envoyeur s'est fermée au
  passage du tour, une réponse ne crée plus la délégation, et la notification reste comme sans l'option.
- **La réponse.** La déclaration qui en sort reçoit celle du bouton Accepter
  (`DiplomacyManager.AddResponse`, « POSITIVE »).
- Délégations d'une IA ou d'un autre camp, autres demandes d'un coéquipier : la notification attend le
  clic, l'écran s'ouvre comme avant.

Test hors jeu : `lua proxy/tests/test_ui_delegations.lua`.

## Merveille retirée de la file après deux échanges

Analyse et trace : [wonder_queue/README.md](../wonder_queue/README.md). Quand une merveille déjà
posée revient en tête de file après un échange, `1801007a0` revérifie sa case avec `18025bad0`, qui
refuse : la merveille est retirée.

- **Le correctif actif : `ui_merveilles`** (voir le tableau des réglages de l'interface). Le proxy ne
  change aucune règle : l'interface du joueur renvoie le rajout de la merveille puis des échanges,
  des commandes du jeu que toutes les machines rejouent à l'identique. Pas de désynchro, même face
  à des joueurs sans proxy.
- **Mis de côté : le correctif dans GameCore**, [wonder_queue/merveilles_gamecore.rs](../wonder_queue/merveilles_gamecore.rs),
  qui faisait réussir le test de `180100a9a` quand la case porte encore le chantier de cette ville.
  Il change une règle chez un seul joueur et désynchronise la partie si les autres ne l'ont pas. Il
  n'est plus compilé ; son en-tête dit comment le rebrancher.

## Rendements d'empire après un gouverneur ou un personnage illustre

[src/rendements_empire.rs](src/rendements_empire.rs) et [src/ui_rendements.lua](src/ui_rendements.lua),
réglage `ui_rendements=on|off` (`-UiRendements`), on par défaut. Analyse et traces :
[empire_yields/README.md](../empire_yields/README.md).

- **Le défaut.** Après un titre de gouverneur, un déplacement de gouverneur ou un personnage
  illustre, le bandeau du haut garde ses anciens rendements jusqu'à un changement de citoyen.
  GameCore calcule pourtant les bons : ce sont les instantanés de l'interface qui ne sont pas
  refaits, ou refaits avant que l'action ne soit appliquée.
- **Côté GameCore.** Quatre détours notent le joueur local : promotion (`1802df340`), retrait
  (`1802df800`) et établissement (`180259b10`) d'un gouverneur, activation d'un personnage illustre
  (`180655560`). Une fois l'action appliquée, on appelle les gestionnaires de cache qu'un
  changement de citoyen déclenche (`0xc2f385c0`) : villes (`180072f80`), culture, foi, sciences,
  trésor. À la sortie de l'action, ou à la fin de la passe de `Game_Processor` (`18004afc0`) si
  elle s'y exécute : détour de `coalesce`, posé pour ce réglage même en mode Off ou en portée
  `cascade`.
- **Côté interface.** `ui_rendements.lua`, ajouté à `TopPanel.lua` : `OnRefreshYields` sur les
  événements de gouverneur et de personnage illustre, puis encore à `GameCoreEventPublishComplete`.
- **Sans désynchro.** Les gestionnaires ne font que lire l'état de jeu et poster un instantané à
  l'interface. Aucun événement Lua, aucune commande : face à des joueurs sans proxy aussi.
- **Journal :** `rendements d'empire : détours posés …`, puis, pour les 10 premiers de chaque
  partie, `rendements d'empire : <action> du joueur N, rafraîchi en fin de l'action|de passe` et
  `instantanés refaits pour le joueur N`, et
  `ui : …TopPanel.lua : rendements redessinés …`.
- **Tests.** `cargo test` (enregistrement d'événement, patch du vrai `TopPanel.lua`) ;
  `check_hooks.py` vérifie la pose et la restauration des quatre détours.

## Mods d'interface repris

[src/mods_ui.rs](src/mods_ui.rs) et [src/mods](src/mods). Analyse, choix et diagnostic de RMA :
[mods_ui/README.md](../mods_ui/README.md). Six mods du Workshop, repris avec leurs défauts corrigés,
plus les tours des routes commerciales.

| réglage | défaut | effet |
|---|---|---|
| `ui_charges=on\|off` (`-UiCharges`) | on | charges restantes sur le drapeau des unités qui en ont (Better Builder Charges Tracking, wltk) |
| `ui_routes=on\|off` (`-UiRoutes`) | on | tours avant la fin de la route sur le drapeau des négociants du joueur ; dans l'écran de choix des routes, l'or que reçoit la destination d'une route intérieure (Poundmaker), ajouté par [src/mods/routes_choix.lua](src/mods/routes_choix.lua) à `TradeRouteChooser.lua` ; test hors jeu : `lua proxy/tests/test_mods_routes_choix.lua` |
| `ui_notifications=on\|off` (`-UiNotifications`) | on | bouton « tout effacer » des notifications (NotificationClear, 336tarot) |
| `ui_bandeau=on\|off` (`-UiBandeau`) | on | nourriture, production, population, activités moyennes par ville et luxes dans le bandeau (TopPanel Extension Pro, 号码菌 / Azukii) |
| `ui_politiques=on\|off` (`-UiPolitiques`) | on | effet chiffré des cartes de politique (Extended Policy Cards, Aristos), avec RMA corrigé |
| `ui_rapports=on\|off` (`-UiRapports`) | on | écran des rapports de Better Report Screen (Infixo), avec RMA corrigé |
| `ui_ressources_equipe=on\|off` (`-UiRessourcesEquipe`) | on | ressources vues par un coéquipier, en icône pâle sur la carte (Team Resource Visibility Sharing, 号码菌), ajoutées par [src/mods/ressources_equipe.lua](src/mods/ressources_equipe.lua) à `WorldViewIconsManager.lua` ; test hors jeu : `lua proxy/tests/test_mods_ressources_equipe.lua` |

- **Le proxy prime.** Réglage actif, les fichiers du mod sont neutralisés quand l'exe les compile ou
  les lit, reconnus par leur nom et une marque de leur contenu. Réglage inactif, le mod reste tel quel.
- **Trois étapes par script.** L'accroche `luaL_loadbuffer` de `ui` remplace d'abord le texte entier
  (`mods_ui::remplacer`), applique ensuite ses correctifs, puis ajoute les blocs des reprises
  (`mods_ui::ajouter`). La compilation n'a lieu qu'une fois. Les XML passent par `mods_ui::xml`.
- **Fichiers embarqués.** Le proxy pose deux fonctions natives dans chaque contexte dont il change un
  script :
  - `Civ6Proxy_Charger(nom)` compile un fichier embarqué : les pages de BRS, RMA,
    [commun.lua](src/mods/commun.lua) et les textes ;
  - `Civ6Proxy_FinRoute` rend le tour de fin d'une route (voir plus bas).
- **RMA dans chaque contexte qui s'en sert**, l'écran du gouvernement et celui des rapports. Il tourne
  dans l'environnement du contexte hôte : HavokScript n'isole pas un chunk par `setfenv`. Toutes ses
  globales sont donc préfixées `RMA_`, et il travaille sur sa propre copie de `YieldTypes`.
  `proxy/tests/test_mods_rma.lua` vérifie qu'il ne change aucune globale de l'hôte.
- **Textes des mods** : [gen_textes.py](gen_textes.py) les lit dans les XML des mods et écrit
  `src/mods/textes.lua` et `textes.tsv`. Côté Lua, nos copies appellent `BGD_Lookup`. Côté XML,
  `mods_ui::traduire_xml` remplace les `"LOC_…"`, dans la langue rendue par
  `Localization::GetCurrentLanguage`.

  ```bash
  .venv/Scripts/python.exe -I proxy/gen_textes.py "C:/Program Files (x86)/Steam/steamapps/workshop/content/289070" proxy/src/mods
  ```

- **Le bandeau** est ajouté au script du contexte TopPanel, quel qu'il soit. C'est le premier compilé
  après la lecture de `TopPanel.xml` : toute la chaîne est alors chargée.
- **La fin d'une route commerciale** n'est pas exposée en Lua. `Civ6Proxy_FinRoute` la lit dans
  GameCore :
  - `18038f6c0` rend le gestionnaire de commerce ;
  - `180386480(gestionnaire + 0xc0, &origine, &destination)` rend la fiche de la route : le
    négociant en `+0x8` / `+0xc`, le tour de départ en `+0x4` ;
  - `18038f720(gestionnaire, départ)` rend la fin de la durée minimale.

  La route finit au premier retour du négociant chez lui après cette fin. Le bloc compte le trajet
  avec `TradeManager:GetTradeRoutePath`, à une case par tour.

  Les octets de ces trois fonctions sont vérifiés au chargement. La lecture se fait depuis le thread
  de l'interface, sans rien écrire.
- **Journal :**
  - `ui : mods repris : charges on, …`, avec les autres accroches ;
  - `ui : <script> : <ce qui est fait>, compilation réussie`, par exemple
    `TopPanel Extension Pro neutralisé ; bandeau de TopPanel Extension Pro` ;
  - `ui : <xml> : écran de Better Report Screen du proxy (fr_FR)` ;
  - `mods : fonctions natives posées` et
    `mods : fin des routes commerciales lue dans GameCore`.
- **Tests :**
  - `cargo test` : patchs des vrais fichiers du jeu, neutralisation des fichiers des mods, traduction
    du XML, octets des fonctions de commerce ;
  - `lua proxy/tests/test_mods_rma.lua` : corrections de RMA ;
  - `lua proxy/tests/test_mods_drapeaux.lua` : charges et routes ;
  - `lua proxy/tests/check_havok.lua <fichiers>` : syntaxe des scripts HavokScript.
- **Crédits** : section en bas de l'onglet BetterGameExperience (`PROXY_CREDITS` de
  `startup_proxy/src/options_proxy.lua`) :
  - Better Report Screen, Real Modifier Analysis et ReportsList Loader : Infixo ; onglets Unités et
    Accords d'origine : Greg Miller ; remerciements : nightfearer, Tyolan, copysoul, RohBang, Gorlod,
    Zergus, Rac, Aristos ;
  - Extended Policy Cards : Aristos ;
  - TopPanel Extension Pro : 号码菌 (Azukii) ; remerciements : JNNR ;
  - NotificationClear : 336tarot ;
  - Better Builder Charges Tracking : wltk ; remerciements : DeepLogic, 小小雨10101 ;
  - Team Resource Visibility Sharing : 号码菌.

## Défauts d'interface corrigés (raccourcis, émissaires, colon, déplacements)

Interface seule, rien ne part sur le réseau, pas de réglage (bugs purs). Ce sont des entrées de
`FIXES` dans [src/ui.rs](src/ui.rs), appliquées dès que l'accroche Lua est posée. Échap des émissaires, Entrée et
zone de déplacement : confirmés en partie le 2026-11-06 ; émissaires en attente : le 2026-11-08 ;
raccourcis et lentille du colon : encore à confirmer.

| fichier patché | défaut | correctif | analyse |
|---|---|---|---|
| `InGame.lua` (XP2 ou MPH) | raccourcis coupés en cours de partie : un contexte d'entrée (`GameOptions` du menu Échap fermé par une diplomatie, `Popup` du congrès empilé deux fois) reste en haut de la pile, et les actions du contexte `World` ne partent plus | [src/ui_raccourcis.lua](src/ui_raccourcis.lua), ajouté après le bloc du départ simultané : retire ce contexte quand son écran est fermé (au repos, à chaque touche, après une diplomatie), avec une ligne `BGD raccourcis : contexte d'entrée N retiré` dans `Lua.log` | [raccourcis](../analyses/raccourcis/README.md) |
| `MPHOptions.lua`, `VotePanel.lua` (MPH) | la pause de MPH passe au-dessus du menu MULTIPLAYER HELPER (Échap puis le bouton) et du vote de remap : la pause est une popup (priorité `PausePanel`, Utmost + 2), les deux panneaux de simples contextes d'InGame affichés par `SetHide(false)`, et le cadre de la pause (`ConsumeMouse`) prend les clics de leurs boutons | chaque `ContextPtr:SetHide(` devient `BGD_PopupMPH(`, définie sur la première ligne : afficher met le panneau dans la file des popups à la priorité du menu Échap (`InGameTopOptionsMenu`, Utmost + 5), masquer l'en retire ; seulement si le texte est celui de MPH | — |
| `CityStates.lua` (copie de BSM) | Échap fait glisser l'écran des émissaires sans `Close()` : les émissaires en attente restent, le blocage de fin de tour aussi | `OnClose` remis dans le gestionnaire d'Échap, comme dans le fichier du jeu (laissé tel quel) | [emissaires_echap](../analyses/emissaires_echap/README.md) |
| `CityStates.lua` (jeu ou BSM) | émissaires en attente effacés à chaque rafraîchissement de l'écran : émissaire, quête, guerre ou paix de n'importe quel joueur | [src/ui_emissaires.lua](src/ui_emissaires.lua), ajouté à la fin : les choix en attente sont gardés, sauf pour une cité-État détruite ou à laquelle l'équipe du joueur déclare la guerre ; une cité-État en guerre par son suzerain garde les siens, qui ne partent pas à la confirmation | [emissaires_reinit](../analyses/emissaires_reinit/README.md) |
| `MinimapPanel.lua` | lentille du colon vide sur les cases visibles : `OnCityAddedToMap` vide la couche à chaque ville fondée, par n'importe quel joueur, sans la recolorier (les cases du brouillard gardent leur ancienne couleur) ; défaut secondaire : les cases à 2 ou 3 d'une ville fondée hors des terres du joueur restent coloriées comme fondables (bit du cache de GameCore périmé) | `OnCityAddedToMap` redemande le coloriage, `OnFlushChanges` recolorie si la couche est allumée, [src/ui_colon_fin.lua](src/ui_colon_fin.lua) recolorie à la sélection d'une unité ; [src/ui_colon.lua](src/ui_colon.lua) passe les cases trop proches en interdites (villes révélées seulement, sous `pcall`) | [filtre_colon](../analyses/filtre_colon/README.md) |
| `ActionPanel.lua` | Entrée fait « Action suivante » même retirée des touches : `OnInputHandler` la teste en dur | [src/ui_entree.lua](src/ui_entree.lua) : Entrée n'agit que si l'action `EndTurn` porte Entrée, Maj+Entrée (fin de tour forcée) reste toujours actif ; première lecture notée dans `Lua.log` (`Action suivante = […]`) | [raccourci_entree](../analyses/raccourci_entree/README.md) |
| `SelectedUnit.lua` | pas de zone de déplacement sur un quartier défendable ennemi : le parcours de GameCore donne 0 PM à la case de départ | [src/ui_mouvements.lua](src/ui_mouvements.lua) enveloppe `RealizeMoveRadius` et refait la zone avec les chemins du survol (`GetMoveToPathEx`), dans ce cas seulement (quartier terminé ou non) : exploration par front, chemins réutilisés, cases inaccessibles écartées d'après la vraie case (infranchissable, eau sans embarquement, océan non débloqué), zones de contrôle ennemies dessinées et non traversées, zone en cache, budget de 50 ms ; lignes `BGD mouvements:` dans `Lua.log` avec `ui_mesure_mouvements=on` (`-UiMesureMouvements`, off par défaut, option avancée de l'onglet) ; test hors jeu : `lua proxy/tests/test_ui_mouvements.lua` | [quartier_capture_mouvements](../analyses/quartier_capture_mouvements/README.md) |
| `GreatPeoplePopup.lua`, `CivilopediaPage_GreatPerson.lua` | effet d'Imhotep à 175 quelle que soit la vitesse : `LOC_GREAT_PERSON_INDIVIDUAL_IMHOTEP_PRODUCTION_ANCIENT_CLASSICAL` écrit le nombre en dur (les autres ingénieurs passent par `{Amount}`), alors que les deux modificateurs (`_OTHER` 175, `_ANCIENT_CLASSICAL` 350) sont `ScaleByGameSpeed` : 87 et 175 en vitesse en ligne | [src/ui_imhotep.lua](src/ui_imhotep.lua), ajouté à la fin des deux fichiers : enveloppe `PopulateData` (écran des personnages illustres) et `GetModifierText` (Civilopédie), remplace ce texte par `LOC_BGD_IMHOTEP_EFFET` rempli avec les montants de la base × `CostMultiplier` de la vitesse (arrondi à l'entier inférieur) ; texte d'un autre mod laissé tel quel s'il ne porte plus 175 ; test hors jeu : `lua proxy/tests/test_ui_imhotep.lua` | — |

- **Journal :** `ui : …<fichier> : <correctif>, compilation réussie`, ou `laissé tel quel : <raison>`
  si le texte attendu manque.
- **Tests :** `cargo test` patche les vrais fichiers du jeu, de BSM et de MPH ; les blocs passent
  `lua proxy/tests/check_havok.lua`.
- **À vérifier en jeu :** que `Input.GetGestureDisplayString` rend bien le texte de
  `LOC_OPTIONS_KEY_RETURN` (sinon Entrée serait coupée pour tous, la ligne du journal le dira) ; que
  `Plot:GetArea()` existe côté interface (sinon repli sur le continent).

## Partie rechargée identique à la partie en cours (correctifs POL, contribution d'OzrielTheLost)

Deux modules, actifs seulement quand POL l'est, sans réglage joueur (les clés ne sont lues que par
les builds de diagnostic, pour comparer avec le jeu d'origine) :

- [unites_promises](src/unites_promises.rs) : la table des unités promises à la création d'un
  quartier (`MajorStartingUnits` avec `OnDistrictCreated` : bonus de difficulté de l'IA, départs en
  ère avancée) est écrite et parcourue dans l'ordre des clés. Avant, son ordre dépendait de
  l'histoire de chaque machine : après un rechargement, le hash de synchro différait sans réparation
  possible, et le colon et le bâtisseur étaient créés dans l'ordre inverse (identifiants échangés).
  Les unités données ne changent pas, seul leur ordre de création est fixé.
- [partie_chargee](src/partie_chargee.rs) : la passe d'après chargement n'écrit plus les
  améliorations mémorisées des joueurs (seule la machine qui charge le faisait) ; les écouteurs
  d'événements connectés en fin de lecture d'un joueur le sont à son début, comme sur une machine qui
  n'a pas rechargé ; les préférences de grande stratégie de l'IA sont remises à zéro après la lecture,
  comme dans une nouvelle partie (Sejong gardait −75 % de points de prophète).

Côté client, avec un réglage (`relecture_fidele`, options avancées, section Performances, activé par défaut) : pas POL,
un joueur peut le couper sans gêner les autres.

- [relecture](src/relecture.rs) : quand l'hôte renvoie une variable d'AutoArchive (delta ou données
  de création), le client la relit dans l'objet qu'il a déjà. Cinq de ces lectures, écrites pour un
  objet neuf, ne rendaient pas ce que l'hôte avait écrit : les opérations d'une unité et les boosts
  suivis par l'IA (`AI::Research`, `AI::CultureAi`) s'ajoutaient à ceux déjà là, un analyseur de
  résolution du Congrès mondial remettait ses quatre derniers champs à zéro après les avoir lus, les
  propriétés d'une case (laissées par un camp barbare, par exemple) n'étaient relues que si l'hôte
  en avait, et les couches d'unités de la carte (`Map.m_kUnits`, `180055310`) gardaient leur ordre
  de création et celles que l'hôte n'a pas. La carte du client différait alors à chaque contrôle.
  Les listes et les propriétés sont vidées avant la lecture, la remise à zéro est sautée, et les
  couches reprennent l'ordre de l'hôte (une couche qu'il n'a pas est libérée si elle est vide).
  Neuf autres perdaient ce que l'archive ne contient pas et que seul un chargement reconstruit :
  - les cases de la carte (`Map.m_aPlots`, `180055300`) prenaient des fiches neuves, sans le masque
    des domaines : les bateaux n'entraient plus dans les villes et les canaux du client, et les IA
    côtières ne construisaient plus de bateaux. Chaque case garde sa fiche, et son masque est
    recalculé (`18004c850`) si son quartier, son joueur ou sa merveille ont changé. Un canal que
    seul l'hôte avait reste fermé aux bateaux du client jusqu'au chargement suivant ;
  - les sites de colonisation de l'IA (`AI::GrandStrategic.m_settleCities`, `1804b9b50`) perdaient
    leur fonction de note : l'IA ne retenait plus aucun site de ville jusqu'au rechargement. Les
    régions relues reçoivent celle des régions qu'elles remplacent ;
  - le planificateur des villes de l'IA (`AI::GrandStrategic.m_cityPlanner`, `1804b9b60`) et son
    gestionnaire de victoire (`m_victoryManager`, `1804b9b70`) : leur lecture les remet à neuf avec
    les seules listes du dirigeant et perd celles que l'IA a activées depuis (une stratégie qui
    commence, par exemple), que seul le chargement rajoute. Avec l'expansion rapide, le client
    perdait sa préférence pour les sites à quatre ou cinq cases de sa ville la plus proche, 24 ou 30
    points de moins sur chaque site : l'IA des villes, la colonisation et la religion différaient à
    chaque contrôle jusqu'au rechargement, et de même les notes des technologies, des gouvernements
    et des politiques après une relecture du gestionnaire de victoire. En service, les deux gardent
    désormais leurs tables quand un delta les relit pour la même IA ; neufs (chargement), ils
    reçoivent les listes activées, par les ajouts du jeu. Les victoires que le gestionnaire poursuit
    (`+0x30`) sont relues sans ce que leur mise en route ou leur arrêt ajoute ou retire aux
    préférences de la grande stratégie : pour chaque victoire que la relecture met en route ou
    arrête, le jeu fait désormais de même, sans annonce ;
  - les équipes d'une opération de l'IA (`AI::Operation.m_teams`) : le rappel de delta du jeu
    (`1804e1a50`) détruisait les équipes relues et en refaisait des vides (`1804de200`). L'opération
    du client perdait les unités que l'hôte y avait recrutées, ces unités passaient à l'IA tactique,
    et ses tirages aléatoires en plus décalaient la suite de la partie jusqu'au rechargement. Les
    équipes relues sont gardées et reçoivent leur joueur et leur définition, comme au chargement.
    Quand l'hôte a fait l'opération en cours de partie, il a pu sauter des définitions non admises
    (`1804de200`) : une équipe du client peut alors être liée à une autre définition que chez lui ;
  - l'analyse de l'arbre des technologies de l'IA (`AI::Research.m_treeAnalysis`, `1804fc990`)
    perdait, pour chaque technologie, les unités et bâtiments qu'elle débloque : le nombre de tours
    avant chaque unité (`m_turnsToResearchUnit`) retombait à zéro chez le client à chaque tour,
    réparé puis perdu à chaque contrôle. Les entrées relues reprennent les listes de celles qu'elles
    remplacent ;
  - les cases découvertes par chaque joueur (`Visibility::Instance.m_pbPlayerRevealed`,
    `1803aeb70`) : avec Gathering Storm, la première fois qu'une grande civilisation découvre une
    case d'un fleuve, d'un désert, d'un lac, d'une chaîne de montagnes, d'une mer ou d'un océan sans
    nom, le jeu le nomme avec un tirage aléatoire, et aucune archive ne garde les noms. Une
    réparation qui donnait au client des cases découvertes chez l'hôte ne les nommait pas : le client
    nommait le fleuve plus tard, avec un tirage que l'hôte n'avait pas fait, et chaque décision de
    l'IA changeait ensuite jusqu'au rechargement. Ce que ces cases auraient fait nommer chez l'hôte
    est désormais nommé chez le client, puis le générateur est remis dans l'état que la réparation
    lui a donné : le nom est tiré à nouveau et peut différer de celui de l'hôte (seul le texte
    affiché change). Cela suppose que l'hôte a découvert ces cases avec une unité, la seule
    découverte qui nomme : un fleuve qu'il a découvert par ses frontières ou la vue d'une ville reste
    sans nom chez lui. La même lecture sert à d'autres variables (menaces, terrains interdits...),
    qui restent lues comme dans le jeu d'origine. À l'inverse, une réparation qui retirait au client
    des cases que l'hôte n'a pas découvertes laissait l'IA de ses villes les juger (`AI::CityBuild`,
    `1803e2aa0`) : une case n'est jugée que si son joueur l'a découverte, mais le jugement retient
    la première fois et ne le vérifie plus. Les notes de ces cases, à zéro chez l'hôte, différaient
    à chaque contrôle jusqu'à ce que l'hôte les découvre. Après une telle réparation, l'IA oublie le
    jugement d'une case que son joueur n'a plus découverte, comme si elle ne l'avait jamais jugée ;
  - le score d'ère des moments historiques (`GameHistoryManager.m_vkMomentList`, `180214220`) : un
    moment que seul l'hôte avait noté arrivait au client sans son score d'ère, que le jeu donne au
    joueur quand il note le moment. Les stratégies de victoire de l'IA qui comparent les scores en
    jugeaient autrement à chaque contrôle. Après la lecture, chaque joueur reçoit (`1801e1dd0`) ce
    que ses moments de l'ère en cours donnent de plus ou de moins qu'avant ;
  - un joueur qui revit (`Player.m_bIsAlive`, `180042b00`) : un delta qui rendait la vie à un joueur
    que seul le client avait éliminé ne posait que la variable, sans son état de tour, et les IA de
    ce joueur ne finissaient plus leur travail hors tour comme chez l'hôte. Le jeu le ranime
    désormais (`1802fa9a0`), pour un delta seulement : un chargement ranime lui-même. L'hôte n'a
    ranimé personne : le client seul voit l'annonce « joueur ranimé », et son IA diplomatique en
    reçoit l'événement.

  Le chargement d'une partie, qui lit dans des objets neufs, ne change pas.

  Sur l'hôte comme sur le client, avec le même réglage, et seulement si tous les détours de
  `relecture` sont posés : l'IA religieuse (`AI::Religious.m_conversionInfo`, `1804ec440`)
  laissait un octet non écrit dans son entrée de conversion d'une ville d'un autre joueur. Chaque
  machine écrivait ce qui se trouvait en mémoire, et le contrôle le trouvait différent à chaque
  tour, dans le jeu d'origine aussi. Rien ne lit cet octet ; il est désormais mis à 0. La boucle
  cesse quand l'hôte et le client ont tous deux cette version et le réglage activé.

Voir aussi `reparation_synchro`, `relecture_sur_place` et `maths_communes` dans
[startup_proxy](../startup_proxy/README.md).

## Places et numéros des objets après une réparation sur place (correctifs POL)

Les conteneurs à places de GameCore (unités, formations, villes, quartiers, IA de ville, opérations
et arbres de comportement de l'IA…) donnent à un nouvel objet la première de leurs places libres, et
au-dessus de la place un numéro de série tiré d'un compteur du conteneur. Ni la liste des places
libres ni le compteur ne sont dans l'instantané de synchronisation, seulement dans la sauvegarde.
Quand un client crée ou retire sur place un objet que l'hôte n'a pas (`creation_sur_place`, proxy de
démarrage), sa liste et son compteur ne suivent plus ceux de l'hôte : ses objets suivants prennent un
autre numéro, le contrôle les trouve d'un seul côté, et la réparation recommence à chaque tour. Deux
modules, correctifs POL à bit (voir « Correctifs POL à bit ») : actifs seulement quand POL l'est et
que tous les joueurs les ont (un Mac en arm64 avec `macos_essai=on`, ou une fois leur bit dans
`MAC_SANS_ESSAI`), en réseau, sans réglage :

- [places_libres](src/places_libres.rs) : une place rendue prend son rang dans la liste, triée par
  numéro, au lieu de passer en tête. La liste ne dépend plus de l'ordre des destructions, que la
  réparation ne suit pas, et un nouvel objet prend la plus petite place libre. Les huit fonctions de
  libération, une par type de conteneur, sont remplacées.
- [numeros_serie](src/numeros_serie.rs) : la série d'un nouvel objet est au moins une base tirée du
  tour de jeu (16 séries par tour, jusqu'au tour 1023). Deux compteurs qui ont divergé se retrouvent
  au premier objet d'un tour dont la base dépasse les deux, le tour suivant en général. Les numéros
  restent croissants dans le temps. Les quinze prises de place sont remplacées ; le tour est lu comme
  `Game.GetCurrentGameTurn` le lit.

Sans tous leurs sites (une GameCore non reconnue), la machine n'annonce pas les correctifs POL.
Journal : `places libres : …`, `numéros : …`.

## Tour d'un joueur absent qui reste fini (POL)

[absent_reactivation](src/absent_reactivation.rs), rapport BGE-4EB5B0. Quand l'hôte finit le tour
d'un joueur déconnecté (`absent_turn` du proxy de démarrage), l'automatisation de fin de tour de
GameCore peut rendre ce joueur actif de nouveau (une unité qui garde des mouvements), et plus
personne ne finit son tour. Pendant l'exécution d'un `PlayerTurnComplete` envoyé par un autre
joueur, et pour ce joueur seulement, la porte que GameCore consulte avant `AppRequestTurnUnready`
répond « non ». Correctif POL, parties réseau seulement.

- **Sites** (1.0.12.58, identiques en 1.0.12.74) : réception `180037b50`,
  `PlayerTurnComplete::Execute` `180039920`, appel de la porte `18005c98a`. La porte (`18005b640`,
  `18005b650` en .74) est la fonction que `congres` réécrit : l'appel détourné passe par sa
  version.
- Vérifié hors jeu par `check_hooks.py` sur les GameCore .58, du 2024-06-26 et .74 ; pas encore
  essayé en partie.

## Villes à convertir plus calculées pour les humains (POL)

[conversions](src/conversions.rs). `AI::Religious` est l'archive de synchro la plus réparée : dans
les rapports, 1 575 des 1 583 variables désynchronisées de cette archive sont `m_conversionInfo`
(`+0x1c8`), la liste des villes que l'IA veut convertir. Elle est recalculée une fois par tour
pour toute grande civilisation, humains compris, par une tâche d'analyse que
`Player::Processor::Update` lance hors du tour du joueur, à un moment propre à chaque machine. Seule
l'IA la lit (`Homeland.cpp`, unités religieuses).

- **Le détour.** `1804ec440` (`1804eb680` en .74) : sous POL, pour un joueur humain (`1802f9820`),
  l'octet « déjà calculé ce tour » (`+0x2b8`) est mis à 1 le temps de l'appel ; la fonction sort par
  son propre chemin et la liste reste celle de la sauvegarde, la même partout. Un joueur joué par
  l'IA garde le calcul.
- **Gain attendu.** Presque plus de réparation de cette archive et un journal de réparation qui ne
  sature plus. En temps de calcul, négligeable (estimé à moins d'1 ms par joueur et par tour).
- **Correctif POL, sans réglage.** Porté sous macOS ([conversions_mac](src/conversions_mac.rs),
  arm64 `0xaa4160` et x86_64 `0xaa9b80`, « joueur humain » `0x9bed74` / `0x9b5e40`). Un détour non
  posé ne retire pas `ST_POL`, sur aucun des deux systèmes : la machine garde le calcul et l'hôte
  répare comme avant.
- **Tests.** `cargo test` (signatures dans les GameCore .58 et .74 de `binaires_jeu`),
  `check_hooks.py` sur les trois GameCore ; pas encore essayé en partie.

## Mouvements des absents laissés au jeu, Multiplayer Helper (POL)

Rapports BGE-804165 et BGE-407E6F : un joueur parti pendant le chargement revient au T1 avec un
colon et un guerrier à 4 PM. Au départ d'un joueur, MPH (`OnDrop`, `data/MP_helper.lua`) note les
PM de ses unités et les met à 0, pour que l'IA qui reprend le joueur ne les joue pas. Au retour,
`RestoreUnits` les **ajoute** (`UnitManager.ChangeMovesRemaining`). Quand un début de tour les a
remis à neuf entre les deux, les unités ont leur maximum plus la valeur notée. Ici, chez les
clients, le départ sortait de la file avant le premier `GameUpdate` du T1 (Lua.log : `Ondrop`, puis
`OnGameTurnStarted: Turn 1`, puis `RestoreUnits` → `65536 4`).

Quand le slot d'un joueur parti reste humain ([drop_slot](src/drop_slot.rs) : détours posés et
protection des départs active, avec les correctifs POL ou le même niveau des départs chez tous),
aucune IA ne joue pour lui et l'immobilisation n'a plus d'objet.
[src/ui_mph_pm.lua](src/ui_mph_pm.lua), ajouté à la fin de `MP_helper.lua`, réenregistre
`OnDrop` et `OnConnect` :
- `OnDrop` ne fait rien si `Civ6RolloverProxy_SlotGarde()` vaut 1 (`drop_slot::garde`, relue à
  chaque départ, posée par `ui` dans l'état de ce script) ;
- `OnConnect` ne rend que ce qu'`OnDrop` a retenu sur cette machine. Slot gardé, rien. Pour un joueur
  dont le départ n'a pas été vu (machine qui a rechargé), plus d'erreur Lua sur `Drop_Data`.

Ce qui change et ce qui reste :
- Sans cette protection (un joueur sans BGE, ou sur une version d'un autre niveau des départs),
  l'IA reprend le joueur et MPH fait comme avant, ajout compris : un départ et un retour de part et d'autre d'un début de tour donnent
  encore trop de PM.
- Depuis le niveau 2 des départs, un joueur expulsé garde lui aussi un emplacement humain : aucune
  IA ne le reprend, l'hôte finit ses tours comme pour un départ (`drop_slot_regle::decide`). Au
  niveau 1, l'IA le reprenait et pouvait jouer ses unités dès le tour de l'expulsion.
- Les ordres déjà donnés continuent : quand l'hôte finit le tour d'un absent (`absent_turn`),
  l'automatisation de fin de tour de GameCore fait avancer ses unités en déplacement sur plusieurs
  tours ou en exploration automatique, dans le message `PlayerTurnComplete`, donc chez tout le
  monde. Avec des PM à 0, elles restaient sur place.
- La pause de MPH au départ d'un joueur (`DropControl.lua`, côté interface) n'est pas touchée.
- La décision est la même chez tous : la protection est fixée au chargement par les verdicts de
  l'hôte, ce bloc compte dans le niveau des départs (`version::NIVEAU_DEPARTS`), et
  `drop_slot` est posé avant `ui`, qui pose alors son accroche Lua (`ui::active`). Une machine où
  la fonction native manquerait (journal : « Civ6RolloverProxy_SlotGarde non posée ») garderait
  le script d'origine : elle seule immobiliserait les absents.
- Correctif de bug, sans réglage. Test hors jeu : `lua proxy/tests/test_mph_pm.lua` (le vrai
  `MP_helper.lua` et le bloc, avec et sans POL). Pas encore essayé en partie.

## Messages exécutés comptés, pour le cache des contrôles de synchro

[executions](src/executions.rs) ne change rien au jeu. Il compte les messages que GameCore exécute,
pour le cache des hachages de l'hôte de [cache_synchro](../startup_proxy/README.md) (proxy de
démarrage).

- **Le site.** GameCore n'exécute un message que dans sa fonction de réception, celle qui écrit
  « GameCore RECV (%i): %s ». Elle a deux appelants, en 2020 comme en 1.0.12.58 :
  - la boucle qui vide la file (`ProcessMessages`), par un `call` ;
  - la méthode du contexte que l'exe appelle pour un message immédiat, par un `jmp`.

  `BroadcastMessage` (« GameCore SEND ») n'exécute rien : il remet le message à l'exe, qui le
  renvoie par l'un de ces deux chemins.
- **La recherche, sans table d'adresses** ([src/pe.rs](src/pe.rs)) :
  - la chaîne, unique ;
  - la fonction qui la désigne, d'après la table des exceptions ;
  - exactement un `call` et un `jmp` vers elle, le `jmp` précédé de `mov ecx,edx ; mov rdx,r8`.

  Le moindre écart, et rien n'est posé.
- **Le compteur** est augmenté avant et après chaque exécution. C'est celui du proxy de démarrage
  (exports `BgdMessagesGameCore` et `BgdSuiviMessages`). Le déchargement du proxy coupe le cache
  avant de remettre les deux appels.

## Messages retenus tant que des écouteurs Lua attendent

[messages_retenus](src/messages_retenus.rs), correctif POL à bit en partie réseau, sans réglage : GameCore
arrête de vider sa file de messages tant qu'un événement suivi par
[attente_ecouteurs](../startup_proxy/README.md) (proxy de démarrage) attend ses écouteurs Lua. La tâche
de GameCore se termine, l'application appelle les écouteurs, et la tâche suivante reprend au message
suivant : les scripts de gameplay tournent juste après le message qui a lancé leur événement, sur
toutes les machines.

- **Le site.** La boucle de `ProcessMessages` compte les messages avant chacun d'eux et sort quand il
  n'y en a plus (`test ecx,ecx ; je`). Ce test, 26h octets avant l'appel de la réception que trouve
  `executions`, est vérifié par motif et remplacé par un saut vers un relais : il refait le test,
  appelle l'export `BgdEvenementsEnAttente` du proxy de démarrage, sort de la boucle si celui-ci
  répond 1 (le message reste en tête), sinon refait les deux instructions écrasées et reprend.
- À chaque `DllCreateGameContext`, il appelle l'export `BgdEvenementsNouvellePartie` du proxy de
  démarrage : ses comptes repartent de zéro avant les événements de la nouvelle partie.
- Le choix de retenir (POL, partie réseau, délai) est fait par le proxy de démarrage. Chaque
  événement suivi coûte à GameCore le reste de l'image de l'application, et les tours d'IA riches en
  tels événements s'allongent (voir son README).
- Sans le site posé (GameCore inattendu, mémoire refusée), ou avec un proxy de démarrage sans
  l'export : rien n'est posé et `ST_POL` est retiré, la machine n'annonce pas les correctifs POL.
  Posé après les modules qui lèvent `ST_POL`. Sans proxy de démarrage du tout, comme dans
  `check_hooks.py` : rien n'est posé et `ST_POL` reste, `pol::actifs` coupant déjà les correctifs POL.
- Le choix de retenir suit `attente_ecouteurs` et son bit (`POL_BIT_ATTENTE_ECOUTEURS`, voir
  « Correctifs POL à bit »).
- Mac (arm64) : [messages_retenus_mac](src/messages_retenus_mac.rs), la même boucle, dont le
  `cbnz w8` devient un saut vers un relais du même rôle, avec le chargeur
  (startup_proxy/src/macos_attente_ecouteurs.rs) ; remise à zéro par le détour de
  `DllCreateGameContext` (`drop_slot_mac`). Pas encore essayé avec un PC : posé seulement avec
  `macos_essai=on`, ou une fois son bit dans `MAC_SANS_ESSAI`.
- `cargo test` : le relais, et le site dans les GameCore 1.0.12.58 et 1.0.12.74 présents.

## Correctifs POL à bit

Les correctifs POL que tous les portages n'ont pas ont un bit chacun (`POL_BIT_*`,
[src/version.rs](src/version.rs)) et ne s'appliquent que si `pol::bit(POL_BIT_…)` est vrai : les
correctifs POL actifs, et ce correctif chez tous les humains de la partie (export `BgdPolBits` du
proxy de démarrage, d'après une annonce à part au salon, voir
[startup_proxy/README.md](../startup_proxy/README.md)). Le Mac a ceux de ses portages (`POL_BITS`
pour macOS), pas encore essayés avec un PC : il ne les pose et ne les annonce qu'avec `macos_essai=on`
([analyses/macos/TESTS.md](../analyses/macos/TESTS.md), section 4 bis), ou une fois confirmés,
quand leur bit est dans `MAC_SANS_ESSAI` (version.rs ; `MAC_SANS_ESSAI = POL_BITS` retire
l'interrupteur). Sans, avec un Mac, ils sont coupés pour tous et les autres correctifs POL restent
actifs. Un portage qui reçoit un de ces correctifs ajoute son bit à son `POL_BITS`. Proxy de démarrage absent ou sans cet export :
coupés. Journal : `pol: POL bits <bits> of <bits du portage>` à chaque changement.

## Limites du prototype

- **Versions du jeu connues seulement.** Le proxy lit la version du jeu dans l'exe (ressource de
  version) et la date d'édition de liens de GameCore. Les versions connues sont dans `BUILDS`
  ([src/patch.rs](src/patch.rs)) : 1.0.12.58 (deux GameCore : celui du 2023-11-11 et celui du
  2024-06-26, même code) et 1.0.12.74. La 1.0.12.72 n'est plus prise en charge depuis le
  2026-11-23 (ses joueurs sont passés à la 1.0.12.74) ; les adresses de GameCore écrites dans les
  modules restent celles de son GameCore, le même code que celui de la 1.0.12.58. Avec une autre
  version, ou un GameCore qui ne correspond pas à la version de l'exe, aucun correctif n'est posé
  et le journal le dit ; le proxy de démarrage le dit au joueur (voir
  [startup_proxy](../startup_proxy/README.md)). Un nouveau build demande de traduire ses adresses
  (`MOVED`, `FIXUPS`).
- **Multijoueur.** Testé avec deux joueurs seulement, le proxy étant chez l'hôte. Le cas où seul
  l'invité a le proxy n'a pas été essayé.
- **Un seul thread suivi.** Si un instantané était demandé depuis un autre thread pendant la
  cascade, il serait exécuté normalement.
- **Interface momentanément en retard.** Pendant la cascade, les infobulles de villes ne sont plus
  rafraîchies au fil de l'eau, mais une fois à la fin.
- **Couverture partielle.** Seuls les instantanés de villes et de diplomatie sont regroupés. Les
  autres gestionnaires de cache, plus petits, ne le sont pas.
- **Portée `message` : interface en retard d'une passe.** Les écouteurs Lua d'un événement émis
  pendant la passe voient encore l'ancien instantané de la ville ou de la diplomatie, jusqu'à la fin
  de la passe.
