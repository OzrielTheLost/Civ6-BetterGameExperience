# Version Epic Games de Civilization VI

Analyse des 2026-12-14 et 2026-12-15 : que faut-il pour que BetterGameExperience marche sur la
version Epic du jeu, côté netcode et côté installeur ? Le 2026-12-15, les tables d'adresses et
l'installeur ont été faits (voir « Prise en charge »). Les binaires sont conservés dans
`binaires_jeu/1.0.12.54` (hors dépôt) : exe et DLL de `Win64EOS` sans `winmm.dll`, GameCore, et
les manifestes du lanceur dans `epic_launcher/`.

Fichiers étudiés, reçus d'un joueur Epic (Epic n'est pas installé sur la machine de l'analyse) :

- 2026-12-14, `GameCore_XP2_FinalRelease.zip` : `CivilizationVI.exe`, `CivilizationVI_DX12.exe` et
  `GameCore_XP2_FinalRelease.dll` ;
- 2026-12-15, `civ6_epic_files.zip` : les manifestes Epic (`*.item`, `LauncherInstalled.dat`), la
  liste et les `.exe`/`.dll` de `Base\Binaries`, le GameCore. Les mêmes exe et GameCore que la
  veille (empreintes identiques). Pas de journaux du jeu (voir « Ce qui manque encore »).

## Prise en charge (2026-12-15)

**Tables de l'exe.** Entrées « DX12 1.0.12.54 » et « DX11 1.0.12.54 » dans `absent_turn`, `flush`,
`messages`, `rejoin`, `reload_all`, `snapshots`, `sync_notes` (proxy de démarrage) et `wmd` (proxy
de GameCore). Relevées par appariement des fonctions de la .58 et de la .54 (table `.pdata`,
déplacements relatifs masqués), puis par les appelants, les références `[rip+…]` et les entrées de
vtable ; la même méthode refait exactement les tables .74 depuis la .58. Deux décalages de champ
diffèrent : `current_view` de `snapshots` (`0x5418`/`0x53f8` au lieu de `0x5420`/`0x5400`) et
`timescale` de `wmd` (`0x556c`/`0x554c`, l'objet application est plus petit de 0x30).
`pings` et `relink` n'ont pas d'entrée .54 : leurs sites sont dans le transport Steam, absent de
l'exe Epic ; les tests vérifient qu'aucune entrée ne correspond à l'exe Epic. `debit_steam` a une
entrée .54 depuis le 2026-12-20, sans tampon de réception (voir plus bas).

**GameCore.** `patch.rs` passe d'un booléen « adresses déplacées » à un index de build
(`Adresses::Connues`, `V74`, `V54`) ; la ligne `("1.0.12.54", 0x64ef_b90c, Adresses::V54)` de
`BUILDS` choisit `MOVED_54` et `FIXUPS_54`. Les décalages varient bien plus qu'en .74 (de
−0x35A950 à +0x1713C0 : certaines fonctions sont rangées ailleurs dans `.text`) : `MOVED_54` porte, en plus des 207 adresses, une ancre au début de
chaque fonction qui en contient une (79), pour qu'un octet de contexte lu avant un site prenne le
décalage du site. `FIXUPS_54` (5 582 octets) ne corrige que des déplacements `[rip+…]` et des
cibles de `call`/`jmp`, sur 0x400 octets après chaque entrée : un vrai changement de code fait
toujours échouer la vérification.

**Vérifications.**

- `check_hooks.py` sur les GameCore .54, .58 et .74 : OK sur les trois. Les journaux du proxy .54
  et .74 sont identiques (adresses et version masquées) : les mêmes correctifs se posent.
- `cargo test --release` des deux crates (avec et sans `diag`) : 176 tests du proxy de démarrage
  (exes .74 installés, .58 et .54 de `binaires_jeu`), 125 du proxy de GameCore lancés deux fois,
  sur le GameCore Steam installé et sur celui d'Epic (`BGE_GAMECORE_TEST`).
- Pas encore d'essai dans le jeu Epic lui-même.

**Installeur.** Voir « Installeur » plus bas.

### Complément du 2026-12-20 : chaque module de l'exe, DX12 et DX11

Revue de tous les modules du proxy de démarrage qui touchent au code de l'exe, sur les deux exe
Epic. Tous sont pris en charge sauf `pings` et `relink` (transport Steam) :

| Module | Repérage | .54 DX12 | .54 DX11 | Test qui lit les exe .54 |
|---|---|---|---|---|
| `absent_turn`, `flush`, `messages`, `rejoin`, `reload_all`, `snapshots`, `sync_notes` | table `EXES` | inscrit (2026-12-15) | inscrit (2026-12-15) | `bytes_in_installed_exes` / `octets_dans_les_exes` |
| `debit_steam` (réglage, remise à zéro, globale) | table `EXES` | `1407d00e0`, `1407cfdb0`, `141244c58` | `1407cd200`, `1407cced0`, `141232c58` | `chunk_table_on_its_exes`, `chunk_sites_by_pattern` |
| `cache_synchro` | motifs | hash_call `7c9c02`, hash `d83f10` | `7c6e92`, `d75290` | `sites_in_known_exes` |
| `reparation_synchro` | motifs | `1407c9510`, `1407ca0dd`, `1407cb820` | `1407c67a0`, `1407c736d`, `1407c8ab0` | `sites_in_installed_exes` |
| `relecture_sur_place` | motifs | `1407c7aeb`, `140d85070`, `140d85110` | `1407c4d7b`, `140d763f0`, `140d76490` | `sites_in_installed_exes` |
| `config_gardee`, `fin_chargement` | motifs | trouvés | trouvés | `locate_in_installed_exes`, `sites_in_installed_exes` |
| `remap_leger`, `pool`, `zones` | motifs | uniques | uniques | `motifs_uniques_dans_les_exes`, `signature_dans_les_exes` |
| `assets`, `ramasse_miettes`, `bdd` | motifs | trouvés | trouvés | `sites_dans_les_exes` (nouveaux) |
| `vsync` | motifs | Begin/End, `Present` DX12 | Begin/End, `Present` DX11 | `sites_dans_les_exes` (étendu au DX11 et à toutes les versions) |
| `chargeur`, `options` | imports `LoadLibraryW/A`, `luaL_loadbuffer` | présents | présents | `imports_dans_les_exes` (nouveau) |
| `logos` | import `CreateFileA` de `bink2w64.dll` | présent | présent | — (DLL, pas l'exe) |
| `wmd` (proxy de GameCore) | table `EXES` de `wmd.rs` | CombatVisBegin `1400d14d0`, End `1400d1530` | `1400ce920`, `1400ce980` | `agencement_des_exe_installes` |
| `pings`, `relink` | table `EXES` | **absent** | **absent** | aucune entrée ne correspond |

Preuves :

- **`debit_steam`** : `SETTER` et `RESET` sont uniques dans les deux exe Epic, et la globale a six
  références `[rip+…]` dans chacun, aux mêmes places relatives que dans la .58 (réglage, remise à
  zéro, fonction qui compte les morceaux). L'entrée .54 a `recv_lea: None` : pas de tampon de
  réception Steam, et pas d'import `steam_api64` (`SteamInternal_FindOrCreateUserInterface`), donc ni
  trace ni contrôle des pairs. `install_chunks` reconnaît l'exe, ne pose rien, et le journalise ; les
  morceaux restent à 1 166 octets. La machine annonce `-t0` comme avant : toutes les machines Epic
  l'annoncent, elles restent donc comptées entre elles (les versions annoncées sont égales).
- **`wmd`** : les deux prologues (`mov [rsp+8],rbx ; push rdi ; sub rsp,40h ; mov rax,[rip+…]`)
  sont vérifiés octet par octet par le test ; l'échelle de temps est confirmée par le seul
  `mov dword [reg+556Ch],3F800000h` (DX12, `554Ch` en DX11) du constructeur de l'application.
- **Modules à motifs sans test sur les exe** (`assets`, `ramasse_miettes`, `bdd`) : leur repérage
  est sorti de `install` (`reperer`) et le test le lance sur chaque exe projeté en mémoire
  (`motifs::pour_chaque_exe` : .74, .58 et .54, DX12 et DX11). Nombre d'occurrences de chaque motif
  identique dans les six exe.

Ce qui reste :

- **`pings`, `relink`, tampon de réception de `debit_steam`** : traités sur
  `FNetEOSTransportThread`, voir [`transport_eos.md`](transport_eos.md). `pings` est corrigé sur
  le transport EOS ; le tampon de réception n'est pas nécessaire ; des morceaux de plus de 1 166
  octets sont impossibles (`EOS_P2P_SendPacket` refuse au-delà de 1 170, vérifié dans
  `EOSSDK-Win64-Shipping.dll`) ; `relink` a ses adresses relevées mais n'est pas codé.
- **En jeu** : rien n'a été essayé dans le jeu Epic. Les vérifications sont statiques (octets,
  motifs, références) ; le comportement de chaque correctif (renvois, rechargements, synchro,
  chargement) ne se vérifie qu'en jouant, en DX12 et en DX11.

## Vérification complète du GameCore (2026-12-20)

Reprise de fond, sur les fonctions entières et non plus sur les seuls octets vérifiés : les 59 082
fonctions de la .54 ont été appariées à celles de la .58 et comparées instruction par
instruction, références relatives résolues (scripts dans [`scripts/`](scripts), plus bas).

**Résultat : aucun vrai changement de code ni de constante entre le GameCore Epic et celui de la
.58.** Le GameCore .54 est celui de la .58 compilé à d'autres adresses.

| | Fonctions (`.pdata`) |
|---|---|
| .58 / .54 | 59 083 / 59 082 |
| appariées | 59 082 (toutes celles de la .54) |
| identiques, références comprises | 59 051 |
| différentes au premier tri | 31, toutes du bruit (ci-dessous) |
| sans homologue | 1 (.58 `180247a50`, repliée, ci-dessous) |

Les 1 714 « différentes » de la première comparaison (2026-12-15) venaient du masquage grossier :
tables de sauts rangées dans les fonctions (RVA d'image, `[rdx+rax*4+RVA]`), fonctions feuilles
sans entrée `.pdata` visées comme des données, déplacements `[rip+…]` non masqués. Une fois
ceux-ci traités, et les cibles comparées par l'appariement (une cible doit être la fonction
homologue au même décalage, ou une donnée de même contenu), restent 31 paires, toutes expliquées :

- **8 « code » sans différence d'instruction** (`1801003b0`, `1801007fb`, `180100c17`,
  `180242f44`, `18030fe8d`, `1804121d0`, `180494190`, `180680fba`) : capstone ne donne pas la
  position du déplacement de certains `movdqa xmm, [rip+…]`, qui reste donc dans les octets
  comparés ; les instructions, cibles résolues, sont les mêmes.
- **`180841160`** : faux positif du script (un déplacement d'une autre fonction tombe par hasard
  dans celle-ci et la fait couper comme une table de sauts) ; relue à la main, identique.
- **Repli de fonctions identiques (ICF)** : `180247a50` (.58) a le même corps que `18016ca30` ;
  l'éditeur de liens de la .54 les a fusionnées (`1804872b0`). Ses trois appelants
  (`18024bc89`, `18024cd07`, `180489074`) appellent donc l'autre copie : même code.
- **13 morceaux de déroulement** (`1808045b0`, `180807980`, `18080b364`, `180826594`,
  `180830518`, `180831db2`, `18083aa3d`, `180853cc4`, `1808793d4`, `18087e728`, `1808a0eb2`,
  `1808aef04`, `1808ef8ed`) : gestionnaires de sortie des accesseurs de la base générés sur un
  même modèle (`FeatureType`, `GovernmentType`, `UnitType`…), corps identiques ; l'appariement
  entre jumeaux reste ambigu et le script les croise.
- **6 tables de pointeurs** (`180202ca0`, `180203900`, `1802224b0`, `180832f60`, `1808baddf`,
  `1808c439f`) : `lea` d'une petite table de pointeurs vers des fonctions feuilles (sans
  `.pdata`), rangée ailleurs ; les fonctions pointées ont les mêmes corps.

Aucune de ces 32 fonctions n'est patchée ni appelée par le proxy, ni appelée par une fonction qu'il
patche (les 160 fonctions qui contiennent une adresse de `MOVED`).

**Données.** Les 25 091 lectures `[rip+…]` du code apparié ont été comparées (taille lue par
l'instruction ; chaîne ou 8 octets pour un `lea` ; pointeurs relogés par l'appariement ; table des
imports exclue). 15 diffèrent, toutes du bruit : constantes regroupées dans un autre ordre (même
valeur, un `lea` dont la taille lue est inconnue), les jumeaux croisés ci-dessus, tables de
pointeurs vers des objets rangés ailleurs. Aucune n'est lue par une fonction du proxy.

**Tables du proxy.** `verifier_sites.py` refait chaque adresse de `MOVED_54` par l'appariement :
les 171 adresses des modules sont justes, dans des fonctions identiques (décalages de champs,
appels et sauts compris) ; les 52 ancres aussi. Les 7 ancres « 0x20 avant » un site qui ouvre une
fonction déplacée à part (`180044ee0`, `180220980`, `1802e3440`, `180306b60`, `18035b340`,
`1803c0930`, `1805d9ca1`) prennent, comme voulu, le décalage du site et non celui de la fonction
qui les précède : leurs octets sont ceux d'une autre fonction, aucun module ne les lit (les
journaux de `check_hooks.py` sur .54 et .58 sont identiques). La même vérification sur `MOVED`
(.74) : 171 justes.

`gen_fixups.py` refait `FIXUPS_54` sur des fenêtres de 0x400 octets bornées à la fonction : il y
manquait 10 octets, dans `180345970` après `180345b40` (`unites_promises`, appels relatifs
`180345b4f`, `180345ba2` et `180345bd9`). Aucun module ne les compare aujourd'hui (seules les
instructions sans champ relatif y sont vérifiées) ; ajoutés. Aucune entrée existante n'était
fausse. Pour `FIXUPS` (.74), 282 octets manquaient de la même façon (aucun lu) : ajoutés aussi.

**Modules.** Tous les modules du proxy de GameCore passent par `MOVED_54`/`FIXUPS_54` ou par
une recherche (`executions` : chaîne « GameCore RECV », puis ses deux appelants ; relevés .54
`36e40`, `36643`, `5908a5`, test `sites_in_known_gamecores`). Les 15 correctifs POL ne font pas
exception. Côté exe, les modules du proxy de GameCore qui cherchent une signature (`depart` :
minuteur, porte de fin de tour, publication des ordres ; `carte` : bornes de la vue) la trouvent
une fois dans les deux exe Epic, comme `wmd` et `ui` (tests déjà là). Les exports de
`HavokScript_FinalRelease.dll` et `Localization_FinalRelease.dll` lus par nom (10 et 2) sont
présents dans les DLL Epic.

**Tests ajoutés.**

- `patch::tests::tables_sur_les_gamecore` : relit `MOVED_54`/`FIXUPS_54` et `MOVED`/`FIXUPS`
  sur les GameCore .58, .54 et .74 de `binaires_jeu` (ou `BGE_GAMECORE_TEST`,
  `CIV6_EXE_58_DIR`) : même décalage dans une fonction de même longueur, et jusqu'à 0x400 octets
  après chaque adresse (sans sortir de la fonction) égaux une fois les déplacements corrigés.
- `depart` et `carte` : `signature_unique_dans_les_deux_exe` lit aussi les exe .58, .74 et .54 de
  `binaires_jeu`.

`cargo test --release` (avec et sans `diag`) : 126 tests, sur le GameCore Steam installé et avec
`BGE_GAMECORE_TEST` sur celui d'Epic. `check_hooks.py` sur .54, .58 et .74 : OK, journaux .54 et
.58 identiques une fois adresses et version masquées.

**Ce qui ne se voit qu'en jouant.** Le code étant le même, le risque restant n'est pas dans le
GameCore : il est dans l'exe Epic (tables `EXES` de l'exe, transport EOS) et dans le proxy de
démarrage, dont dépendent les correctifs POL (`BgdPolActifs`, verdict du salon), le cache des
contrôles de synchro (`executions` ne compte rien sans `BgdMessagesGameCore`) et la protection des
départs. Aucune partie n'a encore été jouée sur la version Epic.

### Scripts

Dans [`scripts/`](scripts), en Python avec `capstone` et `pefile` (déjà installés pour l'utilisateur ;
le Python du venv `hermes` ne les a pas). Les désassemblages sont mis en cache dans
`%TEMP%\bge_desasm`.

```
cd analyses/epic/scripts
set B=..\..\..\binaires_jeu
python apparier.py %B%\1.0.12.58\GameCore_XP2_FinalRelease.dll %B%\1.0.12.54\GameCore_XP2_FinalRelease.dll p54.pkl
python classer.py  <ancien> <nouveau> p54.pkl [RVA… | 0]     # tri des paires non identiques (0 : tout détailler)
python comparer_donnees.py <ancien> <nouveau> p54.pkl        # contenu des données lues
python verifier_sites.py <ancien> <nouveau> p54.pkl MOVED_54 # chaque adresse de la table
python gen_fixups.py <ancien> <nouveau> MOVED_54 [--ecrire]  # FIXUPS_54 complet, ajouté à patch.rs
```

- `desasm.py` : fonctions de `.pdata` désassemblées, champs relatifs masqués, références
  relevées (tables de sauts, pointeurs relogés compris) ;
- `apparier.py` : appariement (ancres uniques, propagation par les appels et les vtables, ordre,
  jumeaux) et verdict par paire ;
- `classer.py`, `comparer_donnees.py`, `verifier_sites.py`, `gen_fixups.py` : ci-dessus.

Les mêmes scripts sur .58 contre .74 (même code, par construction) servent de témoin : 59 077
paires identiques sur 59 083, les 6 autres du même bruit.

## Version

| Fichier | Version | Date PE | Comparaison |
|---|---|---|---|
| `CivilizationVI.exe` | 1.0.12.54 (build 951533) | 2023-08-30 | .58 : 2023-11-10, .74 : 2026-11-10 |
| `CivilizationVI_DX12.exe` | 1.0.12.54 (build 951533) | 2023-08-30 | |
| `GameCore_XP2_FinalRelease.dll` | — | 2023-08-30 | même taille que celui de la .58 (12 925 440 octets), autre empreinte |

**La 1.0.12.54 est plus ancienne que les versions prises en charge** (1.0.12.58 et 1.0.12.74,
`BUILDS` de `proxy/src/patch.rs`). Aujourd'hui, BetterGameExperience posé sur ce jeu ne pose aucun
correctif et dit au joueur que sa version n'est pas prise en charge (même chemin que la 1.0.12.72,
`patch::unsupported_game`) : sans risque, mais sans effet.

**Epic est bien resté à ce build** : les manifestes donnent `AppVersionString`
`1.0.12.951533_nebraska_launcher_removal_Kinglet` pour le jeu et `1.0.12.951533_nebraska_update1_…`
pour les 23 DLC installés. Ce n'est donc pas une installation en retard : la dernière version Epic
est la 1.0.12.54. Les parties mixtes Steam/Epic sont impossibles de toute façon : les versions
doivent être identiques.

Les DLL d'appui de `Win64EOS` diffèrent aussi de celles de la .58 et de la .74 :
`DatabaseDLL_FinalRelease.dll`, `HavokScript_FinalRelease.dll`, `Localization_FinalRelease.dll`
(empreintes différentes des trois versions).

## Installation Epic

D'après les manifestes et la liste des fichiers :

| Élément | Valeur |
|---|---|
| `AppName` du jeu | `Kinglet` (DLC : `MainGameAppName` = `Kinglet`, `AppName` `Kinglet…` ou identifiant hexadécimal) |
| `CatalogNamespace` | `cd14dcaa4f3443f19f7169a980559c62` |
| Dossier par défaut | `C:\Program Files\Epic Games\SidMeiersCivilizationVI` (`MandatoryAppFolderName` = `SidMeiersCivilizationVI`) |
| Dossier de l'exe | `Base\Binaries\Win64EOS` |
| Exe lancé par Epic | `Base/Binaries/Win64EOS/Civ6_Launcher.exe` (`LaunchExecutable`) |

`LauncherInstalled.dat` a une entrée par élément installé (jeu et chaque DLC), toutes avec le même
`InstallLocation`. Le jeu est l'entrée dont `AppName` vaut `Kinglet`.

**`Civ6_Launcher.exe`** est un petit lanceur de Firaxis (`EOSLauncher\Civ6`, 490 Ko), pas celui de
2K. Il lance `CivilizationVI.exe`, ou `CivilizationVI_DX12.exe` avec `-dx12`, dans le même dossier,
et transmet les arguments. Le `winmm.dll` posé à côté de l'exe du jeu est donc chargé comme sur Steam.

`Win64EOS` contient aussi un `steam_api64.dll`, que l'exe Epic n'importe pas.

### Ce que l'installation du joueur contenait déjà

- `Base\Binaries\Win64EOS\winmm.dll` : proxy de démarrage **BetterGameDLLs 0.9.0** (PE du
  2026-11-11), posé à la main. Il est chargé par le jeu ; sur la .54, ses sites vérifiés octet par
  octet ne correspondent pas, donc rien ne se pose.
- `Base\Binaries\Win64Steam\winmm.dll` : proxy de démarrage **0.16.0** (PE du 2026-12-10), dans un
  dossier `Win64Steam` qui n'existe pas chez Epic. **C'est l'installeur 0.16.0 qui l'a créé** :
  `install::run` fait `create_dir_all` sur le dossier de chaque cible, et `TARGETS` vise
  `Base/Binaries/Win64Steam`. L'installation se termine sans erreur alors que le jeu ne chargera
  jamais ce fichier. Le jeu a sans doute été trouvé par `game::from_command` (chemin passé à
  l'installeur), puisque `game::find` ne regarde que Steam.

## Netcode

### Transport

Les deux exe passent par la bibliothèque réseau FireWire de Firaxis, mais pas avec les mêmes
transports :

- **Steam (.58 et .74)** : transport Steam (`FSteamTransportThread`, `SteamNetworking005`,
  `FNetLobbySteam*`, `NetIntroductionSteam`, `NetPeerInfoSteam`) pour les salons Steam, **et**
  transport EOS (`FNetEOSTransportThread`, `FNetLobbyEOS`) pour le crossplay.
- **Epic (.54)** : transport EOS seul. Ni `steam_api64.dll` dans les imports, ni `SteamNetworking`,
  ni SteamID. Les fonctions `EOS_P2P_*` importées sont les mêmes 12 que celles de l'exe Steam
  (`SendPacket`, `ReceivePacket`, `GetNextReceivedPacketSize`, `AcceptConnection`,
  `CloseConnection(s)`, notifications de demande et de fermeture, `QueryNATType`…). L'exe Epic
  importe en plus les services Epic : succès, amis, présence, invitations de salon, propriété du
  jeu (`EOS_Ecom_QueryOwnership`), statistiques.

Chaînes propres à l'exe Epic : `EOSAchievementsEventHandler`, `EOSOwnershipEventHandler`,
`AppEOSFriends.cpp`, « EOS API failed to initialize. Internet Multiplayer will not be available. »,
« No EOS Login parameters found ». Le build s'appelle `GameWindowsDX12FinalReleaseEOS`.

### Correctifs de BetterGameExperience, un par un

Les sites de la .58 (DX12) ont été cherchés dans l'exe Epic DX12, d'abord octet pour octet, puis
avec les déplacements relatifs masqués (`call`/`jmp` rel32 et opérandes `[rip+…]`).

| Module | Site | Dans l'exe Epic |
|---|---|---|
| `absent_turn` | send, controller | trouvés (masqués) : `1400d88a0`, `1400d5d80` |
| `rejoin` | update, turn_end, round_complete | trouvés : `1400d91e0`, `1400d7550`, `1400d6ee0` |
| `messages` | lecture, 5 fonctions | trouvés : `14095b170`, `140773b20`, `1407750b0`, `14077fd00`, `14077f640`, `14023a200` |
| `sync_notes` | check_call, handler, repair_call | trouvés : `1407ccc56`, `1407c9510`, `1407ca0dd` |
| `reload_all` | process, ctor | trouvés : `1407db100`, `1407d8060` |
| `snapshots` | f0, in_game | trouvés (masqués) : `1407d8570`, `1400d2d10` |
| `flush` | call, factory | trouvés : `1408043b9`, `1407ce840` |
| `debit_steam` | setter, reset | trouvés : `1407d00e0`, `1407cfdb0` (réglage de la taille des morceaux, commun) |
| `debit_steam` | `recv_lea` (tampon de réception) | **absent** : il est dans `FSteamTransportThread::Update` |
| `pings` | saut « réponse en attente » | **absent** : motif introuvable, même assoupli ; il est dans `FSteamTransportThread` |
| `relink` | intro, relay | **non trouvés** : `intro` passe par le message `NetIntroductionSteam`, absent de l'exe Epic |
| `wmd` | CombatVisBegin/End | non trouvés par cette recherche : prologues à relever à la main |

Les décalages vont d'environ −0x1A000 (début de `.text`) à −0x30000 (réseau) par rapport à la .58.
Ces candidates ont été confirmées, et les CombatVisBegin/End de `wmd` relevés, lors de la prise en
charge (plus haut).

### Tests des deux proxys sur les binaires Epic (2026-12-15)

`cargo test --release` de `startup_proxy` et de `proxy`, avec `CIV6_EXE_58_DIR` pointé sur les
binaires Epic (exe, DLL de `Win64EOS` et GameCore réunis dans un dossier) : la .54 passe à la place de
la .58.

- **Tables à adresses fixes** (`absent_turn`, `flush`, `messages`, `pings`, `rejoin`, `relink`,
  `reload_all`, `snapshots`, `sync_notes`, `debit_steam`, `wmd`) : toutes refusent l'exe Epic
  (« unexpected bytes », « unexpected vtable »). La vérification octet par octet tient : rien ne se
  poserait au mauvais endroit.
- **Sites cherchés par signature** : retrouvés dans l'exe Epic DX12 ; les tests n'échouent que parce
  qu'ils attendent les adresses de la .58.

  | Module | Sites dans l'exe Epic DX12 |
  |---|---|
  | `cache_synchro` | hash_call `7c9c02`, hash `d83f10`, handler `7c9510`, vtable `1002db0`/`1002db8`/`1002dc8` |
  | `reparation_synchro` | `1407c9510`, `1407ca0dd`, `1407cb820` |
  | `relecture_sur_place` | call `1407c7aeb`, func `140d85070`, header `140d85110` |
  | `debit_steam` (motifs) | setter `1407d00e0`, reset `1407cfdb0`, globale `141244c58`, `recv_lea` **aucun** |
  | `remap_leger` | motifs uniques trouvés (test passé) |

- **GameCore** : `executions` retrouve ses sites dans le GameCore Epic (receive `36e40`, call
  `36643`, jump `5908a5` ; .58 : `37b50`, `37353`, `590825`). Les autres modules du proxy de GameCore
  relisent `binaires_jeu` et n'ont pas été essayés sur ce build.
- `exe::version_des_exe` lit bien `[1, 0, 12, 54]` dans l'exe Epic.

Les relevés pour une table .54 partent donc de ces adresses ; seul `recv_lea` (tampon de réception
du transport Steam) n'a pas d'équivalent.

En résumé :

- **Couche commune** (messages, synchro, renvois, tours d'absent, rechargements) : présente.
  Il suffirait d'ajouter des lignes « DX12 1.0.12.54 » et « DX11 1.0.12.54 » aux tables `EXES`,
  plus la ligne de la .54 dans `BUILDS`.
- **Suite (2026-12-20)** : voir [`transport_eos.md`](transport_eos.md). Pings corrigés aussi sur
  le transport EOS ; tampon de réception inutile ; morceaux de 16 Ko impossibles (le SDK EOS
  refuse tout paquet de plus de 1 170 octets) ; `relink` : adresses EOS relevées, pas codé.
- **Propre au transport Steam** : `pings.rs` (pings à 0 ms), le tampon de réception et la trace de
  `debit_steam.rs`, l'entrée de `relink.rs` par `NetIntroductionSteam`. Ces correctifs sont
  à refaire pour `FNetEOSTransportThread` : il faut d'abord savoir si le transport EOS a les mêmes
  défauts (mesure du ping, taille du tampon de `EOS_P2P_ReceivePacket`).
- **Morceaux de 16 Ko** : `partie.lua` passe des SteamID à `Civ6Proxy_MorceauxReseau`. Sur Epic, il
  faut un autre identifiant de pair (ProductUserID EOS) : sans lui, la fonctionnalité reste coupée.
- **Négociation de version dans le salon** (`salon.rs`, verdict de l'hôte) : passe par la config des
  joueurs, sans dépendre du transport.
- **Rapports de bug** : pas de SteamID sur Epic ; `EOS.log` est déjà exclu des rapports.

### GameCore

Celui d'Epic est presque identique à celui de la .58 : 59 082 fonctions contre 59 083 (table
`.pdata`), `.text` plus court de 0xF0 octets, code décalé. Une comparaison grossière, déplacements
relatifs masqués, trouve 57 369 fonctions identiques ; les 1 714 restantes sont surtout du bruit de
masquage (tables de sauts, immédiats relogés). Les 171 adresses utilisées par le proxy de GameCore
y sont toutes retrouvées, et les octets que ses modules vérifient y sont les mêmes une fois les
déplacements relatifs corrigés (`MOVED_54`, `FIXUPS_54`, prise en charge plus haut).

## Installeur

Corrigé le 2026-12-15 (`updater`, voir son README) :

- `game::find` cherche Steam, puis Epic : manifestes `*.item` de
  `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests`, puis `LauncherInstalled.dat`, entrées
  dont le catalogue est `cd14dcaa4f3443f19f7169a980559c62` (`CatalogNamespace` ou `NamespaceId` :
  `LauncherInstalled.dat` liste aussi les DLC, avec d'autres `AppName`) et dont le dossier passe
  `is_game_dir`. Le manifeste reçu n'a pas de BOM ; il est accepté avec ou sans.
- `winmm.dll` va dans le dossier `Base/Binaries/Win64*` qui contient `CivilizationVI.exe` ou
  `CivilizationVI_DX12.exe` (`install::exe_dir`). Le manifeste de release garde `Win64Steam` comme
  destination, pour les installeurs déjà distribués. Aucun dossier n'est plus créé dans le jeu :
  un dossier manquant est une erreur.
- Le `winmm.dll` de BGE laissé par l'installeur 0.16 dans un `Win64Steam` sans exe est retiré à
  l'installation et à la désinstallation, avec le dossier s'il est vide ; un fichier d'un autre mod
  reste. Un proxy posé à la main dans `Win64EOS` est reconnu comme installé, et mis à jour.
- Après une mise à jour lancée par la notification du jeu, le bouton « relancer par Steam » n'est
  pas proposé pour le jeu Epic.
- Steam et Epic tous les deux : c'est le jeu Steam ; l'autre se désigne par `--game-dir`.
- Pas fait : les textes qui parlent de Steam (jeu introuvable « dans les bibliothèques Steam »,
  vérification des fichiers par Steam) ne sont pas généralisés, et la mise à jour au lancement
  reste propre à Steam (point 3 ci-dessous).

Constat d'avant le correctif. Trois choses bloquaient :

1. **Détection du jeu** : `updater/src/windows/game.rs` (`find`) ne cherche que dans les
   bibliothèques Steam (`HKCU\Software\Valve\Steam\SteamPath`, puis `libraryfolders.vdf`).
2. **Dossier de l'exe codé en dur** : `TARGETS` (`updater/src/install.rs`) pose `winmm.dll` dans
   `Base/Binaries/Win64Steam`, comme le nettoyage des anciens `_orig`. Chez Epic, c'est
   `Base/Binaries/Win64EOS`. Pire : l'installeur crée `Win64Steam` s'il manque, y pose le proxy et
   annonce une installation réussie (constaté chez le joueur, voir « Installation Epic »).
3. **Mise à jour au lancement** : elle enveloppe la commande de lancement Steam (`%command%`,
   `launch` de `windows/app.rs`). Epic permet seulement d'ajouter des arguments, pas d'envelopper
   la commande. Restent l'installeur et la notification du jeu.

Changements à prévoir :

- **Détection Epic** : lire les manifestes `*.item` (JSON) de
  `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests` (dossier également donné par
  `HKLM\SOFTWARE\WOW6432Node\Epic Games\EpicGamesLauncher`, valeur `AppDataPath`) ; garder l'entrée
  dont `AppName` vaut `Kinglet` et dont `InstallLocation` passe `is_game_dir`. Repli :
  `InstallationList` de `C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat`, même
  filtre. Les manifestes sont en UTF-8 avec BOM.
- **Dossier de l'exe** : remplacer `Win64Steam` par le dossier `Base/Binaries/Win64*` qui contient
  `CivilizationVI*.exe` (`Win64Steam` ou `Win64EOS`), pour la pose, la désinstallation et les
  anciens `_orig`. Ne jamais créer ce dossier : s'il manque, c'est une erreur.
- **Nettoyage** : retirer un `winmm.dll` de BGE laissé dans un `Win64Steam` créé par erreur, et
  reconnaître un ancien proxy posé à la main dans `Win64EOS` (marque `StartupProxyStatus`).
- **Installation sous `C:\Program Files`** : comme pour Steam, la pose demande les droits
  d'administrateur (`run` relance déjà l'installeur en administrateur sous Windows).
- **Steam et Epic installés tous les deux** : choisir lequel modifier, ou les deux.
- Textes : les messages qui parlent de Steam (« vérification des fichiers par Steam », jeu
  introuvable) sont à généraliser.

## Ce qui manque encore

Le dossier de l'exe, l'`AppName`, l'exe lancé et la version sont maintenant connus (voir plus
haut). Manquent :

- **Les journaux du jeu** : le zip n'en contient aucun. Le script les cherchait sous
  `%USERPROFILE%\Documents\My Games\Sid Meier's Civilization VI*\Logs` ; si les Documents du joueur
  sont redirigés (OneDrive), ils sont ailleurs : `[Environment]::GetFolderPath('MyDocuments')`. Il
  faut ceux d'une partie en ligne (`net_message_debug.log`, `Net.log`…), sans `EOS.log` ni
  `FiraxisLive.log`, pour voir si les pings et les gros envois posent les mêmes problèmes qu'avec
  Steam.
- **Le journal de BGE** (`%LOCALAPPDATA%\Civ6RolloverProxy\RolloverProxy.log`) : le proxy 0.9.0 de
  `Win64EOS` est chargé et y écrit pourquoi chaque correctif est refusé.
- **Le contenu de `DLC\Expansion2\Binaries\Win64`** : dire si un `BGD_GameCore_XP2.dll` y a été
  posé par l'installeur 0.16.0.
- Mesures sur le transport EOS lui-même (ping affiché, taille du tampon de réception de
  `FNetEOSTransportThread`) : à faire dans l'exe Epic avant de décider s'il faut des équivalents de
  `pings.rs` et de `debit_steam.rs`.
