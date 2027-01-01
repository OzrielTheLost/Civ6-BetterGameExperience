# Proxy de démarrage : winmm.dll

Le proxy de GameCore ([proxy](../proxy/README.md)) n'est chargé qu'au lancement d'une partie
Gathering Storm. Ce second proxy est chargé au démarrage de l'exe, avant le menu principal. C'est
lui qui fait charger le proxy de GameCore à la place de l'original (voir
[Le chargement du proxy de GameCore](#le-chargement-du-proxy-de-gamecore)). Il ajoute à l'écran
d'options du jeu un onglet **BetterGameExperience**, qui édite les réglages du proxy de GameCore
(`rollover_proxy.cfg`). Dans le salon multijoueur, il annonce sa version aux autres joueurs, et
l'hôte établit si tous ont le proxy ; chacun dit à tous, en arrivant, qu'il a BetterGameExperience
activé, et l'hôte peut lancer un BGE Check (voir [Le salon multijoueur](#le-salon-multijoueur--qui-a-le-proxy-)).
Au menu principal, il propose les nouvelles versions (voir
[La notification de mise à jour](#la-notification-de-mise-à-jour)). En partie, le menu Échap gagne
un bouton qui envoie un rapport de bug (voir [Le signalement d'un bug](#le-signalement-dun-bug)).

## Pourquoi winmm

Aucun fichier du dépôt Steam ne doit être remplacé : Steam remet les originaux à chaque
vérification des fichiers ou mise à jour du jeu. Il en traite une avant de télécharger un mod du
Workshop : rejoindre un salon qui demande un mod suffisait à désinstaller les proxys jusqu'à la
v0.3.0, qui remplaçaient `DatabaseDLL_FinalRelease.dll` et `GameCore_XP2_FinalRelease.dll`.
Steam ne supprime pas, en revanche, les fichiers qui ne sont pas dans son dépôt.

Les deux exe (DX11 et DX12) importent statiquement, depuis System32, des DLL de Windows qui ne sont
pas des KnownDLLs et que le jeu ne livre pas : `WINMM.dll`, `WINHTTP.dll`, `IPHLPAPI.DLL`,
`dbghelp.dll` et `VERSION.dll`. Le chargeur les cherche d'abord dans le dossier de l'exe.
- `VERSION.dll` est écartée : le moteur de compatibilité la charge depuis System32 avant l'exe (voir
  le README du proxy de GameCore, « Pistes écartées »).
- `winmm.dll` est chargée depuis `Win64Steam` par les deux exe, lancés directement ou par Steam :
  le moteur de compatibilité ne la précharge pas, et elle ne touche pas au graphisme.

Validé le 2026-11-05 avec un prototype qui ne faisait qu'écrire dans le journal : chargé par les
deux exe et par un lancement Steam, et toujours en place, même SHA-256, après une vérification de
l'intégrité des fichiers par Steam. La mise à jour du même jour (build 15296837 → 26407122) avait
remis les originaux des deux anciens proxys.

## Principe

- Le proxy est posé dans `Base\Binaries\Win64Steam` sous le nom `winmm.dll`. Les noms des fichiers
  posés sont dans [proxy/src/noms.rs](../proxy/src/noms.rs), communs aux proxys et à l'installeur.
- **Images et sons des signaux d'équipe** ([src/medias.rs](src/medias.rs)) : embarqués dans le
  proxy (`include_bytes!` de `ping_assets/`), posés dans `DLC\BGEPings` dans `DllMain`, avant que
  le jeu ne cherche ses mods. Un fichier identique n'est pas réécrit (le jeu garde son cache des
  mods), le `.modinfo` est écrit en dernier, un `BGEPings.modinfo` étranger n'est pas touché. Le
  journal le dit (`médias : …`). Sans droit d'écriture, rien n'est posé : le salon le sait
  (`Civ6Proxy_MediasPings`, clé `BGD_MEDIAS`) et l'hôte n'ajoute alors pas le mod à la partie.
- **Les relais.** Les 180 exports nommés de la winmm de Windows (liste dans
  [src/winmm_exports.txt](src/winmm_exports.txt)) et son ordinal 2, sans nom, sont des relais
  `jmp [rip+case]` générés par [build.rs](build.rs). Au début de `DllMain`, [src/relais.rs](src/relais.rs)
  charge la winmm de System32 par son chemin complet (`GetSystemDirectoryW` : le nom seul désignerait
  ce proxy, déjà chargé) et remplit les cases. Les modules qui importent winmm sont initialisés après
  elle. Un export absent de la winmm de cette version de Windows rend 0, et le journal le compte.
- Des renvois PE (*forwarders*) n'ont pas suffi : leur cible est un nom de module ou un chemin figé
  dans la DLL (`C:\Windows\System32\winmm`), faux si Windows est installé ailleurs.
- **Versions du jeu.** Les modules qui visent des adresses fixes de l'exe (absent_turn, flush,
  messages, pings, rejoin, relink, reload_all, snapshots, sync_notes) ont une table `EXES` dont
  chaque entrée porte le nom de sa version : `DX12 1.0.12.74`. La version du jeu est lue dans la
  ressource de version de l'exe (`exe::game_version`, commun aux deux proxys). Seules les entrées
  de cette version sont essayées ; leurs empreintes départagent DX12 et DX11 et refusent un exe
  différent sous le même numéro. Versions prises en charge : 1.0.12.58 et 1.0.12.74, celles de
  `patch::BUILDS` (commun aux deux proxys). La 1.0.12.72 ne l'est plus depuis le 2026-11-23.
- **Version non prise en charge** (`patch::unsupported_game`, version illisible comprise) :
  `DllMain` ne pose aucun correctif, ceux par signature compris (assets, bdd, pool, vsync…), et
  le journal dit `jeu … non pris en charge par BetterGameExperience`. Restent le chargeur (le
  proxy de GameCore refuse lui-même cette version) et l'accroche du Lua, pour le dire au joueur :
  - au menu principal, la version de BGE en bas à gauche est remplacée par « BGE : jeu … non pris
    en charge », en rouge, et un avertissement s'ouvre une fois par lancement du jeu, avant la
    notification de mise à jour (`maj.lua`) ;
  - dans le salon, un message rouge à tous à l'arrivée, sans annonce de version (`salon.lua`) ;
  - « Signaler un bug (BGE) » n'ouvre pas le formulaire : un popup explique que les rapports sont
    désactivés et invite à mettre le jeu à jour (`rapport.lua`).

  Native `Civ6Proxy_VersionNonPriseEnCharge([« vu »])`, dans le menu et le menu Échap.
- Au chargement, le proxy écrit `démarrage : proxy winmm chargé dans <exe>` puis
  `démarrage : exports relayés vers <winmm de System32>` dans le journal commun,
  `%LOCALAPPDATA%\Civ6RolloverProxy\RolloverProxy.log`.

## Le chargement du proxy de GameCore

[src/chargeur.rs](src/chargeur.rs). L'exe charge `GameCore_XP2_FinalRelease.dll` au lancement d'une
partie Gathering Storm ; son nom vient de `Expansion2.modinfo`. Il n'importe que `LoadLibraryW` et
`LoadLibraryA` pour charger des DLL.

- Dès `DllMain`, le proxy remplace ces deux entrées de la table d'imports de l'exe.
- Si le fichier demandé est `GameCore_XP2_FinalRelease.dll` (casse ignorée, avec ou sans `.dll`) et
  que `BGD_GameCore_XP2.dll` est posé dans le même dossier, c'est lui qui est chargé. Le proxy de
  GameCore charge ensuite l'original sous son vrai nom, par ses propres imports, qui ne passent pas
  par ce détour.
- Sans `BGD_GameCore_XP2.dll`, ou s'il ne se charge pas, l'original est chargé tel quel.
- Le journal le dit : `chargeur : <chemin> demandée, BGD_GameCore_XP2.dll chargé à sa place`.
- Les autres proxys cherchent celui de démarrage par son chemin complet, à côté de l'exe
  (`proxy/src/pol.rs`) : la winmm de System32 porte le même nom de module. Celui de démarrage cherche
  celui de GameCore sous le nom `BGD_GameCore_XP2.dll`.

## L'onglet BetterGameExperience

[src/options.rs](src/options.rs). L'écran d'options est le même contexte `Options.xml` /
`Options.lua` au menu principal et en jeu.

- **Les accroches.** Dès `DllMain`, le proxy remplace l'entrée `luaL_loadbuffer` de la table
  d'imports de l'exe et détourne sa lecture XML. Ce sont les accroches du proxy de GameCore, dans
  le module commun [proxy/src/exe.rs](../proxy/src/exe.rs), inclus par `#[path]`. L'entrée doit déjà
  viser HavokScript : sinon rien n'est posé, et le journal le dit.
- **Le XML.** Après `Options.xml`, on ajoute le bouton d'onglet
  ([src/options_proxy_tab.xml](src/options_proxy_tab.xml)) sous `AppTab`, et le panneau
  ([src/options_proxy_panel.xml](src/options_proxy_panel.xml)) avant `KeyBindings`.
- **Le Lua.** [src/options_proxy.lua](src/options_proxy.lua) est ajouté à la fin d'`Options.lua`,
  pour lire `m_tabs`. Il construit une liste déroulante par réglage, avec les instances du fichier
  (`PullDownParameterInstance`, `KeyBindingCategory` pour les titres). En tête, l'interrupteur
  général `actif` : sur « Désactivé », les autres listes sont grisées, mais leurs valeurs restent
  dans le fichier.
- **Les options avancées**, cachées par défaut comme les options vidéo avancées du jeu. Les
  sections dont le titre porte `avance = true` (performances du passage de tour, diagnostic) vont
  dans la pile `ProxyAdvancedStack`, qu'un bouton « Afficher les options avancées » montre ou cache.
  Restent visibles le confort et l'interface : général, interface, correctifs, mods d'interface
  intégrés, crédits. L'état du bouton est gardé d'une ouverture à l'autre de l'écran.
- **Réinitialiser BGE.** Un bouton rouge `ProxyResetButton`, ajouté au XML juste après
  `ConfirmButton`, n'apparaît que sur l'onglet BGE : `OnSelectTab` est enveloppé, et sur cet
  onglet le bouton se place à gauche et Confirmer se décale à droite, côte à côte ; ailleurs,
  Confirmer reste seul et centré. Le clic ouvre le pop-up du jeu (Oui / Non). Oui retire du
  fichier les lignes de toutes les clés de l'onglet (`Civ6Proxy_ReinitialiserReglages`), qui
  reprennent leur valeur par défaut ; commentaires et clés inconnues restent. Les choix en
  attente sont abandonnés. Le message « redémarrage nécessaire » suit si une valeur change et que
  le proxy de GameCore a déjà lu le fichier, ou qu'elle n'est lue qu'au lancement du jeu.
- **Les fonctions natives**, posées dans la table globale du contexte avant sa compilation :
  `Civ6Proxy_LireReglages()` rend le texte du fichier, 1 si le proxy de GameCore est installé, et 1
  s'il a déjà lu le fichier ; `Civ6Proxy_EcrireReglages(lignes)` fusionne des lignes `clé=valeur`
  dans le fichier, et rend aussi ce dernier indicateur, comme
  `Civ6Proxy_ReinitialiserReglages(cles)`, qui en retire les lignes de ces clés. Seules les
  lignes changées sont réécrites, et les doublons d'une clé changée sont retirés : `read_config`
  garde la dernière occurrence. HavokScript n'exporte ni `lua_pushlstring` ni `lua_pushboolean` :
  les chaînes passent par `lua_pushfstring("%s")`, les booléens par `lua_pushinteger`.
- **Redémarrage seulement s'il le faut.** Le proxy de GameCore ne lit le fichier qu'à son
  chargement, au lancement de la première partie. `gamecore_config_read` le demande à son export
  `RolloverProxyStatus` (bit 2, originale chargée), si le module est chargé.
  - Pas encore lu : **Confirmer** écrit le fichier sans autre message, et l'avertissement dit que
    les réglages prendront effet à la prochaine partie.
  - Déjà lu : **Confirmer** écrit le fichier puis lève `_PromptRestartApp`. Le jeu affiche son
    propre message « redémarrage nécessaire » (`LOC_OPTIONS_CHANGES_REQUIRE_APP_RESTART`), et
    l'avertissement le dit aussi.
  - **L'interrupteur général** (`actif`) demande toujours le redémarrage, partie lancée ou non : le
    proxy de démarrage le lit aussi au lancement du jeu (garde des messages, re-link, signaux,
    options de partie grisées). Il est marqué `demarrage = true`, comme `verif_maj`.
  - **Annuler** n'écrit rien. Chaque ouverture relit le fichier et met l'avertissement à jour.
- **Langue.** Textes dans la langue du jeu, parmi les 11 de BBG ([textes/](../textes/README.md)).
  Le nom et l'aide d'un réglage sont les clés `LOC_BGD_OPT_<CLÉ>_NOM` et `LOC_BGD_OPT_<CLÉ>_AIDE` :
  le test `textes_de_l_onglet` vérifie qu'elles existent pour chaque réglage.
- **Un mod qui remplace `Options.xml`** : sans le bouton et le panneau, le bloc Lua ne fait rien.
- **Coexistence avec le proxy de GameCore.** L'accroche Lua s'enchaîne d'elle-même : il lit notre
  accroche comme fonction d'origine. Pour la lecture XML, il trouve notre `jmp [rip+0]` au lieu du
  prologue et le recopie dans son trampoline. À son déchargement, il remet notre saut.
- **Le journal.** `options : accroches posées`, puis à l'ouverture des options
  `options : …Options.xml : onglet des proxys ajouté` et `…Options.lua : …, compilation réussie`,
  et `options : rollover_proxy.cfg enregistré (clé=valeur, …)` à chaque confirmation.

**Limiteur d'images.** Dans l'onglet Vidéo du jeu, le limiteur ne propose que 20, 30 et 60 images/s
(`tickInterval_options` d'`Options.lua`). Le proxy y ajoute, avant de compiler le script :
- **les entrées** : 45, 75, 90 et 100 images/s ;
- **les valeurs** : 21, 12, 10 et 9 ms de `TickIntervalInMS` (`AppOptions.txt`).

L'exe fait `Sleep` du reste de l'intervalle, en millisecondes entières, avec un minuteur réglé à
1 ms. Une image dure donc l'intervalle plus 0,5 à 1,5 ms. D'où, comme les valeurs du jeu (49, 32,
16), 1000 / n − 1, arrondi. Mesuré à 75 FPS (12 ms) : médiane 13,4 ms, soit 75 images/s (moyenne
71, à cause des accrocs que le jeu a aussi sans limite).
Le choix prend effet tout de suite et s'enregistre dans `AppOptions.txt` comme les autres.

Pas de réglage dans l'onglet BetterGameExperience : rien ne change tant qu'on ne choisit pas l'une de ces
entrées. Si la liste du jeu change de forme, elle reste telle quelle (journal :
`liste du limiteur d'images introuvable`). Mesures : [rollover](../rollover/README.md).

## Passer les logos au démarrage (`sauter_logos`)

Activé par défaut sous Windows, Steam Play et macOS. Jusqu'à la 0.17.0, il était désactivé par défaut
sous macOS, où l'activer bloquait le démarrage : l'exe n'enchaîne pas quand le logo de 2K ne s'ouvre
pas (corrigé dans macos_logos.rs). Pour revoir les deux logos, désactiver le réglage dans
**Options → BetterGameExperience**, puis relancer le jeu. Le réglage général `actif=off`
les laisse aussi s'afficher. La cinématique d'introduction garde son réglage `PlayIntroVideo`.

Le proxy détourne l'import `CreateFileA` de `bink2w64.dll` au démarrage. Seuls `logos.bk2` et
`LOGO_2KFiraxis.bk2` dans `Base/Platforms/Windows/Movies` sont traités comme des fichiers
absents. Les fichiers sur disque restent en place.

Sous macOS, le chargeur remplace les imports `_BinkOpen` et `_BinkOpenWithOptions` de l'exe, qui
reçoivent le chemin de la vidéo : `Bink2_Aspyr_Logo_Black_White_1080P_30FPS.bk2` (le logo d'Aspyr,
à la place de `logos.bk2`) et `LOGO_2KFiraxis.bk2` ne s'ouvrent pas. Code et relevé :
[src/macos_logos.rs](src/macos_logos.rs).

## Le profil des zones de l'exe (`profil_zones`)

Réglage de diagnostic, désactivé par défaut (onglet BetterGameExperience, section Diagnostic, ou
`proxy/install.ps1 -ProfilZones on`). Il prend effet au lancement suivant du jeu. Il n'existe que
dans les builds locaux : la release est compilée sans la feature `diag`
(voir [release/README.md](../release/README.md#diagnostic)). Code :
[src/zones.rs](src/zones.rs).

- **Ce que l'exe chronomètre.** Environ 1 170 zones nommées : image, interface, contextes Lua,
  événements de GameCore… Chaque zone est un objet de portée, ouvert par `140998450` (DX12) et fermé
  par `140998480` (`14098a7b0` en DX11). La fermeture n'écrit dans `Profile.csv` que les zones plus
  longues que leur seuil, et 500 fois au plus par zone.
- **Ce que fait le proxy.** Il détourne la fermeture dès DllMain, avant que l'exe exécute son code. Il
  la retrouve par une signature de 24 octets, identique dans les deux exes. Chaque zone est notée dans
  un tampon circulaire de 524 288 entrées (un clic du salon chronométré en ferme plus de 100 000) : thread, nom (47 octets au plus), début et fin en QPC.
- **Le fichier.** Un thread d'écriture vide le tampon toutes les 100 ms dans
  `%LOCALAPPDATA%\Civ6RolloverProxy\zones\zones-<pid>-<horodatage>.bin`, environ 1 Mo par seconde.
  Le format est décrit en tête de `zones.rs`. Les zones perdues parce que le tampon a débordé sont
  comptées dans le fichier.
- **L'analyse.** `rollover/capture.ps1` copie le fichier de la session dans la capture, et
  `rollover/analyze.py` (avec [rollover/zones.py](../rollover/zones.py)) en tire le temps propre de
  chaque zone. Les zones et la trace WPR partagent la même horloge, QPC : `analyze.py` attribue
  aussi les échantillons CPU à la zone ouverte sur leur thread à cet instant.
- **Le journal.** `zones : détour posé en exe+0x…`, puis `zones : écriture dans …`.
- **Le salon multijoueur.** Avec ce réglage, le salon est chronométré aussi. Code :
  [src/profil_salon.lua](src/profil_salon.lua) et `bloc_profil` dans `zones.rs`.
  - Ce qui est enveloppé : les fonctions globales du salon (celui de MPH ou du jeu), relevées dans
    son source, celles des fichiers qu'il inclut et les méthodes de `SetupParameters`, sauf
    `Utility_ToBool` et `Utility_SortFunction` (des centaines de milliers d'appels minuscules par
    clic). Ses gestionnaires d'événements et de contexte sont réinscrits avec leurs enveloppes.
  - Les étapes que `SetupParameters.lua` signale (`BeginProfiling`, `ProfileStep`, vides sans
    profil) deviennent des zones `lua:étape:<nom>` : « Cache Data », « Query Parameters »… de
    `Data_DiscoverParameters`.
  - Le fichier : chaque appel y devient une zone `lua:<fonction>`, à sa place sous les zones de
    l'exe.
  - Le journal : chaque appel Lua le plus externe de plus de 20 ms y est résumé (`profil salon : …`),
    avec le temps propre, le total et le nombre d'appels de chaque fonction, puis le temps des étapes.
  - Les images lentes : dans les 5 s qui suivent du Lua du salon, chaque image (`Civ6App_UpdateFrame`)
    et chaque traitement des entrées (`UIManager_ProcessInput`, hors de l'image : un clic y tourne) de
    plus de 100 ms y est résumé par temps propre de ses zones (`zones : image de …`,
    `zones : entrées de …`). « (hors zones) » est le temps qu'aucune zone ne couvre.
  - Pour lire le fichier : `python -I rollover/zones.py <fichier .bin> --pics [seuil en ms]` liste les
    images les plus longues et le contenu de chacune.

**Toute nouvelle fonctionnalité des proxys doit avoir son réglage dans cet onglet.** Le test
`cles_communes_avec_le_proxy` échoue si une clé lue par `read_config` (proxy/src/lib_windows.rs) manque à
`PROXY_REGLAGES` dans `options_proxy.lua`, ou l'inverse. Le libellé, l'aide et les choix se
donnent en français et en anglais.

## Débit Steam et taille des morceaux réseau (`trace_steam`, `morceaux_reseau`)

**Depuis la 0.15.0, la release envoie des morceaux de 16 384 octets**, sans réglage joueur, aux
conditions ci-dessous (tampon agrandi partout, même version annoncée par tous les joueurs
connectés). Une machine dont le tampon n'a pas pu être agrandi annonce `<version>-t0` : elle ne
compte pas comme équipée, et les correctifs POL se coupent aussi avec elle.

Dans les builds locaux (feature `diag`), deux réglages de l'onglet, section Diagnostic, qui
prennent effet au lancement suivant du jeu : `trace_steam` (off par défaut, absent de la release)
et `morceaux_reseau` (16384 par défaut, pour essayer d'autres tailles). Ce sont les outils de la
piste « morceaux plus gros »
([analyses/passage_de_tour_reseau](../analyses/passage_de_tour_reseau/README.md), piste 3). Code :
[src/debit_steam.rs](src/debit_steam.rs).

- **`trace_steam=on` : trace des envois et réceptions Steam. Aucune adresse de l'exe.**
  - L'entrée de l'import `SteamInternal_FindOrCreateUserInterface` est redirigée. Quand le jeu
    demande `SteamNetworking005`, `SendP2PPacket` et `ReadP2PPacket` sont détournés dans la table
    virtuelle de l'interface.
  - Toutes les 500 ms, une ligne par pair actif : paquets et octets envoyés et reçus, plus grand
    paquet, envois refusés par Steam (le jeu n'en sait rien), paquets trop grands pour le tampon du
    jeu. S'y ajoute la file d'envoi de Steam (`GetP2PSessionState` : octets et paquets en attente,
    relais ou direct).
  - Fichier : `%LOCALAPPDATA%\Civ6RolloverProxy\steam_debit-<pid>.log`. Il n'entre pas dans les
    rapports de bug. Un pair y est noté par un numéro et l'identifiant de compte de son SteamID.
- **`morceaux_reseau=off|4096|16384|60000` : morceaux plus gros (16384 en release).**
  - Un receveur au tampon d'origine (2 Ko) plante sur un morceau plus gros. Le 2026-11-23, un
    joueur sans BGE (`actif=off`) a planté en rejoignant un hôte réglé à 60 000.
  - **Au lancement**, seul le tampon de réception Steam de 2 Ko est remplacé par un tampon de
    128 Ko : il reçoit aussi bien les morceaux d'origine. Les envois gardent 1 166 octets. Il
    l'est sur toute machine, même réglée à `off`.
  - **En partie seulement**, la taille choisie s'applique quand les correctifs POL sont actifs et
    que chaque joueur connecté annonce la même version (`partie.lua`, native
    `Civ6Proxy_MorceauxReseau` : leurs SteamID). Un build de diagnostic annonce
    `<version>-diag`, plus `-m<taille>` avec ce réglage (`salon::version_annoncee`) : ni la version
    publiée, ni un build réglé autrement ne comptent comme lui. La release annonce sa version
    seule, toutes ses machines envoient donc la même taille.
  - **Retour à 1 166 octets** : correctifs POL coupés (salon), joueur non équipé, ou premier
    paquet Steam, envoyé ou reçu, d'un pair hors de la liste. Un nouveau venu écrit avant que
    l'hôte lui réponde. Un pair hors liste vu dans les 30 dernières secondes bloque aussi le
    passage aux gros morceaux. Le journal dit `debit steam : morceaux de … octets (raison)`.
  - **Injections à des adresses fixes, relevées sur 1.0.12.58 et 1.0.12.74** (table `EXES`, DX12 /
    DX11). Chaque site est vérifié octet par octet avant d'écrire.
    Sur une autre version, rien n'est posé et le journal dit `essai de morceaux non posé`.

    | Site | DX12 .58 | DX11 .58 | DX12 .74 | DX11 .74 | Ce qui est écrit |
    |---|---|---|---|---|---|
    | Réglage de session de la taille (plafond 1 166) | `1407f7ab0` | `1407f7330` | `1407fd2e0` | `1407fc1e0` | `jmp` vers son écriture finale, dont la valeur devient la taille choisie |
    | Remise à 1 166 | `1407f7780` | `1407f7000` | `1407fcfb0` | `1407fbeb0` | la valeur écrite |
    | Globale de la taille | `14128f328` | `14127c328` | `141294328` | `141282328` | la taille choisie |
    | `lea rbx,[tampon]` de `FSteamTransportThread::Update` | `14085dc4c` | `14085d96c` | `1408645ac` | `140861f9c` | l'adresse du nouveau tampon |
    | `mov r8d,800h`, 27 octets plus loin | `14085dc67` | `14085d987` | `1408645c7` | `140861fb7` | 128 Ko |

    Pour une nouvelle version, le test `chunk_sites_by_pattern` cherche les mêmes motifs dans
    chaque exe présent (`CIV6_EXE_74_DIR` ou le jeu installé, `CIV6_EXE_58_DIR`) et affiche les
    adresses : les recopier dans `EXES` avec le nom de la version.
  - Le nombre de morceaux d'un message (`1407f7ae0` en DX12 .58 : `(taille − 1) / globale + 1`)
    n'est calculé qu'à l'envoi, par le vidage de la file sortante (`FNetSession`, « Net Flushing
    Outgoing Message Queue »). La lecture des morceaux à la réception n'est pas encore relue :
    par prudence, seules des machines de même taille échangent des gros morceaux (voir plus haut).
    Essai du 2026-11-23, deux machines à 60 000 : contrôle de synchro de 490 Ko en 9 morceaux,
    sauvegarde de 2,9 Mo reçue en environ 4,5 s, autant de paquets et d'octets reçus qu'envoyés.
- **Lecture.**
  - Chronométrer l'envoi d'une sauvegarde ou d'un contrôle de synchro avec la taille du jeu, puis
    avec des morceaux plus gros, en regardant la file d'envoi se vider.
  - Si le débit en octets ne change pas, Steam limite en octets (fenêtre ÷ ping) : la piste ne
    rapporte rien.
  - S'il grandit avec la taille des paquets, Steam limite en messages, et la piste vaut un
    correctif POL.
- **Le journal.** `debit steam : …` dans `RolloverProxy.log`.

## Recherche de dirigeants

Dans le salon multijoueur, avec ou sans Multiplayer Helper (MPH), et dans la configuration solo,
ouvrir le menu d'un dirigeant puis saisir une partie du nom du dirigeant ou de sa civilisation.
Le champ reçoit le focus à l'ouverture et reste visible pendant le défilement. La recherche utilise
les noms de la langue du jeu, sans tenir compte des majuscules ni des accents. Effacer le champ ou
rouvrir le menu réaffiche la liste complète. Seul un clic sur un dirigeant change la sélection.
Le menu est élargi d'une petite marge de chaque côté, avec une place réservée à la barre de
défilement : les lignes ne couvrent plus la bordure et ne bougent pas quand la barre disparaît.

Le proxy de démarrage ajoute le champ et le filtre au Lua et au XML chargés par le jeu
(`StagingRoom` et `AdvancedSetup`). Le filtre passe les choix trouvés à la fonction d'affichage
d'origine et laisse le jeu ou MPH gérer les droits de chaque emplacement et le clic sur un choix.

Le salon repasse sur la liste de chaque joueur à chaque changement de configuration, souvent
plusieurs fois. Quand aucune recherche n'est en cours, que les valeurs reçues sont celles déjà
affichées et que le cadre a gardé ses dimensions, rien n'est refait. Le pilote de MPH, sans cache,
aurait reconstruit toutes les lignes à chaque passage.

## La liste des parties en ligne

`OnGameListUpdated` (`Lobby.lua`, jeu de base) trie et reconstruit toute la liste à chaque partie
reçue, et Steam les livre en rafale dans une même image. Mesuré le 2026-12-22 (Linux/Proton,
i7-1355U) : 37 appels dans une image, 3,7 s de gel ; 72 appels sur une session, 5,7 s.

[src/liste_parties.lua](src/liste_parties.lua), ajouté à la fin de `Lobby.lua`, garde chaque ajout et
chaque retrait immédiat, mais ne fait qu'un affichage pour tout le lot, à l'image suivante
(`ContextPtr:SetUpdate`). Un affichage demandé entre-temps (tri par colonne, par exemple) est fait
tout de suite et remplace celui en attente ; si l'écran est caché, l'attente est abandonnée.
PlayByCloud, qui n'affiche déjà qu'à la fin de la réception, ne change pas. S'il manque une des
fonctions attendues (autre version du fichier, mod), rien n'est modifié.

Pas de réglage : c'est un bug, sans effet sur la synchro. Windows, Proton et macOS (par
[src/macos_lua.rs](src/macos_lua.rs), le même bloc). Remesuré en jeu sous Proton le 2026-12-22, sur la
même machine : quatre rafales de 31, 33, 36 et 33 parties, images les plus longues de 0,22, 0,20, 0,28
et 0,20 s, contre 3,8, 2,7 et 3,2 s avant (rafales de 37, 33 et 38 parties). Test :
`tests/test_liste_parties.lua`.

## Choix d'un dirigeant plus rapide

Mesuré le 2026-12-07 avec le profil du salon (`profil_zones`), MPH, 14 emplacements : un clic sur un
dirigeant bloquait le traitement des entrées de 390 à 600 ms, de plus en plus au fil du salon. Cinq
causes, cinq correctifs d'interface (sans effet sur la synchro, pas de réglage : ce sont des bugs) :

- **La fuite des critères** (jeu de base, recopiée par MPH). `Data_DiscoverParameters`
  (`SetupParameters.lua`) range les lignes de `ParameterQueries` venues du cache de `CachedQuery`,
  puis leur ajoute leurs critères et dépendances. Les lignes restent en cache tant que la base de
  configuration ne change pas : chaque rafraîchissement en ajoutait un exemplaire de plus, et
  `Parameter_MeetsCriteria` relisait tout (de 7 à 66 ms par écriture en une quinzaine de clics, sans
  limite). L'accroche sur `SetupParameters.lua` vide ces deux listes avant de les remplir
  (`corriger_criteres`, salon_texte.rs) ; elles ne sont lues que par cette fonction, juste après. Dans
  tous les écrans qui incluent ce fichier, sous Windows. Si la ligne attendue manque (autre version
  du fichier), rien n'est changé et le journal le dit.
- **Deux rafraîchissements complets par clic.** Le clic de MPH remet la couleur alternative du
  joueur à 0, puis écrit le dirigeant. Chaque écriture relance `GameSetup_RefreshParameters` (partie et
  tous les joueurs, ~270 ms). [src/salon_rafraichissement.lua](src/salon_rafraichissement.lua) met en
  attente le rafraîchissement de l'écriture de `PlayerColorAlternate` d'un joueur : celui de
  l'écriture suivante le couvre, et part de l'état final. L'écriture elle-même et son envoi
  (`Network.BroadcastPlayerInfo`, dans l'écriture) ne changent pas. Sans écriture suivante (sélecteur
  de couleur), le rafraîchissement est fait à l'événement `GameCoreEventPublishComplete` suivant,
  environ une image plus tard. Les écritures de paramètres de partie, suivies d'un envoi de la
  configuration qui attend leur rafraîchissement, ne sont pas touchées.
- **`GetLocalModVersion`** (salon de MPH) parcourt tous les mods installés à chaque appel (~17 ms
  avec beaucoup de mods), deux fois par changement de joueur, chez tout le monde. Les versions
  locales sont gardées 5 s, et oubliées à chaque `Events.ModStatusUpdated`.
- **Les bans de MPH relançaient un second rafraîchissement chez l'hôte.** `BAN_1` à `BAN_10`,
  paramètres de partie cachés, valent `LEADER_NONE` par défaut, et le salon de MPH remet `BAN_1` à
  `BAN_6` à `LEADER_NONE` à chaque image (`QuickRefresh`, formats de ban 0 et 1). Leur domaine, la
  requête `BansQuery`, ne contient `LEADER_NONE` que par une ligne `Players` de domaine `PLAYER_NONE`
  qu'aucun mod ne fournit : à chaque rafraîchissement, l'hôte y écrivait le premier dirigeant de la
  liste (Abraham Lincoln), écriture qui relançait un second rafraîchissement complet (~95 ms des
  ~180 ms d'un clic). Effet de bord probable dans MPH : `BAN_7` à `BAN_10` restaient à Lincoln,
  compté comme banni dans les drafts (formats 3 et 4). [src/option_partie.lua](src/option_partie.lua)
  ajoute `LEADER_NONE` (nom `LOC_LEADER_NONE_NAME`, en tête) aux `DomainValues` de `BansQuery`, si la
  requête attend `PLAYER_NONE` et que la valeur manque ; vérifié une fois par état de la base.
- **La liste des dirigeants permis relançait aussi un second rafraîchissement chez l'hôte.** Quand
  un joueur prend une civilisation, MPH marque `Invalid` ses dirigeants pour les autres emplacements
  (option sans doublons) ; pendant le rafraîchissement, la clé `LEADER_VALUES` (dirigeants permis,
  valeur annexe de `PlayerLeader`) de chacun des autres emplacements est réécrite (23 sur 24 mesurés),
  et toute écriture pendant un rafraîchissement en demande un autre complet, qui ne change plus rien.
  Aucun paramètre du salon ne dépend de `LEADER_VALUES` : seul le jeu la lit, au lancement.
  [src/salon_rafraichissement.lua](src/salon_rafraichissement.lua) suit chaque lot d'écritures d'un
  joueur pendant un rafraîchissement (`Config_BeginWrite` à `Config_EndWrite`) : s'il ne change que
  cette clé, sans changer le dirigeant (écrit par `SetLeaderTypeName`, comparé avant et après), il ne
  demande pas d'autre rafraîchissement. L'écriture et l'envoi des infos du joueur restent faits ; tout
  autre lot (autre clé changée, effacement, paramètre de partie), ou hors rafraîchissement : inchangé.

Tests : `tests/test_salon_rafraichissement.lua`, `tests/test_option_partie.lua` (bans),
`corriger_criteres` dans les tests de salon.rs.

## Raccourcis de Better Spectator Mod

F1, F2 et F4 ouvrent puis referment aussitôt le classement mondial, les cités-États ou les
routes commerciales. Le mod relance l’initialisation de PartialScreenHooks.lua. Avant ce second
appel, [src/hotkeys.rs](src/hotkeys.rs) retire le premier gestionnaire de raccourcis.

## Presets de Multiplayer Helper

Voir [analyses/lobby/README.md](../analyses/lobby/README.md), L2 et L2b.

- **Lignes des presets PPL** (`MPH_PRESET` 8 = PPL Duel, 9 = PPL Team), corrigées dans la base de
  configuration par [src/option_partie.lua](src/option_partie.lua), une fois par état de la base.
  Seule compte la base de l'hôte, qui applique les `ConfigurationUpdates` :
  - PPL Team en taille Small au lieu de Duel (lignes copiées du preset duel) ;
  - niveau de la mer bas pour les deux (MPH : classique en équipe) ;
  - carte Pangée Ultime de BBM (`pangaea_ultima.lua`), si BBM la fournit ;
  - ridges de BBM (`BBSRidge`) classiques au lieu de standard, si BBM est actif ;
  - nom français de PPL Duel : « Duel PPL » au lieu de « PPL dû » ;
  - Goody Huts de Sailor Cat à 175 %, sans expérience, technologie ni soins, si le mod est actif.
- **Nombre de cités-États de PPL Team à 0 ou à 12.** `CheckPreset` (HostGame.lua de MPH) écrivait
  en dur 12 : hors des bornes de la taille (Duel 0-6, Tiny 0-10), le nombre retombait à 0 ; sinon
  il écrasait le choix de l'hôte. [src/presets_mph.rs](src/presets_mph.rs) retire la ligne : le
  nombre suit le défaut de la taille.
- **Nombre choisi perdu à l'ouverture du salon.** `MapSize_ValueChanged` (GameSetupLogic.lua) remet
  le défaut de la taille à chaque appel, même quand seules les bornes sont à resynchroniser.
  [src/presets_taille.lua](src/presets_taille.lua) range la taille vue dans la config de partie
  (`BGD_CS_TAILLE`) et garde le nombre si la taille est la même et le nombre dans les bornes.
- **Équipes automatiques** (`equipes_presets`, actif par défaut, lu à chaque fois : sans
  redémarrage). Pour CWC (1), Squadrons CivFR (3), CPL Premier League (4), PPL Duel (8) et PPL Team (9),
  l'hôte pose les équipes dans l'ordre des emplacements : 1v1 1-2 (Est contre Ouest), 2v2 1-2-2-1, 3v3 1-2-2-1-1-2, 4v4
  1-2-2-1-2-1-1-2 ([src/presets_equipes.lua](src/presets_equipes.lua), ajouté au HostGame.lua de
  MPH). Seulement quand le preset ou le nombre d'emplacements change : une équipe modifiée à la main
  reste.
  Les spectateurs de Better Spectator Mod (`LEADER_SPECTATOR`) sont hors du motif : un 2v2 avec deux
  spectateurs garde 1-2-2-1 sur les quatre autres.
- **Retiré le 2027-01-01 : l'hôte au 2e emplacement** pour PPL Duel et PPL Team (en 0.17.0 et 0.18.0).
  Un joueur dont la connexion est traitée entre la diffusion du swap et son application chez l'hôte ne
  le reçoit jamais et se croit à la place de l'hôte ([analyses/lobby](../analyses/lobby/README.md)).
  L'hôte change de place à la main. Une version qui attend la fin des arrivées et signale le joueur
  concerné est dans l'historique (commit 3b7fc38), pas essayée en jeu.

Windows et macOS : textes communs dans [src/presets_texte.rs](src/presets_texte.rs), accroches dans
presets_mph.rs (Windows) et [src/macos_presets.rs](src/macos_presets.rs) (macOS, natives à une seule chaîne et
cale). Tests : `tests/test_option_partie.lua` (presets), `tests/test_presets_mph.lua`, tests de presets_texte.rs,
presets_mph.rs et macos_presets.rs.

## Le salon multijoueur : qui a le proxy ?

[src/salon.rs](src/salon.rs) et [src/salon.lua](src/salon.lua). Certains correctifs changent la
simulation : chaque machine recalcule la partie (lockstep), donc un joueur sans le proxy, ou d'une
autre version, se désynchroniserait. Ce sont les **correctifs POL** (« proxy-only lobbies ») : ils
ne s'activent que si tous les humains ont BetterGameExperience à la même version. Les autres correctifs
(interface, performances sans effet sur la partie) n'en dépendent pas.

- **La version** est dans [proxy/src/version.rs](../proxy/src/version.rs), commune aux deux
  proxys : l'augmenter à chaque version qui change la simulation ou cet échange. Elle n'est pas
  réglable, et seule elle est échangée : les correctifs POL n'ont pas de réglage local (les options de
  partie, choisies par l'hôte, viennent de la configuration de la partie).
- **L'accroche.** La même accroche `luaL_loadbuffer` que l'onglet ajoute `salon.lua` à la fin de
  `StagingRoom.lua`, ou de son remplaçant du même nom (celui de MPH, par exemple), après avoir posé
  `Civ6Proxy_Version()`, `Civ6Proxy_Jeton()`, `Civ6Proxy_Journal(texte)` et
  `Civ6Proxy_FixerPol(actif, raison)`. Le bloc ne s'appuie que sur les événements du jeu et sur
  `StartLaunchCountdown`, présents dans les deux versions. Il ne fait rien hors de la période où le
  salon est ouvert : de l'ouverture au chargement de la partie (`LoadScreenContentReady`) ou au
  départ (`LeaveGameComplete`). Le contexte reste chargé en partie et y reçoit encore les
  événements ; `ContextPtr:IsHidden()` ne suffit pas, le salon s'affichant en différé
  (`QueuePopup`).
- **Qui s'annonce.** Seule une machine qui appliquera les correctifs POL. `Civ6Proxy_Version()` rend
  nil et la raison si le proxy de GameCore n'est pas installé, si `actif=off`, ou, une fois chargé,
  s'il n'a pas posé ses correctifs POL (bit 16 de `RolloverProxyStatus`), ou si un correctif POL de
  ce proxy ne s'est pas posé (`salon::retirer_pol`). Elle ne s'annonce pas, et compte donc comme sans
  BetterGameExperience.
- **Les deux DLL à la même version.** La version annoncée est celle de `winmm.dll`, mais les
  correctifs POL sont ceux de `BGD_GameCore_XP2.dll` : après une installation partielle (une seule
  des deux mise à jour), le salon serait vert alors que les joueurs n'appliquent pas les mêmes
  règles. Avant de s'annoncer, ce proxy lit donc la `VERSION` du proxy de GameCore : son export
  `BgdVersion` s'il est chargé, sinon, au premier salon d'une session, la marque
  `BgdVersion=<version>` de son fichier (relue seulement s'il change). Si elle diffère de la sienne,
  ou si le proxy de GameCore n'en a pas (antérieur à l'export), la machine ne s'annonce pas. Le
  journal le dit : `salon : versions différentes : winmm.dll 0.8.0, BGD_GameCore_XP2.dll 0.7.1
  (installation partielle ?)`. Les deux DLL compilent le même `proxy/src/version.rs` : une release
  les produit au même commit, donc à la même version.
- **Les jetons.** Les configurations de joueur sont enregistrées avec la partie : une sauvegarde
  rechargée rapporte les annonces et le verdict d'une session précédente, peut-être chez des
  joueurs qui n'ont plus le proxy. Chaque ouverture du salon, et chaque migration d'hôte, tire donc
  un jeton pour l'hôte et un pour chaque joueur.
- **L'annonce.** Chaque joueur écrit dans sa configuration de joueur `BGD_VERSION =
  <version>@<jeton de l'hôte>#<son jeton>~<son identité>`, puis la diffuse
  (`Network.BroadcastPlayerInfo`, sans effet sur le statut « prêt »). Une annonce qui ne porte pas le
  jeton actuel de l'hôte ne compte pas.
- **Le débit des annonces.** Deux machines qui se croient au même emplacement (swap de l'hôte manqué)
  se réécrivent sans fin, et les autres suivent. Chaque machine limite donc ses propres diffusions :
  une réserve de 10, qui en regagne une tous les 4 tics du minuteur (environ 2 s). L'intervalle double
  chaque fois que la réserve se vide (8 tics après la première rafale, 32 au plus) et revient à 4 quand
  elle est pleine. Les valeurs sont toujours écrites
  tout de suite sur la machine ; ce qui n'a pas pu partir part en une seule diffusion au crédit
  suivant. Au compte à rebours, et dès que le salon se cache, elle part sans égard au débit. Sans le minuteur, pas de limite. Le
  journal : `salon : announcement broadcasts throttled: one every <n> ticks`.
- **L'identité.** C'est l'identifiant Steam du joueur, lu dans le nom réseau de son emplacement
  (`NETWORK_NAME = <nom>@<identifiant>`, sinon `GetNetworkIdentifer`). Un swap d'emplacements
  n'échange que le nom réseau et l'état « prêt » : l'emplacement garde ses autres valeurs, annonce
  comprise ([analyses/lobby](../analyses/lobby/README.md)). Sans identité, un joueur sans le proxy
  qui prenait l'emplacement d'un joueur équipé héritait de son annonce, valide pour ce salon, et le
  salon le croyait équipé (rapport BGE-141E15 : swap de Mateo et StulioS, verdict passé à 1). Une
  annonce compte donc seulement si son identité est celle de l'occupant actuel. Sans identité
  (réseau local, annonce d'une version précédente), un jeton personnel présent sur deux
  emplacements ne compte pour aucun. La même règle sert à l'hôte en partie (`partie.lua`, un remplaçant sur l'emplacement
  d'un joueur parti), aux options de partie (`option_partie.lua`), au départ simultané
  (`proxy/src/ui_depart.lua`) et aux signaux d'équipe (`proxy/src/mods/pings/common.lua`).
- **Le verdict** est celui de l'hôte, le même pour toutes les machines : `BGD_VERDICT =
  <version>@<jeton de l'hôte>:<1|0>:<jetons>` dans sa configuration de joueur. 1 si tous les
  humains connectés annoncent sa version avec son jeton ; les jetons de tous ceux dont il a reçu une
  annonce de ce salon, quelle que soit leur version. Un client ne croit le verdict que s'il y trouve
  son propre jeton du moment : un verdict sorti d'une sauvegarde, chez un hôte qui n'a plus le
  proxy, ne peut pas le contenir. Les IA et les joueurs déconnectés ne comptent pas. Hôte sans
  proxy : pas de verdict valable, donc pas de correctifs POL. Ni la configuration de partie (sa
  diffusion remet tout le monde « pas prêt »), ni le hotseat, ni PlayByCloud (pas de salon commun)
  ne servent.
- **Les messages.** Au démarrage du compte à rebours de lancement, dans le chat, pour tous, une fois
  par contenu, en anglais ; chaque machine équipée les affiche dans sa langue (`BGD_TxtChat`, voir
  [textes/](../textes/README.md)). Leur sens, en français :
  - l'hôte, en rouge : `BGE - Sans BetterGameExperience : Bob. BetterGameExperience d'une autre version que
    0.2.0 : Zoé (0.1.0). Correctifs POL désactivés pour cette partie.` ;
  - l'hôte, en vert : `BGE - Tous les joueurs ont BetterGameExperience 0.2.0 : correctifs POL actifs.` ;
  - si l'hôte n'a pas reçu notre annonce, le premier client équipé, par ordre d'identifiant, en
    rouge : `BGE - L'hôte n'a pas BetterGameExperience, ou pas une version compatible : correctifs POL
    désactivés pour cette partie.` Équipé : son annonce a changé depuis l'ouverture du salon, ce
    qu'une annonce restée d'une sauvegarde ne fait pas. Un client arrivé après l'annonce d'un autre
    ne la voit pas changer : les deux peuvent alors écrire le même message, mais il n'en manque
    jamais.
- **L'annonce d'arrivée.** À chaque ouverture du salon (pas à une migration d'hôte), une machine dont
  BetterGameExperience est actif (celle qui s'annonce, voir « Qui s'annonce ») écrit à tous, en vert :
  `BGE - Bob has BetterGameExperience 0.9.0 enabled.`, avec la version exacte, traduit chez les
  joueurs équipés (`Bob a BetterGameExperience 0.9.0 activé.`). Elle part au premier tic du
  minuteur du salon (environ 0,5 s après l'ouverture), ou tout de suite si le minuteur manque.
  Proxy désactivé dans les options (`actif=off`) : pas d'annonce.
- **Le BGE Check.** Un bouton **BGE CHECK**, distinct du « MOD CHECK » de MPH (qui vérifie les mods) :
  il ne vérifie que BetterGameExperience. Visible seulement chez l'hôte, et seulement si
  BetterGameExperience est actif chez lui, dans un salon en réseau (ni hotseat, ni PlayByCloud) ;
  caché pendant le draft de MPH, dont le bouton RESET occupe la même place.
  - **Le XML.** Après la lecture de `StagingRoom.xml` (celui du jeu ou de MPH), `patch_staging_xml`
    ([src/salon.rs](src/salon.rs)) ajoute `BGD_CheckButton` juste après `BackButton`, dans la barre
    du haut : `Anchor="L,C" Offset="180,0" Size="150,38"`, le miroir du `MOD CHECK` de MPH
    (`Anchor="R,C"`, même décalage et même taille) par rapport à l'axe vertical du centre de
    l'écran. À la fin du contexte, le minuteur `BGD_SalonMinuteur` (une `SlideAnim` d'environ
    0,5 s, comme celui du suivi des rapports). Sans `BackButton`, le fichier reste tel quel et le
    journal le dit (`salon : StagingRoom.xml laissé tel quel : …`) : ni bouton, ni minuteur.
  - **Le protocole**, comme celui du départ simultané, par messages privés cachés : l'hôte tire un
    jeton et envoie à chaque humain connecté `.bgd_check <jeton>`. Le bloc de chaque machine équipée
    répond à l'hôte, même désactivé, `.bgd_version <jeton> <version installée> <1|0>` (1 :
    BetterGameExperience actif ; `Civ6Proxy_VersionInstallee()` donne la version même désactivé).
    Une réponse d'un autre jeton, ou une demande qui ne vient pas de l'hôte, est ignorée. Les
    messages `.bgd_` ne s'affichent pas chez qui a BetterGameExperience ; un joueur sans le proxy les
    voit, comme les signaux de MPH quand on n'a pas MPH.
  - **Le bilan**, pour tous, quand tous ont répondu (ou sont partis), sinon au bout de 12 tics
    (environ 6 s) ; le bouton est grisé jusque-là. En vert :
    `BGE - BGE Check: every player has BetterGameExperience 0.9.0 enabled (Hôte, Bob).` ; sinon, en
    rouge : `BGE - BGE Check (host: 0.9.0). Same version: Hôte. Other version: Bob (0.8.0). Installed
    but inactive: Zoé (0.9.0). No answer (without BetterGameExperience): Léo.` (`-` pour une liste
    vide). Le BGE Check ne change ni l'annonce ni le verdict : il ne fait qu'informer.
- **L'état lu par le proxy de GameCore.** `BgdPolActifs`, export de ce proxy, rend 1 si les
  correctifs POL sont actifs pour la partie en cours. L'interface le tient à jour par
  `Civ6Proxy_FixerPol` :
  - le salon le met à 0 à chaque ouverture, puis à sa conclusion du verdict après chaque annonce ;
  - au chargement d'une partie qui n'est pas en réseau (solo, hotseat), `chargement.lua`, ajouté à
    la fin de `LoadScreen.lua`, le met à 1 : une seule machine, rien à désynchroniser ;
  - en réseau, rien d'autre ne le change jusqu'au prochain salon.
- **Les bits des correctifs POL.** Les correctifs POL que tous les portages n'ont pas ont un bit
  chacun (`POL_BIT_*` et `POL_BITS`, proxy/src/version.rs ; le Mac a ceux de ses portages, en
  arm64, posés quand ils sont dans `MAC_SANS_ESSAI` : tous depuis le 2026-12-29).
  Chaque machine écrit `BGD_POL_BITS = "<ses bits>#<son jeton personnel>"` ; une machine sans la
  native `Civ6Proxy_PolBits` (un Mac qui ne pose aucun bit) n'en écrit pas et efface celle d'une
  session précédente.
  L'hôte tient `BGD_VERDICT_POL_BITS = "<bits>@<son jeton>"` : ses bits que chaque humain connecté
  annonce aussi, avec une annonce valide de ce salon. Export `BgdPolBits` : les bits de ce verdict
  que ce portage a, aucun sans les correctifs POL, tenus aux mêmes moments que `BgdPolActifs`
  (salon, compte à rebours, `chargement.lua`, tous en solo et en hotseat). À l'écran de chargement,
  chaque machine reprend les bits du dernier verdict de l'hôte, plus bas ou plus haut : un joueur
  connecté pendant le lancement peut encore les baisser chez l'hôte. Avec un Mac dans le salon, ceux
  qu'il ne pose pas sont coupés pour tous (tous avec un Mac Intel sans `macos_essai=on`) et les
  autres correctifs POL restent actifs. Une migration d'hôte en partie : le nouvel hôte récrit ce
  verdict d'après ses propres bits chaque fois qu'il en diffère (`partie.lua`) ; un Mac devenu hôte
  écrit les siens. Un client efface les verdicts restés dans son
  emplacement, qu'un swap avec l'hôte y aurait laissés.
- **L'option « Fair Wonders & Great People (BGE) »** (`BGD_PRIORITES_TOUR`, décochée par défaut, figée au
  lancement). `BgdPrioritesTour`, export de ce proxy, rend 1 si elle est cochée pour la partie chargée ; le
  proxy de GameCore n'applique alors sa règle que si `BgdPolActifs` rend 1 aussi. L'interface le tient à jour
  par `Civ6Proxy_PrioritesTour` : 0 à chaque ouverture du salon, puis la valeur de la configuration de la
  partie à chaque écran de chargement (`chargement.lua`) : lancement, arrivée en cours, sauvegarde,
  rechargement de tous. Toujours 0 en solo, en hotseat et en PlayByCloud. L'empreinte des réglages
  (`BGD.Empreinte`) ne compte cette clé que cochée : une version qui ne la connaît pas garde la même
  empreinte tant que l'option est décochée.
- **L'option « Minimum War Duration (BGE) »** (`BGD_DUREE_GUERRE`, un menu déroulant, figée au lancement).
  `BgdDureeGuerre`, export de ce proxy, rend la valeur choisie pour la partie chargée, 0 pour laisser celle du jeu
  ou du mod. L'interface la tient à jour par `Civ6Proxy_DureeGuerre`, aux mêmes moments que la précédente ; le proxy
  la remet aussi à 0 quand `LoadScreen.lua` est compilé, avant le chargement de GameCore. Une valeur hors du
  menu compte pour 0. Dans l'empreinte des réglages, 0 et une clé absente ne comptent pas, et 10,
  10.0 et « 10 » s'écrivent pareil. Sa durée pour chaque preset de Multiplayer Helper est dans la table
  `PRESETS_GUERRE` d'`option_partie.lua`, toutes à 0 pour l'instant. Analyse :
  [duree_guerre](../analyses/duree_guerre/README.md). Pas encore essayé en partie.
- **En cours de partie : reconnexions.** Un joueur qui rejoint ou se reconnecte repasse par le salon
  et tire un nouveau jeton, que l'hôte, en jeu, ne verrait pas. `partie.lua`, ajouté à la fin de
  `InGame.lua` (ou de son remplaçant, celui de MPH), le relaie : quand un humain connecté annonce la
  version et le jeton de l'hôte, celui-ci ajoute son jeton au verdict, sans en changer l'état. Le
  nouveau venu conclut comme les autres. Si les correctifs POL sont actifs et qu'un humain se met
  prêt sans s'être annoncé, l'hôte écrit en rouge : `BGE - Léo : arrivée sans BetterGameExperience (ou
  d'une autre version) alors que les correctifs POL sont actifs. Sa partie va se désynchroniser.`
- **En cours de partie : un nouveau venu avec moins de bits** (`partie.lua`). Il n'applique que les
  bits du verdict qu'il a aussi. S'il lui en manque (un Mac qui ne les pose pas tous), l'hôte, une
  fois ce joueur prêt, baisse son verdict des bits à ceux qu'il a, le diffuse, et recharge tout le
  monde au prochain contrôle de fin de tour qu'il traite ([baisse_bits](src/baisse_bits.rs) ; sous macOS
  [macos_baisse_bits](src/macos_baisse_bits.rs), mêmes règles) : chaque machine prend ces bits à ce
  chargement, les autres correctifs POL restent actifs. Sans rechargement possible (`reload_all` coupé,
  un joueur d'une autre version connecté), il le note seulement au journal.
- **Le journal** : `salon : bloc chargé`, `salon : pas d'annonce : <raison>`,
  `salon : versions différentes : …` (une fois par raison),
  `pol : correctifs POL actifs|désactivés (<raison>)` à chaque changement de l'état,
  `partie : verdict relayé : …`, `partie : POL bits verdict lowered to …`,
  `partie : POL bits left at …`, `POL bits lowered: …` (hôte), `load: POL bits … (launch data)`,
  `salon : annonce …, verdict …`,
  `salon : message : …`, `salon : BGE Check : demande <jeton> à <n> joueur(s)`,
  `salon : BGE Check : réponse <version> (actif|inactif)`,
  `salon : lancement : correctifs POL actifs|désactivés` (la conclusion de
  chaque machine), et toute erreur du bloc, qui n'est jamais propagée au salon.
- **Correctif : mise en page du salon de MPH.** MPH descend le tableau des joueurs de 66 px
  (`PrimaryPanelStack` à `Offset="3,180"`, contre `3,114` dans le jeu de base) pour loger son draft
  (phase, consignes, bans, votes de carte). Hors draft, cet espace reste vide, et une partie
  rechargée y montre son libellé de phase (`PhaseLabel`) sans texte, dont la valeur du XML est
  « . ». À chaque tic du minuteur, `BGD.MiseEnPage` vide ce « . » et, tant qu'aucun contrôle du
  draft n'est visible (liste `BGD.DRAFT`, ou un libellé de phase écrit), remonte le tableau de
  52 px en l'agrandissant d'autant ; le bandeau des colonnes (`HeaderStack`, un contrôle à part)
  et la version de MPH (`PhaseLabel_Version`) remontent avec lui. Dès qu'un contrôle du draft paraît, la mise en page de MPH revient.
  `Resize` (changement de résolution) est enveloppé pour garder la place rendue. Sans les
  contrôles de MPH (salon du jeu de base), rien ne bouge.
- **Correctif : cités-États d'une partie chargée.** Le salon de MPH affiche tout emplacement sous
  le maximum de joueurs de la carte (plafonné à 50, contre 12 dans le jeu de base), et ce maximum
  n'est pas recalculé au chargement d'une partie. Les cités-États reçoivent alors un menu de
  dirigeant. Leur dirigeant (`LEADER_MINOR_CIV_*`) n'est pas dans la liste et ne peut plus être
  changé : erreur `MissingDomainValue`, « Opt. joueur invalides. », et Prêt grisé pour tous
  jusqu'à ce qu'un changement d'option reconstruise la liste. Le bloc enveloppe
  `GetPlayerParameterError` et ignore cette erreur-là pour tout joueur qui n'est pas une
  civilisation majeure (`salon : joueur N (pas une civilisation majeure) : dirigeant hors liste
  ignoré`). Un diagnostic note dans le journal chaque apparition et levée d'une erreur de
  paramètre (`salon : diag : …`, avec le joueur, son dirigeant, la liste et l'état de la partie).

**Les correctifs POL** à ce jour : le choix des cases travaillées
([citoyens/README.md](../citoyens/README.md)).

**Pas encore fait :**
- un joueur sans le proxy qui arrive en cours de partie alors que les correctifs POL sont actifs se
  désynchronise ; l'hôte le dit seulement. Les couper pour tous demande de le faire au même point
  de la simulation sur chaque machine, par une commande du jeu ;
- après une migration d'hôte en cours de partie, le nouvel hôte n'a pas le verdict : un joueur qui
  se reconnecte ensuite conclut « désactivés » alors que les autres les appliquent ;
- un joueur qui rejoint en cours de partie doit recevoir le verdict relayé avant de quitter le salon
  pour le chargement.

**Risque connu :** au premier salon d'une session, le proxy de GameCore n'est pas encore chargé. La
machine s'annonce si le fichier de réglages le permet et si la marque de version de son fichier est
la bonne ; si, au lancement, le détour ne peut pas être posé (jeu mis à jour sans le proxy), elle
n'appliquera pas les correctifs que les autres appliquent. Le journal le dit (`citoyens : version
inattendue`).

## La notification de mise à jour

[src/maj.rs](src/maj.rs) et [src/maj.lua](src/maj.lua).

- **La vérification.** Au premier script Lua chargé par l'exe, bien avant le menu principal, un
  thread lit `releases/latest/download/manifest.json` (WinHTTP, sans processus ni fenêtre, 20 s
  au plus par étape ; sous Wine aussi, où `curl.exe` n'existe pas) et compare sa `version` à celle
  gravée dans ces DLL par le workflow de release (`BGD_RELEASE`, `RELEASE` dans [proxy/src/version.rs](../proxy/src/version.rs)). Une compilation
  locale n'a pas de version de release : elle ne vérifie rien. Le manifeste n'est pas vérifié ici :
  il ne sert qu'à prévenir, et l'installeur vérifie sa signature avant d'installer.
- **Le canal.** Elle suit la case « Pré-release » de l'installeur (`%LOCALAPPDATA%\BetterGameExperience\canal.txt`).
  Cochée, elle lit à la place la liste des releases de l'API GitHub et prend la release publiée au
  plus grand numéro `vX.Y.Z`, pré-releases comprises. Le popup dit si la version proposée est une
  release ou une pré-release (titre et texte), et rappelle pour une pré-release que c'est la case de
  l'installeur qui la fait recevoir. Sans installeur, le bouton ouvre la page de cette version.
- **Le réglage.** `verif_maj=on|off` (on par défaut), dans l'onglet BetterGameExperience, jamais grisé
  par l'interrupteur général, qui ne concerne que le proxy de GameCore. Lu au lancement du jeu.
- **L'accroche.** La même accroche `luaL_loadbuffer` ajoute `maj.lua` à la fin de `MainMenu.lua`,
  après avoir posé `Civ6Proxy_MiseAJour([action])` et `Civ6Proxy_Journal(texte)`. Le bloc enveloppe
  le gestionnaire d'affichage du menu, et, tant que la notification reste à montrer, sa mise à jour
  par image : il attend la fin de la vérification, et la fermeture d'un autre message du menu.
- **Un menu remplacé par un mod.** Le `MainMenu` de MPH n'a ni `g_PopupDialog` ni `OnUpdate` : son
  XML inclut le modèle `PopupDialog` sans l'instancier. L'accroche XML ajoute alors
  `<MakeInstance Name="PopupDialog" />` à la fin de `MainMenu.xml` (et le modèle s'il manque), comme
  le XML du jeu, et le bloc crée son popup sur ces contrôles (`include("PopupDialog")`). Sans ces
  contrôles, l'erreur va au journal.
- **L'indicateur de version.** `Initialize()` du menu, du jeu comme de MPH, écrit la version du jeu
  dans `VersionLabel`, en bas à gauche ; MPH y ajoute la sienne (` - MPH / <version>`, en bleu clair).
  Le bloc, exécuté juste après, ajoute de la même façon ` - BGE / <version>` : celle de la release, ou
  celle du salon pour une compilation locale, réécrite dans le bloc par le proxy
  (`local BGD_VERSION`). L'indicateur s'affiche aussi avec `verif_maj=off`, et sans `VersionLabel`
  il n'y a rien. Le label étant placé avant les sous-écrans du menu, ceux-ci le recouvrent.
- **Le message**, dans le popup du menu (`g_PopupDialog`, ou le sien), dans la langue du jeu
  ([textes/](../textes/README.md)) : « La version 0.1.2 de BetterGameExperience est disponible (installée : 0.1.1) ».
  - **Mettre à jour** lance l'installeur, `%LOCALAPPDATA%\BetterGameExperience\BetterGameExperience.exe`
    (il s'y copie à chaque installation), avec `--after-game <dossier de l'exe>`, puis ferme le jeu
    (`Events.UserConfirmedClose()`, comme « Quitter vers le bureau » ; `UI.ExitGame()` ne ferme le jeu qu'en partie). L'installeur attend la fin du jeu, installe, et propose de le relancer.
    Sans installeur à cet endroit, la page de la release s'ouvre dans le navigateur, et le jeu reste
    ouvert.
  - **Plus tard** (ou Échap) : plus de notification jusqu'au prochain lancement du jeu.
- **Sous Wine (Proton).** Détecté par `wine_get_version` de `ntdll.dll` ([src/wine.rs](src/wine.rs)).
  L'installeur Linux ([updater/README.md](../updater/README.md#linux-proton)) remplace celui de
  Windows : le canal se lit dans son `canal.txt` (`$XDG_DATA_HOME/BetterGameExperience`, par défaut
  `~/.local/share/BetterGameExperience`, vu par le lecteur `Z:`), et **Mettre à jour** lance son
  script `bge-launch.sh` avec `--after-game <dossier de l'exe, en chemin Unix>`. Le binaire ELF n'est
  jamais lancé directement : Wine le prendrait pour un de ses modules. Le script retire de
  l'environnement ce que Steam y met (`LD_PRELOAD`…) et détache l'installeur du jeu (`setsid`).
  L'installeur met à jour une fois le jeu fermé, sans relancer le jeu : Steam le compterait encore
  en cours (voir [updater/README.md](../updater/README.md#linux-proton)).
- **Le journal** : `maj : version … disponible (installée : …)`, `maj : à jour …`,
  `maj : vérification impossible : …`, `maj : notification de la version …`, `maj : installeur
  lancé (…)`, et toute erreur du bloc, qui n'est jamais propagée au menu.

## Le signalement d'un bug

[src/rapport.rs](src/rapport.rs) et [src/rapport.lua](src/rapport.lua). Le relais qui reçoit les
rapports et les publie sur Discord : [rapport_worker](../rapport_worker/README.md).

- **Le bouton.** « Signaler un bug (BGE) », dans la liste principale du menu Échap, juste sous
  « Options ». Après la lecture d'`InGameTopOptionsMenu.xml`, l'accroche XML recopie l'élément du
  bouton `OptionsButton` juste après lui, sous l'ID `BGD_RapportButton` : même style, même taille,
  même pile. La copie perd son texte et son infobulle (le bloc pose les siens), et les ID de ses
  enfants sont préfixés. Sans `OptionsButton` (autre version du menu), rien n'est ajouté, et le
  journal liste les boutons trouvés. À la fin du contexte s'ajoutent le formulaire du rapport
  ([src/rapport_formulaire.xml](src/rapport_formulaire.xml) : explication, consigne, champ de texte
  `EditBox` dans un cadre `EditTextArea`, comme le nom LAN de l'écran d'options, Envoyer et
  Annuler), puis l'instance `PopupDialog` si le menu ne l'a pas.
- **L'accroche Lua.** `rapport.lua` est ajouté à la fin d'`InGameTopOptionsMenu.lua`, que le
  remplaçant de MPH inclut (`ingametopoptionsmenu_MPH.lua`), après avoir posé
  `Civ6Proxy_RapportEnvoyer(lignes)`, `Civ6Proxy_RapportEtat()` et `Civ6Proxy_Journal(texte)`.
- **En multijoueur**, à chaque étape, un message `BGE -` part dans le chat de tous, en anglais, et
  s'affiche dans sa langue chez chaque joueur qui a BetterGameExperience (`BGD_TxtChat`), dans les
  couleurs atténuées du jeu (`COLOR_Civ6Green`, `COLOR_Civ6Red`, propres à ce module) :
  1. Clic : « X signale un bug. » La partie n'est pas mise en pause.
     Le formulaire s'ouvre : ce qui sera envoyé, un champ pour décrire le problème (1 000
     caractères au plus, envoyé dans `meta.json`), **Envoyer le rapport** et **Annuler**. Menu
     fermé puis rouvert, le formulaire revient tel quel, texte compris.
  2. **Annuler** : « X a annulé le rapport de bug. »
  3. **Envoyer le rapport** : « X : envoi du rapport en cours... ». Le bloc demande une sauvegarde
     `BGE_rapport` (comme la sauvegarde rapide), et le proxy lance l'envoi dans un thread.
  4. Fin de l'envoi : « X : envoi du rapport terminé. », ou, en échec, « X : le rapport n'a pas pu
     être envoyé, il est gardé sur son ordinateur. »

  En solo, pas de message à tous : le rapport part seul.
- **Le suivi.** Un popup dit que l'envoi est en cours ; on peut le fermer, et fermer le menu,
  l'envoi continue. Le menu interroge `Civ6Proxy_RapportEtat()` à chaque image tant qu'il est
  affiché. Fermé, il n'a plus d'images, et la partie en pause n'a plus d'événements : le suivi passe
  par le contexte `InGame`, toujours affiché. `InGame.xml` reçoit un minuteur
  (`BGD_RapportMinuteur`, une `SlideAnim` d'une demi-seconde, comme le minuteur de la minimap du
  jeu) et `InGame.lua` le bloc [src/rapport_suivi.lua](src/rapport_suivi.lua), lancé par
  `LuaEvents.BGD_RapportSuivre`, aidé hors pause par `GameCoreEventPublishComplete`.
- **La fin** ([src/rapport_fin.lua](src/rapport_fin.lua), `BGD_RapportTerminer`), par le suivi
  d'InGame, ou par le menu s'il n'y a pas de suivi : le message à tous, puis une ligne du chat que
  seul le joueur local voit (`LuaEvents.BGD_DepartTexte`, le canal des lignes locales du proxy de
  GameCore) : le numéro du rapport (`BGE-7F3A2C`), ou le chemin du zip en cas d'échec, et le contact
  (@goaterino en message privé Discord). Pas de popup : celui du menu ne se voyait qu'en le
  rouvrant. Le menu remet son état à zéro et ferme le popup « envoi en cours »
  (`LuaEvents.BGD_RapportFini`).
- **Le zip**, préparé dans le thread : il attend la sauvegarde `BGE_rapport.Civ6Save` (20 s au
  plus, taille stable), puis réunit :
  - `meta.json` : ce que dit le bloc (tour, pseudo, Steam ID, civilisation, dirigeant,
    multijoueur, hôte, pause, humains, langue, description), la version de BGE, l'exe (DX11 ou
    DX12), le compte Steam connecté sur la machine (`steam_id_windows`, lu dans
    `HKCU\Software\Valve\Steam\ActiveProcess`, utile en solo où le jeu ne donne pas toujours le
    Steam ID), le système (`systeme` : `Windows 10.0.22631` par `RtlGetVersion` ; sous Wine,
    `Linux 6.12.1 (Wine 9.0, Windows 10.0.19045)`, par `wine_get_host_version` et
    `wine_get_version`, affiché dans le fil Discord) et la liste des fichiers ;
  - `bge/RolloverProxy.log` et `bge/rollover_proxy.cfg` ;
  - `logs/` : le dossier `Logs` du jeu (`%LOCALAPPDATA%\Firaxis Games\Sid Meier's Civilization VI`),
    `AppOptions.txt` et `Mods.sqlite` ;
  - `saves/` : la sauvegarde du rapport et les 3 derniers autosaves (multijoueur, ou solo et
    hotseat), dans `Documents\My Games\…\Saves` (dossier Documents de Windows, OneDrive compris).

  Les fichiers texte sont coupés à leurs 5 derniers Mo, et le nom d'utilisateur Windows est retiré
  des chemins (`C:\Users\<utilisateur>`). Sous Wine, où l'utilisateur Windows est `steamuser`, c'est
  le nom d'utilisateur Linux, dernier élément du dossier personnel (`HOME`, sinon `WINEHOMEDIR`), qui
  est retiré, sous ses deux formes : `/home/<utilisateur>` et `Z:\home\<utilisateur>` (`/var/home/…`
  aussi), ainsi que dans les dossiers de montage automatique, où sont souvent les bibliothèques
  Steam d'un autre disque : `/run/media/<utilisateur>` (udisks) et `/media/<utilisateur>` (Ubuntu).
  Au-delà de 40 Mo, les autosaves sont retirés, du plus
  ancien au plus récent. Compression deflate ([miniz_oxide](https://crates.io/crates/miniz_oxide)).
  Les 5 derniers zips restent dans `%LOCALAPPDATA%\BetterGameExperience\rapports`.
- **L'envoi** : WinHTTP ([src/http.rs](src/http.rs)), sans processus ni fenêtre, 300 s au plus par
  étape, champ `archive` d'un formulaire multipart, vers l'URL du relais gravée à la compilation (`BGE_RAPPORT_URL`, variable
  du dépôt GitHub lue par le workflow de release). `rapport_url=https://…` dans
  `rollover_proxy.cfg` la remplace, pour essayer un autre relais. L'en-tête `X-BGE-Cle` porte la
  clé que le relais exige (`CLE_CLIENT`, la même dans le Worker, un test le vérifie) : elle écarte
  les envois qui ne viennent pas de la DLL. Le relais rend `{"id": "BGE-…"}`.
  Sans relais (compilation locale), ou s'il échoue, le zip est copié sur le Bureau. Sous Wine, celui
  de Linux (`XDG_DESKTOP_DIR` de `user-dirs.dirs`, sinon `~/Desktop`) et non celui du préfixe, et le
  chemin montré au joueur est le chemin Unix.
- **Le journal** : `rapport : formulaire ouvert`, `message : …`, `envoi lancé
  (…)`, `<zip> écrit (… octets)`, `envoyé, numéro …` ou `envoi impossible : …`, et toute erreur du
  bloc, qui n'est jamais propagée au menu.

## La garde des messages réseau

[src/messages.rs](src/messages.rs).

**Le gel.** Le 9 novembre 2026, à la déconnexion d'un joueur, pendant le vidage de la file des
messages entrants (`FNetSession`), un message compressé est arrivé abîmé : zlib le refuse
(« invalid distance too far back »). Le jeu ignore l'erreur de décompression et désérialise ce qui
suit. Dans `Data_Variant.cpp`, `TypedVariantMap::Deserialize` lit alors un compte d'entrées sur
4 octets, ici `0x61746143` (« Cata » lu comme un entier), et boucle dessus sans aucune borne ni
contrôle de lecture, en allouant à chaque tour : image figée, 5 Go de mémoire par minute, puis
plantage par manque de mémoire dix minutes plus tard (écriture à l'adresse 0x18, une allocation
nulle utilisée telle quelle). Le vidage mémoire, la décompilation et le message extrait sont gardés
hors dépôt.

**Sept lectures non bornées**, toutes par la lecture de champ du sérialiseur (`14099f9d0`, vtable
+0x30 du lecteur ; noms du projet Ghidra `civ6-netcode`, signets « Gel 2026-11-09 ») :

| fonction | lecture | retour |
|---|---|---|
| `DeserializeTypedVariantMap` (`1407a1e20`) | compte des paires clé/valeur | `1407a1f44` |
| idem | compte des entrées (la boucle du gel) | `1407a209f` |
| `DeserializeNamedVariantMap` (`1407adf50`, racine de `NetPlayerInfo` et `NetGameConfig`) | compte, ou mot de drapeaux si négatif | `1407adfe3` |
| idem | compte après les drapeaux | `1407ae03a` |
| `DeserializeVariantList` (`1407ad890`) | compte | `1407ad901` |
| `DeserializeDataVariant` (`1407a3450`) | longueur, allouée élément × longueur pour un tampon brut | `1407a34f4` |
| lecture des clés changées de `NetGameConfig` (`140266140`) | compte, recherche linéaire à chaque tour | `14026619b` |

**La garde.** Le proxy détourne la lecture de champ dès DllMain. Après la lecture d'origine, si
l'adresse de retour est l'un des sept sites et que la valeur lue est impossible — plus de 100 000
entrées, ou un tampon brut de plus de 16 Mo (4 Ko pour un scalaire) — elle est remplacée par 0 : la
boucle ne tourne pas, le message est consommé vide, la partie continue. Dans la carte nommée, un
premier mot négatif est un mot de drapeaux, pas un compte : il est laissé. Une valeur plausible
n'est jamais touchée ; le coût est de quelques instructions par champ lu.

**Les messages de configuration ne sont pas appliqués.** Vider ne suffit pas pour `NetGameConfig`
et `NetPlayerInfo` : leur traitement efface la configuration avant d'y recopier la carte reçue
(entrée `+0x178` de la carte, `1407a6660`, quatrième argument 0). Une carte vidée par la garde
effacerait donc toute la configuration de la partie (`NetGameConfig` sans clé changée) ou celle d'un
joueur (`NetPlayerInfo`) sur la machine qui l'a reçue. Le proxy remplace lecture et traitement dans
leurs vtables (`140fe0020` et `140fe0048`, cinq entrées : destructeur, texte, écriture, lecture,
traitement) : un message dont la lecture a demandé une correction n'est pas appliqué, et la
configuration reste celle d'avant. Le traitement de `NetPlayerInfo` ne vérifie l'identifiant du
joueur que contre -1 et écrit en `emplacements + id × 0x40` : un identifiant hors des emplacements
de la configuration (singleton `1423100a0`, emplacements de `[+0x2e0]` à `[+0x2e8]`) n'est pas
appliqué non plus, et compte comme une correction.

A late lobby `NetPlayerInfo` can erase a randomly assigned leader after loading.
On Windows, the guard ignores the update in the game view if it would replace a leader with Random or no leader.

- Journal : `messages : garde posée (lecture de champ en exe+…, 7 sites)` et `messages :
  NetGameConfig et NetPlayerInfo abîmés écartés`, puis à chaque correction `messages : <site> :
  compte impossible (0x61746143, drapeaux 0x0) remplacé par 0 (n corrections)` (les 20 premières,
  puis une sur 100). Pour un message de configuration : `messages : NetPlayerInfo abîmé à la
  lecture, il ne sera pas appliqué`, puis `… abîmé non appliqué, la configuration est gardée` ; ou
  `messages : NetPlayerInfo : joueur <id> hors des <n> emplacements, non appliqué`.
- Chat: in game, `partie.lua` asks `Civ6Proxy_GardeMessages()` (impossible counts replaced) and
  `Civ6Proxy_GardeWipes()` (configuration wipes refused) at each `GameCoreEventPublishComplete`, and
  the player tells everyone, in green: `BGE - Game freeze prevented for <player>.` or `BGE - Game
  settings wipe prevented for <player>.` (`LOC_BGD_CHAT_GARDE`, `LOC_BGD_CHAT_GARDE_CONFIG`,
  translated on arrival). A refused `NetPlayerInfo` is logged only. At most one line of each kind
  per minute; something prevented in the lobby or the load is said on arrival in game. Without chat
  (solo, hotseat, PlayByCloud), the log only: `partie : freeze prevented for <player>`.
- Avec l'interrupteur général `actif=off`, rien n'est posé, comme pour le reste du mod
  (`messages : garde non posée (actif=off)`). C'est un correctif de bug : en release, aucun
  réglage, la garde est toujours posée. Dans les builds de diagnostic (feature `diag`) seulement,
  `garde_messages` (onglet, section Diagnostic ; `-GardeMessages` de `proxy/install.ps1`) :
  `off` désactive la garde seule, `test` la laisse active et injecte
  une fois le compte du gel à la première lecture « carte : entrées » : dans une partie en réseau
  (Internet ou LAN) lancée seul contre l'IA, le journal doit montrer `messages : test : compte du
  gel (0x61746143) injecté…` puis `… remplacé par 0 (1 corrections)`, la ligne `BGE - Blocked…`
  doit arriver dans le chat à l'arrivée en jeu, et la partie continue (la carte visée est vidée,
  sans effet visible). En solo, il n'y a pas de chat : le journal seulement. Remettre `on` ensuite.
- Addresses of both exes, `CivilizationVI_DX12.exe` and `CivilizationVI.exe` (DX11), one table
  each per game version (`EXES`). The loaded exe is checked byte by byte against each table of its
  version (prologue of
  the read, start of the five functions, `call [rax+30h]` before each return, the five entries of
  both vtables, the configuration singleton and the displacement leading to it, the start of the
  `NetPlayerInfo` handler); the vtables and the singleton are touched only if everything matches.
  The log says which table was used: `messages: guard installed (DX11, …)`. On another exe, nothing is
  installed and the log says `messages: unknown exe (game …: DX12 …: …; DX11 …: …), guard not
  installed`, or `(no table for game …)` for an unknown version. `cargo test` checks that each table matches its own installed exe, and only that
  one.
- The DX11 table (added on 2026-11-10): before it, a player on DX11 had no guard, and that player
  froze, then crashed, at the disconnection of 2026-11-10 (20:09), while the players on DX12 were
  protected. DX11 is the same code as DX12 at other addresses: each function was found there by its
  first bytes, then compared in full (same size in the `.pdata` table, same bytes except the
  relative displacements of calls and `rip`-relative addressing, same bytes around each read); the
  vtables are the five entries found one after the other in `.rdata`.
- Les mêmes règles, posées par un hook externe pendant la mise au point, ont tourné sur deux
  parties entières de dix joueurs (57 et 105 tours, 108 000 messages reçus, des déconnexions dont
  deux départs de l'hôte avec migration) sans se déclencher à tort.

Ce qui abîme le message en amont (réassemblage des morceaux pendant le vidage de la file, erreur de
décompression ignorée) n'est pas corrigé : la garde empêche seulement le gel. Le site des clés
changées, les vtables et la borne de l'identifiant (ajoutés le 2026-11-10, d'après l'exe) n'ont pas
encore tourné en partie.

## Re-linking pairs relayed through the host

[src/relink.rs](src/relink.rs), the "Links relayed through the host" block of
[src/partie.lua](src/partie.lua), and `EnvoyerPret` in
[../proxy/src/ui_depart.lua](../proxy/src/ui_depart.lua).

**The problem.** A player who arrives (or comes back) opens a direct link to each player, one at a
time. A player who does not answer for 20 s (busy game, slow machine) makes the link fail: the host
broadcasts `NetRelay(new, existing)` and, for the rest of the game, messages between the two go
through it. Nothing retries the link. Worse: when the host leaves, every machine disconnects all
the players in its relay table ("Dropping net relayed player… because the host dropped", seen on
2026-11-10 at 20:19:55). Only leaving and coming back rebuilds the link. A relayed player has no
connection of their own, so according to the code the player list shows −1 ms for them (not seen
in a game yet); the usual "0 ms" is a different problem, see "Pings stuck at 0 ms" below.

**What Civ6 does** (Ghidra, DX12 exe of 2026-11-05):
- the host sends the arriving player one `NetPeerInfoSteam(player, steamID)` per player; its
  handler (`140851aa0`) opens a pending connection (the session's queue, `+0x48`). The other side
  accepts any connection carrying the session key; when the link opens, each side sends its
  `NetIntroductionSteam`, then `NetRegister`, `NetAppRegister` and `NetSnapshotProcessed`;
- the introduction (`140851730`) drops the pending connection and calls `CreateNetPlayer`
  (`140812f90`), which binds the network player to the connection;
- the relay table (session `+0x60`): player → partners, on every machine (`NetRelay` is
  broadcast). Sending to a relayed player goes through the host (`14084efd0`);
- Civ6's own path does not link a pair that is already relayed: it skips the queue, and
  `CreateNetPlayer` replaces the existing player ("Using a playerID with an existing network
  connection. Disconnecting the old connection."), which publishes `DelayedPlayerLeft`, the
  player's departure as far as the game is concerned (pause, MPH's disconnect handling, desync). A
  failed pending connection stays at the front of the queue: the host, which relays, does not
  answer `NetPeerFailure`.

**What BGE does**, during the simultaneous turn start ("No First/Last moves" option, every human
with BGE at the same version, so both players of the pair): nobody plays, orders are held, nothing
is in flight between the two.
1. For each pair in its table, the player with the lower ID says in the chat "*A* and *B* are
   linked through the host (0 ms). Trying to connect them directly during the turn change.", and
   opens a pending connection to the other, as on arrival (a made-up `NetPeerInfoSteam` message).
   Its `.bgd_pret` signal waits for the result; the host waits at most 60 s, an attempt lasts at
   most 45 s.
2. On both sides, the hooked introduction recognises the re-link (the player is relayed with us,
   arrives on a connection that no player has, and its network player has no connection): the
   existing network player takes the connection in place (connection at `+0x10`, connection →
   player table at `+0x40` of the player manager), the pending connection to it is dropped, and the
   pair leaves the relay table. Nothing is published: as far as the game is concerned, nobody left.
   The `NetRegister`, `NetAppRegister` and `NetSnapshotProcessed` that follow on this connection
   are dropped for 30 s: the player is already registered, and `NetRegister` would call the
   application back.
3. Success: "*A* and *B* are now connected directly: 0 ms link fixed.", and `.bgd_relinked a b` to
   everyone (hidden): every other machine with BGE removes the pair from its table, so it no longer
   disconnects them when the host leaves. A and B ignore the announcement: it can arrive before the
   other's introduction, which would then no longer be recognised as a re-link; they remove their
   pair when the introduction arrives.
4. Failure (no answer within 20 s): Civ6 sends `NetPeerFailure`, the host sends `NetRelay` for the
   pair again; a `NetRelay` for a pair already relayed is ignored (handling it would resend the
   introductions through the relay and publish a departure). BGE pops the failed connection from the
   front of the queue, the pair stays relayed, and the chat says so; new try at the next turn, at
   most 3 per pair per game (the last message suggests rejoining once).

Addresses of both exes of 2026-11-05 (`EXES`), found in DX11 as for the guard, checked byte by byte
at startup (vtables of six messages, start of the called functions, the read of the network
manager); log: `relink: re-link of relayed pairs installed (DX12)`, then `relink: …` at each
attempt. Switch: `relink=off` in `rollover_proxy.cfg` installs nothing. Diagnostic builds only:
`relink_test=<player>` in the `rollover_proxy.cfg` of the player who joins makes their link to that
player fail through Civ6's real failure path, to try the re-link. `cargo test` checks each table
against its exe, the attempt-following logic and the partner list.

**Not tried in a game yet**: it needs three machines with BGE (the host, and both players of the
pair: a relay never involves a link with the host), and a link that fails.

Sous macOS (depuis le 2026-12-20), le chargeur fait de même, re-lien et liaison perdue compris :
`macos_relink.rs`, règles communes `relink_regle.rs` ; adresses des deux tranches et protocole
d'essai dans [analyses/macos/README.md](../analyses/macos/README.md) (« relink : relevé ») et
[TESTS.md](../analyses/macos/TESTS.md) (section 7). Journal : `relink: re-link of relayed pairs
installed (macOS aarch64)` ou `x86_64`.

### A direct link lost during the game (BGE-9AAB65)

**The problem.** When the direct link between two clients closes (the transport gives up after
about 20 s without an answer), Civ6's `ConnectionClosed` drops the player from our game at once
(departure published), then sends `NetCloseConnection(player)` to the host. The host, and every
machine, closes that player without checking its own link to it. One machine with a bad link has
every player it lost kicked out. BGE-9AAB65 (T71, during a reload of everyone): at 00:12:45 two
clients reported the same three players lost in the same second; the host, still linked to all
three, kicked them, and the game fell apart. A player who loses its link to the host asks for a
host migration, which the host, still there, answers by kicking it: that part does not change.

**What BGE does**, with the fixes on (the host's verdict: every machine has the same BGE):
1. `ConnectionClosed` is detoured. A lost player other than the host, while our own link to the
   host is still alive, stays: its connection leaves the connection → player table, the player
   keeps none (as a relayed player), and the pair enters our relay table in both directions. Our
   messages to it now go through the host, which forwards a message carrying a final recipient
   without looking at its own table; the recipient reads the original sender from the message.
   No departure, nothing sent to the host.
2. We send the partner `NetRelay(us, partner)` through the host: its own end of the link may still
   look alive. A `NetRelay` that does not come from the host is BGE's (Civ6 sends it only from the
   host): the partner keeps us the same way. Civ6's own handling of it, which would resend the
   introductions and make us replace the player, is never called.
3. At the next simultaneous turn start, the re-link above rebuilds the direct link.

Left to Civ6: a player disconnected on purpose (closed by the host, left the game: Civ6 calls the
session's `disconnect`, hooked in both session vtables, and its link closes a moment later), the
host's own links, a link to the host, and everything when our link to the host is gone too (Civ6
then drops the relayed players, as before). Messages in flight on the lost link are lost, as before;
a desync that follows is handled by the resync.

Reverse on the DX12 1.0.12.72 exe (Ghidra project `civ6exe1105`), functions found in the four
supported exes by their bytes (`ConnectionClosed`, its thunk at session + 0x108, `disconnect` at
session + 0xf0, the relay table's insert and list push, the connection table's erase), checked at
startup; log: `relink: a lost direct link goes through the host (with the fixes on)`, then
`relink: direct link to player N lost …: kept through the host`. Same switch, `relink=off`.
Diagnostic builds only: `relink_drop=<player>` closes our direct link to that player at our next
turn (`Civ6Proxy_RelinkDropTest`, called by `partie.lua`), to try it without waiting for a real
failure. `cargo test` checks the decision (`on_closed`) and the bytes in each exe.

**Not tried in a game yet**: it needs three machines with BGE.

## Pings stuck at 0 ms

[src/pings.rs](src/pings.rs).

**The problem.** Seen on 2026-11-11 while joining a public game: the player-list tooltip showed
0 ms for the host (who can never be relayed) and for two other players, and 127 ms for a third,
although all seven links had opened directly, the same way, with no `NetRelay`. The link works; the
measurement is frozen. Players still rejoin "to fix the 0 ms", and a reconnection often costs a
desync.

**What Civ6 does** (Ghidra, DX12 exe of 2026-11-05):
- `Network.GetPingTime(player)` (`14026c3f0`) → session, entry `+0x170` (`14083e3e0`): the network
  player, its connection (`+0x10`), then the session's transport (`+0x28`, entry `+0x20`; Steam:
  `140854480`), which reads that Steam account's ping from its thread's table (`+0x108`, field
  `+0x28`). Without a connection (relayed player) the lookup fails: −1.
- The Steam transport thread (`140864130`) visits every link every 5 s (`141032ec8`), and every
  visit is a measuring round (`+0x120` = 1): it resets the round time (`+0xe0`), then, for each
  player, sends an "SP" request if none is waiting for an answer (`+0x30`). The "Sp" answer gives
  the ping (time since the round time) and clears the wait.
- If a request is still waiting, it sends no new one and writes the time elapsed since the round
  time it has just reset: 0 ms. The intended retry after 10 s (ping ≥ 9999) therefore never
  happens: a single unanswered request freezes the link at 0 ms until a reconnection.
- A request goes unanswered when the other side does not know the sending account yet ("Received a
  Steam transport ping request from steamID without a registered connection"): that is the case
  when joining, while the links open one after the other over about thirty seconds. On a second
  join everything opens within two seconds, hence "rejoin twice to fix the 0 ms".

**What BGE does.** The two bytes of the "a request is waiting" jump (`jnz` after
`cmp qword [rdi+30h],0`, at `140864ad6`; DX11: `140862936`) become two `nop`: every measuring round
sends a new request, and a frozen link gets its real ping back 5 s later. The other players need
nothing: they already answer every request from a known account; only the machine with BGE sees
correct pings. Practically nothing more on the network: the two-byte packet already goes to every
player every 5 s ("S" + space, to keep the link alive); it becomes a request, and the other side
answers with two bytes.

- Installed when `winmm.dll` loads, before the transport thread runs, only if the 19 bytes of the
  comparison are the expected ones at the loaded exe's address; log: `pings: resend of unanswered
  pings installed (DX12)` or `… (DX11)`, otherwise `pings: unknown exe (…), fix not installed`.
- `actif=off` installs nothing; `resend_pings=off` in `rollover_proxy.cfg` turns off this fix
  alone.
- `cargo test` checks that each address matches its own installed exe, and only that one, and that
  the bytes occur once in it.
- Not tried in a game yet: to check by joining a public game, where 0 ms is common.

## Double load when entering a game

[src/snapshots.rs](src/snapshots.rs); analysis and captures in
[analyses/double_load](../analyses/double_load/README.md).

**The problem.** When a game is entered, the host sends everyone the same snapshot (the save), then,
as soon as its own load is over, a second one to every player whose acknowledgement it has not
received yet. The client ignores a snapshot that arrives while its loading screen is up, but loads
any other one. The client starts loading later than the host, by the transfer time of the first
snapshot: when the host finishes first, and the second snapshot takes longer to arrive than what the
client has left to load, the client reloads the game from the game view, then stays stuck in
GameCore's deserialization. Captured on both sides on 2026-11-13: 2.9 MB snapshot, 11 s of transfer,
second snapshot received 1.7 s after the end of the load; the same thing an entry earlier in the
same session.

**What BGE does.** The "process" entry of the `NetSnapshot` vtable is replaced (`140810fa0`; DX11:
`14080f230`). A snapshot is refused when the game view is the current view (`1400f1ab0`; DX11:
`1400f0d60`, called as is) and the local player is not waiting for a snapshot (network player
`+0x1a`). Entering from the lobby and reconnecting happen in the menu; a full resync,
`Network.RequestSnapshot()` and a reload asked by the host all send `NetSnapshotRequest` for the
local player to everyone, ourselves included, which raises `+0x1a` first: these snapshots go
through. To refuse, the message's size (`+0x58`) is 0 for the duration of the original call: the
original does everything else, but does not call `ProcessSnapshot`, as in its own "ignored" branch.
Only the machine with BGE is protected; the others notice nothing.

- Installed when `winmm.dll` loads, only if the vtable, the start of `NetSnapshot::Process` and the
  "game view" test are the expected ones; log: `snapshots: double load guard installed (DX12)` or
  `… (DX11)`, otherwise `snapshots: unknown exe (…), double load guard not installed`. Each refusal
  is logged: `snapshots: snapshot of … bytes received in the game view without being asked for,
  ignored`.
- `actif=off` installs nothing; a pure bug fix, without its own setting.
- `cargo test` checks that each table matches its own installed exe, and only that one.
- Not tried in a game yet: it needs a client that finishes loading after the host by less than the
  snapshot's transfer time (a late game, a slow link).

## Fins de tour plus courtes : index des tables du contrôle

[index_synchro](src/index_synchro.rs) (`index_synchro=on|verify|off`, `on` par défaut), hôte et
clients, sans changer le protocole ni les tables du jeu. Pas un correctif POL. L'analyse est dans
[analyses/passage_de_tour_reseau](../analyses/passage_de_tour_reseau/README.md), piste 5.

- **Le constat.** Le contrôle de fin de tour range chaque archive dans une table de hachage dont le
  seau vient des 32 bits bas de la clé. Presque toutes les clés finissent par `0045ffff` : dans une
  partie de 43 000 archives, 41 700 tombent dans le même seau, et chaque recherche parcourt cette
  chaîne. Image figée à chaque fin de tour : environ 12 s chez le client et 18 s chez l'hôte, avec ou
  sans BGE.
- **Ce qui est remplacé.** Les cinq parcours de chaîne qui coûtent, relevés en échantillonnant les
  piles pendant le gel. Chacun appelle un relais qui cherche la clé dans un index clé → nœud :
  - le client qui construit son contrôle : les deux parcours de sa recherche-insertion ;
  - la lecture d'un contrôle reçu : le parcours avant chaque insertion ;
  - l'hôte qui traite le contrôle : chaque archive du client parmi les siennes, puis chaque archive
    de l'hôte parmi celles du client.
- **Portée.** Un index ne vit que pendant la construction, la lecture ou le traitement du contrôle
  (détour de leur entrée), sur le fil qui les exécute. Il est construit au premier usage d'une table
  et jeté à la sortie. Hors de ces trois fonctions, le relais fait le parcours du jeu.
- **Quand l'index sert.** Seulement s'il décrit encore la table, vérifié à chaque recherche :
  - même tableau de seaux, même nombre de seaux et d'éléments ;
  - pour les archives de l'hôte, aucune inscription ni désinscription comptée par `cache_synchro`
    depuis. Sans ses relais (`cache_synchro=off`), ce parcours-là reste celui du jeu ;
  - un nœud rendu doit porter la clé cherchée.

  Une insertion du jeu juste après une recherche manquée est suivie : un élément de plus et la clé en
  tête de son seau, même après un agrandissement du tableau (les nœuds ne bougent pas). Tout autre
  changement reconstruit l'index depuis la table.
- **`verify`.** Fait aussi le parcours du jeu, rend son résultat et note chaque écart. Une ligne par
  portée utilisée, forme (nombres pour l'exemple) : `sync table index: host check: N lookup(s), N found,
  0 insert(s) followed, 2 index build(s), 40 ms, verify: N walked, 0 differed`.
- **Sites, sans table d'adresses.**
  - Les quatre parcours sont trouvés par motif, un seul chacun.
  - La construction est la seule fonction qui appelle la recherche-insertion (deux fois). La lecture
    et le traitement sont les fonctions qui contiennent leurs parcours.
  - Les premiers octets de ces trois fonctions doivent être ceux attendus : ils sont recopiés dans le
    trampoline.
  - Posé après les autres modules du contrôle, dont les recherches lisent ces fonctions intactes.
- **macOS** ([macos_index_synchro](src/macos_index_synchro.rs), arm64 et x86_64) : mêmes réglages, mêmes
  règles (`index_synchro_regle.rs`), adresses fixes et empreinte de chaque fonction. Quatre parcours au
  lieu de cinq : la lecture d'un contrôle reçu insère par la même fonction que la recherche-insertion.
  Une portée de plus, `check queue shift` : retirer un contrôle de la file recopie les tables des
  suivants.
- **Vérifié hors jeu sur 1.0.12.58, 1.0.12.74 et 1.0.12.54** (DX12 et DX11) par `sites_in_known_exes`. En
  DX11 .74 :
  recherche-insertion `1407f1080`, lecture `14080afb0`, traitement `1407f53d0`, construction
  `1407f7350` ; en DX12 : `1407f2280`, `14080c010`, `1407f65e0`, `1407f8560`.

## Autosave in the background on macOS (`background_saves`)

[macos_background_saves](src/macos_background_saves.rs) (`background_saves=on|verify|off`, `off` by default, in
`rollover_proxy.cfg` only), macOS on Apple silicon and Intel (the addresses below are those of arm64). Only the machine with
BGE is concerned, nothing changes for the others.

**The problem.** The game writes the autosave of every turn on the Game Core thread, in one go, and the turn stands
still meanwhile. Nearly all of that time is a single `deflate` of the game state (30 MB in a game at turn 136).

**What BGE does.** During an autosave (`0x101324a60`), the game's imports `deflateInit_`, `deflate` and `deflateEnd` only
copy the state. When the game writes its buffer to the file (`0x10089a7c0`), a thread compresses the copy the way the game
does (same zlib, level and 64 KB chunks), writes a temporary file in the same folder and renames it. The file is the same,
byte for byte.

- **Never half a save**: until the rename, the final name is absent or holds the old file. The disk space is reserved
  first. If anything fails (a full disk, for example), a message at the top of the screen says so, in single player too
  (`Civ6Proxy_AutosaveLost`, read by a block after StatusMessagePanel.lua), and the game writes its later autosaves itself until it is
  restarted.
- **What it costs**: the game goes on about 0.3 s before the file is in place. A crash in that time loses the autosave of
  that turn; the older ones stay.
- **What waits for the thread** (10 s at most): the next autosave, any request to save or load (`0x101310d04`), listing the
  folder of the save (`opendir`), and quitting (`exit`, `_exit`, `atexit`), which after 10 s ends without that autosave.
- Manual saves, quicksaves and what is sent over the network stay as they are.
- **`verify`**: the game writes its autosave itself, and BGE only compares its own with it, in `save_check`. Log:
  `background saves: verify: EQUAL, …` or `DIFFERENT, …`.
- All 14 functions relied on are checked whole (FNV-1a) at the start: with another version of the game nothing is
  installed. `actif=off` installs nothing.
- Log: `background saves: on, …` at the start, then for the first autosaves how long each held the game and when the file was
  in place.
- `cargo test` plays the game's way of saving against the hooks: pieces of all sizes, the borders of a chunk, no temporary
  file, a failed rename, a missing state. `BGE_TEST_DISK=<folder on a small disk>` adds a full disk. `BGE_TEST_SAVES=<folder>` writes the saves of a folder again and compares them.

- **Intel Macs and Rosetta**: the addresses come from reading the x86_64 part of the exe, and it has never run there. Start
  with `verify`, which writes nothing in the place of the game, and use `on` once it says `EQUAL`.

Windows: not ported, the addresses are not known there.

## Désynchros réparées sur place, rechargements plus rapides (contribution d'OzrielTheLost)

Correctifs de stabilité, sans réglage joueur (les clés ne sont lues que par les builds de
diagnostic) :

- [reparation_synchro](src/reparation_synchro.rs), hôte seulement : quand une AutoArchive reste
  désynchronisée (delta d'origine vide, ou déjà désynchronisée au contrôle précédent), l'hôte envoie
  un delta qui liste toutes ses variables. Le client, avec le code d'origine, répare ainsi une
  variable que personne n'a modifiée, que le delta d'origine n'envoie jamais, au lieu d'aller
  jusqu'au rechargement. Après trois essais de suite sur une archive, retour au delta d'origine.
  S'enchaîne au relais de `sync_notes`.
- [maths_communes](src/maths_communes.rs), sans réglage, pas POL : l'UCRT calcule `exp`, `pow`… par
  la voie sans FMA3 dans toutes les parties, quel que soit le verdict du salon (ces écarts existent
  déjà entre PC et entre PC et Mac dans le jeu d'origine).
- [ecouteurs_lua](src/ecouteurs_lua.rs), POL à bit, en partie réseau : les listes d'écouteurs d'un événement
  `LuaEvents` (`LuaEvents.X`, et ceux faits par `LuaEvent()`) sont appelées dans l'ordre où elles ont
  été créées. Chaque contexte Lua a sa liste dans une table de l'événement aux valeurs faibles ; le
  jeu range une nouvelle liste à `#t + 1`, qui peut tomber dans le trou laissé par la liste d'un
  contexte disparu, retirée par le ramasse-miettes à un moment propre à chaque machine, et parcourt la
  table avec `next`, dans l'ordre de la table en mémoire : deux machines pouvaient appeler les listes
  dans des ordres différents, et diverger si des écouteurs de deux contextes changent la partie au
  même événement. Ici, une nouvelle liste va après le plus grand indice, et le parcours suit les
  indices ; dans chaque liste, les écouteurs gardent l'ordre du jeu. Les `Events.X` du moteur et les
  `GameEvents` ne passent pas par là. Une table qui a une autre clé qu'un entier positif garde le
  chemin d'origine, comme tout en solo, en hotseat, en PlayByCloud et hors POL. Une machine où il ne
  se pose pas n'annonce pas les correctifs POL (`salon::retirer_pol`). Journal : `Lua listeners: ...`.
  Mac (arm64) : [macos_ecouteurs_lua](src/macos_ecouteurs_lua.rs), même règle
  ([ecouteurs_lua_regle](src/ecouteurs_lua_regle.rs)), posé par défaut (`MAC_SANS_ESSAI`),
  pas encore essayé avec un PC (journal du Mac : `ordre des écouteurs Lua : …`).
- [attente_ecouteurs](src/attente_ecouteurs.rs), POL à bit, en partie réseau : les écouteurs Lua de
  `CityProductionChanged`, `ImprovementAddedToMap` et `PlayerTurnDeactivated` tournent juste après le
  message de GameCore qui a lancé leur événement. Le jeu range ces événements dans une file que le
  fil de l'application ne vide que si aucune tâche de GameCore n'est en cours ; selon la vitesse de
  chaque machine, une tâche exécutait plus ou moins de messages avant ce creux, et un tirage aléatoire
  d'un script de gameplay tombait entre des tirages de la partie différents d'une machine à l'autre.
  Ici, l'événement est compté rangé, puis distribué une fois ses écouteurs revenus. Tant qu'un
  événement attend, l'export `BgdEvenementsEnAttente` fait arrêter au proxy de GameCore
  (`messages_retenus`) de vider sa file, et l'application ne lance pas de nouvelle tâche de GameCore
  (la condition qui saute ce lancement est redirigée) : elle vide sa file au creux suivant. Chaque
  événement suivi coûte ainsi à GameCore le reste de l'image (17 à 27 ms en moyenne, plus sur une
  machine lente), et les tours d'IA riches en tels événements s'allongent. Une animation de combat,
  une tempête ou une fenêtre garde en cours l'événement qui l'a lancée, et la file des événements
  attend qu'elle le rende, sur les seules machines qui la montrent. Après 2 s, l'application vide la
  file sans l'attendre, jusqu'à ce que plus rien ne la garde : l'animation ou la fenêtre continue, et
  les écouteurs tournent au même point de la partie que sur les autres machines. Si la file ne se vide
  toujours pas après 4 s, plus rien n'est retenu jusqu'à la distribution suivante, et ces
  événements-là tournent au moment d'origine sur cette machine (la divergence d'origine peut
  revenir). Leurs distributions tardives
  comptent alors pour des événements plus récents, dont la retenue peut finir trop tôt tant que ce
  retard n'est pas résorbé ; un appel direct du relais d'un événement peut aussi finir une retenue en
  cours. Les comptes repartent de zéro au début de chaque chargement (export
  `BgdEvenementsNouvellePartie`, appelé par le proxy de GameCore à chaque `DllCreateGameContext`),
  et rien n'est retenu avant la première distribution vue. Une machine où il ne se pose pas
  n'annonce pas les correctifs POL (`salon::retirer_pol`). Journal : `event wait: ...`. Mac (arm64) :
  [macos_attente_ecouteurs](src/macos_attente_ecouteurs.rs), avec `messages_retenus_mac` du proxy de
  GameCore, même règle ([attente_ecouteurs_regle](src/attente_ecouteurs_regle.rs)), posé par
  défaut (`MAC_SANS_ESSAI`), pas encore essayé avec un PC (journal du Mac :
  `attente des écouteurs : …`).
- [relecture_sur_place](src/relecture_sur_place.rs), client seulement, avec un réglage
  (`relecture_fidele`, options avancées, section Performances, comme `relecture` dans le proxy de GameCore ; pas POL) :
  quand l'hôte renvoie en données de création une archive que le client a déjà, le client ne relit
  que les variables dont les octets diffèrent de ceux de l'hôte, comme le chemin de delta d'origine,
  puis lance leurs DeltaDesyncCallbacks. Le chemin sur place d'origine relisait tout et n'en lançait
  aucune : relire une variable déjà égale changeait ensuite les décisions de l'IA, et un arbre de
  comportement y restait sans liens. Sous macOS :
  [macos_relecture_sur_place](src/macos_relecture_sur_place.rs), même règle
  ([relecture_sur_place_regle](src/relecture_sur_place_regle.rs)), réglage et journal.
- [creation_sur_place](src/creation_sur_place.rs), client seulement, avec un réglage
  (`creation_sur_place`, options avancées, section Performances ; pas POL), si l'hôte a le même
  niveau (`synchro_commune`) : quand une archive n'existe que d'un côté, le client d'origine
  demande un rechargement complet. Le client crée l'objet avec les données de création de l'hôte, ou
  retire celui que l'hôte n'a pas, puis laisse le jeu appliquer les deltas. Types : unités,
  formations, villes avec leur IA de production et leur loyauté, quartiers, tronçons de routes
  commerciales, contrats, opérations et arbres de comportement de l'IA, modificateurs. Une ville prise
  chez l'hôte est retirée à l'ancien propriétaire puis créée chez le nouveau, comme le fait le jeu.
  Tout ou rien : un autre type, plus de 64 objets (256 modificateurs), une GameCore non reconnue ou
  une étape qui échoue laissent le rechargement d'origine, comme un même objet réparé trois fois de
  suite, des objets d'un seul côté à plus de 7 des 10 derniers contrôles (la partie du client ne
  revient pas à celle de l'hôte), ou cinq contrôles de suite qui ont encore des objets d'un seul côté
  après une réparation sur place (elle ne tient pas) ; ces comptes repartent de zéro à chaque partie
  chargée. Des deltas seuls après une réparation sont laissés aux deltas, comme le jeu le fait pour
  ses propres boucles, sans recharger, et des modificateurs refaits seuls ne comptent pas. Chez
  l'hôte, le contrôle d'un client qui a le niveau et des objets d'un seul côté ne compte pas dans le
  volume de `resynchro_volume` : cette réparation est grosse par nature (données de création,
  modificateurs refaits, deltas de l'IA qui suivent), et ce module juge si elle tient. Si une
  étape échoue après d'autres, le client fait demander le rechargement par le jeu, à la place de son
  accusé de réception du contrôle, comme le jeu d'origine : l'hôte, qui l'attend encore, recharge
  alors tout le monde avant le tour suivant. Une demande faite après l'accusé ne rechargeait que ce
  client, pendant que l'hôte lançait le tour suivant, dont le client pouvait perdre le début et
  rester bloqué. Les modificateurs ont leurs numéros d'un compteur commun, qu'un objet d'un seul côté
  décale : à un client qui a ce niveau, l'hôte envoie en données de création ceux qui diffèrent
  (`reparation_synchro`), et le client les refait.
  Les tronçons aussi ont un compteur, hors de toute archive : il suit un tronçon créé, et recule quand
  les derniers créés sont retirés. Une unité créée dans une formation que les deux ont y est reliée,
  comme à la création de la formation. Les bâtiments et la merveille d'un quartier créé ou retiré sont
  montrés ou retirés sur la carte avec lui, comme à la prise d'une ville. Une unité ou un quartier qui
  garde son numéro mais change de type, de lieu ou de bâtiments par les deltas est retiré de la carte
  puis montré de nouveau : rien d'autre ne le dit à la carte. Un contrat de l'hôte qui prend le numéro d'un contrat en trop
  reçoit aussi les poignées des IA restées sur celui-ci, que les deltas ne relisent pas (leur archive
  ne garde que le joueur et le numéro, les mêmes des deux côtés). Journal : `in-place creation: ...`.
  Le code est réparti comme les objets qu'il touche : [règles](src/creation_sur_place_regle.rs) (types,
  clés, ordre, suivi des contrôles), [suivi d'un instantané](src/creation_sur_place_suivi.rs) (relevé,
  réparation, décision), [créations et retraits](src/creation_sur_place_chantier.rs),
  [contrats](src/creation_sur_place_contrats.rs), [décalages](src/creation_sur_place_decalages.rs) et
  [fonctions du jeu](src/creation_sur_place_outils.rs), communs à Windows et à macOS ;
  [archives](src/archives.rs) lit les archives et le gestionnaire de synchro, pour lui et `loyaute`.
  Ce qui les trouve : sous Windows, [creation_sur_place](src/creation_sur_place.rs) (exe) et ses
  [pièces de GameCore](src/creation_sur_place_pieces.rs), par motifs ; sous macOS,
  [macos_creation_sur_place](src/macos_creation_sur_place.rs) et ses
  [pièces](src/macos_creation_sur_place_pieces.rs), par adresse et empreinte, dans les deux architectures.
  Mêmes types, réglage et journal.
- [loyaute](src/loyaute.rs), hôte et client (pas POL) : la loyauté d'une ville est une archive à
  laquelle le jeu ne donne jamais de clé, donc jamais comparée : un écart restait jusqu'au
  rechargement complet suivant. Elle reçoit la clé de sa ville avec le type 43 ; le client la déclare,
  et l'hôte compare ce que le client déclare. À un client qui la déclare, l'hôte envoie aussi celle des
  villes qu'il n'a pas, que `creation_sur_place` lit dans la ville créée. Le sens du changement (en
  hausse, en baisse) et les tours restants, que le jeu ne met pas dans l'archive et que l'IA lit,
  deviennent deux variables de plus : après une réparation, le client a ceux de l'hôte. Un écart est réparé sans le message de
  `sync_notes`, et ne compte pas dans les archives de `resynchro_volume`. `loyaute_synchro=off` dans
  `rollover_proxy.cfg` : cette machine n'annonce plus de niveau de synchro (ci-dessous). Journal :
  `loyalty check: ...`. Sous macOS : [macos_loyaute](src/macos_loyaute.rs), même règle
  ([loyaute_regle](src/loyaute_regle.rs)), mêmes clés et mêmes octets sur le réseau.
- [synchro_commune](src/synchro_commune.rs) : `creation_sur_place` et `loyaute` n'agissent chez un client
  que si l'hôte a une version de BGE qui les prend en charge. Les autres joueurs ne comptent pas pour
  cela : le contrôle compare un client à l'hôte, jamais deux clients, et rien n'est envoyé aux autres.
  Ils comptent pour qu'une réparation tienne : les objets suivants du client ne prennent les places et
  les numéros de ceux de l'hôte qu'avec les correctifs POL `places_libres` et `numeros_serie` (proxy
  GameCore), actifs seulement si tous les joueurs humains ont cette version. Sinon, des objets d'un
  seul côté reviennent aux contrôles suivants, chaque réparation renvoie ses données de création (hors
  du volume de `resynchro_volume`), et les règles d'abandon de `creation_sur_place` finissent par
  laisser le rechargement d'origine. Chaque
  machine annonce son niveau dans le salon (`BGD_SYNCHRO = "<niveau>#<jeton personnel>"`) ; en partie,
  le `partie.lua` du client relit celle de l'hôte à chaque arrivée, migration et tour. Le réglage de
  l'hôte ne compte pas : `creation_sur_place=off` n'agit que chez le client qui l'a. Même fichier sous
  macOS. Journal : `sync level: ...`.

Rechargements (options avancées, section Performances) :

- [config_gardee](src/config_gardee.rs) (`config_gardee`) : à un rechargement avec les mêmes mods,
  l'étape de configuration prend son chemin « matches » ; l'étape de gameplay garde son chemin
  complet, donc GameCore est toujours rechargé (la contrainte de
  [analyses/chargement](../analyses/chargement/README.md)). `bdd` laisse alors la localisation
  intacte (avec `textes_gardes`).
- [config_menu](src/config_menu.rs) (même réglage, `config_gardee`) : vise à éviter la deuxième
  configuration des mods au lancement, dans les langues autres que l'anglais. À l'arrivée au menu, le jeu écrit les
  textes du contenu téléchargé (carrousel, panthéon des défis) dans la base de localisation. Les
  `<Row>` anglais, déjà présents, sont refusés ; les `<Replace>` des autres langues changent le
  compteur de modifications, et l'étape de configuration refait tout pour la même liste de mods.
  Constaté dans 7 lancements sur 7 en français et en russe, 0 sur 18 en anglais ; coût de cette
  deuxième configuration : 1,2 à 2,3 s dans les rapports de joueurs, 4,6 s sur un i7-1355U sous
  Linux/Proton. Le module encadre cette écriture : si rien d'autre n'a touché aux textes depuis la
  dernière configuration, il prévient le dictionnaire des textes et met à jour le compteur retenu
  par l'étape. Sinon, le jeu reconfigure comme avant. Pas encore vérifié en jeu. L'exe d'Epic
  (1.0.12.54) n'a pas ces textes téléchargés : le module n'y pose rien
  ([analyses/epic](../analyses/epic/README.md)).
- Configuration des mods plus rapide (« Configuring game content » : ouverture d'un salon, retour au
  menu, chargement), sans rien changer au contenu. Trois leviers indépendants, tirés d'une mesure par
  échantillonnage sous Proton (gel de 1,5 à 5,8 s). Essayé en jeu le 2026-12-22 (1.0.12.74, Proton) :
  0,9 à 1,0 s par configuration, salon et retour au menu. La machine était plus rapide et les mods
  différents ; à vitesse égale (un seul retour au menu comparable), 1,50 s → 0,94 s, dont 530 → 60 ms
  pour les trois postes visés. Chargement d'une partie pas encore essayé.
  - [mods_lecture](src/mods_lecture.rs) (`mods_lecture`) : une lecture reste ouverte sur
    `Mods.sqlite` pendant l'étape de configuration (détour à son entrée, donc pour tous ses appelants)
    et pendant l'étape de gameplay (dans le crochet de `bdd`, s'il est posé). SQLite garde ainsi son
    verrou partagé au lieu de le reprendre, avec la vérification du journal, à chaque petite lecture.
    Le jeu peut toujours écrire dans la base ; une autre instance peut la lire, mais attend la fin de
    l'étape pour l'écrire.
  - [textes_directs](src/textes_directs.rs) (`textes_directs`) : la requête qui relit les 15 000 textes
    du dictionnaire après chaque configuration cherche d'abord le texte dans la langue du jeu, au lieu
    de trier 12 langues à chaque fois. Le tri d'origine reste pour les textes absents de cette langue.
  - [sqlite_sans_stats](src/sqlite_sans_stats.rs) (`sqlite_sans_stats` ; `on` : statistiques coupées) :
    SQLite ne compte plus sa mémoire, donc plus de verrou global ni de `_msize` à chaque allocation et
    libération.
- [fin_chargement](src/fin_chargement.rs) (`pause_fin_chargement`) : la phase d'après chargement
  (cache du terrain) n'attend plus 16 ms entre ses ticks. L'intervalle est remis dès que
  `WorldView_PostLoadUpdate` n'a plus rien à cuire, au plus tard 3 s après le premier appel, et la
  levée de VSync de `vsync` s'arrête au même moment (si le jeu l'avait demandée). En
  0.14.0, il restait à 0 jusqu'à `LoadGameViewState::End()` : toute l'attente qui suivait sur
  l'écran de chargement tournait sans pause, VSync levée, CPU à fond (plaintes de joueurs). Journal :
  `post-load: N step(s) without pause in X ms, tick interval back to Y ms (terrain done|time cap)`.
  macOS: [macos_chargement](src/macos_chargement.rs), same setting, rules (fin_chargement_regle.rs) and log
  line. It also shortens a pause that only the Mac version has: while a game loads, the main thread sleeps
  500 ms per step, and the timings suggest that the loading thread waits for it. Now 20 ms, the game's own
  value for the end of the load. `pause_chargement=off` in `rollover_proxy.cfg` keeps the original pause (not in the options tab).
- **macOS, text converter** ([macos_text_converter](src/macos_text_converter.rs)): the game opens a text converter (`iconv`) for every file name, and the threads that load wait for each other there. Now each thread keeps its own.
  `faster_text_converter_game_load=off` in `rollover_proxy.cfg` keeps the original (not in the options tab).
- [vsync](src/vsync.rs) (`vsync_chargement`) : aussi en DX11.

Mesure de l'auteur (client, petite carte, deux joueurs, DX11) : 13 s → 9 s. Les sites DX12 ne sont
vérifiés que par les tests sur l'exe.

## Rechargement de tout le monde quand les réparations deviennent trop grosses

[resynchro_volume](src/resynchro_volume.rs), **hôte seulement**. À un contrôle de synchro de fin de
tour, si l'hôte envoie à un joueur au moins `resynchro_volume_ko` Ko de deltas (500 par défaut) ou
répare au moins `resynchro_volume_archives` archives (30 par défaut), et de nouveau au contrôle suivant
du même joueur, il recharge tout le monde par le chemin de `reload_all`. Une grosse réparation qui a
marché est suivie d'un petit contrôle : personne ne recharge. Un joueur sain reçoit 3 à 16 Ko et au
plus une dizaine d'archives. Le joueur revenu en plein tour de BGE-2890AC recevait 5,5 à 5,9 Mo sur 74 à 83 archives à
chaque tour, pendant 30 tours ([analyses/passage_de_tour_reseau](../analyses/passage_de_tour_reseau/README.md),
piste 2).

- **Mesure** : `sync_notes` compte chaque archive ajoutée à la réparation, et lit la taille de son
  delta dans le sérialiseur du gestionnaire, juste après sa copie (`[vtable+0x10]`, l'appel que le
  jeu fait lui-même ; vérifié dans les quatre exe).
- **Garde-fou** : au plus un rechargement par ce chemin tous les 10 tours. Deux nouveaux
  dépassements de suite pendant ces 10 tours ne rechargent rien : c'est annoncé une fois dans le
  chat, avec le tour de reprise. Le compte repart de zéro au chargement : le premier gros contrôle de
  la partie rechargée n'est qu'un premier dépassement. Si le chargement recréait lui-même l'écart, on
  ne recharge donc pas en boucle. Un rechargement déjà en cours n'est ni compté ni gêné.
- **Pas au tour d'un départ** (BGE-9AAB65) : si un joueur est parti pendant ce tour, ni ce chemin
  ni celui des objets d'un seul côté ne recharge tout le monde ; le jeu répare, ou recharge le seul
  joueur concerné. Chaque machine applique un départ quand elle le voit, pas à un point commun de
  la partie : au T71 de BGE-9AAB65, le joueur 9 part 26 s après la fin du tour, et le contrôle
  tardif du joueur 3, parti avant qu'il ne voie ce départ, diffère sur 41 archives (unités et
  formations du joueur 9, état de la partie). Ce n'était pas une désynchro, mais l'hôte a rechargé
  tout le monde alors que les connexions bougeaient encore (un joueur expiré pendant le chargement,
  le joueur 9 revenu au milieu) : tout le salon est tombé 45 s plus tard. `partie.lua` donne le tour
  du départ à `Civ6Proxy_ReloadAllRecheck(tour, joueur)` ; journal `reload: player N left during
  turn T: no reload of everyone in this turn`.
- **Chat** (`partie.lua`, `Civ6Proxy_ResyncVolume(tour)`, en anglais comme les autres messages
  `BGE -`) : après le rechargement, qui l'a causé, avec le nombre d'archives et les Ko
  (`LOC_BGD_CHAT_SYNC_RELOAD_VOLUME`) ; la pause (`LOC_BGD_CHAT_SYNC_RELOAD_PAUSE`).
- **Réglages**, dans `rollover_proxy.cfg` seulement (pas d'onglet) : `resynchro_volume=on|off`,
  `resynchro_volume_ko`, `resynchro_volume_archives`, lus à chaque contrôle.
- **Journal** : `resync volume: player N: A archive(s), K KB repaired at turn T: the host reloads
  everyone only if the next check is also over the limit`, puis `… the host reloads everyone`, puis
  `… again … no automatic reload before turn T` ou `(paused)`.

Essayé en partie : avec un seuil d'une archive, rechargement au deuxième contrôle de suite ; avec le seuil
par défaut, une réparation de 58 archives et 706 Ko suivie de petits contrôles ne recharge personne. Le
seuil lui-même n'a été vérifié que sur les chiffres des rapports.

## Contrôle de synchro compact et réparations compressées

[synchro_compacte](src/synchro_compacte.rs) (`controle_compact=on|off` et
`reparations_compressees=on|off`, `on` par défaut), seulement entre machines qui annoncent la même
version de BGE et le même protocole de ces trames, en partie réseau, correctifs POL actifs. Les
règles indépendantes de l'exe (SHA-256, trames, esquisse, reconstruction) sont dans
[synchro_compacte_regle](src/synchro_compacte_regle.rs), la suite des échanges dans
[synchro_compacte_echange](src/synchro_compacte_echange.rs). Sous macOS :
[macos_synchro_compacte](src/macos_synchro_compacte.rs), mêmes octets, un Mac et un PC se
comprennent dans les deux sens.

- **Le constat.** À chaque fin de tour, chaque client envoie à l'hôte sa table de contrôle, une
  ligne par archive : 30 Ko sur une petite carte à deux joueurs, 230 Ko par client (médiane) en fin
  de partie à six joueurs, où l'hôte reçoit plus d'un Mo par tour. Presque toujours, tout concorde.
- **Contrôle compact (client → hôte).** Le client envoie une empreinte : 57 octets à la place de la
  table, 86 octets pour tout le message. Elle porte un identifiant, le nombre de lignes, le SHA-256
  de ses paires (clé, hachage) triées, et en entier ses lignes de hachage 0, que l'hôte répare
  toujours avec leurs variables. Il garde ses quatre dernières tables. L'hôte compare au moment où le
  jeu comparerait (même état, même test : l'hôte a lui-même répondu à la ronde de synchro) :
  - même empreinte que ses propres paires : la table du client est reconstruite et passée au
    gestionnaire d'origine, qui répond comme toujours ;
  - empreinte différente : l'hôte demande une esquisse (blocs de 1152 octets : 4, 8 puis 16),
    en tire les clés qui diffèrent, demande ces lignes seulement, reconstruit la table et vérifie
    son empreinte ;
  - tout échec (esquisse qui ne se décode pas, empreinte fausse, trame illisible, identifiant
    inconnu, table reconstruite refusée par la lecture du jeu, 10 s sans réponse) : le contrôle
    sort de la file et l'hôte demande la table entière, au format d'origine. Pour un contrôle qu'il
    ne garde plus, ou une demande sans identifiant, le client renvoie sa dernière table, celle d'un
    contrôle plus récent : rare, mais l'hôte peut alors comparer deux fois le même état, et
    `reparation_synchro` y voir deux écarts de suite. `resynchro_volume`, lui, ne le compte qu'une
    fois : l'hôte garde l'empreinte de la dernière table comparée de chaque joueur, et `sync_notes`
    ne lui passe pas une table qui a la même (sinon une grosse réparation y serait deux dépassements
    de suite, et tout le monde rechargerait sans attendre le contrôle suivant).
- **La file.** Pendant l'échange, le contrôle attend dans la file du gestionnaire. Le jeu ne la
  reparcourt qu'à l'arrivée d'un contrôle : quand la table est prête, ou l'échange abandonné, ce
  module reprend lui-même le parcours, depuis le traitement de la réponse.
- **Jamais d'attente sans fin.** Un client à qui l'on demande l'esquisse ou les lignes d'un contrôle
  qu'il ne garde plus le dit à l'hôte (trame « not kept »), qui abandonne l'échange. Pour une réponse
  qui n'arrive pas du tout, l'hôte arme pendant l'échange un minuteur Windows (`SetTimer`, chaque
  seconde) sur le thread qui traite les contrôles, le seul où il se déclenche : passé 10 s, il
  reprend le parcours, le contrôle sort de la file et l'hôte demande la table entière. Ce contrôle
  n'est comparé que si elle arrive ; un client qui ne garde plus aucune table (rechargé entre-temps)
  répond « not kept », et il est abandonné. Le minuteur s'arrête quand plus aucun échange n'attend.
  Une réponse arrivée plus tard est ignorée.
- **Réparations compressées (hôte → client).** Les cinq parties d'un `NetSyncSnapshot` sont
  compressées (deflate, avec leur taille et leur SHA-256) ; l'en-tête et les deux octets de fin
  restent ceux du jeu. Le client vérifie tout avant que rien n'atteigne le gestionnaire : un message
  qui échoue n'est pas appliqué et le client demande l'instantané complet. Une réparation de moins
  de 512 octets, ou que deflate ne réduit pas, part telle quelle.
- **Avec qui.** Dans le salon, une machine dont les détours sont en place annonce le protocole de
  ces trames avec son jeton (`BGD_SYNCHRO_COMPACTE` = `1#<jeton>`, salon.lua), à part de sa
  version : un build de la même version sans ce module, un exe où les sites ne sont pas trouvés
  n'en annoncent pas, et gardent les correctifs POL avec les autres. `partie.lua` passe
  (`Civ6Proxy_SynchroCompacte`) les joueurs connectés qui annoncent la version de cette machine sous
  leur propre identité et son protocole avec leur jeton. Un client n'envoie d'empreinte qu'à un hôte
  de cette liste, l'hôte ne compresse que pour un client de cette liste ; la lecture reconnaît
  toujours les deux formes.
- **Ordre.** Posé en dernier sur les deux appels qu'il enchaîne. L'appel du gestionnaire de l'hôte
  passe ensuite par `loyaute`, `reparation_synchro` et `sync_notes`, qui ne voient qu'une table
  entière (reconstruite, ou envoyée telle quelle). L'entrée de traitement du contrôle passe par
  `reload_all`, qui voit la ligne témoin d'une empreinte mais n'en lit que l'en-tête. Un module posé
  plus tard sur l'un de ces appels est appelé avant lui : il voit la ligne témoin, et ne doit lire
  que l'en-tête du contrôle.
- **Mesuré** sur une petite carte à deux joueurs, 12 tours dont 8 avec un écart d'IA chez le
  client : contrôles du client 414 Ko → 14 Ko (esquisses et lignes comprises), réparations 444 Ko →
  41 Ko, même issue de synchro qu'avec les deux réglages coupés.
- **Sites, sans table d'adresses**, vérifiés à l'installation et par `sites_dans_les_exes`. En DX12
  .74 : table du contrôle `14104ead0`, table de l'instantané `141050d70`, gestionnaire de l'hôte
  `1407f65e0`, parcours de la file `1407f9cd0` ; en DX11 .74 : `14103f590`, `141041830`,
  `1407f53d0`, `1407f8ac0`.
- **macOS** (Civ6 1.4.6, arm64 et x86_64) : adresses fixes, vérifiées par empreinte ; les entrées des
  tables virtuelles des deux messages sont remplacées. Pas de `SetTimer` : la veille des 10 s se fait à
  la fin de la mise à jour de la session, à chaque image, sur le thread qui traite les contrôles
  (tableau et preuves dans l'en-tête du module).
- **Journal** : `compact sync: check … sent as a digest to host H: N rows, 57 bytes instead of B`,
  `… same digest (N rows), table rebuilt`, `… digest differs …, sketch requested`, `… K sketch
  block(s) decoded …`, `… rebuilt table handed to the game's comparison`, `compact sync: repair to
  player P compressed, C bytes instead of B`, `… check no longer kept by the client`, `… no answer
  for 10 s, full table requested`, `… rebuilt table not taken by the game's reader, full table
  requested`. Le nombre d'octets d'une empreinte est celui de la table (57), sans les 29 octets
  d'en-tête du message.

## Un joueur ignoré après un rechargement de tout le monde (BGE-DA4955)

[reload_all](src/reload_all.rs), [macos_reload](src/macos_reload.rs), règles et tests dans
[reload_all_regle](src/reload_all_regle.rs). Côté **client** ; rien ne change chez l'hôte ni dans ce
que les machines s'envoient.

**Le problème.** Au rechargement de tout le monde du T47, les demandes de l'hôte pour le joueur 3
attendaient derrière 4,9 Mo de réparations sur la même liaison. Le joueur 7, déjà rechargé, l'a dit
au joueur 3 par leur liaison directe (`NetSnapshotProcessed`, 02:57:29) avant que n'arrive la
demande de l'hôte à son sujet (`NetSnapshotRequest`, 02:57:37). Cette demande a donc marqué « en
rechargement » un joueur qui avait fini, et plus rien ne baissait cette marque sur un client : les
68 ordres du joueur 7 au T48 ont été ignorés, sa fin de tour comprise, et le tour ne s'est jamais
terminé chez le joueur 3, donc pour toute la partie.

**Ce que fait BGE.**

- **Fin de chargement arrivée avant sa demande** : un `NetSnapshotProcessed` (`infoOnly=0`) d'un
  joueur dont « attend la partie » n'est pas levé est retenu ; la demande de l'hôte à son sujet n'est
  alors pas appliquée. Oublié à la fin du tour et au départ du suivant.
- **Filet** : le `GameUpdate` de l'hôte (ID `0x5851cc3b`, le même dans tous les GameCore pris en
  charge, Windows et macOS) efface sur un client toutes les marques de rechargement. L'hôte ne lance
  un tour qu'une fois tout le monde chargé et contrôlé. Le début de tour vu par l'interface
  viendrait trop tard : les ordres des autres joueurs peuvent arriver avant.
- **Contrôle d'après chargement** : la fin d'une manche de synchro n'oublie plus, sur un client,
  que ce contrôle est attendu par l'hôte ; elle arrive parfois avant la copie elle-même.

- **Accroches** : l'entrée « process » de `NetSnapshotProcessed` (après `relink`, qui prend la même
  case : son accroche est appelée à la suite) et le test de réception déjà remplacé. La fonction
  « texte » de `NetGameCoreMessage` est seulement vérifiée : elle lit l'ID de l'ordre et sa taille
  là où le proxy les lit. Tables : DX12 et DX11 de 1.0.12.74, 1.0.12.58 et 1.0.12.54 (Epic),
  macOS arm64 et x86_64.
- **Journal** : `reload: the host's request for player N came after the end of that player's load,
  not applied` ; si le filet a servi, `reload: the host starts the turn, player(s) N no longer
  counted as reloading`.
- `reload_orders=off` retire aussi le filet : les marques sont alors effacées à la fin du tour.

Pas encore essayé en partie. Les tests rejouent l'ordre des messages du rapport.

**Essayer un rechargement de tous sans désynchro, même seul** (builds de diagnostic) :
`reload_test=<tour>` dans le `rollover_proxy.cfg` de l'hôte recharge tout le monde à la fin de ce
tour, par le vrai chemin (`start`). Le réglage est relu à chaque fin de tour : pas besoin de relancer
le jeu. Déclenché par la réponse de l'hôte à sa propre manche de synchro, qui arrive même sans client
(manche ouverte, `+0x3c`). Une seule fois par tour ; pour recommencer, mettre un autre tour. Journal :
`reload: test (reload_test=N): started`, ou `not possible (state S)` (valeurs de
`Civ6Proxy_ReloadAllState`). Essayé en partie le 2026-12-28, hôte seul (DX12 1.0.12.74, Proton).

## Contrôles de synchro plus rapides : cache des hachages de l'hôte

[cache_synchro](src/cache_synchro.rs) (`cache_synchro=on|verify|off`, `on` par défaut depuis la 0.15.0), **hôte
seulement**, sans changer le protocole ni ce que reçoivent les clients. Pas un correctif POL.
L'analyse est dans [analyses/passage_de_tour_reseau](../analyses/passage_de_tour_reseau/README.md),
piste 1.

- **Le constat.** Pour chaque contrôle reçu d'un client, l'hôte recalcule le hachage de chacune de
  ses archives (`140dc5390` en DX12 1.0.12.58), alors que rien n'a changé depuis le contrôle
  précédent du même tour. Avec dix clients, il fait dix fois le même calcul.
- **Ce qui est redirigé.** Le seul appel au hachage fait par le gestionnaire du contrôle. Le relais
  passe aussi le hachage annoncé par le client et la clé de l'archive. Les autres appels du hachage,
  dont celui du client qui construit son propre contrôle, ne sont pas touchés.
- **Quand une valeur gardée sert.** Seulement si elle est égale au hachage annoncé par le client,
  pour la même archive sous la même clé, et dans la même **génération**. Un écart est toujours
  recalculé : une réparation part d'une valeur fraîche, comme dans le jeu d'origine.
- **La génération** change, et le cache est vidé, à chaque :
  - début de contrôle (`StartGameSyncCheck`) ;
  - inscription ou désinscription d'une archive : création ou destruction d'objets, chargement ;
  - message exécuté par GameCore, compté avant et après son exécution par le proxy de GameCore
    (`executions`). C'est le cache **périmé** : un ordre appliqué pendant la barrière le vide, et il
    repart de valeurs fraîches ;
  - création ou destruction d'un contexte de partie, pose ou retrait du proxy de GameCore.
- **Sans le proxy de GameCore** (absent, ancien, `actif=off`, GameCore inattendu), le cache ne sert
  jamais : chaque hachage est calculé comme dans le jeu d'origine.
- **Sites, sans table d'adresses.**
  - L'appel du hachage est trouvé par motif, dans le gestionnaire que reconnaît `reparation_synchro`.
  - Le hachage doit avoir exactement deux appelants.
  - Les trois fonctions du gestionnaire sont trouvées dans sa table virtuelle (+0x28, +0x30, +0x40),
    chacune par une chaîne qu'elle seule écrit (`proxy/src/pe.rs`).
  - Ces entrées pointent vers un relais qui augmente un compteur puis saute à la fonction du jeu.
- **`verify`.** Recalcule même quand une valeur gardée servirait, rend la valeur fraîche et note
  chaque écart. Le journal donne, par génération utilisée, les valeurs réutilisées, calculées,
  vérifiées et différentes, et ce qui l'a close. Forme de la ligne (nombres pour l'exemple) :
  `sync hash cache: 0 reused, N computed, verify: M checked, 0 differed; closed by new sync check`.
  **`verify` est le défaut** : le cache ne fait rien gagner tant qu'une partie réelle, sans aucun
  écart, n'a pas permis de passer à `on`.
- **Vérifié hors jeu sur 1.0.12.58 et 1.0.12.74** (DX12 et DX11, et leurs GameCore, celui du
  2024-06-26 compris) par `sites_in_known_exes` et `sites_in_known_gamecores`. En DX12 .74 :
  appel du hachage `1407f6cd2`, hachage `140dca1b0`, gestionnaire `1407f65e0` (celui de
  `sync_notes`), table `14104ead0` ; en DX11 .74 : `1407f5ac2`, `140dbc070`, `1407f53d0`,
  `14103f590`.

## Contrôles de synchro d'une partie quittée

[controles_perimes](src/controles_perimes.rs) (`controles_perimes=on|off`, `on` par défaut, dans
`rollover_proxy.cfg` seulement), **hôte seulement**.

- **Le bug.** L'hôte range les contrôles de fin de tour reçus des clients dans une file du
  gestionnaire des contrôles, qui vit du lancement à la fermeture du jeu. Un contrôle d'un tour que
  l'hôte n'a pas encore atteint y reste. Rien ne vide cette file quand on quitte la partie : un
  joueur qui quitte une partie qu'il hébergeait, puis en héberge une autre sans relancer le jeu,
  compare ces vieux contrôles aux archives de la nouvelle partie. Il en sort des écarts imaginaires,
  des réparations envoyées au joueur qui a ce numéro dans la nouvelle partie, et parfois des objets
  « d'un seul côté » qui font recharger tout le monde.
- **Le correctif.** Au départ de la partie (la fonction qui écrit « Network manager leaving game. »
  dans `net_message_debug.log`), le module relève l'empreinte de chaque contrôle encore en file. Un
  contrôle relevé qui arrive ensuite au gestionnaire de l'hôte est rendu « traité » sans être
  comparé : le jeu le retire de la file comme un contrôle traité. Chaque empreinte ne sert qu'une
  fois, et le premier contrôle qui n'est pas relevé vide la liste.
- **L'empreinte** : les champs d'en-tête du message que le jeu recopie quand il décale la file
  (joueur, contrôle de test…) et le nombre d'archives. Pas l'adresse de ses données : en décalant la
  file, le jeu recopie chaque contrôle dans la case d'avant, qui garde son propre stockage. La file
  est parcourue dans l'ordre d'arrivée : les contrôles relevés passent avant ceux de la partie
  suivante, et un contrôle neuf identique n'est pas pris pour l'un d'eux.
- **Départ depuis un autre fil.** `Network.LeaveGame` appelé depuis le Lua de l'interface en partie
  (le jeu ne le fait que depuis le menu principal, mais un mod peut le faire) relève la file pendant
  que le jeu peut la décaler. Une empreinte mal lue : ce contrôle et les suivants sont comparés,
  comme sans ce module. Un contrôle relevé deux fois : l'empreinte en trop attend le premier
  contrôle de la partie suivante, qui vide la liste ; au pire, s'il lui est identique, ce contrôle
  est rendu « traité » sans être comparé.
- **Sites, sans table d'adresses**, vérifiés à l'installation et par `sites_in_known_exes` :
  - le départ, par sa chaîne et le motif exact de son début (son appel à `__chkstk` est refait dans
    le trampoline) ;
  - le pointeur global du gestionnaire, écrit par sa fonction de création (0xc8 octets,
    `FGameSyncManager.h`) ;
  - l'appel du gestionnaire de l'hôte dans la boucle de la file, par le motif de
    `reparation_synchro`, suivi de la lecture du nombre d'entrées et de leur taille (0x68).
  - En DX12 .74 : départ `1402849f0`, global `142392ee8`, appel `1407f9d26` ; en DX11 .74 :
    `1402831a0`, `14235b868`, `1407f8b16`.
- **Ordre.** L'appel de la boucle est redirigé après tous les autres modules qui le redirigent
  (`sync_notes`, `reparation_synchro`, `loyaute`…) : ce détour est appelé le premier, et un
  contrôle périmé n'atteint aucun d'eux.
- **macOS** ([macos_controles_perimes](src/macos_controles_perimes.rs), arm64 et x86_64) : mêmes règles
  (`controles_perimes_regle.rs`), adresses fixes et empreintes. Le tri est la première chose que fait le
  détour de l'entrée du gestionnaire, celui de `sync_notes`, posé même si les notes et la réparation
  sont coupées, ou n'ont pas pu rediriger leurs appels. La file est lue par `mach_vm_read_overwrite`,
  qui échoue sans faute quand le jeu la libère au même moment.
- **Journal** : au départ, s'il reste des contrôles en file, `stale sync checks: leaving the game
  with N client check(s) still queued…` ; puis, pour chacun, `stale sync checks: player P's check
  from a game left earlier answered as handled, not compared (K left)` ; si un contrôle non relevé
  arrive alors que la liste n'est pas vide, `stale sync checks: player P's check was not noted when
  the game was left; the N noted check(s) that never came up are dropped`.

## Crash fix on macOS: forgotten jobs

**This is a crash fix.** On macOS the game can stop at any moment with SIGABRT in a "TBB" thread
(`__cxa_pure_virtual`, `Civ6_Exe_Child+0x8cbbec` in arm64). The fault is in the game's own job library, not in a mod.
The game hands jobs to TBB, waits for them, then destroys them; here a job was forgotten by the wait and run after
it was destroyed. [macos_jobs.rs](src/macos_jobs.rs) (macOS only) makes sure that no job is left behind.

**Cause.** In the game's libtbb (TBB 2017, interface 9006), `internal_spawn` stores the task,
then reads the arena state with no full barrier in between. A thread that finds nothing can declare the arena empty
at that moment, and nobody is woken for the task. The wait returns with the task still queued, and the next push
runs it. Reproduced outside the game; that the crashes seen in the game (two full reports, 2026-12-17 and
2026-12-26, M4 Pro) come from it is probable, **not proven**.

**Fix.** The exe's import of `internal_spawn` leads to `internal_enqueue`, which has the barrier and which
`internal_spawn` already uses in some cases. No code is patched. Jobs start in the order they were sent instead of
last first.

**Checked** with the game's own libtbb, outside the game (arm64, second send aimed at the moment the arena is
declared empty; test `race`, 20 s per path):

| path | rounds | waits returned too early |
|---|---|---|
| original (`internal_spawn`) | 154,036 | 18 |
| queue (`internal_enqueue`) | 223,249 | 0 |

In the game (M4 Pro, 120 Hz display, a test build that switched paths every 10 s, 34 minutes on each):

| | original | queue |
|---|---|---|
| average frame rate | 111.7 fps | 111.7 fps |
| 99 % of frames under | 11.4 ms | 11.5 ms |
| longest frame | 464 ms | 286 ms |
| longest single send | 1.1 ms | 10.6 ms |

x86_64: same gap and same barrier in the code, same symbols; built, **not run**.

- `actif=off` installs nothing; `job_queue=off` in `rollover_proxy.cfg` turns off this fix alone. An unexpected
  libtbb is left as it is.
- Log: `jobs: sent through libtbb's queue (1 import(s))`.
- Race test, with the game installed: `cargo test --release --no-default-features race -- --ignored --nocapture`.

## Rivières absentes de la vue 3D (`rivieres`)

[rivieres](src/rivieres.rs), [macos_rivieres](src/macos_rivieres.rs), actif par défaut, dans la section des correctifs de l'onglet ; lu au
lancement du jeu. Au chargement, la vue 3D trace chaque réseau de rivières depuis son embouchure, et
n'accepte une embouchure que face à de l'eau : une rivière qui finit dans les terres, ou dont une
arête parasite du script de carte repart de l'embouchure, n'est jamais dessinée (BGE-0D5C24,
BGE-F88DE3). Le proxy retire ce seul test, deux octets de l'exe trouvés par motif en DX11 et DX12. Si
le motif n'est pas unique, rien n'est posé. Sous macOS, le site est fixe (Civ6 1.4.6), et l'empreinte
de la fonction est vérifiée avant d'écrire. Dessin seulement, chez le joueur qui l'a : sans effet sur
la partie ni sur la synchro.

Journal : `rivers: drawn even when they do not end in water`, `rivers: drawn as the game does
(rivieres=off)` ou `rivers: not installed (…)`.

Vérifié hors jeu : le site dans les exe des 1.0.12.54, .58 et .74, et le tracé sur les cartes de 31
sauvegardes ; sous macOS, les octets et les empreintes des deux tranches, et le tracé par le code
x86_64. Essayé en jeu le 2026-12-29 : les rivières sont dessinées. Correctif jamais posé sur un Mac.
Détail : [analyses/rivieres_invisibles](../analyses/rivieres_invisibles/README.md).

## Compiler, tester, installer

```bash
cd startup_proxy && cargo build --release
```

**Tests hors jeu.**
- `cargo test --release` : le patch du vrai `Options.xml`, la fusion du fichier de réglages, la
  concordance des clés avec le proxy de GameCore.
- Le bloc Lua, chargé à la suite du vrai `Options.lua` : onglet, listes, valeurs du fichier,
  enregistrement à la confirmation, message de redémarrage, réouverture.

  ```bash
  lua startup_proxy/tests/test_options_proxy.lua
  ```
- Le bloc du salon, sur plusieurs machines simulées qui ont chacune leur copie des configurations
  de joueur : tous équipés, joueur sans proxy, annonce restée d'une sauvegarde, autre version, IA
  et absents, hôte sans proxy (un client prévient), hotseat, migration d'hôte, arrivée tardive,
  verdict périmé rediffusé par un hôte qui n'a plus le proxy, machine qui ne s'annonce pas,
  reconnexion en cours de partie (relais de l'hôte), arrivée sans proxy en cours de partie,
  migration d'hôte en partie, écran de chargement en solo et en réseau.

  ```bash
  lua startup_proxy/tests/test_salon.lua
  ```
- Le débit des annonces, dans un salon asynchrone où chaque machine a sa propre idée de son
  emplacement : tous d'accord, joueur qui se croit à la place de l'hôte, annonce retenue puis envoyée,
  lancement sans crédit, onze arrivées d'un coup.

  ```bash
  lua startup_proxy/tests/test_salon_conflit.lua
  ```
- Le bloc de la notification, dans un menu principal simulé : vérification en cours, nouvelle
  version, à jour, autre popup ouvert, Mettre à jour, Plus tard, installeur absent, anglais, erreur.

  ```bash
  lua startup_proxy/tests/test_maj.lua
  ```
- Le bloc des options de partie « No First/Last moves (BGE) » (cochée par défaut) et « Disable
  Advanced UI indicators (BGE) » (décochée par défaut, juste en dessous), des signaux d'équipe et de
  « Fair Wonders & Great People (BGE) » (décochées par défaut), et des délégations des coéquipiers
  acceptées (décochée) (`option_partie.lua`, à la fin de
  `SetupParameters.lua`) : lignes ajoutées à `Parameters` avant chaque lecture des options,
  sans doublon, valeur par défaut remise sur une ligne d'une version précédente, cache vidé,
  libellés français et anglais, écriture refusée sans casser l'écran ; options grisées chez un hôte
  dont BetterGameExperience est désactivé (`actif=off` ou proxy de GameCore absent, native
  `Civ6Proxy_Actif()`), les autres options intactes, règle du jeu gardée chez les clients. « Minimum War
  Duration (BGE) » : menu, valeurs entières, presets, clé absente, correctifs POL perdus. Voir
  [depart_tour/README.md](../depart_tour/README.md).

  ```bash
  lua startup_proxy/tests/test_option_partie.lua
  ```
- Le signalement d'un bug, dans un menu Échap et un contexte InGame simulés qui partagent leurs
  `LuaEvents` : partie jamais mise en pause, messages du chat à chaque étape (couleurs,
  traduction à l'arrivée), formulaire, description et Steam ID envoyés, annulation, sauvegarde,
  fin (message à tous et ligne locale) menu ouvert, menu fermé et partie en pause, sans minuteur,
  sans le bloc du suivi, échec, refus, solo, natives, bouton ou formulaire absents.

  ```bash
  lua startup_proxy/tests/test_rapport.lua
  ```
- La DLL : elle se charge, chaque export aboutit à la même adresse que dans la winmm de System32
  (ordinal 2 compris), `timeGetTime` répond par le relais, les lignes de journal sont écrites, et
  aucun détour n'est posé hors du jeu.

  ```bash
  .venv/Scripts/python.exe -I startup_proxy/tests/check_relais.py startup_proxy/target/release/winmm.dll <dossier temporaire>
  ```

**Installation**, jeu fermé. Le script remet d'abord en place une installation de la v0.3.0 ou
d'avant (l'original sous `DatabaseDLL_FinalRelease_orig.dll`), puis pose `winmm.dll`. Il refuse
d'écraser une `winmm.dll` qui n'est pas la sienne (un autre mod). Une vérification des fichiers ou
une mise à jour du jeu par Steam ne la retire pas.

```bash
powershell -ExecutionPolicy Bypass -File startup_proxy/install.ps1
```

```bash
powershell -ExecutionPolicy Bypass -File startup_proxy/install.ps1 -Uninstall
```

## Résultat (31 octobre 2026)

Lancements en DX12 puis en DX11 jusqu'au menu principal : le journal contient
`démarrage : proxy DatabaseDLL chargé dans …\Win64Steam\CivilizationVI_DX12.exe`, puis la même
ligne avec `CivilizationVI.exe`. Le jeu démarre normalement dans les deux cas.

Onglet, en DX12 : il apparaît au menu principal et en jeu, avec les valeurs du fichier. Trois
réglages changés et confirmés sont écrits (`portee`, `ameliorations`, `rendements`), et le jeu
affiche son message de redémarrage. En partie, les boutons d'attaque restent au-dessus des
drapeaux : les deux détours de la lecture XML s'enchaînent.
