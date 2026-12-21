# Portage macOS : tests à faire en partie

État au 2026-11-25 (branche `feat/macos-launcher`). Les tests unitaires et ceux qui lisent les
binaires installés passent sur les deux architectures (arm64, et x86_64 sous Rosetta) ; la CI
couvre Windows, Linux et macOS. Rien de ce qui suit n'est couvert par eux : il faut le jeu.

Lancement avec les dylibs d'un dossier `$V/dylib` (journal dans `$V/RolloverProxy.log`) :

```bash
G="$HOME/Library/Application Support/Steam/steamapps/common/Sid Meier's Civilization VI/Civ6.app/Contents/MacOS"
cd "$V" && SteamAppId=289070 SteamGameId=289070 DYLD_INSERT_LIBRARIES="$V/dylib/libBGE_Chargeur.dylib" BGE_DYLIBS="$V/dylib" "$G/Civ6_Exe"
```

Sous Rosetta (x86_64), la même commande précédée de `arch -x86_64`.

Légende : **S** = faisable seul (multijoueur seul, pour les préréglages) ; **2H** = demande un
second joueur humain ; **PC** = demande un PC Windows.

## 1. Pose (chaque architecture) — S

Au chargement d'une partie, le journal doit avoir une ligne par correctif, sans erreur :
citoyens, fin de tour, ports, production, empilement, spectateurs, congrès, départs, absents,
échange d'unités, vision après une guerre, unités promises, progression des unités, partie chargée,
départ simultané, conversions, ameliorations, rendements, delaunay, tours, coalesce, rendements
d'empire, wmd ;
puis `pol : correctifs POL actifs`. Côté chargeur : `absent :`, `xml :`, les scripts du
congrès, de la partie et du départ `compilation réussie`, `debit steam : tampon de réception de
131072 octets…`, `reload :` sans erreur, `messages: guard installed …`, `queue flush: queued messages
kept out of chunked messages …`, `carte : minimap et caméra sur la carte entière …`. Aucun rapport de crash
(`~/Library/Logs/DiagnosticReports/Civ6_Exe_Child-*.ips`).

- arm64 et x86_64 : tout doit passer. En x86_64, vérifier en plus les lignes « premier appel » du
  départ simultané : preuve que les sauts écrits sous Rosetta sont exécutés.
- La version annoncée au salon est celle du PC, sans `-t0` ; `-macos-partiel` seulement avec
  `macos_pol=off`.

## 2. Correctifs, un par un (arm64 d'abord, puis x86_64)

| Correctif | Comment le provoquer | Ce qu'on doit voir | Qui |
|---|---|---|---|
| Fin de tour | finir son tour pendant qu'une diplomatie arrive | tour suivant normal (déjà vérifié arm64) | S |
| Ports | téléporter une unité depuis un quartier | téléportation permise (déjà vérifié arm64) | S |
| Production | poser puis retirer Ilkum | modificateur rendu exactement (déjà vérifié arm64) | S |
| Empilement | combat avec des unités empilées à côté | `empilement : unité … en excédent, ignorée` ; bonus de soutien et contournement sans l'excédent | S |
| Spectateurs | Better Spectator Mod, un spectateur | tourisme divisé sans lui ; ses votes de résolution **et de proposition** refusés (le second est corrigé depuis le dernier test) | S |
| Congrès | voter, finir son tour, revenir au vote | bouton « Revoter », `congrès : annulation …`, `revote … faveur rendue`, faveur débitée une seule fois | 2H |
| Citoyens | focus nourriture + production, ville qui grandit | `citoyens : choix corrigé (n)` quand le choix diffère du jeu | S |
| Échange d'unités | échanger deux unités voisines (surtout avec un chemin) | aucune unité laissée à mi-chemin ou empilée hors de sa case | S |
| Vision après une guerre | guerre puis paix avec une cité-État | la vision partagée reprend après la paix | S |
| Départs (drop_slot) | un joueur quitte la partie | sa place reste humaine, l'IA ne joue pas pour lui | 2H |
| Absents | après son départ, l'hôte finit son tour | le tour passe et ne se rouvre pas (BGE-4EB5B0) ; `Civ6Proxy_EndTurnFor` | 2H |
| Unités promises | partie avec IA jusqu'aux premiers quartiers, sauvegarder, recharger | pas de désynchro au rechargement ; journal du correctif | S puis 2H |
| Conversions | partie avec une religion fondée, quelques tours | `conversions : villes à convertir non calculées pour le joueur humain …` une fois par humain ; avec un hôte PC, plus de réparation de `AI::Religious` / `m_conversionInfo` | S puis PC |
| Progression des unités | unité en tête de file rendue obsolète par une technologie (amélioration formable), puis la remettre en file | `progression des unités : … améliorée en file : … remis à 0` ; l'ancienne unité revient sans progression négative | S |
| Partie chargée | sauvegarder, recharger, continuer quelques tours | pas de désynchro après rechargement (améliorations, écouteurs, préférences d'IA) | S puis 2H |
| Gros morceaux réseau | deux Mac de cette version, partie en réseau | `morceaux de 16384 octets (1 joueur(s) équipé(s))`, retour à 1166 au départ d'un joueur | 2H (deux Mac) |
| Rechargement de tous | provoquer une désynchro (deux Mac) | l'hôte recharge tout le monde, lignes `reload:` et `rejoin:`, le tour reprend après le chargement de tous | 2H (deux Mac) |
| Garde des messages | `garde_messages=test`, rejoindre une partie | `messages : test : compte du gel … injecté`, puis `… remplacé par 0` ; pas de gel | S |
| Vidage de la file | recharger une partie en réseau pendant qu'un instantané arrive encore | pas de message abîmé ; lignes `queue flush:` | 2H |
| Améliorations (IA) | `ameliorations=verify`, une partie avec IA quelques tours | `ameliorations : … ecarts=0` | S, arm64 et x86_64 |
| Rendements (IA) | `rendements=verify`, une partie avec IA quelques tours | `rendements : … ecarts=0` | S, arm64 et x86_64 |
| Delaunay | `delaunay_rapide=verifier`, générer plusieurs cartes | `delaunay : … ecarts=0` | S, arm64 et x86_64 |
| Tours de production | gouvernement à bonus fixe de production (ex. Oligarchie), panneau de production | tours affichés comptant le bonus | S |
| Instantanés regroupés | `mode=count` puis `mode=coalesce`, déclarer une guerre | lignes `cascade …` et `passes …` ; interface à jour après la guerre | S |
| Rendements d'empire | promouvoir ou établir un gouverneur, activer un personnage illustre | bandeau du haut à jour aussitôt ; `rendements d'empire : …` | S |
| Carte entière | nouvelle partie, premier tour | minimap et caméra sur toute la carte | S |
| Pings à « 0 ms » | rejoindre une partie à trois joueurs ou plus | `pings: resend of unanswered pings installed`, aucun lien figé à 0 ms dans la liste des joueurs | S |
| Signaux d'équipe | partie en équipes, roue (raccourci), marqueur, filtre du chat | signaux affichés avec leurs glyphes ; son joué ; `pings : son joué (…, fil principal : …, play=1)` | 2H |
| Préférences des signaux | changer le volume ou un raccourci, recharger | réglage gardé (`ping_*` dans rollover_proxy.cfg) | S |
| Son sans focus | « Mute Focus » activé, autre fenêtre devant | aucun son | S |
| Remap de MPH | hôte Mac, remap de MPH | `remap : host's first load started without the 3D terrain`, pas de plantage, les clients chargent | 2H |
| Frappe WMD | combat rapide activé, une frappe nucléaire | `wmd : visualisation accélérée, échelle 1 → 20`, puis `échelle rendue` | S |
| Départ simultané | option « No First/Last moves (BGE) » au salon | `depart : armé`, `interface retenue avant le début du tour`, ordres `retenu, tour pas encore lancé` avant le départ, minuteur gelé, `depart : parti (…)` ; signaux `.bgd_` cachés dans le chat | S (seul : départ immédiat), 2H (vrai test) |

## 3. Compatibilité PC / Mac — PC

Avec `macos_pol=off` dans `rollover_proxy.cfg` (à côté de `RolloverProxy.log`), le Mac annonce
`<version>-macos-partiel` :
- dans le salon, le PC voit la version partielle et coupe les correctifs POL pour toute la partie ;
- la partie se joue sans désynchro, Mac hôte puis PC hôte ;
- ni gros morceaux réseau (16 Ko) ni rechargement de tous (reload_all) entre le PC et le Mac ;
- protection des départs active partout (même `NIVEAU_DEPARTS`) : `drop verdict 1@…:1` chez
  l'hôte, `départs : protection des départs (niveau 1) active` côté Mac, `drops: … on` côté PC ;
  un joueur (PC puis Mac) qui part garde sa place, l'hôte finit ses tours. Avec MPH :
  `mph : …MP_helper.lua : mouvements des absents laissés au jeu…, compilation réussie` côté Mac,
  et un départ journalisé `BGE - MPH : départ du joueur … slot gardé humain` sur les deux.

## 4. PC et Mac avec les correctifs POL (`macos_pol`, on par défaut)

Correctifs POL portés (2026-12-09) : les 15 du proxy de GameCore, et les deux retouches de Better
Spectator Mod (`Spectator.lua`, `Spectator_UI.lua`, macos_bsm.rs). Non portés, sans effet sur la
simulation : le contrôle de synchro compact et les réparations compressées (`synchro_compacte` : un Mac
envoie et reçoit les tables et les réparations au format du jeu, les PC entre eux gardent la forme
compacte), et l'index des tables du contrôle (`index_synchro`, propre à chaque machine : la fin de
tour du Mac garde sa durée d'origine). `relink`, la reliaison des paires relayées, est porté depuis le
2026-12-20 (section 7). Le
compteur des messages exécutés (`executions`) et le cache de l'hôte au contrôle de synchro
(`cache_synchro`) sont portés depuis le 2026-12-17. `conversions` (ajouté sous Windows après le 2026-12-09) est porté
depuis le 2026-12-17 (conversions_mac.rs), hors du compte des 15 : non posé, il ne coupe pas les
correctifs POL, l'humain sur Mac garde alors le calcul et l'hôte répare comme avant.

Depuis le 2026-12-10, le Mac annonce la version sans `-macos-partiel` par défaut (essayé avec un
PC le 2026-12-09, alors avec `macos_pol=on`). `macos_pol=off` remet le suffixe. Au salon, le BGE
Check doit montrer la même version partout et le lancement `correctifs POL activés` ; dans la
partie, les lignes des correctifs (`citoyens : …`, `progression des unités : …`, `bsm : …` si BSM
est là). Les correctifs POL à bit restent coupés pour tous tant que le Mac n'a pas
`macos_essai=on` (section 4 bis) : chez l'hôte PC, l'annonce
porte `POL bits verdict 0@<jeton>` une fois le Mac connecté, et son journal finit par
`load: POL bits 0 (launch data)` au chargement puis `pol: POL bits 0 of 31` dans la partie (plus tôt,
seul au salon, il a bien `pol: POL bits verdict 31`).

## 4 bis. Correctifs à bit portés, pas encore essayés (`macos_essai`, off par défaut)

Les correctifs à bit (`POL_BIT_*`, version.rs) portés sur le Mac sont ceux de `POL_BITS` pour
macOS (une ligne `MAC_…` par correctif dans version.rs), en arm64 seulement : un Mac Intel, ou le jeu
sous Rosetta, n'en a aucun, même avec le réglage. Aucun n'a encore tourné sur un Mac : sans réglage,
le proxy de GameCore ne les pose pas (`correctifs à bit : macos_essai=off, aucun posé`) et le Mac
n'en annonce aucun, comme avant leur portage. Pour les essayer, mettre `macos_essai=on` dans
`rollover_proxy.cfg`, sur le Mac seulement, avant de lancer le jeu : le réglage est lu une fois, au
lancement (`pol : correctifs à bit posés pour cette session : <bits> sur <bits portés>`), et il faut
relancer le jeu après l'avoir changé.

- au lancement, le journal du Mac doit avoir une ligne `<correctif> (macos_essai) : …` par
  correctif porté, sans `bit N refusé` (sinon le Mac n'annonce pas ce bit, et le correctif reste
  coupé pour tous). Les correctifs de GameCore ne se posent qu'au lancement de la première partie :
  un bit refusé là a déjà été annoncé au premier salon, et cette partie-là se désynchroniserait avec
  un PC ; les salons suivants ne l'annoncent plus ;
- en solo, rien ne change : ces correctifs ne s'appliquent qu'en partie réseau, comme sous Windows ;
- un Mac sans le réglage qui rejoint en cours de partie un PC hôte dont le verdict a plus de bits :
  l'hôte journalise `partie : POL bits verdict lowered to <bits du Mac>@<jeton> for player <n> (…)`,
  puis `POL bits lowered: this reload of everyone lowers the POL bits on every machine`, et chaque
  machine `load: POL bits <bits du Mac> (launch data)` à ce chargement ;
- avec un PC hôte de la même version, en réseau : l'annonce de l'hôte porte
  `POL bits verdict <bits du Mac>@<jeton>`, le PC journalise `pol: POL bits <bits du Mac> of 31`
  et le Mac `pol : bits des correctifs POL <bits du Mac> sur <bits du Mac>` ; puis une partie
  complète sans désynchro, et la même chose avec le Mac hôte.

Ordre des écouteurs Lua (`ecouteurs_lua`, arm64 seulement, posé par le chargeur et non par le
proxy de GameCore) : au lancement, `ordre des écouteurs Lua (macos_essai) : listes appelées dans
l'ordre de leur création, …`. En réseau avec son bit, après qu'un écran a été fermé puis rouvert (ses
écouteurs `LuaEvents` disparaissent, d'autres s'inscrivent), le journal du Mac peut avoir `ordre des
écouteurs Lua : la nouvelle liste d'un contexte va à l'indice …` ou `… listes d'un événement appelées
dans l'ordre de leur création …`, comme `Lua listeners: …` sur le PC. Rien de tel en solo. Le cas qui
désynchronisait : des mods dont deux écrans agissent sur la partie au même `LuaEvents`.

Attente des écouteurs (`attente_ecouteurs`, arm64 seulement, en deux moitiés : le chargeur pour
l'exe, le proxy de GameCore pour la file des messages) : au lancement, `attente des écouteurs
(macos_essai) : événements suivis comptés, …` et `messages retenus (macos_essai) : la file des
messages attend les écouteurs Lua …`. En réseau avec son bit, pendant les tours des IA, le journal du
Mac a de temps en temps `attente des écouteurs : N retenues, … ms en moyenne, … ms au plus, …`, comme
`event wait: N holds, …` sur le PC (quelques dizaines de ms en moyenne). Rien de tel en solo. Le cas
qui désynchronisait : des mods dont les scripts tirent au hasard à `CityProductionChanged`,
`ImprovementAddedToMap` ou `PlayerTurnDeactivated`. Des tours d'IA un peu plus longs sont attendus ;
`événements encore gardés par une animation ou une fenêtre après 2000 ms` l'est aussi, pendant un
combat visible ou une fenêtre ouverte ; des `événements non distribués par le jeu après 4000 ms` ne le
sont pas.

Un correctif confirmé ainsi se pose sans le réglage une fois son bit dans `MAC_SANS_ESSAI`
(proxy/src/version.rs, une ligne) : le Mac le pose et l'annonce par défaut, et son journal ne dit
plus `(macos_essai)`. `MAC_SANS_ESSAI = POL_BITS` fait de même pour tous les portages et retire
l'interrupteur.

Analyse des villes (`analyse_villes`, arm64 seulement) : au lancement, `analyse des villes
(macos_essai) : boucle de la note des charges, 7 contrôles de réservation, quatre détours, fiche
d'une autre ville ; …`. En réseau avec son bit, le journal du Mac doit avoir `analyse des villes :
début de tour 1 : N villes relevées, …` au premier début de tour, puis `analyse des villes : 1 tâches
ont lu un relevé ; …`, comme `city analysis: …` sur le PC. Le cas qui désynchronisait sous Windows :
un bâtiment à `EFFECT_ADJUST_UNIT_BUILD_CHARGES` (les pyramides) ou à
`EFFECT_ADJUST_VALID_FEATURES_DISTRICTS` (le canal de Panama d'un mod), dans une partie longue avec
plusieurs villes par joueur : la colonne de ce bâtiment ne doit plus revenir à chaque tour dans les
réparations de la synchro.

Reste à confirmer, avec deux Mac puis avec un PC de la même version : partie complète avec POL actif, gros morceaux réseau, une désynchro
provoquée (rechargement de tous, Mac client puis Mac hôte), un joueur qui part, le départ
simultané à deux. Points les plus fragiles : la réécriture en ligne de la réception de
`reload` (`0x100c11038`), l'écriture des vtables de messages (`__DATA_CONST` en arm64), et les
détours Steam si le client Steam signait ses pointeurs (arm64e). Depuis le 2026-12-17, un hôte Mac
explique le rechargement dans le chat (`sync_notes`) : à vérifier avec une désynchro provoquée d'un
client, la ligne `sync notes: installed` au journal et la note dans le chat.

Portés aussi le 2026-12-17, côté hôte Mac, à vérifier de la même façon (une désynchro provoquée d'un
client, Mac hôte) :

- `reparation_synchro` : `sync repair: installed (macOS, …)` au chargement, puis pour une archive
  qui ne converge pas `sync repair: <type>#<clé> out of sync … -> FullDelta` et, au contrôle
  suivant, plus de ligne pour elle ;
- `resynchro_volume` : un client qui reçoit plus de 500 Ko ou 30 archives à un contrôle fait
  recharger tout le monde (`resync volume: … the host reloads everyone` et le message du chat) ;
  `resynchro_volume_ko=1` pour le provoquer ;
- `cache_synchro` : `sync hash cache: installed, mode On` (chargeur) et `executions : messages
  exécutés par GameCore comptés` (proxy de GameCore), puis à chaque contrôle `sync hash cache: N
  reused, M computed; closed by …`. Avec `cache_synchro=verify`, aucune ligne `verify: archive …
  kept …, computed …` ne doit apparaître.

Côté client Mac (porté le 2026-12-17) : `relecture : posé` au chargement du GameCore, puis, quand
l'hôte répare une unité, une IA de recherche ou de culture, `re-read: … released before reading
them again`, `… emptied before reading it again` ou `… kept the values they read`, et pas de
nouvelle désynchro de la même archive au contrôle suivant.

`relink` est porté depuis le 2026-12-20 (macos_relink.rs) : protocole à trois machines ou plus en
section 7.

`maths_communes` (le PC calcule `exp`/`pow` sans FMA3) n'est plus un correctif POL : il s'applique
dans toutes les parties. Le Mac calcule avec sa propre bibliothèque, comme dans le jeu d'origine,
où PC et Mac jouent ensemble sans désynchro : ce n'est pas une raison de remettre `-macos-partiel`.

## 5. Installation et Windows

- Lanceur macOS (`updater/`, bundle de la CI) : installation des dylibs et option de lancement
  Steam, puis jeu lancé par Steam. — S
- Windows : `drop_slot`, `absent_reactivation`, `unites_promises` et `progression_unites` ont leur logique déplacée dans
  des `*_regle.rs` communs (tests Windows de la CI verts) ; une partie Windows de cette branche
  confirmerait qu'ils se comportent comme sur main. — PC

## 6. Diagnostic `m_settleCities` (BGE-C01B3F) — PC

`AI::GrandStrategic` diverge chez le Mac (variable `m_settleCities` seule). Côté Mac, ajouter
`diag_settle=on` à `rollover_proxy.cfg` (le journal dit « diagnostic : m_settleCities de l'hôte et
du Mac relevés… »), jouer une partie avec un hôte PC jusqu'à quelques « Variable Out Of Sync ».
Chaque écart donne une ligne « diag settle » au journal et deux fichiers dans
`diag_settle/` (`<horodatage>_<archive>_mac.bin` et `_hote.bin`, format réseau du jeu) : les
comparer dira si seul l'ordre des sites diffère, ou les sites et leurs scores.

## 7. Paires relayées par l'hôte (`relink`) — trois Mac ou plus, puis avec un PC

Porté le 2026-12-20 (macos_relink.rs, règles communes relink_regle.rs). Rien n'en a été essayé en
partie : seuls les tests qui lisent les deux tranches de `Civ6_Exe_Child` le couvrent. Il faut au
moins trois machines (un hôte, deux clients), toutes de la même version de BGE, et un **build de
diagnostic** (`diag`, le défaut des builds locaux) pour les réglages de test.

**Pose (chaque architecture, S).** Au démarrage, le journal du chargeur doit avoir
`relink: re-link of relayed pairs installed (macOS aarch64)` (ou `x86_64`), puis
`relink: a lost direct link goes through the host (with the fixes on, …)`. Une ligne
`relink: unknown exe (…)` dit quelle fonction ne correspond pas : rien n'est posé. `relink=off`
donne `relink: turned off (relink=off)`.

**A. Re-lien d'une paire relayée à l'arrivée (3 machines, `relink_test`).**
1. Machines H (hôte), A et B. Sur B, celui qui rejoint en dernier, mettre
   `relink_test=<identifiant de A>` dans `rollover_proxy.cfg` (identifiant de joueur du salon,
   0 pour le premier emplacement…). Au démarrage de B : `relink: test: the link to player … will fail
   on arrival`.
2. H crée la partie, A rejoint, puis B. B doit journaliser `relink: test: link to player <A> marked
   failed, the host will relay the pair`, puis, environ 20 s plus tard, chez A et B :
   `relink: NetRelay <B>-<A> (direct link failed, relayed through the host)`. La partie se lance
   normalement : A et B se voient par l'hôte.
3. Cocher « No First/Last moves (BGE) » au salon (le re-lien a lieu pendant le départ de tour
   simultané). Au premier départ de tour : dans le chat, en jaune, le message de paire relayée
   détectée ; chez le plus petit identifiant de la paire `relink: direct link attempt <a>-<b>
   (steamID …)`, chez l'autre `relink: player <a> linked directly (connection …), pair …
   removed from the relay`, puis chez l'initiateur `relink: attempt <a>-<b>: direct link` et, en
   vert, le message de réussite. Chez H : `relink: pair <a>-<b> removed (announced as linked)`.
4. À vérifier ensuite : aucun départ publié (ni pause, ni « a quitté la partie »), aucune
   désynchro, les tours suivants passent ; `relink: NetRegister repeated on the re-linked
   connection, dropped` (et `NetAppRegister`, `NetSnapshotProcessed`) au plus une fois chacun ;
   `Civ6Proxy_RelayedPairs` vide (plus de message de paire relayée aux départs suivants).
5. Faire partir H (hôte qui quitte, migration d'hôte) : A et B ne doivent **pas** être déconnectés
   l'un de l'autre (avant le portage, Civ6 déconnectait chaque joueur de la table des relais).

**B. Échec d'une tentative.** Recommencer A avec B derrière un réseau qui bloque la connexion
directe (ou couper A pendant la tentative) : `relink: attempt …: failed, the pair stays relayed`,
message rouge, au plus trois tentatives par paire et par partie, et la partie continue par l'hôte
(`relink: NetRelay … already known, ignored` quand l'hôte renvoie la paire).

**C. Liaison directe perdue en partie (POL actifs, `relink_drop`).**
1. Sur A, `relink_drop=<identifiant de B>`. Au démarrage : `relink: test: the direct link to player
   … will be closed at our next turn`.
2. Au tour de A : `relink: test: closing the direct link to player <B> (connection …)`, puis
   `relink: direct link to player <B> lost (connection …): kept through the host, pair <A>-<B>
   relayed` chez A et `relink: player <A> lost its direct link to us: kept through the host…`
   chez B (le `NetRelay` envoyé par A à travers l'hôte). Le transport signale ensuite l'ancienne
   liaison : `relink: old link to player … closed, already through the host`.
3. Ni A ni B ne quitte la partie, l'hôte n'exclut personne ; au départ de tour simultané suivant, la
   paire est re-liée comme en A (étape 3, message vert).
4. Sans les correctifs POL (un joueur sans BGE au salon) : `relink: link to player … closed, Civ6
   drops it (fixes off)` et le comportement d'origine.

**D. Machines mêlées.** Refaire A et C avec un PC Windows parmi les trois (PC hôte, puis PC dans la
paire) : les messages réseau sont ceux de Windows, seul le relevé des adresses diffère. Refaire le
tout en x86_64 (Rosetta, et si possible un Mac Intel) : le détour en ligne de `ConnectionClosed`
n'a jamais été exécuté sous Rosetta.

Points les plus fragiles : l'insertion dans la table connexion → joueur et l'ajout d'un partenaire
appelés directement (fonctions internes du jeu, conventions d'appel lues sur leurs appelants), le
retrait d'une entrée de table refait à la main (inliné dans l'exe), et l'identifiant de connexion
sur 64 bits (32 sous Windows).
