//! Une variable relue sur place redevient ce que l'hôte a écrit (`relecture_fidele=on`, par défaut ;
//! adresses du GameCore_XP2 1.0.12.72, les mêmes en 1.0.12.58, traduites pour la 1.0.12.74 par `patch`).
//!
//! Le client relit une variable d'AutoArchive dans l'objet qu'il a déjà : lecture complète
//! (vtable `+0x08`) quand l'hôte renvoie l'archive en données de création (`reparation_synchro`,
//! « already exists on client »), et application d'un delta (vtable `+0x10`, qui saute à la même
//! lecture complète). Ces lectures sont écrites pour un objet neuf. Sur un objet en service, six
//! d'entre elles ne rendent pas ce que l'hôte a écrit : le delta qui devait réparer la variable la
//! laisse différente, ou la casse, et l'IA du client agit ensuite autrement que celle de l'hôte.
//! Mesuré en renvoyant chaque archive en données de création, sans divergence, puis en comparant
//! octet par octet l'écriture de l'hôte et celle du client après relecture : quatre types d'archive
//! diffèrent, les 68 autres se relisent exactement. Parmi ces 68, deux ne diffèrent que quand
//! l'hôte et le client n'ont pas le même contenu : celle des cases garde en plus les propriétés que
//! l'hôte n'a pas, et celle des unités de la carte l'ordre de ses couches (voir plus bas). Ce module
//! corrige cinq de ces six lectures ; la sixième, celle des arbres de comportement, a déjà sa
//! réparation dans le jeu, que seule la relecture sur place ne lance pas (`relecture_sur_place`,
//! proxy de démarrage). Neuf autres rendent bien ce que l'hôte
//! a écrit, mais perdent ce que l'archive ne contient pas et que seul un chargement refait : les cases
//! de la carte, celles que chaque joueur a découvertes, le score d'ère des moments historiques, ce que
//! le jeu refait pour un joueur qui revit, et de l'IA ses sites de colonisation, le planificateur de ses villes, son gestionnaire de victoire, les
//! équipes de ses opérations et son analyse de l'arbre des technologies.
//!
//! - **Opérations d'une unité** (`Unit.m_kOperations`, lecture `180041c30`). La lecture ajoute
//!   chaque opération lue à celles de l'unité sans les vider : après une relecture, l'unité suit
//!   ses opérations en double. Les opérations en place sont désormais libérées (`180372fc0`, ce que
//!   fait la comparaison de la variable pour sa copie temporaire) avant la lecture.
//! - **Gestionnaires de boosts** (`AI::Research` et `AI::CultureAi`, `m_boostManager`, lecture
//!   `1803d51b0`). Même ajout, sur une liste de paires d'entiers, vidée désormais avant la lecture.
//!   La mise en place qui suit la lecture (`1803d6080`) reconstruit sa table de boosts depuis zéro
//!   (`1803d7e20`) : la refaire ne double rien.
//! - **Analyseurs de résolutions** (`AI::CultureAi.m_resolutionAnalyzers`, vecteur lu par
//!   `180405940`, chaque analyseur par `180411630`). La lecture d'un analyseur lit ses quatre derniers
//!   champs (`+0x10` à `+0x1c`, son score compris) puis les remet à 0, -1, 0 et 0 (`180411781`) :
//!   l'analyseur relu perd ses valeurs, que l'hôte garde. La remise à zéro est sautée pendant la
//!   relecture d'un vecteur en service.
//! - **Arbres de comportement** (`BehaviorTree.m_definitions`, lecture `180546fe0`), pas corrigés
//!   ici. Chaque paramètre d'un nœud est {table partagée, numéro de la table, indice}. La lecture
//!   d'un nœud met tout le nœud à zéro (`180566f60`) puis relit numéro et indice, mais pas le
//!   pointeur de table, que pose l'édition de liens de l'arbre (`180543f50`, depuis les tables
//!   partagées de son propriétaire). Le constructeur de l'arbre (`18053e4d0`) inscrit sur
//!   `m_definitions` une DeltaDesyncCallback (`180543fd0`) qui refait cette édition de liens : le
//!   chemin de delta la lance après avoir appliqué la variable, la relecture sur place d'origine
//!   non, et l'arbre y restait sans liens (son écriture donne -1 pour chaque indice).
//!
//! - **Cases de la carte** (`Map.m_aPlots`, lecture de la variable `180055300`, des cases
//!   `180051b70`). Une case possédée garde ses données (propriétaire, ville, quartier, merveille)
//!   dans une fiche d'une réserve commune, désignée par son numéro (`+0x4e`). La lecture d'une case
//!   (`180060950`) met ce numéro à zéro et relit la fiche dans une neuve. L'ancienne n'est jamais
//!   rendue, et la neuve n'a ni son masque des domaines admis (`+0x14`), qui laisse entrer les
//!   navires dans une ville côtière ou un canal, ni son numéro de territoire (`+0x18`) ; un
//!   chargement refait le masque à la fin (`18004c4e0`), un delta non. Après une réparation de la
//!   carte, plus aucun navire du client n'entrait dans une ville, et son IA ne jugeait plus aucune
//!   ville bonne pour une galère (`AI::CityBuild`, `AI::Research`), jusqu'au rechargement suivant.
//!   L'ancienne fiche est désormais gardée : elle reçoit les données relues, et la neuve est rendue.
//!   Son masque n'est recalculé (`18004c850`, le calcul du jeu à un changement de propriétaire) que
//!   si la case n'avait pas de fiche ou si son joueur, son quartier ou sa merveille ont changé. Un
//!   canal que seul l'hôte avait ne s'ouvre donc aux navires du client qu'au chargement suivant.
//!   La lecture d'une case ne relit ses propriétés (`+0x20`, créées à la demande, leur nombre en
//!   `+0x50`) que si l'hôte en a écrit, et les vide alors d'abord (vtable `+0x160`). Celles que le
//!   client était seul à avoir (laissées par un camp barbare qui n'existait que chez lui, par
//!   exemple) restaient, et la carte différait à chaque vérification. Les propriétés d'une case sont
//!   désormais vidées avant sa relecture, qui ne garde ainsi que celles de l'hôte.
//! - **Unités de la carte** (`Map.m_kUnits`, lecture de la variable `180055310`, des couches
//!   `180055c40`). Les unités de chaque case sont rangées par couche, sous une clé tirée des données
//!   de l'unité (`+0x120`) ; une couche est créée à la première unité qui y va, et l'écriture suit
//!   l'ordre de création. La lecture retrouve chaque couche par sa clé et la remplit, sans changer cet
//!   ordre ni retirer celles que l'hôte n'a pas. Un client qui avait créé une couche avant l'hôte la
//!   gardait, vide, ou dans un autre ordre une fois que l'hôte l'avait aussi, et la carte différait à
//!   chaque vérification. Les couches du client sont désormais mises de côté avant la relecture, qui
//!   les refait dans l'ordre de l'hôte. Chacune reprend ensuite sa place, avec le contenu lu, et la
//!   neuve est libérée ; une couche que l'hôte n'a pas est libérée si elle est vide (`180056570`,
//!   comme le fait le jeu), gardée à la fin sinon.
//! - **Sites de colonisation** (`AI::GrandStrategic.m_settleCities`, lecture de la variable
//!   `1804b9b50`, de la liste `1804ab9c0`). Chaque région de la liste note ses cases par une fonction
//!   (`+0x48`, `std::function`) que pose la création de la région ou la fin d'un chargement
//!   (`1804b5560`), pas un delta : après une réparation de la liste, l'IA de ce joueur ne notait plus
//!   aucun site chez le client et renonçait à ses colons, que l'hôte envoyait. La fonction des
//!   régions en place est désormais rendue aux régions relues.
//! - **Planificateur des villes** (`AI::GrandStrategic.m_cityPlanner`, lecture de la variable
//!   `1804b9b60`, du planificateur `1804afde0`). L'archive ne tient que son joueur et deux entiers ; la
//!   lecture remet le planificateur à neuf (`1804b4250`) avec les seules listes du dirigeant. Celles
//!   que l'IA du joueur a activées depuis (`1802f7400`, une stratégie qui commence, par exemple ;
//!   numéros dans sa variable `+0x478`) y ont été ajoutées (`1804b0a10`) et y restent quand la
//!   stratégie prend fin, jusqu'au chargement : celui-ci n'ajoute que les listes encore actives (fin
//!   de la lecture de l'IA du joueur, `1803037b0`). Ce que tient le planificateur n'est donc dans
//!   aucune archive, et un delta le perdait. L'expansion rapide, par exemple, ajoute
//!   `ExpansionSettlementPreferences` (ville amie la plus proche +6 par case, autre continent +4) ;
//!   après la fondation d'une deuxième ville, la stratégie prend fin, la liste reste chez l'hôte et le
//!   client relu la perdait : 24 ou 30 points de moins sur chaque site, sur ses colons et sur une
//!   croyance, que le contrôle trouvait différents à chaque tour (`m_settleCities`, `AI::CityBuild`
//!   `m_unitEvaluations`, `AI::Religious`) jusqu'au rechargement. Un planificateur en service (un
//!   joueur, une table des cases non vide) garde désormais ses tables quand un delta le relit : sa
//!   remise à neuf est sautée si le joueur relu est le sien, et seuls ses deux entiers sont relus.
//!   Un planificateur neuf (chargement) est remis à neuf comme avant, puis reçoit les listes que l'IA
//!   de son joueur a activées (`180415c40` pour ses trois listes, `1804b2ae0` pour sa table des
//!   cases) ; au chargement, cette IA est neuve et n'en a encore aucune.
//! - **Gestionnaire de victoire** (`AI::GrandStrategic.m_victoryManager`, lecture de la variable
//!   `1804b9b70`, du gestionnaire `1805351e0`). Même perte : la lecture relit son joueur (`+0x28`)
//!   puis refait sa liste (`+0xa8`, `1805385b0`) avec les seules préférences du dirigeant ; celles des
//!   listes activées depuis (`180535f50`) n'y reviennent qu'au chargement. Après une relecture, l'IA
//!   du client notait autrement les technologies, les gouvernements et les emplacements de
//!   politiques, et le contrôle trouvait ces archives différentes à chaque tour. Comme pour le
//!   planificateur, les listes d'une stratégie qui a pris fin y restent jusqu'au chargement, et la
//!   remise à neuf est la seule perte : la lecture relit tout ce qu'elle vide, sauf cette liste. Un
//!   gestionnaire en service (un joueur, une liste non vide) garde désormais sa liste quand un delta le
//!   relit pour la même IA ; un gestionnaire neuf (chargement) est remis à neuf puis reçoit les listes
//!   activées (`180415c40`), qu'une IA neuve n'a pas encore. La lecture relit aussi les victoires qu'il
//!   poursuit (`+0x30`), sans ce que leur mise en route (`180538fb0`) ou leur arrêt (`1805366c0`)
//!   ajoute ou retire aux préférences de la grande stratégie, qu'aucune archive ne porte : une
//!   victoire mise en route chez le client seul (une unité perdue d'un seul côté) y laissait ces
//!   préférences jusqu'au rechargement, et l'IA notait autrement les technologies, les politiques et
//!   les gouvernements à chaque tour. Pour chaque victoire que la relecture met en route ou arrête,
//!   le jeu fait désormais de même, sans annonce ; les poids et le tour que ces appels touchent dans
//!   le gestionnaire gardent les valeurs lues.
//! - **Moments historiques** (`GameHistoryManager.m_vkMomentList`, lecture de la variable `180214220`,
//!   du vecteur `1802104f0`). Un moment donne son score d'ère (`+0x1c`) au joueur qui l'a fait
//!   (`+0x04`) quand il est noté (`18021302e`, catégorie 0 de `1801e1dd0`), dans les scores des ères
//!   (`GameEras.m_vCurrentScores`), qu'aucune archive du contrôle ne contient. Un delta qui donne au
//!   client des moments que seul l'hôte avait notés (le guerrier qui entre dans un village tribal, la
//!   ville que le client n'avait pas) ne lui donne pas leur score : le joueur gardait chez le client
//!   un score d'ère, donc un score, plus bas. Les stratégies de victoire de l'IA qui comparent les
//!   scores (« Leads Score », « Next Lower Score ») en jugeaient autrement, et ses notes des
//!   technologies, des dogmes, des gouvernements et des sites de colonisation différaient à chaque
//!   contrôle jusqu'au rechargement ; à la fin de l'ère, l'âge d'or ou l'âge sombre aurait pu
//!   différer aussi. Après la lecture, chaque joueur reçoit désormais (`1801e1dd0`, catégorie 0) ce
//!   que ses moments de l'ère en cours (`+0x14`, `GameEras` `+0xb8`) donnent de plus ou de moins
//!   qu'avant. Le score que d'autres sources donnent sans moment (les dédicaces, `ChangePlayerEraScore`
//!   de Lua) n'est pas couvert.
//! - **Équipes des opérations de l'IA** (`AI::Operation.m_teams`, vecteur relu par `1804d6e20`).
//!   L'archive d'une équipe n'a ni son joueur (`+0x00`) ni sa définition (`+0x08`) : le chargement
//!   d'une partie les pose à la fin de la lecture de l'opération, la définition de même rang pour
//!   chaque équipe. Le constructeur de l'opération (`1804d80b0`) inscrit sur `m_teams` une
//!   DeltaDesyncCallback (`1804e1a50`) qui, elle, détruit les équipes relues et en refait des vides,
//!   une par définition admise (`1804de200`, la mise en place d'une opération neuve). Après un delta,
//!   l'opération du client perdait les unités que l'hôte y avait recrutées, puis les reprenait dans
//!   un autre ordre ou se terminait ; ces unités passaient à l'IA tactique, dont un tirage aléatoire
//!   de plus décalait tous ceux qui suivaient, jusqu'au rechargement. Les équipes relues sont
//!   désormais gardées, et liées comme au chargement. Chez un hôte en service, une opération neuve
//!   a reçu ses équipes de `1804de200`, qui saute les définitions non admises : là où il en a sauté
//!   une, l'équipe du client peut être liée à une autre définition que celle de l'hôte, ce
//!   qu'aucune archive ne montre.
//! - **Analyse de l'arbre des technologies** (`AI::Research.m_treeAnalysis`, lecture de la variable
//!   `1804fc990`, du vecteur `1804f2e40`). Chaque entrée, une par technologie, tient son joueur
//!   (`+0x08`) et les unités et bâtiments que sa technologie débloque (`+0x20`, `+0x38`), que pose la
//!   mise en place de l'IA (`1804f9990`) et que l'archive ne contient pas. Le chargement relit les
//!   entrées en place (`1804f2ce0`) ; la lecture de la variable les libère et en refait des vides.
//!   Après un delta, l'IA du client ne voyait plus aucune unité au bout d'aucune technologie : son
//!   nombre de tours avant chaque unité (`m_turnsToResearchUnit`, refait depuis ces listes par
//!   `1804fb250`) retombait à zéro au tour suivant, réparé puis perdu à chaque contrôle jusqu'au
//!   rechargement. Les entrées en place cèdent désormais leur joueur et leurs listes avant la
//!   lecture, et chaque entrée relue reprend celles de sa technologie.
//! - **Cases découvertes** (`Visibility::Instance.m_pbPlayerRevealed`, lecture de la variable
//!   `1803aeb70`, un octet par case). Avec Gathering Storm, la première fois qu'une civilisation
//!   majeure découvre une case d'un fleuve ou d'un lieu (désert, lac, chaîne de montagnes, mer,
//!   océan) encore sans nom, la découverte (`18037ba80`) lui en donne un, tiré au sort parmi ceux de
//!   cette civilisation par le générateur synchronisé. Ni les noms ni ceux qui les ont donnés ne sont
//!   dans une archive. Un delta qui donne au client une case que l'hôte a découverte (une unité que
//!   le client n'avait pas, par exemple) ne refait pas la découverte : le fleuve reste sans nom chez
//!   le client, qui le nomme à la découverte suivante d'une de ses cases, par un tirage que l'hôte
//!   ne fait pas. Tous les tirages qui suivent changent, l'IA décide autrement à chaque tour, et la
//!   réparation, trop grosse deux contrôles de suite, recharge toute la partie. Chaque case que la
//!   relecture fait découvrir à une civilisation majeure fait désormais nommer ce qu'elle aurait
//!   nommé chez l'hôte (`18072d080` pour les fleuves, `1807373f0` pour les lieux), puis le
//!   générateur reprend l'état que le delta lui a donné. Le nom tiré peut différer de celui de
//!   l'hôte (seul le texte affiché change) ; un fleuve que le client a nommé et l'hôte non le reste.
//!   Ce nommage suppose que l'hôte a découvert la case avec une unité : le jeu ne nomme qu'à la
//!   découverte par la vue d'une unité (`18037ba80`, appelée par `1803b4040`). Un fleuve ou un lieu
//!   que l'hôte a découvert autrement (frontières, vue d'une ville) reste sans nom chez lui et en
//!   reçoit un chez le client ; quand une unité en découvre plus tard une case, l'hôte fait un
//!   tirage que le client ne fait pas. La lecture `1803aeb70` sert aussi aux autres variables de
//!   vecteur d'octets (menaces majeures, dominations, terrains interdits ou ignorés...) : seule est
//!   suivie celle que la visibilité du joueur désigné par la clé de son archive tient en `+0x128`.
//!   À l'inverse, un delta qui retire au client des cases que l'hôte n'a pas découvertes (vues par
//!   une unité que l'hôte n'avait pas) laisse l'IA de ses villes les juger. Chaque ville tient une
//!   entrée par case à trois anneaux ou moins (`AI::CityBuild`, `0x78` octets, `+0x4c8`) ; le
//!   jugement d'une case (`1803e2aa0`) ne la juge que si son joueur l'a découverte, puis le retient
//!   (`+0x59`) et ne le vérifie plus. Chez le client, les cases vues seul restaient jugées : leurs
//!   notes (`m_buildingEvaluations`, `m_districtEvaluations`, `m_improvementEvaluations`), à zéro
//!   chez l'hôte, différaient à chaque vérification, et le delta qui les remettait à zéro était
//!   perdu au tour suivant, jusqu'à ce que l'hôte découvre ces cases à son tour. Après une relecture
//!   qui retire des cases à un joueur, l'IA de ses villes oublie, à son jugement suivant, celui
//!   d'une case qu'il n'a plus découverte : l'entrée reprend ce qu'elle avait avant le premier
//!   (ressource et caractéristique à -1, drapeaux `+0x50` à `+0x5b` à zéro), comme chez l'hôte, et
//!   la case n'est plus jugée.
//! - **Joueur qui revit** (`Player.m_bIsAlive`, lue par `180042b00`, la lecture de toutes les variables
//!   booléennes). Le jeu fait vivre ou mourir un joueur par `1802fa9a0` : la variable et la
//!   configuration de la partie (`1802f9470`), puis, s'il revit, son état de tour (`18005db70`) et
//!   l'annonce « joueur ranimé » (aux notifications et à l'IA diplomatique), enfin l'événement du
//!   changement. Un delta qui rend la vie à un joueur que seul le client avait éliminé (un joueur
//!   humain qui n'avait plus que son colon, perdu chez le client seulement) ne pose que la variable.
//!   Chez le client, le gestionnaire de contrôle de ce joueur restait alors en traitement hors tour,
//!   et ses IA (culture, diplomatie, espionnage, gouverneurs, recherche) ne finissaient plus leur
//!   travail hors tour comme chez l'hôte : le contrôle trouvait leurs archives différentes à chaque
//!   tour, jusqu'au rechargement. Quand un delta fait passer cette variable de faux à vrai, elle reprend
//!   désormais sa valeur, et le jeu ranime le joueur par `1802fa9a0`. Seulement pour un joueur qui a
//!   déjà vécu (`m_bWasEverAlive`), et pour une lecture appelée par l'entrée `+0x10` de la vtable (un
//!   delta) : un chargement lit par `+0x08`, dans des joueurs que le jeu vient de remettre à neuf, morts
//!   et ayant déjà vécu, et les ranime lui-même. Un delta qui fait mourir un joueur n'est pas traité.
//!   L'hôte, lui, n'a ranimé personne : le client seul voit l'annonce « joueur ranimé », et son IA
//!   diplomatique en reçoit l'événement.
//!
//! Chaque correction ne s'applique qu'à un objet en service (liste non vide avant la lecture, IA qui
//! a déjà activé des listes, ou DeltaDesyncCallback, que le chargement ne lance pas) : le chargement
//! d'une partie, qui lit dans des objets neufs, reste celui du jeu d'origine, et l'hôte ne relit rien.
//! Ce n'est donc pas un correctif POL : un client qui a ce proxy converge vers l'hôte, que les autres
//! joueurs l'aient ou non.
//!
//! - **Conversions de l'IA religieuse** (`AI::Religious.m_conversionInfo`, refaites à chaque tour
//!   par `1804ec440`), une écriture et non une lecture. Chaque entrée (`0x40` octets) est montée
//!   sur la pile puis copiée. Pour une ville du joueur, l'octet `+0x20` dit si elle suit déjà sa
//!   religion ; pour celle d'un autre joueur, rien ne le pose, et l'archive (`1804eb350`) écrit ce
//!   que la pile contenait : 0x40 chez le client, 0xc0 chez l'hôte, par exemple. Le contrôle le
//!   trouvait différent à chaque tour, dans le jeu d'origine aussi, et le delta qui le réparait
//!   était perdu au tour suivant. Cet octet est désormais mis à zéro avec `+0x24`. Aucune décision
//!   ne le lit : seules la copie de l'entrée et l'archive y touchent. Il agit chez l'hôte comme
//!   chez le client, et l'archive ne redevient égale que si les deux l'ont ; avec un seul des deux,
//!   le contrôle la trouve différente comme avant. Il suit le réglage du module : rien n'est posé
//!   avec `relecture_fidele=off`, et il n'est posé qu'une fois tous les détours du module en place.
//!
//! Réglage : `relecture_fidele=on|off` (on par défaut). Les sites sont vérifiés avant d'en poser un
//! seul.

use crate::exe::rd;
use crate::patch::{self, Site};
use crate::{log, win};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

// ------------------------------------------------------------------ sites (GameCore_XP2 1.0.12.72)

/// Lecture des opérations d'une unité (flux, objet) : version, nombre, puis chaque opération,
/// ajoutée au vecteur `+0xd0` (nombre en `+0xe0`).
const OPS_READ: Site = Site {
    name: "unit operations read",
    address: 0x1_8004_1c30,
    // push rbp ; push rsi ; push rdi ; push r14 ; push r15 ; lea rbp,[rsp-0x37] ; sub rsp,0xd0
    expected: &[
        0x40, 0x55, 0x56, 0x57, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8D, 0x6C, 0x24, 0xC9, 0x48, 0x81, 0xEC, 0xD0, 0x00, 0x00, 0x00,
    ],
    copy: (0, 20),
    resume: 20,
};
/// Lecture d'un gestionnaire de boosts (flux, gestionnaire) : joueur, `+0x38`, puis les paires
/// ajoutées au vecteur `+0x08` (nombre en `+0x18`), puis la mise en place `1803d6080`.
const BOOSTS_READ: Site = Site {
    name: "boost manager read",
    address: 0x1_803d_51b0,
    // push rbp ; push rbx ; push rsi ; push rdi ; push r12 ; push r14 ; push r15 ; mov rbp,rsp
    expected: &[0x40, 0x55, 0x53, 0x56, 0x57, 0x41, 0x54, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8B, 0xEC],
    copy: (0, 14),
    resume: 14,
};
/// Lecture d'un vecteur d'analyseurs de résolutions (flux, vecteur : nombre en `+0x10`, remis à 0
/// d'entrée), chaque analyseur par `180411630`.
const ANALYZERS_READ: Site = Site {
    name: "resolution analyzers read",
    address: 0x1_8040_5940,
    // mov r11,rsp ; mov [r11+0x18],rbx ; mov [r11+0x20],rbp ; push rsi ; sub rsp,0x50
    expected: &[0x4C, 0x8B, 0xDC, 0x49, 0x89, 0x5B, 0x18, 0x49, 0x89, 0x6B, 0x20, 0x56, 0x48, 0x83, 0xEC, 0x50],
    copy: (0, 16),
    resume: 16,
};
/// Fin de la lecture d'un analyseur (`rsi` l'analyseur, `rax` nul) : remise à zéro des champs lus.
const ANALYZER_RESET: Site = Site {
    name: "resolution analyzer reset",
    address: 0x1_8041_1781,
    // mov [rsi+0x10],eax ; mov dword [rsi+0x14],-1 ; mov [rsi+0x18],rax
    expected: &[0x89, 0x46, 0x10, 0xC7, 0x46, 0x14, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0x89, 0x46, 0x18],
    copy: (0, 14),
    resume: 14,
};
/// Lecture de `Map.m_aPlots` (variable, flux) : un saut vers celle du vecteur (flux, variable
/// `+0x10`), que le chargement d'une carte appelle sans passer par ici.
const PLOTS_READ: Site = Site {
    name: "map plots read",
    address: 0x1_8005_5300,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 180051b70
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0x61, 0xC8, 0xFF, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Lecture de `AI::GrandStrategic.m_settleCities` (variable, flux) : le même saut.
const SETTLE_READ: Site = Site {
    name: "settle regions read",
    address: 0x1_804b_9b50,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 1804ab9c0
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0x61, 0x1E, 0xFF, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Lecture de `AI::Research.m_treeAnalysis` (variable, flux) : le même saut, vers la lecture du
/// vecteur (`1804f2e40`), qui libère chaque entrée et en refait une vide avant de la lire.
const TREE_READ: Site = Site {
    name: "research tree analysis read",
    address: 0x1_804f_c990,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 1804f2e40
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0xA1, 0x64, 0xFF, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Fin de la DeltaDesyncCallback de `AI::Operation.m_teams` (`1804e1a50`), `rax` l'opération qu'elle
/// a cherchée : son épilogue, son saut vers la remise à neuf des équipes, un octet de bourrage.
const TEAMS_CALLBACK: Site = Site {
    name: "operation teams delta callback",
    address: 0x1_804e_1a85,
    // mov rcx,rax ; add rsp,0x20 ; pop rbx ; jmp 1804de200 ; int3
    expected: &[0x48, 0x8B, 0xC8, 0x48, 0x83, 0xC4, 0x20, 0x5B, 0xE9, 0x6E, 0xC7, 0xFF, 0xFF, 0xCC],
    copy: (0, 0),
    resume: 13,
};
/// Lecture de `Visibility::Instance.m_pbPlayerRevealed` (variable, flux) : le même saut, vers la
/// lecture d'un vecteur d'octets {début, capacité, nombre}, un par case (`18011fc60`).
const REVEALED_READ: Site = Site {
    name: "revealed plots read",
    address: 0x1_803a_eb70,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 18011fc60
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0xE1, 0x10, 0xD7, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Lecture de `Map.m_kUnits` (variable, flux) : le même saut, vers la lecture des couches.
const UNITS_READ: Site = Site {
    name: "map units read",
    address: 0x1_8005_5310,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 180055c40
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0x21, 0x09, 0x00, 0x00],
    copy: (0, 10),
    resume: 10,
};
/// Jugement d'une case par l'IA d'une ville (entrée, rang de la tâche), lancé pour chaque entrée
/// par la tâche `1803e2a40`.
const CITY_PLOT_EVAL: Site = Site {
    name: "city AI plot evaluation",
    address: 0x1_803e_2aa0,
    // mov [rsp+8],rcx ; push rbp ; push rdi ; push r12 ; lea rbp,[rsp-0x90]
    expected: &[0x48, 0x89, 0x4C, 0x24, 0x08, 0x55, 0x57, 0x41, 0x54, 0x48, 0x8D, 0xAC, 0x24, 0x70, 0xFF, 0xFF, 0xFF],
    copy: (0, 17),
    resume: 17,
};
/// Lecture de `AI::GrandStrategic.m_cityPlanner` (variable, flux) : le même saut, vers la lecture du
/// planificateur (`1804afde0`), qui relit son joueur, le remet à neuf (`PLANNER_RESET`) puis relit ses
/// deux entiers.
const PLANNER_READ: Site = Site {
    name: "city planner read",
    address: 0x1_804b_9b60,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 1804afde0
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0x71, 0x62, 0xFF, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Lecture de `AI::GrandStrategic.m_victoryManager` (variable, flux) : le même saut, vers la lecture
/// du gestionnaire (`1805351e0`), qui relit son joueur, le remet à neuf (`VICTORY_RESET`) puis relit
/// tout ce que la remise à neuf vide, sauf sa liste.
const VICTORY_READ: Site = Site {
    name: "victory manager read",
    address: 0x1_804b_9b70,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 1805351e0
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0x61, 0xB6, 0x07, 0x00],
    copy: (0, 10),
    resume: 10,
};
/// Lecture de `GameHistoryManager.m_vkMomentList` (variable, flux) : le même saut, vers la lecture
/// du vecteur des moments (`1802104f0`), qui le vide puis le relit.
const MOMENTS_READ: Site = Site {
    name: "historic moments read",
    address: 0x1_8021_4220,
    // mov rax,rdx ; lea rdx,[rcx+0x10] ; mov rcx,rax ; jmp 1802104f0
    expected: &[0x48, 0x8B, 0xC2, 0x48, 0x8D, 0x51, 0x10, 0x48, 0x8B, 0xC8, 0xE9, 0xC1, 0xC2, 0xFF, 0xFF],
    copy: (0, 10),
    resume: 10,
};
/// Lecture d'une variable booléenne d'AutoArchive (variable, flux), un octet en `+0x10` : celle de tous
/// les booléens.
const BOOL_READ: Site = Site {
    name: "boolean variable read",
    address: 0x1_8004_2b00,
    // push rbx ; sub rsp,0x50 ; xor eax,eax ; mov qword [rsp+0x20],-1 ; mov rbx,rdx
    expected: &[
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x50, 0x33, 0xC0, 0x48, 0xC7, 0x44, 0x24, 0x20, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0x8B, 0xDA,
    ],
    copy: (0, 17),
    resume: 17,
};
/// Remise à neuf du planificateur des villes (planificateur, joueur) : vide ses tables et les refait
/// avec les seules listes du dirigeant. Appelée par la lecture du planificateur et par sa mise en place.
const PLANNER_RESET: Site = Site {
    name: "city planner reset",
    address: 0x1_804b_4250,
    // push rbx ; push rbp ; push rsi ; push rdi ; sub rsp,0x38 ; mov rsi,rcx ; mov rbx,rdx
    expected: &[0x40, 0x53, 0x55, 0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x8B, 0xF1, 0x48, 0x8B, 0xDA],
    copy: (0, 15),
    resume: 15,
};
/// Remise à neuf du gestionnaire de victoire (gestionnaire, joueur) : refait sa liste (`+0xa8`) avec
/// les seules préférences du dirigeant et vide ses vecteurs. Appelée par sa lecture et sa mise en place.
const VICTORY_RESET: Site = Site {
    name: "victory manager reset",
    address: 0x1_8053_85b0,
    // push rbx ; push rdi ; push r12 ; sub rsp,0x30 ; mov [rsp+0x58],rsi ; mov rsi,rdx
    expected: &[0x40, 0x53, 0x57, 0x41, 0x54, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0x74, 0x24, 0x58, 0x48, 0x8B, 0xF2],
    copy: (0, 17),
    resume: 17,
};
const SITES: [Site; 17] = [
    OPS_READ,
    BOOSTS_READ,
    ANALYZERS_READ,
    PLOTS_READ,
    SETTLE_READ,
    TREE_READ,
    REVEALED_READ,
    UNITS_READ,
    CITY_PLOT_EVAL,
    PLANNER_READ,
    VICTORY_READ,
    MOMENTS_READ,
    BOOL_READ,
    PLANNER_RESET,
    VICTORY_RESET,
    ANALYZER_RESET,
    TEAMS_CALLBACK,
];
/// Sites détournés par une fonction d'ici : les premiers ; les suivants ont un relais.
const HOOKED: usize = 15;

/// Libère les opérations [début, début + n) (objet, début, n) : la référence partagée de chacune.
/// Appelée, pas détournée : ses octets sont seulement vérifiés avec les sites.
const OPS_RELEASE: Site = Site {
    name: "unit operations release",
    address: 0x1_8037_2fc0,
    // sub rsp,0x28 ; test r8d,r8d ; je +0x63 ; mov [rsp+0x30],rbx
    expected: &[0x48, 0x83, 0xEC, 0x28, 0x45, 0x85, 0xC0, 0x74, 0x63, 0x48, 0x89, 0x5C, 0x24, 0x30],
    copy: (0, 0),
    resume: 0,
};
/// Masque des domaines admis d'une case (inutilisé, case), recalculé depuis son terrain et sa ville.
const PLOT_DOMAINS: Site = Site {
    name: "plot domain mask",
    address: 0x1_8004_c850,
    // mov [rsp+8],rbx ; push rdi ; sub rsp,0x20 ; mov rax,[rdx] ; mov rcx,rdx ; mov rbx,rdx ; call [rax+0x38]
    expected: &[
        0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x02, 0x48, 0x8B, 0xCA, 0x48, 0x8B, 0xDA, 0xFF, 0x50, 0x38,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Remise à neuf des équipes d'une opération (opération) : les détruit, puis en refait une vide par
/// définition admise.
const TEAMS_RESET: Site = Site {
    name: "operation teams reset",
    address: 0x1_804d_e200,
    // mov [rsp+0x10],rbx ; mov [rsp+0x18],rbp ; mov [rsp+0x20],rsi
    expected: &[0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x6C, 0x24, 0x18, 0x48, 0x89, 0x74, 0x24, 0x20],
    copy: (0, 0),
    resume: 0,
};
/// Mise en place d'une entrée de conversion de l'IA religieuse pour la ville d'un autre joueur
/// (`1804ec440`, l'entrée en cours en `rsp+0x40`) : `+0x18` et `+0x24` à zéro, mais pas `+0x20`.
const CONVERSION_ENTRY: Site = Site {
    name: "religious conversion entry",
    address: 0x1_804e_cd05,
    // mov [rsp+0x58],r14 ; mov [rsp+0x64],r14d ; mov [rsp+0x78],r14d
    expected: &[0x4C, 0x89, 0x74, 0x24, 0x58, 0x44, 0x89, 0x74, 0x24, 0x64, 0x44, 0x89, 0x74, 0x24, 0x78],
    copy: (0, 0),
    resume: 0,
};
/// À la place du second `mov`, `mov [rsp+0x60],r14` (`r14` est nul) : `+0x20` à `+0x27` à zéro.
const CONVERSION_FIX_AT: usize = 5;
const CONVERSION_FIX: [u8; 5] = [0x4C, 0x89, 0x74, 0x24, 0x60];
// Ce que la découverte d'une case fait nommer (`18037ba80`), appelé comme il l'appelle.
/// Joueur d'un numéro (numéro).
const PLAYER_GET: Site = Site {
    name: "player by id",
    address: 0x1_8004_4f00,
    // mov edx,ecx ; mov rcx,[partie] ; jmp
    expected: &[0x8B, 0xD1, 0x48, 0x8B, 0x0D, 0x5F, 0x5B, 0xB4, 0x00, 0xE9, 0x72, 0x81, 0x5F, 0x00],
    copy: (0, 0),
    resume: 0,
};
/// Carte de la partie (), nulle sans partie.
const MAP_GET: Site = Site {
    name: "map",
    address: 0x1_8004_4d40,
    // mov rax,[partie] ; test rax,rax ; je ; mov rax,[rax+0x248] ; ret
    expected: &[
        0x48, 0x8B, 0x05, 0x21, 0x5D, 0xB4, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x08, 0x48, 0x8B, 0x80, 0x48, 0x02, 0x00, 0x00, 0xC3, 0xC3,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Le joueur est-il une civilisation majeure (joueur) : seules les siennes nomment.
const MAJOR_CIV: Site = Site {
    name: "major civilization",
    address: 0x1_802f_9860,
    // sub rsp,0x28 ; mov edx,[rcx+0xd8] ; mov rcx,[joueurs] ; call
    expected: &[
        0x48, 0x83, 0xEC, 0x28, 0x8B, 0x91, 0xD8, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x0D, 0x07, 0x12, 0x89, 0x00, 0xE8, 0xEA, 0xB4, 0xE6, 0xFF,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Type de civilisation du joueur (joueur).
const CIV_TYPE: Site = Site {
    name: "civilization type",
    address: 0x1_802f_7e50,
    // sub rsp,0x28 ; mov edx,[rcx+0xd8] ; mov rcx,[joueurs] ; call
    expected: &[
        0x48, 0x83, 0xEC, 0x28, 0x8B, 0x91, 0xD8, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x0D, 0x17, 0x2C, 0x89, 0x00, 0xE8, 0xFA, 0xCE, 0xE6, 0xFF,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Gestionnaire des fleuves (), nul sans Gathering Storm.
const RIVERS_GET: Site = Site {
    name: "river manager",
    address: 0x1_8072_d170,
    // push rbx ; sub rsp,0x20 ; mov ebx,[indice] ; call ; mov r8,[rax+8]
    expected: &[
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x1D, 0xA4, 0xF9, 0x43, 0x00, 0xE8, 0x3F, 0x55, 0x92, 0xFF, 0x4C, 0x8B, 0x40, 0x08, 0x48,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Nomme chaque fleuve sans nom d'une case (gestionnaire, case, type de civilisation) : un tirage
/// du générateur synchronisé par nom donné (« Random River »).
const RIVERS_NAME: Site = Site {
    name: "river naming",
    address: 0x1_8072_d080,
    // mov [rsp+0x10],rbp ; mov [rsp+0x18],rsi ; mov [rsp+0x20],rdi ; push r14 ; sub rsp,0x20 ; mov
    expected: &[
        0x48, 0x89, 0x6C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x48, 0x89, 0x7C, 0x24, 0x20, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x8B,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Gestionnaire des lieux nommés : déserts, lacs, chaînes de montagnes, mers et océans (), nul sans eux.
const PLACES_GET: Site = Site {
    name: "named places",
    address: 0x1_8003_3400,
    // push rbx ; sub rsp,0x20 ; mov ebx,[indice] ; call
    expected: &[0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x1D, 0x44, 0xD7, 0xB2, 0x00, 0xE8, 0xAF, 0xF2, 0x01],
    copy: (0, 0),
    resume: 0,
};
/// Lieu nommé d'une case (gestionnaire, &{x, y} en i32), nul s'il n'y en a pas.
const PLACE_AT: Site = Site {
    name: "named place of a plot",
    address: 0x1_8003_3460,
    // mov rax,[rcx+8] ; mov r8,rcx ; mov ecx,[rax+0x28] ; imul ecx,[rdx+4] ; mov
    expected: &[0x48, 0x8B, 0x41, 0x08, 0x4C, 0x8B, 0xC1, 0x8B, 0x48, 0x28, 0x0F, 0xAF, 0x4A, 0x04, 0x49, 0x8B],
    copy: (0, 0),
    resume: 0,
};
/// Gestionnaire des noms de lieux (), nul sans eux.
const NAMES_GET: Site = Site {
    name: "place names",
    address: 0x1_8073_8410,
    // push rbx ; sub rsp,0x20 ; mov ebx,[indice] ; call ; mov r8,[rax+8]
    expected: &[
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x1D, 0x74, 0x47, 0x43, 0x00, 0xE8, 0x9F, 0xA2, 0x91, 0xFF, 0x4C, 0x8B, 0x40, 0x08, 0x48,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Nomme un lieu (gestionnaire, lieu, case, type de civilisation) : un tirage (« Random Desert »…).
const PLACE_NAME: Site = Site {
    name: "place naming",
    address: 0x1_8073_73f0,
    // mov [rsp+0x10],rbx ; mov [rsp+0x18],rsi ; push rbp ; push rdi ; push r14 ; lea
    expected: &[0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x55, 0x57, 0x41, 0x56, 0x48, 0x8D],
    copy: (0, 0),
    resume: 0,
};
/// Vide une couche d'unités et libère ses cases (couche) ; la couche se libère ensuite comme un bloc
/// aligné (`_aligned_free`).
const LAYER_DROP: Site = Site {
    name: "map units layer destructor",
    address: 0x1_8005_6570,
    // push r14 ; sub rsp,0x20 ; cmp qword [rcx+0x10],0 ; mov r14,rcx
    expected: &[0x41, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x83, 0x79, 0x10, 0x00, 0x4C, 0x8B, 0xF1],
    copy: (0, 0),
    resume: 0,
};
/// Agrandit le vecteur des couches (vecteur, nombre voulu, exact) : au moins le double, sinon.
const LAYERS_GROW: Site = Site {
    name: "map units layers grow",
    address: 0x1_8005_7310,
    // mov [rsp+8],rbx ; push rdi ; sub rsp,0x50 ; movups xmm0,[rcx] ; xor ebx,ebx
    expected: &[0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83, 0xEC, 0x50, 0x0F, 0x10, 0x01, 0x33, 0xDB],
    copy: (0, 0),
    resume: 0,
};
/// Visibilité d'un joueur (visibilités de la partie, numéro), celle que lit le jugement d'une case.
const VISIBILITY_GET: Site = Site {
    name: "player visibility",
    address: 0x1_8035_b620,
    // mov r8,rcx ; cmp edx,0x3e8 ; jne +5 ; mov rax,[rcx+0x50] ; ret
    expected: &[0x4C, 0x8B, 0xC1, 0x81, 0xFA, 0xE8, 0x03, 0x00, 0x00, 0x75, 0x05, 0x48, 0x8B, 0x41, 0x50, 0xC3],
    copy: (0, 0),
    resume: 0,
};
/// Ajoute à une liste du planificateur les éléments d'une liste de l'IA (table de la base, liste du
/// planificateur, numéro de la liste, `+0x2d0` de l'IA du joueur), comme l'activation de la liste.
const LIST_ADD: Site = Site {
    name: "AI list add",
    address: 0x1_8041_5c40,
    // mov [rsp+0x10],rbx ; mov [rsp+0x18],rsi ; mov [rsp+0x20],rdi ; push r14 ; sub rsp,0x30 ;
    // cmp qword [rcx+0x10],0 ; mov esi,r9d ; mov edi,r8d
    expected: &[
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x48, 0x89, 0x7C, 0x24, 0x20, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x30,
        0x48, 0x83, 0x79, 0x10, 0x00, 0x41, 0x8B, 0xF1, 0x41, 0x8B, 0xF8,
    ],
    copy: (0, 0),
    resume: 0,
};
/// La même chose pour la table des cases du planificateur (`+0x10`, une entrée de `0x78` octets par
/// type d'évaluation).
const PLANNER_PLOTS_ADD: Site = Site {
    name: "city planner plot evaluations add",
    address: 0x1_804b_2ae0,
    // mov [rsp+0x10],rbx ; mov [rsp+0x18],rbp ; mov [rsp+0x20],rsi ; push rdi ; sub rsp,0x30 ;
    // cmp qword [rcx+0x10],0 ; mov esi,r9d ; mov edi,r8d
    expected: &[
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x6C, 0x24, 0x18, 0x48, 0x89, 0x74, 0x24, 0x20, 0x57, 0x48, 0x83, 0xEC, 0x30, 0x48,
        0x83, 0x79, 0x10, 0x00, 0x41, 0x8B, 0xF1, 0x41, 0x8B, 0xF8,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Les ères sont-elles dans la partie () : ce que vérifie `ChangePlayerEraScore` de Lua avant d'y toucher.
const ERAS_ON: Site = Site {
    name: "eras in game",
    address: 0x1_8063_da30,
    // xor eax,eax ; cmp [rip+..],rax ; setne al ; ret ; int3
    expected: &[0x33, 0xC0, 0x48, 0x39, 0x05, 0x2F, 0xD0, 0x54, 0x00, 0x0F, 0x95, 0xC0, 0xC3, 0xCC],
    copy: (0, 0),
    resume: 0,
};
/// Les ères de la partie (`GameEras`) ().
const ERAS_GET: Site = Site {
    name: "game eras",
    address: 0x1_801e_5460,
    // push rbx ; sub rsp,0x20 ; mov ebx,[rip+..] ; call
    expected: &[0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x1D, 0x74, 0xE7, 0x97, 0x00, 0xE8, 0xDF, 0xC0, 0x76, 0x00],
    copy: (0, 0),
    resume: 0,
};
/// Change le score d'ère d'un joueur (ères, joueur, montant, catégorie : 0 pour un moment).
const ERA_SCORE_CHANGE: Site = Site {
    name: "player era score change",
    address: 0x1_801e_1dd0,
    // cmp edx,-1 ; je ; mov [rsp+0x18],r8d ; push rbp ; push rdi ; push r13 ; push r14 ; push r15
    expected: &[
        0x83, 0xFA, 0xFF, 0x0F, 0x84, 0x31, 0x04, 0x00, 0x00, 0x44, 0x89, 0x44, 0x24, 0x18, 0x55, 0x57, 0x41, 0x55, 0x41, 0x56, 0x41,
        0x57,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Fait vivre ou mourir un joueur comme le jeu (joueur, vivant) : la variable et la configuration, puis,
/// s'il revit, son état de tour et l'annonce, enfin l'événement du changement.
const SET_ALIVE: Site = Site {
    name: "player alive change",
    address: 0x1_802f_a9a0,
    // mov [rsp+0x10],rbx ; mov [rsp+0x18],rsi ; push rdi ; sub rsp,0x60 ; movzx edi,byte [rcx+0x258]
    expected: &[
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x57, 0x48, 0x83, 0xEC, 0x60, 0x0F, 0xB6, 0xB9, 0x58, 0x02, 0x00,
        0x00,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Mise en route d'une victoire (gestionnaire, victoire, annonce) : ajoute aux préférences de la
/// grande stratégie celles des listes de la victoire, et ses poids à ceux du gestionnaire.
const VICTORY_ON: Site = Site {
    name: "victory pursuit start",
    address: 0x1_8053_8fb0,
    // mov rax,rsp ; mov [rax+0x18],r8b ; push r12 ; push r15 ; sub rsp,0x88 ; mov [rax+8],rbx ;
    // mov r12,rdx ; mov rbx,[rdx+0x70] ; mov r15,rcx
    expected: &[
        0x48, 0x8B, 0xC4, 0x44, 0x88, 0x40, 0x18, 0x41, 0x54, 0x41, 0x57, 0x48, 0x81, 0xEC, 0x88, 0x00, 0x00, 0x00, 0x48, 0x89, 0x58,
        0x08, 0x4C, 0x8B, 0xE2, 0x48, 0x8B, 0x5A, 0x70, 0x4C, 0x8B, 0xF9,
    ],
    copy: (0, 0),
    resume: 0,
};
/// Son arrêt (mêmes paramètres) : retire ce que la mise en route a ajouté et note le tour (`+0x90`).
const VICTORY_OFF: Site = Site {
    name: "victory pursuit stop",
    address: 0x1_8053_66c0,
    // mov r11,rsp ; mov [r11+0x18],r8b ; push r12 ; push r15 ; sub rsp,0x88
    expected: &[0x4C, 0x8B, 0xDC, 0x45, 0x88, 0x43, 0x18, 0x41, 0x54, 0x41, 0x57, 0x48, 0x81, 0xEC, 0x88, 0x00, 0x00, 0x00],
    copy: (0, 0),
    resume: 0,
};
const CALLED: [Site; 25] = [
    OPS_RELEASE, PLOT_DOMAINS, TEAMS_RESET, CONVERSION_ENTRY, PLAYER_GET, MAP_GET, MAJOR_CIV, CIV_TYPE, RIVERS_GET, RIVERS_NAME,
    PLACES_GET, PLACE_AT, NAMES_GET, PLACE_NAME, LAYER_DROP, LAYERS_GROW, VISIBILITY_GET, LIST_ADD, PLANNER_PLOTS_ADD, ERAS_ON,
    ERAS_GET, ERA_SCORE_CHANGE, SET_ALIVE, VICTORY_ON, VICTORY_OFF,
];
/// La partie (pointeur), son générateur synchronisé (`m_kSyncRandom`, `+0xf0`) : graine (u32) puis
/// nombre de tirages (u32) en `+0x08`.
const GAME: u64 = 0x1_80b8_aa68;
const GAME_SYNC_RANDOM: usize = 0xf8;
/// Variable d'AutoArchive : son archive ; archive : sa clé (joueur sur les 16 bits du bas).
const VAR_ARCHIVE: usize = 0x08;
const ARCHIVE_KEY: usize = 0x58;
/// Vecteur d'octets {début, capacité, nombre} : nombre.
const BYTES_COUNT: usize = 0x10;
/// Carte : vtable, case d'un indice. Case : x, y (i16), fleuve (i8, positif s'il y en a un).
const MAP_VT_PLOT: usize = 0x90;
const PLOT_X: usize = 0x28;
const PLOT_Y: usize = 0x2a;
const PLOT_RIVER: usize = 0x37;
/// Lieu nommé : son nom (`Localization::String`).
const PLACE_NAME_TEXT: usize = 0x68;
const OPS_DATA: usize = 0xd0;
const OPS_COUNT: usize = 0xe0;
const BOOSTS_COUNT: usize = 0x18;
const ANALYZERS_COUNT: usize = 0x10;
/// Valeur d'une variable d'AutoArchive, et longueur de sa lecture (le saut qui la finit compris).
const VAR_VALUE: usize = 0x10;
const VAR_READ_LEN: usize = 15;
// Case : taille, numéro de sa fiche (u16, 0 sans fiche), vtable (fiche, rendre la fiche).
const PLOT_SIZE: usize = 0x50;
const PLOT_RECORD: usize = 0x4e;
const PLOT_VT_RECORD: usize = 0x30;
const PLOT_VT_RELEASE: usize = 0x80;
// Case : ses propriétés (0 tant qu'elle n'en a jamais eu) ; propriétés : leur nombre, les vider.
const PLOT_PROPERTIES: usize = 0x20;
const PROPERTIES_COUNT: usize = 0x50;
const PROPERTIES_VT_CLEAR: usize = 0x160;
// Unités de la carte : vecteur {début, capacité u32, nombre u32} de paires {clé u32, couche}. Couche
// (0x20 octets) : largeur, hauteur (u32), ses cases (pointeurs, 0 sans unité) ; case : nombre d'unités.
const LAYERS: usize = 0x70;
const LAYERS_CAPACITY: usize = 0x78;
const LAYERS_COUNT: usize = 0x80;
const LAYER_PAIR: usize = 0x10;
const LAYER_SIZE: usize = 0x20;
const LAYER_CELLS: usize = 0x10;
const CELL_UNITS: usize = 0x60;
// Fiche : champs archivés (ville et propriétaire d'amélioration, quartier ; joueur ; merveille).
const RECORD_IDS: usize = 0x08;
const RECORD_DISTRICT: usize = 0x10;
const RECORD_PLAYER: usize = 0x1c;
const RECORD_WONDER: usize = 0x1e;
// Région de colonisation : taille, `std::function` (place, fonction) ; vtable de la fonction.
const REGION_SIZE: usize = 0x168;
const REGION_COUNT: usize = 0x10;
const REGION_PLACE: usize = 0x48;
const REGION_SCORER: usize = 0x80;
const SCORER_VT_COPY: usize = 0x00;
const SCORER_VT_DELETE: usize = 0x20;
// Opération de l'IA : joueur ; définitions {début, nombre} ; équipes {début, nombre} ; tailles.
const OP_PLAYER: usize = 0x90;
const OP_DEFS: usize = 0xf0;
const OP_DEF_COUNT: usize = 0x100;
const OP_DEF_SIZE: usize = 0x30;
const OP_TEAMS: usize = 0x150;
const OP_TEAM_COUNT: usize = 0x160;
const OP_TEAM_SIZE: usize = 0x118;
// Entrée de l'analyse de l'arbre, une par technologie : taille, nombre d'entrées du vecteur ;
// technologie, joueur, unités et bâtiments débloqués (vecteurs {début, capacité, nombre}).
const TREE_ENTRY_SIZE: usize = 0x50;
const TREE_COUNT: usize = 0x10;
const TREE_TECH: usize = 0x00;
const TREE_PLAYER: usize = 0x08;
const TREE_LISTS: [usize; 2] = [0x20, 0x38];
const LIST_SIZE: usize = 0x18;
// Partie : ses visibilités (`+0x248`, puis `+0x280`). Visibilité d'un joueur : largeur de la carte
// (i32), cases découvertes (`m_pbPlayerRevealed`, vecteur d'octets, un par case).
const GAME_VISIBILITY: usize = 0x248;
const VISIBILITY_PLAYERS: usize = 0x280;
const VISIBILITY_WIDTH: usize = 0xc8;
const VISIBILITY_REVEALED: usize = 0x138;
// Entrée d'une case de l'IA d'une ville : ressource, caractéristique (i32, -1 avant le premier
// jugement), drapeaux du jugement (`+0x50` à `+0x5b`, dont « déjà découverte » en `+0x59`), sa case
// (x, y, i32) et son joueur (i16).
const ENTRY_RESOURCE: usize = 0x00;
const ENTRY_FEATURE: usize = 0x04;
const ENTRY_FLAGS: usize = 0x50;
const ENTRY_FLAGS_LEN: usize = 12;
const ENTRY_SEEN: usize = 0x59;
const ENTRY_X: usize = 0x64;
const ENTRY_Y: usize = 0x68;
const ENTRY_PLAYER: usize = 0x70;
// Planificateur des villes : l'IA de son joueur (`+0x00`), chacune de ses trois listes avec sa table
// dans la base de la partie (`+0x250` de la partie), puis sa table des cases avec la sienne. IA d'un
// joueur : son numéro, ce que passe chaque ajout (`+0x2d0`), ses listes activées (variable `+0x478`,
// vecteur d'entiers {début, capacité, nombre}, -1 pour une place libre).
const GAME_DATABASE: usize = 0x250;
const PLANNER_AI: usize = 0x00;
const PLANNER_LISTS: [(usize, usize); 3] = [(0x28, 0x1168), (0x40, 0x1310), (0x58, 0x27b0)];
const PLANNER_PLOTS: (usize, usize) = (0x10, 0x1ba8);
// Nombre d'entrées de la table des cases ({début, capacité, nombre} en `+0x10`).
const PLANNER_PLOTS_COUNT: usize = 0x20;
// Gestionnaire de victoire : l'IA de son joueur, sa liste avec sa table dans la base de la partie.
const VICTORY_AI: usize = 0x28;
const VICTORY_LIST: (usize, usize) = (0xa8, 0x3348);
// Nombre d'entrées de la liste ({début, capacité, nombre} en `+0xa8`).
const VICTORY_LIST_COUNT: usize = 0xb8;
// Gestionnaire de victoire : victoires poursuivies (un octet par victoire, `+0x30`), tour de la dernière
// décision (`+0x90`, i32 par numéro de victoire), poids (`+0xc0`, `+0xd8`, i32). Victoire : son
// numéro (`+0x14`), ses entrées (vecteur {début, fin} de pointeurs, `+0x70`), chacune avec ses deux
// cibles (`+0x50` pour les poids `+0xc0`, `+0x58` pour `+0xd8`, numéro en `+0x14`). Les victoires :
// vecteur {début, fin} en `+0x2760` des données de jeu (`+0x68` de la configuration).
const VICTORY_PURSUED: usize = 0x30;
const VICTORY_TURN: usize = 0x90;
const VICTORY_WEIGHTS: [(usize, usize); 2] = [(0x50, 0xc0), (0x58, 0xd8)];
const VICTORY_ID: usize = 0x14;
const VICTORY_ENTRIES: usize = 0x70;
const CONFIG: u64 = 0x1_80b8_aa60;
const CONFIG_DATA: usize = 0x68;
const DATA_VICTORIES: usize = 0x2760;
const MAX_VICTORIES: usize = 64;
const AI_PLAYER_ID: usize = 0xd8;
const AI_LIST_ARG: usize = 0x2d0;
const AI_ACTIVE_LISTS: usize = 0x478;
const ACTIVE_LISTS_COUNT: usize = 0x10;
// Page des relais : celui de la remise à zéro des analyseurs, son octet de décision, celui des équipes,
// celui de la lecture des booléens.
const RELAY_KEEP: usize = 0x30;
const RELAY_TEAMS: usize = 0x40;
const RELAY_BOOL: usize = 0x60;
// Moment historique (0x60 octets) : joueur qui l'a fait, ère de la partie, score d'ère donné. Ères de
// la partie : l'ère en cours (`m_eCurrentGameEra`).
const MOMENT_SIZE: usize = 0x60;
const MOMENT_PLAYER: usize = 0x04;
const MOMENT_ERA: usize = 0x14;
const MOMENT_SCORE: usize = 0x1c;
const ERAS_CURRENT: usize = 0xb8;
const PLAYERS: usize = 64;
// Joueur : son numéro, l'archive de ses variables, `m_bIsAlive` et `m_bWasEverAlive` (variables
// booléennes).
const PLAYER_ID: usize = 0xd8;
const PLAYER_ARCHIVE: usize = 0x38;
const PLAYER_ALIVE: usize = 0x248;
const PLAYER_EVER_ALIVE: usize = 0x260;

// ------------------------------------------------------------------ état

static ON: AtomicBool = AtomicBool::new(true);
static BASE: AtomicUsize = AtomicUsize::new(0);
static TRAMPS: [AtomicUsize; HOOKED] = [const { AtomicUsize::new(0) }; HOOKED];
/// Octet de décision du relais de la remise à zéro : non nul pendant la relecture d'un vecteur
/// d'analyseurs en service.
static KEEP: AtomicUsize = AtomicUsize::new(0);
/// Objet en service (planificateur des villes, gestionnaire de victoire) qu'un delta relit, et l'IA de
/// son joueur d'avant la lecture : sa remise à neuf est sautée. `RESET_SKIPPED` dit qu'elle l'a été.
static KEPT: AtomicUsize = AtomicUsize::new(0);
static KEPT_AI: AtomicUsize = AtomicUsize::new(0);
static RESET_SKIPPED: AtomicBool = AtomicBool::new(false);
/// `_aligned_free` de l'UCRT, celle qu'importe GameCore : libère une liste de l'arbre restée sans entrée.
static FREE: AtomicUsize = AtomicUsize::new(0);
/// `Localization::String::IsEmpty`, qu'importe GameCore : un lieu sans nom en reçoit un.
static IS_EMPTY: AtomicUsize = AtomicUsize::new(0);
/// Joueurs (un bit par numéro, 0 à 63) à qui une relecture a retiré des cases découvertes : l'IA
/// de leurs villes oublie le jugement des cases qu'ils n'ont plus découvertes.
static HIDDEN: AtomicU64 = AtomicU64::new(0);
/// Lignes de journal écrites (plafond `MAX_LINES`).
static LINES: AtomicU32 = AtomicU32::new(0);
const MAX_LINES: u32 = 200;

pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Nouvelle partie : les joueurs à qui une relecture avait retiré des cases sont ceux d'une autre.
pub fn reset() {
    HIDDEN.store(0, Ordering::Relaxed);
}

fn say(msg: String) {
    let n = LINES.fetch_add(1, Ordering::Relaxed);
    if n < MAX_LINES {
        log(&msg);
    } else if n == MAX_LINES {
        log("re-read: log limit reached, further corrections not logged");
    }
}

fn tramp(i: usize) -> usize {
    TRAMPS[i].load(Ordering::Relaxed)
}

fn global(address: u64) -> usize {
    BASE.load(Ordering::Relaxed) + patch::rva(address)
}

// ------------------------------------------------------------------ détours

type ReadFn = unsafe extern "system-unwind" fn(usize, usize) -> usize;
type ReleaseFn = unsafe extern "system-unwind" fn(usize, usize, u32);
type Fn1 = unsafe extern "system-unwind" fn(usize) -> usize;
type DomainsFn = unsafe extern "system-unwind" fn(usize, usize);
type CopyFn = unsafe extern "system-unwind" fn(usize, usize) -> usize;
type DeleteFn = unsafe extern "system-unwind" fn(usize, u8);
type DropFn = unsafe extern "system-unwind" fn(usize);
type GrowFn = unsafe extern "system-unwind" fn(usize, u32, u8);
type ListAddFn = unsafe extern "system-unwind" fn(usize, usize, i32, i32);
type VictoryFn = unsafe extern "system-unwind" fn(usize, usize, u8);
type ResetFn = unsafe extern "system-unwind" fn(usize, usize);

unsafe extern "system-unwind" fn ops_read_hook(stream: usize, ops: usize) -> usize {
    let orig: ReadFn = std::mem::transmute(tramp(0));
    if ON.load(Ordering::Relaxed) && ops != 0 {
        let n: u32 = rd(ops + OPS_COUNT);
        let data: usize = rd(ops + OPS_DATA);
        if n != 0 && data != 0 {
            let release: ReleaseFn = std::mem::transmute(global(OPS_RELEASE.address));
            release(ops, data, n);
            *((ops + OPS_COUNT) as *mut u32) = 0;
            say(format!("re-read: {n} unit operation(s) released before reading them again"));
        }
    }
    orig(stream, ops)
}

unsafe extern "system-unwind" fn boosts_read_hook(stream: usize, mgr: usize) -> usize {
    let orig: ReadFn = std::mem::transmute(tramp(1));
    if ON.load(Ordering::Relaxed) && mgr != 0 {
        let n: u32 = rd(mgr + BOOSTS_COUNT);
        if n != 0 {
            *((mgr + BOOSTS_COUNT) as *mut u32) = 0;
            say(format!("re-read: boost list of {n} pair(s) emptied before reading it again"));
        }
    }
    orig(stream, mgr)
}

unsafe extern "system-unwind" fn analyzers_read_hook(stream: usize, vec: usize) -> usize {
    let orig: ReadFn = std::mem::transmute(tramp(2));
    let n: u32 = if vec != 0 { rd(vec + ANALYZERS_COUNT) } else { 0 };
    let keep = ON.load(Ordering::Relaxed) && n != 0;
    let flag = KEEP.load(Ordering::Relaxed) as *mut u8;
    *flag = keep as u8;
    let r = orig(stream, vec);
    *flag = 0;
    if keep {
        say(format!("re-read: {} resolution analyzer(s) kept the values they read", rd::<u32>(vec + ANALYZERS_COUNT)));
    }
    r
}

/// Fonction où saute une lecture de variable (`jmp rel32` à la fin du site).
fn read_behind(site: &Site) -> usize {
    let code = patch::as_loaded(site.address, site.expected);
    let rel = i32::from_le_bytes(code[VAR_READ_LEN - 4..VAR_READ_LEN].try_into().unwrap());
    (global(site.address) + VAR_READ_LEN).wrapping_add_signed(rel as isize)
}

unsafe fn vcall(obj: usize, slot: usize) -> usize {
    let vt: usize = rd(obj);
    let f: Fn1 = std::mem::transmute(rd::<usize>(vt + slot));
    f(obj)
}

unsafe fn wr<T>(at: usize, v: T) {
    (at as *mut T).write_unaligned(v)
}

/// Vecteur de cases {début, fin, capacité} : (début, nombre).
unsafe fn plots_of(vec: usize) -> (usize, usize) {
    let (begin, end): (usize, usize) = (rd(vec), rd(vec + 8));
    (begin, if begin == 0 { 0 } else { (end - begin) / PLOT_SIZE })
}

/// Numéros des fiches des cases, vide si aucune n'en a (carte neuve).
unsafe fn records_before(vec: usize) -> Vec<u16> {
    let (begin, n) = plots_of(vec);
    let v: Vec<u16> = (0..n).map(|i| rd(begin + i * PLOT_SIZE + PLOT_RECORD)).collect();
    if v.iter().all(|&r| r == 0) {
        Vec::new()
    } else {
        v
    }
}

/// Ce qu'a donné `keep_records` : fiches gardées, masques recalculés, fiches rendues sans remplacement.
#[derive(Debug, Default, PartialEq)]
struct Records {
    kept: usize,
    masks: usize,
    released: usize,
}

/// Après la relecture des cases : chaque case reprend la fiche qu'elle avait, avec les données
/// relues dans la neuve, qui est rendue.
unsafe fn keep_records(vec: usize, before: &[u16], domains: DomainsFn) -> Records {
    let mut r = Records::default();
    let (begin, n) = plots_of(vec);
    if n != before.len() {
        return r;
    }
    for (i, &old) in before.iter().enumerate() {
        let plot = begin + i * PLOT_SIZE;
        let new: u16 = rd(plot + PLOT_RECORD);
        match (old, new) {
            (0, 0) => {}
            (0, _) => {
                domains(0, plot);
                r.masks += 1;
            }
            (_, 0) => {
                // Une ancienne fiche qui n'existe plus donne la fiche commune : rien à rendre.
                let shared = vcall(plot, PLOT_VT_RECORD);
                wr(plot + PLOT_RECORD, old);
                if vcall(plot, PLOT_VT_RECORD) == shared {
                    wr(plot + PLOT_RECORD, 0u16);
                } else {
                    vcall(plot, PLOT_VT_RELEASE);
                    r.released += 1;
                }
            }
            _ => {
                let fresh = vcall(plot, PLOT_VT_RECORD);
                let ids: [u32; 3] = rd(fresh + RECORD_IDS);
                let (player, wonder): (u8, u16) = (rd(fresh + RECORD_PLAYER), rd(fresh + RECORD_WONDER));
                // Sans fiche, une case donne la fiche commune : une ancienne fiche qui n'existe plus
                // la donne aussi, et la neuve reste alors.
                wr(plot + PLOT_RECORD, 0u16);
                let shared = vcall(plot, PLOT_VT_RECORD);
                wr(plot + PLOT_RECORD, old);
                let record = vcall(plot, PLOT_VT_RECORD);
                wr(plot + PLOT_RECORD, new);
                if record == shared || record == fresh {
                    domains(0, plot);
                    r.masks += 1;
                    continue;
                }
                let same = rd::<u32>(record + RECORD_DISTRICT) == ids[2]
                    && rd::<u8>(record + RECORD_PLAYER) == player
                    && rd::<u16>(record + RECORD_WONDER) == wonder;
                wr(record + RECORD_IDS, ids);
                wr(record + RECORD_PLAYER, player);
                wr(record + RECORD_WONDER, wonder);
                vcall(plot, PLOT_VT_RELEASE);
                wr(plot + PLOT_RECORD, old);
                r.kept += 1;
                if !same {
                    domains(0, plot);
                    r.masks += 1;
                }
            }
        }
    }
    r
}

/// Vide les propriétés des cases qui en ont : la lecture ne vide que celles que l'hôte a écrites.
/// Rend les indices des cases vidées.
unsafe fn clear_properties(vec: usize) -> Vec<usize> {
    let (begin, n) = plots_of(vec);
    let mut cleared = Vec::new();
    for i in 0..n {
        let props: usize = rd(begin + i * PLOT_SIZE + PLOT_PROPERTIES);
        if props != 0 && rd::<u32>(props + PROPERTIES_COUNT) != 0 {
            let clear: ReadFn = std::mem::transmute(rd::<usize>(rd::<usize>(props) + PROPERTIES_VT_CLEAR));
            clear(props, 0);
            cleared.push(i);
        }
    }
    cleared
}

/// Parmi les cases vidées, celles qui le sont restées après la relecture (l'hôte n'en a pas).
unsafe fn properties_left_empty(vec: usize, cleared: &[usize]) -> usize {
    let (begin, n) = plots_of(vec);
    cleared
        .iter()
        .filter(|&&i| {
            let props: usize = if i < n { rd(begin + i * PLOT_SIZE + PLOT_PROPERTIES) } else { 0 };
            i < n && (props == 0 || rd::<u32>(props + PROPERTIES_COUNT) == 0)
        })
        .count()
}

unsafe extern "system-unwind" fn plots_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&PLOTS_READ));
    let vec = var + VAR_VALUE;
    let on = ON.load(Ordering::Relaxed);
    let before = if on { records_before(vec) } else { Vec::new() };
    let cleared = if on { clear_properties(vec) } else { Vec::new() };
    let r = read(stream, vec);
    let removed = properties_left_empty(vec, &cleared);
    if removed != 0 {
        say(format!("re-read: map plots: {removed} property set(s) the host does not have cleared"));
    }
    if !before.is_empty() {
        let domains: DomainsFn = std::mem::transmute(global(PLOT_DOMAINS.address));
        let k = keep_records(vec, &before, domains);
        say(format!(
            "re-read: map plots: {} record(s) kept, {} domain mask(s) computed again, {} record(s) released",
            k.kept, k.masks, k.released
        ));
    }
    r
}

/// Place d'une `std::function`, pour en garder une copie pendant une relecture.
#[repr(align(16))]
struct Place([usize; 7]);

/// Une région après l'autre : (début, nombre).
unsafe fn regions_of(vec: usize) -> (usize, usize) {
    let (begin, n): (usize, u32) = (rd(vec), rd(vec + REGION_COUNT));
    (begin, if begin == 0 { 0 } else { n as usize })
}

/// Copie, dans `place`, de la fonction d'une région en place ; 0 s'il n'y en a pas.
unsafe fn scorer_of(vec: usize, place: &mut Place) -> usize {
    let (begin, n) = regions_of(vec);
    let scorer = (0..n).map(|i| rd::<usize>(begin + i * REGION_SIZE + REGION_SCORER)).find(|&f| f != 0);
    scorer.map_or(0, |f| copy_scorer(f, place.0.as_mut_ptr() as usize))
}

unsafe fn copy_scorer(scorer: usize, place: usize) -> usize {
    let vt: usize = rd(scorer);
    let f: CopyFn = std::mem::transmute(rd::<usize>(vt + SCORER_VT_COPY));
    f(scorer, place)
}

/// Donne `scorer` à chaque région qui n'a pas de fonction, puis la détruit ; nombre de régions.
unsafe fn give_scorer(vec: usize, scorer: usize, place: &Place) -> usize {
    let (begin, n) = regions_of(vec);
    let mut given = 0;
    for i in 0..n {
        let region = begin + i * REGION_SIZE;
        if rd::<usize>(region + REGION_SCORER) == 0 {
            wr(region + REGION_SCORER, copy_scorer(scorer, region + REGION_PLACE));
            given += 1;
        }
    }
    let vt: usize = rd(scorer);
    let delete: DeleteFn = std::mem::transmute(rd::<usize>(vt + SCORER_VT_DELETE));
    delete(scorer, (scorer != place.0.as_ptr() as usize) as u8);
    given
}

unsafe extern "system-unwind" fn settle_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&SETTLE_READ));
    let vec = var + VAR_VALUE;
    let mut place = Place([0; 7]);
    let scorer = if ON.load(Ordering::Relaxed) { scorer_of(vec, &mut place) } else { 0 };
    let r = read(stream, vec);
    if scorer != 0 {
        let n = give_scorer(vec, scorer, &place);
        say(format!("re-read: {n} settle region(s) given their scoring function again"));
    }
    r
}

/// Les listes que l'IA `ai` a activées, dans leur ordre, et ce que passe chaque ajout ; aucune sans IA.
unsafe fn active_lists(ai: usize) -> (Vec<i32>, i32) {
    if ai == 0 {
        return (Vec::new(), 0);
    }
    let lists = ai + AI_ACTIVE_LISTS + VAR_VALUE;
    let (data, n): (usize, u32) = (rd(lists), rd(lists + ACTIVE_LISTS_COUNT));
    if data == 0 {
        return (Vec::new(), 0);
    }
    ((0..n as usize).map(|i| rd::<i32>(data + i * 4)).filter(|&l| l >= 0).collect(), rd(ai + AI_LIST_ARG))
}

/// Ajoute au planificateur relu, dans leur ordre, les listes que l'IA de son joueur a activées, comme
/// le fait l'activation de chacune (base : celle de la partie) ; le nombre de listes ajoutées.
unsafe fn add_active_lists(planner: usize, base: usize, add: ListAddFn, add_plots: ListAddFn) -> usize {
    let (lists, arg) = active_lists(rd(planner + PLANNER_AI));
    for &list in &lists {
        for (at, table) in PLANNER_LISTS {
            add(base + table, planner + at, list, arg);
        }
        add_plots(base + PLANNER_PLOTS.1, planner + PLANNER_PLOTS.0, list, arg);
    }
    lists.len()
}

/// De même pour le gestionnaire de victoire relu et sa seule liste.
unsafe fn add_victory_lists(manager: usize, base: usize, add: ListAddFn) -> usize {
    let (lists, arg) = active_lists(rd(manager + VICTORY_AI));
    for &list in &lists {
        add(base + VICTORY_LIST.1, manager + VICTORY_LIST.0, list, arg);
    }
    lists.len()
}

/// Les victoires du jeu, dans leur ordre ; aucune sans données de jeu.
unsafe fn victories() -> Vec<usize> {
    let config: usize = rd(global(CONFIG));
    let data: usize = if config != 0 { rd(config + CONFIG_DATA) } else { 0 };
    if data == 0 {
        return Vec::new();
    }
    let (begin, end): (usize, usize) = (rd(data + DATA_VICTORIES), rd(data + DATA_VICTORIES + 8));
    if begin == 0 || end < begin || (end - begin) / 8 > MAX_VICTORIES {
        return Vec::new();
    }
    (0..(end - begin) / 8).map(|i| rd::<usize>(begin + 8 * i)).collect()
}

/// Les `n` octets des victoires que le gestionnaire poursuit.
unsafe fn pursued(manager: usize, n: usize) -> Vec<u8> {
    let flags: usize = rd(manager + VICTORY_PURSUED);
    (0..n).map(|i| if flags != 0 { rd::<u8>(flags + i) } else { 0 }).collect()
}

/// Les cases du gestionnaire que la mise en route ou l'arrêt d'une victoire écrit : son tour et les
/// poids de ses entrées.
unsafe fn victory_cells(manager: usize, victory: usize) -> Vec<usize> {
    let mut cells = Vec::new();
    let turns: usize = rd(manager + VICTORY_TURN);
    if turns != 0 {
        cells.push(turns + 4 * rd::<u32>(victory + VICTORY_ID) as usize);
    }
    let (begin, end): (usize, usize) = (rd(victory + VICTORY_ENTRIES), rd(victory + VICTORY_ENTRIES + 8));
    if begin == 0 || end < begin {
        return cells;
    }
    for at in (begin..end).step_by(8) {
        let entry: usize = rd(at);
        if entry == 0 {
            continue;
        }
        for (target, weights) in VICTORY_WEIGHTS {
            let (t, w): (usize, usize) = (rd(entry + target), rd(manager + weights));
            if t != 0 && w != 0 {
                cells.push(w + 4 * rd::<u32>(t + VICTORY_ID) as usize);
            }
        }
    }
    cells
}

/// Après une relecture : chaque victoire que le gestionnaire poursuit désormais, ou plus, est mise en
/// route ou arrêtée par le jeu, sans annonce, et les cases que ces appels écrivent dans le
/// gestionnaire reprennent les valeurs lues. Rend le nombre de victoires mises en route et arrêtées.
unsafe fn follow_victories(manager: usize, victories: &[usize], before: &[u8], on: VictoryFn, off: VictoryFn) -> (usize, usize) {
    let after = pursued(manager, victories.len());
    let (mut started, mut stopped) = (0, 0);
    for (i, &victory) in victories.iter().enumerate() {
        if victory == 0 || (before[i] != 0) == (after[i] != 0) {
            continue;
        }
        let kept: Vec<(usize, i32)> = victory_cells(manager, victory).into_iter().map(|c| (c, rd::<i32>(c))).collect();
        if after[i] != 0 {
            on(manager, victory, 0);
            started += 1;
        } else {
            off(manager, victory, 0);
            stopped += 1;
        }
        for (cell, value) in kept {
            wr(cell, value);
        }
    }
    (started, stopped)
}

unsafe extern "system-unwind" fn victory_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&VICTORY_READ));
    let manager = var + VAR_VALUE;
    // Un gestionnaire en service : son IA a déjà activé des listes (au chargement, il est neuf).
    let lists_on = ON.load(Ordering::Relaxed) && !active_lists(rd(manager + VICTORY_AI)).0.is_empty();
    let all = if lists_on { victories() } else { Vec::new() };
    let before = pursued(manager, all.len());
    let ai = if ON.load(Ordering::Relaxed) { in_service(manager, VICTORY_AI, VICTORY_LIST_COUNT) } else { 0 };
    keep_during_read(manager, ai);
    let r = read(stream, manager);
    let kept = reset_skipped();
    if !all.is_empty() {
        let (on, off): (VictoryFn, VictoryFn) =
            (std::mem::transmute(global(VICTORY_ON.address)), std::mem::transmute(global(VICTORY_OFF.address)));
        let (started, stopped) = follow_victories(manager, &all, &before, on, off);
        if started + stopped != 0 {
            let player: i32 = rd(rd::<usize>(manager + VICTORY_AI) + AI_PLAYER_ID);
            say(format!(
                "re-read: victory manager of player {player}: {started} victory pursuit(s) started and {stopped} stopped \
                 as the read says, with their AI preferences"
            ));
        }
    }
    if kept {
        let player: i32 = rd(rd::<usize>(manager + VICTORY_AI) + AI_PLAYER_ID);
        say(format!("re-read: victory manager of player {player} kept its list (no archive holds it)"));
        return r;
    }
    let game: usize = rd(global(GAME));
    if ON.load(Ordering::Relaxed) && game != 0 {
        let base: usize = rd(game + GAME_DATABASE);
        let add: ListAddFn = std::mem::transmute(global(LIST_ADD.address));
        let n = if base != 0 { add_victory_lists(manager, base, add) } else { 0 };
        if n != 0 {
            let player: i32 = rd(rd::<usize>(manager + VICTORY_AI) + AI_PLAYER_ID);
            say(format!("re-read: victory manager of player {player} given its {n} active AI list(s) again"));
        }
    }
    r
}

/// Score d'ère que les moments de l'ère `era` donnent à chaque joueur (vecteur {début, fin}).
unsafe fn moment_scores(moments: usize, era: i32) -> [i32; PLAYERS] {
    let mut scores = [0; PLAYERS];
    let (begin, end): (usize, usize) = (rd(moments), rd(moments + 8));
    if begin == 0 || end <= begin {
        return scores;
    }
    for i in 0..(end - begin) / MOMENT_SIZE {
        let m = begin + i * MOMENT_SIZE;
        let player: i32 = rd(m + MOMENT_PLAYER);
        if (0..PLAYERS as i32).contains(&player) && rd::<i32>(m + MOMENT_ERA) == era {
            scores[player as usize] += rd::<i32>(m + MOMENT_SCORE);
        }
    }
    scores
}

unsafe extern "system-unwind" fn moments_read_hook(var: usize, stream: usize) -> usize {
    type OnFn = unsafe extern "system-unwind" fn() -> u8;
    type ErasFn = unsafe extern "system-unwind" fn() -> usize;
    type ChangeFn = unsafe extern "system-unwind" fn(usize, i32, i32, i32);
    let read: ReadFn = std::mem::transmute(read_behind(&MOMENTS_READ));
    let moments = var + VAR_VALUE;
    // En service seulement : au chargement, la liste est neuve, et le score d'ère se lit avec les ères.
    let in_service = rd::<usize>(moments) != rd::<usize>(moments + 8);
    let eras_on: OnFn = std::mem::transmute(global(ERAS_ON.address));
    let eras = if ON.load(Ordering::Relaxed) && in_service && eras_on() != 0 {
        let get: ErasFn = std::mem::transmute(global(ERAS_GET.address));
        get()
    } else {
        0
    };
    let era: i32 = if eras != 0 { rd(eras + ERAS_CURRENT) } else { -1 };
    let before = if eras != 0 { moment_scores(moments, era) } else { [0; PLAYERS] };
    let r = read(stream, moments);
    if eras != 0 {
        let after = moment_scores(moments, era);
        let change: ChangeFn = std::mem::transmute(global(ERA_SCORE_CHANGE.address));
        for player in 0..PLAYERS {
            let d = after[player] - before[player];
            if d != 0 {
                change(eras, player as i32, d, 0);
                say(format!("re-read: historic moments of player {player} in era {era}: era score {d:+}"));
            }
        }
    }
    r
}

/// Reçoit en plus, par son relais, l'adresse de retour de la lecture.
unsafe extern "system-unwind" fn bool_read_hook(var: usize, stream: usize, ret: usize) -> usize {
    let read: ReadFn = std::mem::transmute(tramp(12));
    let before: u8 = rd(var + VAR_VALUE);
    let r = read(var, stream);
    if before == 0 && rd::<u8>(var + VAR_VALUE) == 1 && ON.load(Ordering::Relaxed) {
        revive(var, ret);
    }
    r
}

/// Lecture appelée par l'entrée `+0x10` de la vtable (l'application d'un delta, qui saute à la lecture) :
/// `call [reg+0x10]` juste avant l'adresse de retour. Un chargement appelle `+0x08`.
unsafe fn from_delta(ret: usize) -> bool {
    let call: [u8; 3] = rd(ret - 3);
    call[0] == 0xFF && call[1] & 0xF8 == 0x50 && call[1] != 0x54 && call[2] == 0x10
}

/// Joueurs dont la variable est passée à vrai hors d'un delta, notés une fois au journal.
static LOADED_ALIVE: AtomicBool = AtomicBool::new(false);

/// Une variable booléenne qu'une relecture vient de rendre vraie : si c'est `m_bIsAlive` d'un joueur qui
/// a déjà vécu, et que la lecture vient d'un delta, elle reprend sa valeur et le jeu ranime le joueur.
unsafe fn revive(var: usize, ret: usize) {
    type PlayerFn = unsafe extern "system-unwind" fn(u32) -> usize;
    type AliveFn = unsafe extern "system-unwind" fn(usize, u8);
    // L'archive d'abord : le numéro et la variable suivante ne se lisent que dans un joueur.
    let player = var.wrapping_sub(PLAYER_ALIVE);
    if rd::<usize>(var + VAR_ARCHIVE) != player.wrapping_add(PLAYER_ARCHIVE) {
        return;
    }
    let id: i32 = rd(player + PLAYER_ID);
    if !(0..PLAYERS as i32).contains(&id) || rd::<usize>(global(GAME)) == 0 {
        return;
    }
    if std::mem::transmute::<usize, PlayerFn>(global(PLAYER_GET.address))(id as u32) != player {
        return;
    }
    if rd::<u8>(player + PLAYER_EVER_ALIVE + VAR_VALUE) == 0 {
        return;
    }
    // Adresse de retour en adresse du GameCore (base 0x180000000), pour le journal.
    let from = ret.wrapping_sub(BASE.load(Ordering::Relaxed)) as u64 + patch::IMAGE_BASE;
    if !from_delta(ret) {
        if !LOADED_ALIVE.swap(true, Ordering::Relaxed) {
            say(format!("re-read: player {id} alive from a full read at {from:#x} (a load), left to the game"));
        }
        return;
    }
    wr(var + VAR_VALUE, 0u8);
    std::mem::transmute::<usize, AliveFn>(global(SET_ALIVE.address))(player, 1);
    // Un delta est lu par l'exe : son adresse de retour n'est pas dans le GameCore.
    say(format!("re-read: player {id} alive again (delta read): the game revived it"));
}

/// L'IA du joueur d'un objet en service (`ai` : où il la tient ; `count` : le nombre d'entrées d'une
/// table que sa mise en place remplit) ; 0 pour un objet neuf.
unsafe fn in_service(obj: usize, ai: usize, count: usize) -> usize {
    let at: usize = rd(obj + ai);
    if at != 0 && rd::<u32>(obj + count) != 0 {
        at
    } else {
        0
    }
}

/// Retient pour la lecture qui commence l'objet en service et son IA (0 : aucun) : sa remise à neuf
/// sera sautée si elle se fait pour la même IA.
fn keep_during_read(obj: usize, ai: usize) {
    KEPT_AI.store(ai, Ordering::Relaxed);
    KEPT.store(if ai != 0 { obj } else { 0 }, Ordering::Relaxed);
    RESET_SKIPPED.store(false, Ordering::Relaxed);
}

/// La remise à neuf de `obj` pour `ai` est-elle à sauter ? Elle l'est alors.
fn skip_reset(obj: usize, ai: usize) -> bool {
    let skip = obj != 0 && obj == KEPT.load(Ordering::Relaxed) && ai == KEPT_AI.load(Ordering::Relaxed);
    if skip {
        RESET_SKIPPED.store(true, Ordering::Relaxed);
    }
    skip
}

/// Fin de la lecture : la remise à neuf a-t-elle été sautée ?
fn reset_skipped() -> bool {
    KEPT.store(0, Ordering::Relaxed);
    RESET_SKIPPED.swap(false, Ordering::Relaxed)
}

unsafe extern "system-unwind" fn planner_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&PLANNER_READ));
    let planner = var + VAR_VALUE;
    let ai = if ON.load(Ordering::Relaxed) { in_service(planner, PLANNER_AI, PLANNER_PLOTS_COUNT) } else { 0 };
    keep_during_read(planner, ai);
    let r = read(stream, planner);
    if reset_skipped() {
        let player: i32 = rd(rd::<usize>(planner + PLANNER_AI) + AI_PLAYER_ID);
        say(format!("re-read: city planner of player {player} kept its tables (the archive holds only its player and two counters)"));
        return r;
    }
    let game: usize = rd(global(GAME));
    if ON.load(Ordering::Relaxed) && game != 0 {
        let base: usize = rd(game + GAME_DATABASE);
        let add: ListAddFn = std::mem::transmute(global(LIST_ADD.address));
        let add_plots: ListAddFn = std::mem::transmute(global(PLANNER_PLOTS_ADD.address));
        let n = if base != 0 { add_active_lists(planner, base, add, add_plots) } else { 0 };
        if n != 0 {
            let player: i32 = rd(rd::<usize>(planner + PLANNER_AI) + AI_PLAYER_ID);
            say(format!("re-read: city planner of player {player} given its {n} active AI list(s) again"));
        }
    }
    r
}

/// Remise à neuf du planificateur : sautée pour le planificateur en service que relit un delta, si le
/// joueur relu est le sien. Ses tables viennent des listes ajoutées depuis la mise en place, qu'aucune
/// archive ne tient.
unsafe extern "system-unwind" fn planner_reset_hook(planner: usize, ai: usize) {
    if !skip_reset(planner, ai) {
        let reset: ResetFn = std::mem::transmute(tramp(13));
        reset(planner, ai)
    }
}

/// Remise à neuf du gestionnaire de victoire : de même, sa liste vient des listes ajoutées depuis sa
/// mise en place ; la lecture relit le reste.
unsafe extern "system-unwind" fn victory_reset_hook(manager: usize, ai: usize) {
    if !skip_reset(manager, ai) {
        let reset: ResetFn = std::mem::transmute(tramp(14));
        reset(manager, ai)
    }
}

/// Ce qu'une entrée de l'arbre tient de la mise en place : son joueur et ses listes, dont elle cède la
/// mémoire.
struct Unlocks {
    tech: u32,
    player: usize,
    lists: [[u8; LIST_SIZE]; 2],
}

/// Prend aux entrées en place leur joueur et leurs listes : la lecture ne libère plus rien d'elles.
unsafe fn take_unlocks(vec: usize) -> Vec<Option<Unlocks>> {
    let (begin, n): (usize, u32) = (rd(vec), rd(vec + TREE_COUNT));
    if begin == 0 {
        return Vec::new();
    }
    (0..n as usize)
        .map(|i| {
            let e = begin + i * TREE_ENTRY_SIZE;
            let u = Unlocks { tech: rd(e + TREE_TECH), player: rd(e + TREE_PLAYER), lists: TREE_LISTS.map(|o| rd(e + o)) };
            for o in TREE_LISTS {
                wr(e + o, [0u8; LIST_SIZE]);
            }
            Some(u)
        })
        .collect()
}

/// Rend à chaque entrée relue, encore sans liste, celles de l'entrée en place de même technologie, puis
/// libère celles qui restent : (entrées servies, listes libérées).
unsafe fn give_unlocks(vec: usize, mut kept: Vec<Option<Unlocks>>, free: unsafe extern "C" fn(usize)) -> (usize, usize) {
    let (begin, n): (usize, u32) = (rd(vec), rd(vec + TREE_COUNT));
    let mut given = 0;
    for i in 0..if begin == 0 { 0 } else { n as usize } {
        let e = begin + i * TREE_ENTRY_SIZE;
        if TREE_LISTS.iter().any(|&o| rd::<usize>(e + o) != 0) {
            continue;
        }
        let tech: u32 = rd(e + TREE_TECH);
        // Même rang d'abord : chaque côté a une entrée par technologie, dans le même ordre.
        let same = |k: &Option<Unlocks>| k.as_ref().is_some_and(|k| k.tech == tech);
        let at = if kept.get(i).is_some_and(same) { Some(i) } else { kept.iter().position(same) };
        let Some(u) = at.and_then(|j| kept[j].take()) else { continue };
        for (o, list) in TREE_LISTS.iter().zip(u.lists) {
            wr(e + o, list);
        }
        if rd::<usize>(e + TREE_PLAYER) == 0 {
            wr(e + TREE_PLAYER, u.player);
        }
        given += 1;
    }
    let mut freed = 0;
    for u in kept.into_iter().flatten() {
        for list in u.lists {
            let data = usize::from_le_bytes(list[..8].try_into().unwrap());
            if data != 0 {
                free(data);
                freed += 1;
            }
        }
    }
    (given, freed)
}

unsafe extern "system-unwind" fn tree_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&TREE_READ));
    let vec = var + VAR_VALUE;
    let free = FREE.load(Ordering::Relaxed);
    let kept = if ON.load(Ordering::Relaxed) && free != 0 { take_unlocks(vec) } else { Vec::new() };
    let r = read(stream, vec);
    if !kept.is_empty() {
        let (given, freed) = give_unlocks(vec, kept, std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(free));
        say(format!("re-read: research tree: {given} tech(s) kept the units and buildings they unlock, {freed} list(s) without their tech freed"));
    }
    r
}

/// Couches de la carte (clé, couche), mises de côté : le vecteur est laissé vide pour la relecture.
unsafe fn take_layers(value: usize) -> Vec<(u32, usize)> {
    let (data, n): (usize, u32) = (rd(value + LAYERS), rd(value + LAYERS_COUNT));
    let v: Vec<(u32, usize)> =
        (0..n as usize).map(|i| (rd(data + i * LAYER_PAIR), rd(data + i * LAYER_PAIR + 8))).collect();
    wr(value + LAYERS_COUNT, 0u32);
    v
}

/// Une couche sans aucune unité.
unsafe fn layer_empty(layer: usize) -> bool {
    let n = rd::<u32>(layer) as usize * rd::<u32>(layer + 4) as usize;
    let cells: usize = rd(layer + LAYER_CELLS);
    cells == 0
        || (0..n).all(|i| {
            let cell: usize = rd(cells + i * 8);
            cell == 0 || rd::<u32>(cell + CELL_UNITS) == 0
        })
}

/// Ce qu'a donné `give_layers` : couches reprises, dans un autre ordre qu'avant, libérées, gardées en plus.
#[derive(Debug, Default, PartialEq)]
struct Layers {
    kept: usize,
    moved: bool,
    dropped: usize,
    extra: usize,
}

/// Après la relecture des couches, dans l'ordre de l'hôte : chacune reprend la place de celle du
/// client de même clé, qui reçoit son contenu, et la neuve est libérée. Une couche que l'hôte n'a pas
/// est libérée si elle est vide, gardée à la fin sinon.
unsafe fn give_layers(value: usize, old: &[(u32, usize)], drop: impl Fn(usize), grow: impl Fn(usize, u32)) -> Layers {
    let mut r = Layers::default();
    let (data, n): (usize, u32) = (rd(value + LAYERS), rd(value + LAYERS_COUNT));
    let mut read = Vec::new();
    let mut places = Vec::new();
    for i in 0..n as usize {
        let at = data + i * LAYER_PAIR;
        let (key, fresh): (u32, usize) = (rd(at), rd(at + 8));
        read.push(key);
        if let Some(j) = old.iter().position(|&(k, _)| k == key) {
            let kept = old[j].1;
            let (a, b): ([u8; LAYER_SIZE], [u8; LAYER_SIZE]) = (rd(kept), rd(fresh));
            wr(kept, b);
            wr(fresh, a);
            drop(fresh);
            wr(at + 8, kept);
            places.push(j);
            r.kept += 1;
        }
    }
    r.moved = places.windows(2).any(|w| w[0] > w[1]);
    for &(key, layer) in old.iter().filter(|(k, _)| !read.contains(k)) {
        if layer_empty(layer) {
            drop(layer);
            r.dropped += 1;
            continue;
        }
        let count: u32 = rd(value + LAYERS_COUNT);
        if count >= rd::<u32>(value + LAYERS_CAPACITY) {
            grow(value + LAYERS, count + 1);
        }
        let at = rd::<usize>(value + LAYERS) + count as usize * LAYER_PAIR;
        wr(at, key);
        wr(at + 8, layer);
        wr(value + LAYERS_COUNT, count + 1);
        r.extra += 1;
    }
    r
}

unsafe extern "system-unwind" fn units_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&UNITS_READ));
    let value = var + VAR_VALUE;
    let free = FREE.load(Ordering::Relaxed);
    let old = if ON.load(Ordering::Relaxed) && free != 0 { take_layers(value) } else { Vec::new() };
    let r = read(stream, value);
    if !old.is_empty() {
        let layer_drop: DropFn = std::mem::transmute(global(LAYER_DROP.address));
        let layers_grow: GrowFn = std::mem::transmute(global(LAYERS_GROW.address));
        let free: unsafe extern "C" fn(usize) = std::mem::transmute(free);
        let l = give_layers(
            value,
            &old,
            |layer| {
                layer_drop(layer);
                free(layer)
            },
            |vec, n| layers_grow(vec, n, 0),
        );
        if l.moved || l.dropped != 0 || l.extra != 0 {
            say(format!(
                "re-read: map units: {} layer(s) put in the host's order{}, {} empty layer(s) the host does not have removed, {} kept",
                l.kept,
                if l.moved { " (order changed)" } else { "" },
                l.dropped,
                l.extra
            ));
        }
    }
    r
}

unsafe extern "system-unwind" fn revealed_read_hook(var: usize, stream: usize) -> usize {
    let read: ReadFn = std::mem::transmute(read_behind(&REVEALED_READ));
    let vec = var + VAR_VALUE;
    // Vide avant la lecture : le chargement d'une partie, qui lit dans un objet neuf. Cette lecture
    // sert aussi aux autres variables de vecteur d'octets (menaces majeures, dominations, terrains
    // interdits ou ignorés...) : seules les cases découvertes d'un joueur sont suivies.
    let player = if ON.load(Ordering::Relaxed) && rd::<u32>(vec + BYTES_COUNT) != 0 { revealed_owner(var) } else { None };
    let before = if player.is_some() { bytes_of(vec) } else { Vec::new() };
    let r = read(stream, vec);
    if let (false, Some(player)) = (before.is_empty(), player) {
        let after = bytes_of(vec);
        let lost = before.iter().zip(&after).filter(|(b, a)| **b != 0 && **a == 0).count();
        if lost != 0 {
            HIDDEN.fetch_or(1 << player, Ordering::Relaxed);
            say(format!(
                "re-read: revealed plots of player {player}: {lost} the host has not found, their city AI evaluations will be forgotten"
            ));
        }
        let found: Vec<u32> =
            before.iter().zip(&after).enumerate().filter(|(_, (b, a))| **b == 0 && **a != 0).map(|(i, _)| i as u32).collect();
        if !found.is_empty() {
            if let Some(given) = name_found(player, &found).filter(|&n| n != 0) {
                say(format!(
                    "re-read: revealed plots of player {player}: {} found by the host, {given} name(s) given without a random draw",
                    found.len()
                ));
            }
        }
    }
    r
}

unsafe extern "system-unwind" fn city_plot_eval_hook(entry: usize, rank: usize) -> usize {
    let orig: CopyFn = std::mem::transmute(tramp(8));
    if rd::<u8>(entry + ENTRY_SEEN) != 0 {
        let player = rd::<i16>(entry + ENTRY_PLAYER);
        if (0..64).contains(&player) && HIDDEN.load(Ordering::Relaxed) & (1 << player) != 0 {
            let (x, y) = (rd::<i32>(entry + ENTRY_X), rd::<i32>(entry + ENTRY_Y));
            if plot_revealed(player, x, y) == Some(false) {
                forget_plot(entry);
                say(format!("re-read: city AI of player {player}: evaluation of plot ({x}, {y}), which it has not found, forgotten"));
            }
        }
    }
    orig(entry, rank)
}

/// La case (x, y) est-elle découverte par ce joueur, comme la lit le jugement d'une case ? None si
/// sa visibilité ou la case manquent.
unsafe fn plot_revealed(player: i16, x: i32, y: i32) -> Option<bool> {
    revealed_in(visibility_of(player)?, x, y)
}

/// Visibilité d'un joueur (0 à 63), celle que lit le jugement d'une case. None sans partie ou sans
/// visibilité.
unsafe fn visibility_of(player: i16) -> Option<usize> {
    type VisibilityFn = unsafe extern "system-unwind" fn(usize, u32) -> usize;
    // Le jeu ne borne pas un numéro négatif autre que -1 : il lirait avant sa table.
    if !(0..PLAYERS as i16).contains(&player) {
        return None;
    }
    let game: usize = rd(global(GAME));
    if game == 0 {
        return None;
    }
    let all: usize = rd(game + GAME_VISIBILITY);
    if all == 0 || rd::<usize>(all + VISIBILITY_PLAYERS) == 0 {
        return None;
    }
    let get: VisibilityFn = std::mem::transmute(global(VISIBILITY_GET.address));
    Some(get(rd(all + VISIBILITY_PLAYERS), player as u32)).filter(|&v| v != 0)
}

/// Joueur dont cette variable est `m_pbPlayerRevealed`, d'après la clé de son archive ; None pour
/// une autre variable de la même classe. La visibilité de ce joueur tient la variable en `+0x128`
/// (constructeur de `Visibility::Instance`, `180355c10`, mêmes champs en 1.0.12.74), donc sa
/// valeur en `VISIBILITY_REVEALED`.
unsafe fn revealed_owner(var: usize) -> Option<i16> {
    let archive: usize = rd(var + VAR_ARCHIVE);
    if archive == 0 {
        return None;
    }
    let player = rd::<u64>(archive + ARCHIVE_KEY) as u16 as i16;
    visibility_of(player).filter(|&v| is_revealed_of(var, v)).map(|_| player)
}

/// La variable est-elle les cases découvertes de cette visibilité ?
fn is_revealed_of(var: usize, visibility: usize) -> bool {
    visibility != 0 && var + VAR_VALUE == visibility + VISIBILITY_REVEALED
}

/// Octet de la case (x, y) dans les cases découvertes d'une visibilité (ligne par ligne, de la
/// largeur de la carte). None hors de la carte.
unsafe fn revealed_in(visibility: usize, x: i32, y: i32) -> Option<bool> {
    let width = rd::<i32>(visibility + VISIBILITY_WIDTH);
    let (data, n): (usize, u32) = (rd(visibility + VISIBILITY_REVEALED), rd(visibility + VISIBILITY_REVEALED + BYTES_COUNT));
    if data == 0 || x < 0 || y < 0 || x >= width {
        return None;
    }
    let i = y as usize * width as usize + x as usize;
    (i < n as usize).then(|| rd::<u8>(data + i) != 0)
}

/// Rend à une entrée ce qu'elle avait avant son premier jugement (`1803ee560`) : ce que le jugement
/// pose, sauf sa case, qu'il recopie seulement (ses notes sont dans l'archive, que le delta répare).
unsafe fn forget_plot(entry: usize) {
    wr(entry + ENTRY_RESOURCE, -1i32);
    wr(entry + ENTRY_FEATURE, -1i32);
    std::ptr::write_bytes((entry + ENTRY_FLAGS) as *mut u8, 0, ENTRY_FLAGS_LEN);
}

/// Octets d'un vecteur {début, capacité, nombre}.
unsafe fn bytes_of(vec: usize) -> Vec<u8> {
    let (data, n): (usize, u32) = (rd(vec), rd(vec + BYTES_COUNT));
    if data == 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(data as *const u8, n as usize).to_vec()
}

/// Les noms que la découverte de ces cases a fait donner chez l'hôte (`18037ba80`) : chaque fleuve
/// et chaque lieu encore sans nom en reçoit un, au nom de la civilisation de ce joueur. Le
/// générateur synchronisé reprend ensuite son état : l'hôte a fait ces tirages à la découverte, et le
/// delta les a déjà rendus au client. Nombre de noms donnés ; None si ce joueur ne nomme rien.
unsafe fn name_found(player: i16, plots: &[u32]) -> Option<u32> {
    type PlayerFn = unsafe extern "system-unwind" fn(u32) -> usize;
    type Fn0 = unsafe extern "system-unwind" fn() -> usize;
    type TestFn = unsafe extern "system-unwind" fn(usize) -> u8;
    type TypeFn = unsafe extern "system-unwind" fn(usize) -> u32;
    type PlotFn = unsafe extern "system-unwind" fn(usize, u32) -> usize;
    type RiversFn = unsafe extern "system-unwind" fn(usize, u32, u32);
    type PlaceAtFn = unsafe extern "system-unwind" fn(usize, *const [i32; 2]) -> usize;
    type PlaceNameFn = unsafe extern "system-unwind" fn(usize, usize, u32, u32);
    // Le jeu cherche le joueur sans borne (`PLAYER_GET`) : un autre numéro lirait hors du tableau.
    if !(0..PLAYERS as i16).contains(&player) {
        return None;
    }
    let p = std::mem::transmute::<usize, PlayerFn>(global(PLAYER_GET.address))(player as u32);
    if p == 0 || std::mem::transmute::<usize, TestFn>(global(MAJOR_CIV.address))(p) == 0 {
        return None;
    }
    let civ = std::mem::transmute::<usize, TypeFn>(global(CIV_TYPE.address))(p);
    let map = std::mem::transmute::<usize, Fn0>(global(MAP_GET.address))();
    let game: usize = rd(global(GAME));
    if map == 0 || game == 0 {
        return None;
    }
    let get = |s: &Site| std::mem::transmute::<usize, Fn0>(global(s.address))();
    let (rivers, places, names) = (get(&RIVERS_GET), get(&PLACES_GET), get(&NAMES_GET));
    let is_empty = IS_EMPTY.load(Ordering::Relaxed);
    let plot_at: PlotFn = std::mem::transmute(rd::<usize>(rd::<usize>(map) + MAP_VT_PLOT));
    let random = game + GAME_SYNC_RANDOM;
    let mut given = 0u32;
    for &i in plots {
        let plot = plot_at(map, i);
        if plot == 0 {
            continue;
        }
        let saved: u64 = rd(random);
        if rivers != 0 && rd::<i8>(plot + PLOT_RIVER) > 0 {
            std::mem::transmute::<usize, RiversFn>(global(RIVERS_NAME.address))(rivers, i, civ);
        }
        if places != 0 && names != 0 && is_empty != 0 {
            let at = [rd::<i16>(plot + PLOT_X) as i32, rd::<i16>(plot + PLOT_Y) as i32];
            let place = std::mem::transmute::<usize, PlaceAtFn>(global(PLACE_AT.address))(places, &at);
            if place != 0 && std::mem::transmute::<usize, TestFn>(is_empty)(place + PLACE_NAME_TEXT) != 0 {
                std::mem::transmute::<usize, PlaceNameFn>(global(PLACE_NAME.address))(names, place, i, civ);
            }
        }
        let now: u64 = rd(random);
        if now != saved {
            given += ((now >> 32) as u32).wrapping_sub((saved >> 32) as u32);
            wr(random, saved);
        }
    }
    Some(given)
}

/// Ce que fait le chargement d'une partie à la fin de la lecture d'une opération : chaque équipe
/// reçoit le joueur de l'opération et la définition de même rang. Nombre d'équipes liées ; None si
/// l'opération n'a pas de joueur.
unsafe fn link_teams(op: usize) -> Option<usize> {
    let player: usize = rd(op + OP_PLAYER);
    if player == 0 {
        return None;
    }
    let (defs, teams): (usize, usize) = (rd(op + OP_DEFS), rd(op + OP_TEAMS));
    let n = rd::<u32>(op + OP_TEAM_COUNT).min(rd::<u32>(op + OP_DEF_COUNT)) as usize;
    for i in 0..n {
        wr(teams + i * OP_TEAM_SIZE, player);
        wr(teams + i * OP_TEAM_SIZE + 8, defs + i * OP_DEF_SIZE);
    }
    Some(n)
}

/// DeltaDesyncCallback de `AI::Operation.m_teams`, entrée par son relais une fois l'opération
/// trouvée : les équipes relues sont liées au lieu d'être refaites à neuf.
unsafe extern "system-unwind" fn teams_delta_hook(op: usize) {
    if ON.load(Ordering::Relaxed) && op != 0 {
        if let Some(n) = link_teams(op) {
            say(format!("re-read: operation teams kept: {n} team(s) linked to their definitions"));
            return;
        }
    }
    let reset: unsafe extern "system-unwind" fn(usize) = std::mem::transmute(global(TEAMS_RESET.address));
    reset(op)
}

/// Relais de la remise à zéro, placé au site par un saut (registres de la lecture en cours) :
/// octet de décision non nul -> reprise après la remise à zéro ; sinon le trampoline, qui la fait.
///
/// ```text
/// +0x00 cmp byte [rip+X],0   ; X -> +0x30
/// +0x07 jne +6               ; -> +0x0f
/// +0x09 jmp [rip+X]          ; X -> +0x20 (trampoline)
/// +0x0f jmp [rip+X]          ; X -> +0x28 (reprise)
/// ```
unsafe fn build_relay(page: usize, tramp: usize, resume: usize) {
    let mut code = vec![0x80, 0x3D];
    code.extend_from_slice(&(0x30i32 - 0x07).to_le_bytes());
    code.push(0x00);
    code.extend_from_slice(&[0x75, 0x06]);
    code.extend_from_slice(&[0xFF, 0x25]);
    code.extend_from_slice(&(0x20i32 - 0x0f).to_le_bytes());
    code.extend_from_slice(&[0xFF, 0x25]);
    code.extend_from_slice(&(0x28i32 - 0x15).to_le_bytes());
    code.resize(0x20, 0xCC);
    code.extend_from_slice(&(tramp as u64).to_le_bytes());
    code.extend_from_slice(&(resume as u64).to_le_bytes());
    code.push(0);
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
}

/// Relais de la lecture des booléens, où saute le site : passe l'adresse de retour au détour (troisième
/// argument ; la lecture n'en a que deux).
///
/// ```text
/// +0x00 mov r8,[rsp]
/// +0x04 jmp [rip+X]          ; X -> +0x10 (détour)
/// ```
unsafe fn build_bool_relay(page: usize, hook: usize) {
    let mut code = vec![0x4C, 0x8B, 0x04, 0x24, 0xFF, 0x25];
    code.extend_from_slice(&(0x10i32 - 0x0a).to_le_bytes());
    code.resize(0x10, 0xCC);
    code.extend_from_slice(&(hook as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
}

/// Relais de la fin du rappel des équipes, placé au site par un saut (`rax` l'opération) : refait
/// l'épilogue du rappel, puis saute au détour, qui rend la main à l'appelant du rappel.
///
/// ```text
/// +0x00 mov rcx,rax ; add rsp,0x20 ; pop rbx
/// +0x08 jmp [rip+X]          ; X -> +0x10 (détour)
/// ```
unsafe fn build_teams_relay(page: usize, hook: usize) {
    let mut code = TEAMS_CALLBACK.expected[..8].to_vec();
    code.extend_from_slice(&[0xFF, 0x25]);
    code.extend_from_slice(&(0x10i32 - 0x0e).to_le_bytes());
    code.resize(0x10, 0xCC);
    code.extend_from_slice(&(hook as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
}

// ------------------------------------------------------------------ pose

pub unsafe fn on_gamecore_loaded(base: usize) {
    if !ON.load(Ordering::Relaxed) {
        log("re-read: off (relecture_fidele=off), no hooks");
        return;
    }
    if let Err(e) = patch::check(base, &SITES).and_then(|_| patch::check(base, &CALLED)) {
        log(&format!("re-read: unexpected game version, no hooks: {e}"));
        return;
    }
    let relay = win::VirtualAlloc(std::ptr::null_mut(), 0x1000, win::MEM_COMMIT | win::MEM_RESERVE, win::PAGE_EXECUTE_READWRITE) as usize;
    if relay == 0 {
        log("re-read: VirtualAlloc failed, no hooks");
        return;
    }
    BASE.store(base, Ordering::Relaxed);
    KEEP.store(relay + RELAY_KEEP, Ordering::Relaxed);
    // La remise à zéro d'abord : son relais doit être prêt avant que la lecture du vecteur le règle.
    let reset_at = base + patch::rva(ANALYZER_RESET.address);
    let resume = reset_at + ANALYZER_RESET.resume;
    match patch::install_at(ANALYZER_RESET.name, reset_at, &patch::as_loaded(ANALYZER_RESET.address, ANALYZER_RESET.expected), resume, relay) {
        Ok(t) => build_relay(relay, t, resume),
        Err(e) => {
            log(&format!("re-read: failed to hook {}: {e}; no hooks", ANALYZER_RESET.name));
            BASE.store(0, Ordering::Relaxed);
            return;
        }
    }
    // Le relais des équipes est prêt avant le saut qui y mène ; il ne reprend jamais dans le rappel.
    build_teams_relay(relay + RELAY_TEAMS, teams_delta_hook as *const () as usize);
    let teams_at = base + patch::rva(TEAMS_CALLBACK.address);
    if let Err(e) = patch::install_at(TEAMS_CALLBACK.name, teams_at, &[], teams_at + TEAMS_CALLBACK.resume, relay + RELAY_TEAMS) {
        log(&format!("re-read: failed to hook {}: {e}; no hooks", TEAMS_CALLBACK.name));
        patch::restore(base, &ANALYZER_RESET);
        BASE.store(0, Ordering::Relaxed);
        return;
    }
    // Sans elle, l'arbre se relit comme dans le jeu d'origine.
    let ucrt: Vec<u16> = "ucrtbase.dll\0".encode_utf16().collect();
    let module = win::GetModuleHandleW(ucrt.as_ptr());
    if !module.is_null() {
        FREE.store(win::GetProcAddress(module, b"_aligned_free\0".as_ptr()) as usize, Ordering::Relaxed);
    }
    if FREE.load(Ordering::Relaxed) == 0 {
        log("re-read: _aligned_free not found in ucrtbase.dll, the research tree and the map units are read as in the original game");
    }
    // Sans elle, les fleuves sont nommés, pas les autres lieux.
    let loc: Vec<u16> = "Localization_FinalRelease.dll\0".encode_utf16().collect();
    let module = win::GetModuleHandleW(loc.as_ptr());
    if !module.is_null() {
        IS_EMPTY.store(win::GetProcAddress(module, b"?IsEmpty@String@Localization@@QEBA_NXZ\0".as_ptr()) as usize, Ordering::Relaxed);
    }
    if IS_EMPTY.load(Ordering::Relaxed) == 0 {
        log("re-read: Localization::String::IsEmpty not found, places found by the host are not named");
    }
    build_bool_relay(relay + RELAY_BOOL, bool_read_hook as *const () as usize);
    let hooks: [usize; HOOKED] = [
        ops_read_hook as *const () as usize,
        boosts_read_hook as *const () as usize,
        analyzers_read_hook as *const () as usize,
        plots_read_hook as *const () as usize,
        settle_read_hook as *const () as usize,
        tree_read_hook as *const () as usize,
        revealed_read_hook as *const () as usize,
        units_read_hook as *const () as usize,
        city_plot_eval_hook as *const () as usize,
        planner_read_hook as *const () as usize,
        victory_read_hook as *const () as usize,
        moments_read_hook as *const () as usize,
        relay + RELAY_BOOL,
        planner_reset_hook as *const () as usize,
        victory_reset_hook as *const () as usize,
    ];
    for (i, s) in SITES[..HOOKED].iter().enumerate() {
        match patch::install(base, s, hooks[i]) {
            Ok(t) => TRAMPS[i].store(t, Ordering::Relaxed),
            Err(e) => {
                log(&format!("re-read: failed to hook {}: {e}; hooks removed", s.name));
                for s in SITES[..i].iter().chain(&SITES[HOOKED..]) {
                    patch::restore(base, s);
                }
                BASE.store(0, Ordering::Relaxed);
                return;
            }
        }
    }
    let mut entry = patch::as_loaded(CONVERSION_ENTRY.address, CONVERSION_ENTRY.expected);
    entry[CONVERSION_FIX_AT..CONVERSION_FIX_AT + CONVERSION_FIX.len()].copy_from_slice(&CONVERSION_FIX);
    patch::restore_at(base + patch::rva(CONVERSION_ENTRY.address), &entry);
    log(&format!("re-read: {} hooks installed, religious AI conversion flag cleared", SITES.len()));
}

pub unsafe fn on_proxy_unload() {
    let base = BASE.swap(0, Ordering::Relaxed);
    if base != 0 {
        for s in SITES.iter().chain([&CONVERSION_ENTRY]) {
            patch::restore(base, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque site a ses octets attendus dans le GameCore installé, quel que soit son build (test
    /// sauté sans lui).
    #[test]
    fn sites_match_installed_gamecore() {
        let path = &crate::patch::test_gamecore();
        let Ok(file) = std::fs::read(path) else {
            eprintln!("GameCore missing, test skipped");
            return;
        };
        let rd32 = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap()) as usize;
        let rd16 = |o: usize| u16::from_le_bytes(file[o..o + 2].try_into().unwrap()) as usize;
        let nt = rd32(0x3c);
        let sections = nt + 24 + rd16(nt + 20);
        let offset = |rva: usize| {
            (0..rd16(nt + 6)).map(|i| sections + 40 * i).find_map(|h| {
                let (va, size, raw) = (rd32(h + 12), rd32(h + 16), rd32(h + 20));
                (rva >= va && rva < va + size).then(|| rva - va + raw)
            })
        };
        for s in SITES.iter().chain(&CALLED) {
            let o = offset(patch::rva(s.address)).unwrap_or_else(|| panic!("{}: not in the file", s.name));
            assert_eq!(patch::as_known(s.address, &file[o..o + s.expected.len()]), s.expected, "{}", s.name);
            assert!(s.expected.len() >= 14 && s.copy.1 <= s.expected.len() && s.resume >= s.copy.1, "{}", s.name);
        }
    }

    /// Les GameCore de la 1.0.12.58 (2023-11-11 et 2024-06-26, dans `binaires_jeu`) ont le code de
    /// référence aux mêmes adresses : chaque site y a ses octets attendus, sans traduction (test
    /// sauté sans eux).
    #[test]
    fn sites_match_gamecores_58() {
        let mut seen = 0;
        for dir in ["1.0.12.58", "1.0.12.58_gamecore_2024-06-26"] {
            let path = format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/{}/GameCore_XP2_FinalRelease.dll"), dir);
            let Ok(file) = std::fs::read(&path) else { continue };
            seen += 1;
            let rd32 = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap()) as usize;
            let rd16 = |o: usize| u16::from_le_bytes(file[o..o + 2].try_into().unwrap()) as usize;
            let nt = rd32(0x3c);
            assert!(matches!(rd32(nt + 8), 0x654e_cd4e | 0x667c_6f5b), "{path}: not a 1.0.12.58 GameCore");
            let sections = nt + 24 + rd16(nt + 20);
            let offset = |rva: usize| {
                (0..rd16(nt + 6)).map(|i| sections + 40 * i).find_map(|h| {
                    let (va, size, raw) = (rd32(h + 12), rd32(h + 16), rd32(h + 20));
                    (rva >= va && rva < va + size).then(|| rva - va + raw)
                })
            };
            for s in SITES.iter().chain(&CALLED) {
                let o = offset((s.address - patch::IMAGE_BASE) as usize).unwrap_or_else(|| panic!("{path}: {}", s.name));
                assert_eq!(&file[o..o + s.expected.len()], s.expected, "{path}: {}", s.name);
            }
        }
        if seen == 0 {
            eprintln!("no 1.0.12.58 GameCore, test skipped");
        }
    }

    // Cases factices : les fiches sont {numéro..., +0x28 chacune}, la vtable donne et rend comme le jeu.
    thread_local! {
        static POOL: std::cell::RefCell<Vec<[u8; 0x20]>> = const { std::cell::RefCell::new(Vec::new()) };
        static FREED: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
        static MASKS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    unsafe extern "system-unwind" fn fake_record(plot: usize) -> usize {
        let n: u16 = rd(plot + PLOT_RECORD);
        POOL.with_borrow_mut(|p| {
            let i = if (n as usize) < p.len() { n as usize } else { 0 };
            p[i].as_mut_ptr() as usize
        })
    }
    unsafe extern "system-unwind" fn fake_release(plot: usize) -> usize {
        FREED.with_borrow_mut(|f| f.push(rd(plot + PLOT_RECORD)));
        wr(plot + PLOT_RECORD, 0u16);
        0
    }
    unsafe extern "system-unwind" fn fake_domains(_: usize, plot: usize) {
        MASKS.with_borrow_mut(|m| m.push(plot));
    }
    fn fiche(city: u32, district: u32, player: u8, wonder: u16, mask: u16, territory: u32) -> [u8; 0x20] {
        let mut f = [0u8; 0x20];
        f[0x08..0x0c].copy_from_slice(&city.to_le_bytes());
        f[0x10..0x14].copy_from_slice(&district.to_le_bytes());
        f[0x14..0x16].copy_from_slice(&mask.to_le_bytes());
        f[0x18..0x1c].copy_from_slice(&territory.to_le_bytes());
        f[0x1c] = player;
        f[0x1e..0x20].copy_from_slice(&wonder.to_le_bytes());
        f
    }

    /// Une case relue garde sa fiche, son masque et son territoire ; le masque n'est recalculé que si
    /// son quartier, son joueur ou sa merveille ont changé.
    #[test]
    fn plot_records_are_kept() {
        let mut vt = [0usize; 0x20];
        vt[PLOT_VT_RECORD / 8] = fake_record as *const () as usize;
        vt[PLOT_VT_RELEASE / 8] = fake_release as *const () as usize;
        // 0 : commune ; 1 à 3 : anciennes ; 4 à 7 : neuves.
        POOL.with_borrow_mut(|p| {
            *p = vec![
                fiche(0, 0, 0xff, 0xffff, 0, 0),
                fiche(10, 100, 2, 0xffff, 0x17, 9),
                fiche(10, 101, 2, 0xffff, 0x16, 8),
                fiche(11, 102, 3, 0xffff, 0x16, 7),
                fiche(12, 100, 2, 0xffff, 0, 0),
                fiche(10, 0xffff_ffff, 2, 0xffff, 0, 0),
                fiche(13, 103, 4, 0xffff, 0, 0),
                fiche(14, 104, 5, 0xffff, 0, 0),
            ]
        });
        let mut plots = vec![[0u8; PLOT_SIZE]; 7];
        for p in plots.iter_mut() {
            p[..8].copy_from_slice(&(vt.as_ptr() as usize).to_le_bytes());
        }
        let begin = plots.as_mut_ptr() as usize;
        let vec = [begin, begin + 7 * PLOT_SIZE, begin + 7 * PLOT_SIZE];
        let at = |i: usize| begin + i * PLOT_SIZE + PLOT_RECORD;
        unsafe {
            assert!(records_before(vec.as_ptr() as usize).is_empty(), "carte neuve");
            // Gardée ; quartier retiré ; fiche disparue ; nouvelle ; sans fiche ; ancienne inconnue ; ancienne
            // inconnue et disparue.
            let before = [1u16, 2, 3, 0, 0, 99, 98];
            for (i, &r) in before.iter().enumerate() {
                wr(at(i), r);
            }
            assert_eq!(records_before(vec.as_ptr() as usize), before);
            for (i, r) in [4u16, 5, 0, 6, 0, 7, 0].into_iter().enumerate() {
                wr(at(i), r);
            }
            let r = keep_records(vec.as_ptr() as usize, &before, fake_domains);
            assert_eq!(r, Records { kept: 2, masks: 3, released: 1 });
            assert_eq!((0..7).map(|i| rd::<u16>(at(i))).collect::<Vec<_>>(), [1, 2, 0, 6, 0, 7, 0]);
        }
        FREED.with_borrow(|f| assert_eq!(*f, [4, 5, 3]));
        MASKS.with_borrow(|m| assert_eq!(*m, [1, 3, 5].map(|i| begin + i * PLOT_SIZE)));
        POOL.with_borrow(|p| {
            assert_eq!(p[1], fiche(12, 100, 2, 0xffff, 0x17, 9), "données relues, masque et territoire gardés");
            assert_eq!(p[2], fiche(10, 0xffff_ffff, 2, 0xffff, 0x16, 8));
            assert_eq!(p[0], fiche(0, 0, 0xff, 0xffff, 0, 0), "fiche commune intacte");
        });
    }

    unsafe extern "system-unwind" fn fake_clear(props: usize, except: usize) -> usize {
        assert_eq!(except, 0, "tout vider");
        wr(props + PROPERTIES_COUNT, 0u32);
        0
    }

    /// Les propriétés d'une case sont vidées avant la relecture ; celles que l'hôte n'a pas restent vides.
    #[test]
    fn plot_properties_are_cleared() {
        let mut vt = [0usize; 0x30];
        vt[PROPERTIES_VT_CLEAR / 8] = fake_clear as *const () as usize;
        let mut props = vec![[0u8; 0x58]; 3];
        for (p, n) in props.iter_mut().zip([2u32, 0, 1]) {
            p[..8].copy_from_slice(&(vt.as_ptr() as usize).to_le_bytes());
            p[0x50..0x54].copy_from_slice(&n.to_le_bytes());
        }
        let at = |p: &mut [u8; 0x58]| p.as_mut_ptr() as usize;
        let addrs: Vec<usize> = props.iter_mut().map(at).collect();
        // Sans propriétés ; deux ; vides ; une.
        let mut plots = vec![[0u8; PLOT_SIZE]; 4];
        for (plot, a) in plots.iter_mut().skip(1).zip(&addrs) {
            plot[PLOT_PROPERTIES..PLOT_PROPERTIES + 8].copy_from_slice(&a.to_le_bytes());
        }
        let begin = plots.as_mut_ptr() as usize;
        let vec = [begin, begin + 4 * PLOT_SIZE, begin + 4 * PLOT_SIZE];
        unsafe {
            let cleared = clear_properties(vec.as_ptr() as usize);
            assert_eq!(cleared, [1, 3]);
            assert!(addrs.iter().all(|&a| rd::<u32>(a + PROPERTIES_COUNT) == 0));
            // L'hôte en a écrit pour la case 1, pas pour la 3.
            wr(addrs[0] + PROPERTIES_COUNT, 3u32);
            assert_eq!(properties_left_empty(vec.as_ptr() as usize, &cleared), 1);
        }
    }

    /// Une case se lit dans les cases découvertes ligne par ligne ; hors de la carte, rien. L'entrée
    /// oubliée reprend ce qu'avait l'entrée neuve, et garde sa case et ses notes.
    #[test]
    fn city_plot_evaluation_is_forgotten() {
        // Carte 4 x 3 : seule (2, 1) est découverte.
        let mut revealed = [0u8; 12];
        revealed[1 * 4 + 2] = 1;
        let mut visibility = [0u8; 0x150];
        visibility[VISIBILITY_WIDTH..VISIBILITY_WIDTH + 4].copy_from_slice(&4i32.to_le_bytes());
        let data = revealed.as_ptr() as usize;
        visibility[VISIBILITY_REVEALED..VISIBILITY_REVEALED + 8].copy_from_slice(&data.to_le_bytes());
        let n = VISIBILITY_REVEALED + BYTES_COUNT;
        visibility[n..n + 4].copy_from_slice(&12u32.to_le_bytes());
        let v = visibility.as_ptr() as usize;
        unsafe {
            assert_eq!(revealed_in(v, 2, 1), Some(true));
            assert_eq!(revealed_in(v, 1, 2), Some(false));
            assert_eq!(revealed_in(v, 4, 0), None, "au-delà de la largeur");
            assert_eq!(revealed_in(v, 0, 3), None, "au-delà de la hauteur");
            assert_eq!(revealed_in(v, -1, 0), None);
        }
        // Entrée jugée : ressource 3, caractéristique 5, tous ses drapeaux posés.
        let mut entry = [0u8; 0x78];
        entry[ENTRY_RESOURCE..ENTRY_RESOURCE + 4].copy_from_slice(&3i32.to_le_bytes());
        entry[ENTRY_FEATURE..ENTRY_FEATURE + 4].copy_from_slice(&5i32.to_le_bytes());
        entry[0x08..0x10].copy_from_slice(&[1, 0, 0, 0, 2, 0, 0, 0]);
        entry[0x20..0x28].copy_from_slice(&0x1234usize.to_le_bytes());
        entry[ENTRY_FLAGS..ENTRY_FLAGS + ENTRY_FLAGS_LEN].fill(1);
        entry[ENTRY_X..ENTRY_X + 4].copy_from_slice(&1i32.to_le_bytes());
        entry[ENTRY_Y..ENTRY_Y + 4].copy_from_slice(&2i32.to_le_bytes());
        let before = entry;
        unsafe { forget_plot(entry.as_mut_ptr() as usize) };
        assert_eq!(&entry[ENTRY_RESOURCE..ENTRY_FEATURE + 4], &[0xFF; 8]);
        assert!(entry[ENTRY_FLAGS..ENTRY_FLAGS + ENTRY_FLAGS_LEN].iter().all(|&b| b == 0));
        assert_eq!(entry[ENTRY_SEEN], 0);
        assert_eq!(&entry[0x08..ENTRY_FLAGS], &before[0x08..ENTRY_FLAGS]);
        assert_eq!(&entry[ENTRY_FLAGS + ENTRY_FLAGS_LEN..], &before[ENTRY_FLAGS + ENTRY_FLAGS_LEN..]);
    }

    /// Les couches relues prennent l'ordre de l'hôte et gardent leur adresse ; une couche vide que
    /// l'hôte n'a pas est libérée, une pleine est gardée à la fin, le vecteur agrandi pour elle.
    #[test]
    fn map_layers_follow_the_host() {
        // Une case pleine, une vide ; couches 2 x 1.
        let full = {
            let mut c = [0u8; 0x68];
            c[CELL_UNITS] = 1;
            c
        };
        let empty = [0u8; 0x68];
        let cells_full = [full.as_ptr() as usize, 0];
        let cells_empty = [empty.as_ptr() as usize, 0];
        let layer = |tag: u8, cells: usize| {
            let mut l = [0u8; LAYER_SIZE];
            l[0] = 2;
            l[4] = 1;
            l[8] = tag;
            l[LAYER_CELLS..LAYER_CELLS + 8].copy_from_slice(&cells.to_le_bytes());
            l
        };
        // Client : 0, 7, 9 (vide), 3 (pleine). Lues : 7, 0, 5.
        let mut old = [layer(10, 0), layer(17, 0), layer(19, cells_empty.as_ptr() as usize), layer(13, cells_full.as_ptr() as usize)];
        let mut fresh = [layer(27, 0), layer(20, 0), layer(25, 0)];
        let o: Vec<usize> = old.iter_mut().map(|l| l.as_mut_ptr() as usize).collect();
        let f: Vec<usize> = fresh.iter_mut().map(|l| l.as_mut_ptr() as usize).collect();
        let mut pairs = vec![[0u8; LAYER_PAIR]; 4];
        let mut bigger = vec![[0u8; LAYER_PAIR]; 8];
        let mut value = [0u8; 0xa0];
        let v = value.as_mut_ptr() as usize;
        let dropped = std::cell::RefCell::new(Vec::new());
        let grown = std::cell::RefCell::new(Vec::new());
        unsafe {
            let p = pairs.as_mut_ptr() as usize;
            for (i, (k, l)) in [0u32, 7, 9, 3].into_iter().zip(&o).enumerate() {
                wr(p + i * LAYER_PAIR, k);
                wr(p + i * LAYER_PAIR + 8, *l);
            }
            wr(v + LAYERS, p);
            wr(v + LAYERS_CAPACITY, 3u32);
            wr(v + LAYERS_COUNT, 4u32);
            let taken = take_layers(v);
            assert_eq!(taken, [(0, o[0]), (7, o[1]), (9, o[2]), (3, o[3])]);
            assert_eq!(rd::<u32>(v + LAYERS_COUNT), 0);
            for (i, (k, l)) in [7u32, 0, 5].into_iter().zip(&f).enumerate() {
                wr(p + i * LAYER_PAIR, k);
                wr(p + i * LAYER_PAIR + 8, *l);
            }
            wr(v + LAYERS_COUNT, 3u32);
            let big = bigger.as_mut_ptr() as usize;
            let r = give_layers(
                v,
                &taken,
                |l| dropped.borrow_mut().push(l),
                |vec, n| {
                    grown.borrow_mut().push(n);
                    for i in 0..3 * LAYER_PAIR {
                        wr(big + i, rd::<u8>(rd::<usize>(vec) + i));
                    }
                    wr(vec, big);
                    wr(vec + 8, 8u32);
                },
            );
            assert_eq!(r, Layers { kept: 2, moved: true, dropped: 1, extra: 1 });
            let got: Vec<(u32, usize)> =
                (0..rd::<u32>(v + LAYERS_COUNT) as usize).map(|i| (rd(big + i * LAYER_PAIR), rd(big + i * LAYER_PAIR + 8))).collect();
            assert_eq!(got, [(7, o[1]), (0, o[0]), (5, f[2]), (3, o[3])]);
        }
        assert_eq!(*dropped.borrow(), [f[0], f[1], o[2]]);
        assert_eq!(*grown.borrow(), [4]);
        assert_eq!((old[1][8], old[0][8], fresh[0][8], fresh[1][8]), (27, 20, 17, 10), "contenus échangés");
    }

    unsafe extern "system-unwind" fn fake_copy(from: usize, to: usize) -> usize {
        wr(to, rd::<[usize; 2]>(from));
        to
    }
    unsafe extern "system-unwind" fn fake_delete(_: usize, heap: u8) {
        assert_eq!(heap, 0, "copie dans sa place");
        FREED.with_borrow_mut(|f| f.push(0xffff));
    }

    /// Les régions relues reçoivent la fonction de celles qu'elles remplacent.
    #[test]
    fn settle_regions_keep_their_scorer() {
        let mut vt = [0usize; 8];
        vt[SCORER_VT_COPY / 8] = fake_copy as *const () as usize;
        vt[SCORER_VT_DELETE / 8] = fake_delete as *const () as usize;
        let mut regions = vec![[0u8; REGION_SIZE]; 3];
        let begin = regions.as_mut_ptr() as usize;
        let mut vec = [begin, 0, 3];
        vec[2] = 3;
        let list = vec.as_ptr() as usize;
        let mut place = Place([0; 7]);
        unsafe {
            assert_eq!(scorer_of(list, &mut place), 0, "régions sans fonction");
            let region = begin + REGION_SIZE;
            wr(region + REGION_PLACE, [vt.as_ptr() as usize, 0xabcd]);
            wr(region + REGION_SCORER, region + REGION_PLACE);
            let scorer = scorer_of(list, &mut place);
            assert_eq!(scorer, place.0.as_ptr() as usize);
            // La relecture refait les régions, sans fonction.
            wr(region + REGION_PLACE, [0usize; 2]);
            wr(region + REGION_SCORER, 0usize);
            assert_eq!(give_scorer(list, scorer, &place), 3);
            for i in 0..3 {
                let region = begin + i * REGION_SIZE;
                assert_eq!(rd::<usize>(region + REGION_SCORER), region + REGION_PLACE);
                assert_eq!(rd::<[usize; 2]>(region + REGION_PLACE), [vt.as_ptr() as usize, 0xabcd]);
            }
        }
        FREED.with_borrow(|f| assert_eq!(*f, [0xffff]));
    }

    thread_local! {
        static ADDS: std::cell::RefCell<Vec<(usize, usize, i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    unsafe extern "system-unwind" fn fake_add(table: usize, list: usize, n: i32, arg: i32) {
        ADDS.with_borrow_mut(|a| a.push((table, list, n, arg)));
    }
    unsafe extern "system-unwind" fn fake_add_plots(table: usize, list: usize, n: i32, arg: i32) {
        ADDS.with_borrow_mut(|a| a.push((table | 1 << 60, list, n, arg)));
    }

    /// Le planificateur relu reçoit les listes activées de l'IA de son joueur, dans leur ordre et comme
    /// leur activation ; rien pour une IA neuve (chargement).
    #[test]
    fn city_planner_gets_its_active_lists_again() {
        let mut ai = vec![0u8; 0x500];
        let mut planner = [0u8; 0x70];
        let base = 0x1000_0000;
        let ai_at = ai.as_mut_ptr() as usize;
        let at = planner.as_mut_ptr() as usize;
        unsafe {
            assert_eq!(add_active_lists(at, base, fake_add, fake_add_plots), 0, "sans joueur");
            wr(at + PLANNER_AI, ai_at);
            wr(ai_at + AI_LIST_ARG, 9i32);
            // IA neuve : chaque place libre.
            let fresh = [-1i32; 4];
            wr(ai_at + AI_ACTIVE_LISTS + VAR_VALUE, [fresh.as_ptr() as usize, 4, 4]);
            assert_eq!(add_active_lists(at, base, fake_add, fake_add_plots), 0, "IA neuve");
            let active = [12i32, 3, -1, -1];
            wr(ai_at + AI_ACTIVE_LISTS + VAR_VALUE, [active.as_ptr() as usize, 4, 4]);
            assert_eq!(add_active_lists(at, base, fake_add, fake_add_plots), 2);
        }
        let plots = (base + PLANNER_PLOTS.1) | 1 << 60;
        let each = |n: i32| {
            [
                (base + 0x1168, at + 0x28, n, 9),
                (base + 0x1310, at + 0x40, n, 9),
                (base + 0x27b0, at + 0x58, n, 9),
                (plots, at + PLANNER_PLOTS.0, n, 9),
            ]
        };
        ADDS.with_borrow(|a| assert_eq!(*a, [each(12), each(3)].concat()));
    }

    /// Un planificateur ou un gestionnaire de victoire en service (une IA, une table non vide) garde ce
    /// que sa mise en place a rempli quand un delta le relit pour la même IA ; un objet neuf n'est pas
    /// en service, et la remise à neuf d'un autre objet ou pour une autre IA n'est pas sautée.
    #[test]
    fn objects_in_service_keep_their_tables() {
        let mut planner = [0u8; 0x70];
        let mut manager = [0u8; 0xc0];
        let (p, m) = (planner.as_mut_ptr() as usize, manager.as_mut_ptr() as usize);
        unsafe {
            assert_eq!(in_service(p, PLANNER_AI, PLANNER_PLOTS_COUNT), 0, "neuf");
            wr(p + PLANNER_AI, 0x5000usize);
            assert_eq!(in_service(p, PLANNER_AI, PLANNER_PLOTS_COUNT), 0, "table des cases vide");
            wr(p + PLANNER_PLOTS_COUNT, 12u32);
            assert_eq!(in_service(p, PLANNER_AI, PLANNER_PLOTS_COUNT), 0x5000);
            wr(m + VICTORY_AI, 0x6000usize);
            assert_eq!(in_service(m, VICTORY_AI, VICTORY_LIST_COUNT), 0, "liste vide");
            wr(m + VICTORY_LIST_COUNT, 30u32);
            assert_eq!(in_service(m, VICTORY_AI, VICTORY_LIST_COUNT), 0x6000);
        }
        // Lecture d'un objet neuf : rien n'est sauté.
        keep_during_read(p, 0);
        assert!(!skip_reset(p, 0));
        assert!(!reset_skipped());
        // Lecture du planificateur en service : sa seule remise à neuf, pour la même IA, est sautée.
        keep_during_read(p, 0x5000);
        assert!(!skip_reset(p, 0x7000), "autre IA");
        assert!(!skip_reset(m, 0x5000), "autre objet");
        assert!(skip_reset(p, 0x5000));
        assert!(reset_skipped());
        assert!(!skip_reset(p, 0x5000), "après la lecture");
        assert!(!reset_skipped());
    }

    /// Le gestionnaire de victoire relu reçoit de même les listes activées, dans sa seule liste.
    #[test]
    fn victory_manager_gets_its_active_lists_again() {
        let mut ai = vec![0u8; 0x500];
        let mut manager = [0u8; 0xc0];
        let base = 0x2000_0000;
        let ai_at = ai.as_mut_ptr() as usize;
        let at = manager.as_mut_ptr() as usize;
        ADDS.with_borrow_mut(|a| a.clear());
        unsafe {
            assert_eq!(add_victory_lists(at, base, fake_add), 0, "sans joueur");
            wr(at + VICTORY_AI, ai_at);
            wr(ai_at + AI_LIST_ARG, 7i32);
            let fresh = [-1i32; 3];
            wr(ai_at + AI_ACTIVE_LISTS + VAR_VALUE, [fresh.as_ptr() as usize, 3, 3]);
            assert_eq!(add_victory_lists(at, base, fake_add), 0, "IA neuve");
            let active = [-1i32, 5, 8];
            wr(ai_at + AI_ACTIVE_LISTS + VAR_VALUE, [active.as_ptr() as usize, 3, 3]);
            assert_eq!(add_victory_lists(at, base, fake_add), 2);
        }
        ADDS.with_borrow(|a| assert_eq!(*a, [(base + 0x3348, at + 0xa8, 5, 7), (base + 0x3348, at + 0xa8, 8, 7)]));
    }

    thread_local! {
        static PURSUITS: std::cell::RefCell<Vec<(usize, usize, u8, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Comme le jeu : la mise en route ajoute 5 aux poids de la victoire et note le tour ; l'arrêt les retire.
    unsafe extern "system-unwind" fn fake_pursuit(manager: usize, victory: usize, announce: u8, on: bool) {
        PURSUITS.with_borrow_mut(|p| p.push((manager, victory, announce, on)));
        for cell in victory_cells(manager, victory) {
            wr(cell, rd::<i32>(cell) + if on { 5 } else { -5 });
        }
    }
    unsafe extern "system-unwind" fn fake_on(manager: usize, victory: usize, announce: u8) {
        fake_pursuit(manager, victory, announce, true)
    }
    unsafe extern "system-unwind" fn fake_off(manager: usize, victory: usize, announce: u8) {
        fake_pursuit(manager, victory, announce, false)
    }

    /// Une victoire que la relecture met en route ou arrête l'est par le jeu, sans annonce ; les cases
    /// que l'appel écrit dans le gestionnaire gardent les valeurs lues.
    #[test]
    fn victory_pursuits_follow_the_read() {
        let mut manager = [0u8; 0x100];
        let (mut flags, mut turns, mut w50, mut wd8) = ([0u8; 3], [100i32; 3], [10i32; 4], [20i32; 4]);
        let at = manager.as_mut_ptr() as usize;
        // Cibles des entrées (numéro en +0x14), entrées (+0x50, +0x58), victoires (numéro, entrées).
        let mut targets = [[0u8; 0x18]; 4];
        for (k, t) in targets.iter_mut().enumerate() {
            t[0x14] = k as u8;
        }
        let tp = |k: usize| targets[k].as_ptr() as usize;
        let mut entries = [[0u8; 0x60]; 2];
        let mut victories = [[0u8; 0x80]; 3];
        unsafe {
            let e0 = entries[0].as_mut_ptr() as usize;
            wr(e0 + 0x50, tp(1));
            wr(e0 + 0x58, tp(2));
            let e1 = entries[1].as_mut_ptr() as usize;
            wr(e1 + 0x58, tp(3));
            let list = [e0, e1];
            for (k, v) in victories.iter_mut().enumerate() {
                let v = v.as_mut_ptr() as usize;
                wr::<u32>(v + VICTORY_ID, k as u32);
                if k > 0 {
                    wr(v + VICTORY_ENTRIES, [list.as_ptr() as usize, list.as_ptr() as usize + 8 * k]);
                }
            }
            wr(at + VICTORY_PURSUED, flags.as_mut_ptr() as usize);
            wr(at + VICTORY_TURN, turns.as_mut_ptr() as usize);
            wr(at + 0xc0, w50.as_mut_ptr() as usize);
            wr(at + 0xd8, wd8.as_mut_ptr() as usize);
            let all: Vec<usize> = victories.iter().map(|v| v.as_ptr() as usize).collect();
            assert_eq!(victory_cells(at, all[0]), [turns.as_ptr() as usize]);
            assert_eq!(victory_cells(at, all[2]).len(), 4, "turn, 1 and 2 of the first entry, 3 of the second");
            PURSUITS.with_borrow_mut(|p| p.clear());
            // Avant : victoires 0 et 1 poursuivies ; la relecture arrête la 1 et met en route la 2.
            let before = [1u8, 1, 0];
            flags = [1, 0, 1];
            let read = (turns, w50, wd8);
            assert_eq!(follow_victories(at, &all, &before, fake_on, fake_off), (1, 1));
            assert_eq!((turns, w50, wd8), read, "the manager keeps what was read");
            assert_eq!(flags, [1, 0, 1]);
            PURSUITS.with_borrow(|p| assert_eq!(*p, [(at, all[1], 0, false), (at, all[2], 0, true)]));
            // Rien de changé : aucun appel.
            assert_eq!(follow_victories(at, &all, &flags.clone(), fake_on, fake_off), (0, 0));
        }
    }

    /// Le relais saute au trampoline quand l'octet de décision est nul, à la reprise sinon.
    #[test]
    fn relay_layout() {
        let mut page = vec![0u8; 0x40];
        unsafe { build_relay(page.as_mut_ptr() as usize, 0x1111, 0x2222) };
        // cmp byte [rip+0x29],0 -> +0x30 ; jne +6 -> +0x0f
        assert_eq!(&page[..9], &[0x80, 0x3D, 0x29, 0, 0, 0, 0x00, 0x75, 0x06]);
        assert_eq!(i32::from_le_bytes(page[0x0b..0x0f].try_into().unwrap()) + 0x0f, 0x20);
        assert_eq!(i32::from_le_bytes(page[0x11..0x15].try_into().unwrap()) + 0x15, 0x28);
        assert_eq!(u64::from_le_bytes(page[0x20..0x28].try_into().unwrap()), 0x1111);
        assert_eq!(u64::from_le_bytes(page[0x28..0x30].try_into().unwrap()), 0x2222);
        assert_eq!(page[0x30], 0);
    }

    /// Le relais des équipes refait l'épilogue du rappel, puis saute au détour.
    #[test]
    fn teams_relay_layout() {
        let mut page = vec![0u8; RELAY_TEAMS + 0x18];
        unsafe { build_relay(page.as_mut_ptr() as usize, 0x1111, 0x2222) };
        unsafe { build_teams_relay(page.as_mut_ptr() as usize + RELAY_TEAMS, 0x3333) };
        assert!(RELAY_TEAMS > RELAY_KEEP, "après l'octet de décision");
        let t = &page[RELAY_TEAMS..];
        // mov rcx,rax ; add rsp,0x20 ; pop rbx ; jmp [rip+2] -> +0x10
        assert_eq!(&t[..0x0e], &[0x48, 0x8B, 0xC8, 0x48, 0x83, 0xC4, 0x20, 0x5B, 0xFF, 0x25, 0x02, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(t[0x10..0x18].try_into().unwrap()), 0x3333);
        assert_eq!(page[RELAY_KEEP], 0, "octet de décision intact");
    }

    thread_local! {
        static FREED_LISTS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    unsafe extern "C" fn fake_free(p: usize) {
        FREED_LISTS.with_borrow_mut(|f| f.push(p));
    }

    /// Les entrées relues reprennent le joueur et les listes de l'entrée de même technologie, au même
    /// rang ou ailleurs ; une liste sans entrée est libérée, une entrée qui a déjà les siennes les garde.
    #[test]
    fn research_tree_keeps_its_lists() {
        let entry = |tech: u32, player: usize, lists: [usize; 2]| {
            let mut e = [0u8; TREE_ENTRY_SIZE];
            e[TREE_TECH..TREE_TECH + 4].copy_from_slice(&tech.to_le_bytes());
            e[TREE_PLAYER..TREE_PLAYER + 8].copy_from_slice(&player.to_le_bytes());
            for (o, l) in TREE_LISTS.iter().zip(lists) {
                e[*o..*o + 8].copy_from_slice(&l.to_le_bytes());
                e[*o + 8..*o + 12].copy_from_slice(&(l as u32 & 0xff).to_le_bytes());
                e[*o + 0x10..*o + 0x14].copy_from_slice(&(l as u32 & 0xf).to_le_bytes());
            }
            e
        };
        let mut entries = vec![entry(7, 0x50, [0x1001, 0x1002]), entry(8, 0x50, [0x2001, 0]), entry(9, 0x50, [0x3001, 0x3002])];
        let begin = entries.as_mut_ptr() as usize;
        let vec = [begin, 0, 3];
        let list = |i: usize, k: usize| unsafe { rd::<[u8; LIST_SIZE]>(begin + i * TREE_ENTRY_SIZE + TREE_LISTS[k]) };
        unsafe {
            let kept = take_unlocks(vec.as_ptr() as usize);
            assert_eq!(kept.len(), 3);
            assert!((0..3).all(|i| list(i, 0) == [0; LIST_SIZE] && list(i, 1) == [0; LIST_SIZE]), "rien à libérer pour la lecture");
            // Relues : 8 au premier rang, 7 au deuxième, 10 sans entrée en place, puis 9 qui a déjà ses listes.
            entries[0] = entry(8, 0, [0, 0]);
            entries[1] = entry(7, 0, [0, 0]);
            entries[2] = entry(10, 0, [0, 0]);
            entries.push(entry(9, 0, [0x4001, 0]));
            let begin = entries.as_mut_ptr() as usize;
            let vec = [begin, 0, 4];
            assert_eq!(give_unlocks(vec.as_ptr() as usize, kept, fake_free), (2, 2));
            let at = |i: usize| begin + i * TREE_ENTRY_SIZE;
            assert_eq!(rd::<usize>(at(0) + TREE_LISTS[0]), 0x2001);
            assert_eq!(rd::<u32>(at(0) + TREE_LISTS[0] + 8), 0x01);
            assert_eq!(rd::<usize>(at(0) + TREE_PLAYER), 0x50);
            assert_eq!((rd::<usize>(at(1) + TREE_LISTS[0]), rd::<usize>(at(1) + TREE_LISTS[1])), (0x1001, 0x1002));
            assert_eq!((rd::<usize>(at(2) + TREE_LISTS[0]), rd::<usize>(at(2) + TREE_PLAYER)), (0, 0), "technologie sans entrée en place");
            assert_eq!(rd::<usize>(at(3) + TREE_LISTS[0]), 0x4001, "listes de la relue gardées");
        }
        FREED_LISTS.with_borrow(|f| assert_eq!(*f, [0x3001, 0x3002]));
    }

    /// Chaque équipe relue reçoit le joueur et la définition de même rang ; sans joueur, rien.
    #[test]
    fn operation_teams_are_linked() {
        let defs = vec![[0u8; OP_DEF_SIZE]; 2];
        let mut teams = vec![[0xAAu8; OP_TEAM_SIZE]; 3];
        let mut op = vec![0u8; 0x170];
        let at = op.as_mut_ptr() as usize;
        let (d, t) = (defs.as_ptr() as usize, teams.as_mut_ptr() as usize);
        unsafe {
            wr(at + OP_DEFS, d);
            wr(at + OP_DEF_COUNT, 2u32);
            wr(at + OP_TEAMS, t);
            wr(at + OP_TEAM_COUNT, 3u32);
            assert_eq!(link_teams(at), None, "opération sans joueur");
            assert_eq!(rd::<usize>(t), 0xAAAA_AAAA_AAAA_AAAA);
            wr(at + OP_PLAYER, 0x1234usize);
            assert_eq!(link_teams(at), Some(2), "plus d'équipes que de définitions : comme le chargement");
            for i in 0..2 {
                assert_eq!(rd::<usize>(t + i * OP_TEAM_SIZE), 0x1234);
                assert_eq!(rd::<usize>(t + i * OP_TEAM_SIZE + 8), d + i * OP_DEF_SIZE);
                assert_eq!(rd::<u8>(t + i * OP_TEAM_SIZE + 0x10), 0xAA, "données relues intactes");
            }
            assert_eq!(rd::<usize>(t + 2 * OP_TEAM_SIZE), 0xAAAA_AAAA_AAAA_AAAA);
        }
    }

    /// Seule la variable des cases découvertes de la visibilité du joueur est suivie : une autre
    /// variable de la même classe, ailleurs dans cette visibilité ou dans un autre objet, ne l'est pas.
    #[test]
    fn only_the_players_revealed_plots_are_followed() {
        let visibility = vec![0u8; 0x200];
        let v = visibility.as_ptr() as usize;
        let revealed = v + VISIBILITY_REVEALED - VAR_VALUE;
        assert_eq!(revealed - v, 0x128, "constructeur de Visibility::Instance");
        assert!(is_revealed_of(revealed, v));
        assert!(!is_revealed_of(revealed + 0x28, v), "autre variable de la visibilité");
        let other = vec![0u8; 0x200];
        assert!(!is_revealed_of(other.as_ptr() as usize + 0x128, v), "même place dans un autre objet");
        assert!(!is_revealed_of(revealed, 0), "joueur sans visibilité");
    }
}
