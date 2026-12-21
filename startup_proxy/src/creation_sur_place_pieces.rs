//! Les pièces de GameCore dont se sert `creation_sur_place.rs` : les fonctions de création et de
//! destruction de la fabrique d'archives, celles qu'elles appellent et celles du chargement d'une
//! partie, trouvées par motif et vérifiées octet par octet (test `pieces_in_installed_gamecore`).

use super::*;
use crate::archives::{noeuds, texte};
use crate::motifs::module_de;
use std::collections::HashMap;
use std::sync::Mutex;

// ------------------------------------------------------------------ GameCore

// Fonctions de la fabrique, en entier : seuls leurs rel32 et leurs adresses relatives sont libres.
const TREE_CREATE: &str = "48 89 5C 24 10 48 89 74 24 18 57 48 83 EC 20 48 8B 01 48 8B F2 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? \
     8B 54 24 34 48 8B B8 A8 06 00 00 48 8D 8F 50 03 00 00 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 2D 48 8B D6 48 8B C8 E8 ?? ?? ?? ?? \
     48 8B CB 48 89 BB 28 02 00 00 E8 ?? ?? ?? ?? 48 8B C3 48 8B 5C 24 38 48 8B 74 24 40 48 83 C4 20 5F C3";
const TREE_DESTROY: &str = "48 83 EC 28 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 A8 06 00 00 48 81 C1 50 03 00 00 \
     83 FA FF 74 47 4C 8B 11 48 8B 41 08 49 2B C2 44 0F B7 CA 45 8B C1 48 C1 F8 03 41 C1 E8 03 44 3B C0 73 29 42 8D 04 C5 00 00 00 00 \
     44 2B C8 41 8B C0 4F 8B 04 C2 4F 8D 0C 49 4B 83 3C C8 00 74 0C E8 ?? ?? ?? ?? B0 01 48 83 C4 28 C3";
const OPERATION_CREATE: &str = "48 89 5C 24 10 57 48 83 EC 20 48 8B 01 48 8B FA 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 80 06 00 00 \
     48 81 C1 B8 01 00 00 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 21 48 8B D7 48 8B C8 E8 ?? ?? ?? ?? 48 8B CB E8 ?? ?? ?? ?? 48 8B C3";
const OPERATION_DESTROY: &str = "48 83 EC 28 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 80 06 00 00 48 81 C1 B8 01 00 00 \
     83 FA FF 74 47 4C 8B 11 48 8B 41 08 49 2B C2 44 0F B7 CA 45 8B C1 48 C1 F8 03 41 C1 E8 03 44 3B C0 73 29 42 8D 04 C5 00 00 00 00 \
     44 2B C8 41 8B C0 4F 8B 04 C2 4F 8D 0C 49 4B 83 3C C8 00 74 0C E8 ?? ?? ?? ?? B0 01 48 83 C4 28 C3";
const CONTRACT_CREATE: &str = "48 89 6C 24 18 48 89 74 24 20 57 48 83 EC 20 48 8B 01 48 8B F2 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? \
     48 8B E8 48 8B 89 50 02 00 00 48 81 C1 68 01 00 00 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B C8 C1 EA 10 E8 ?? ?? ?? ?? 48 8B F8 48 85 C0 74 39 \
     48 8B D6 48 89 5C 24 38 48 8D 48 08 E8 ?? ?? ?? ?? 48 8B 8D B0 06 00 00 48 8B D7 E8 ?? ?? ?? ?? 48 8B 5C 24 38 48 8D 47 08";
const CONTRACT_DESTROY: &str = "48 83 EC 28 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 0F B7 54 24 34 48 8B 88 B0 06 00 00 E8 ?? ?? ?? ?? \
     48 85 C0 74 0E 4C 8B 00 BA 01 00 00 00 48 8B C8 41 FF 10 B0 01 48 83 C4 28 C3";
const FORMATION_CREATE: &str = "48 89 5C 24 10 57 48 83 EC 20 48 8B 01 48 8B FA 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 28 07 00 00 \
     E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 21 48 8B D7 48 8B C8 E8 ?? ?? ?? ?? 48 8B CB E8 ?? ?? ?? ?? 48 8B C3";
/// Relie une formation à son joueur et à chaque unité de sa liste (`1801a43a0`).
const FORMATION_LINK: &str = "48 89 5C 24 10 57 48 83 EC 20 0F B7 81 D8 00 00 00 48 8B D9 66 89 44 24 30 B8 2C 00 00 00 66 89 44 24 32 \
     8B 81 A8 00 00 00 89 44 24 34 48 8B 54 24 30 E8 ?? ?? ?? ?? 8B 8B D8 00 00 00 E8 ?? ?? ?? ?? 48 8B BB 58 02 00 00 48 89 83 90 00 00 00 \
     8B 8B 68 02 00 00 48 8D 0C 8F 48 3B F9 74 40 90 48 8B 83 90 00 00 00 8B 17 48 8B 88 C8 06 00 00 E8 ?? ?? ?? ?? 48 85 C0 74 0B \
     48 8B D3 48 8B C8 E8 ?? ?? ?? ??";
const FORMATION_DESTROY: &str = "40 53 48 83 EC 20 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 98 28 07 00 00 48 8B CB E8 ?? ?? ?? ?? \
     48 85 C0 74 13 48 8B D0 48 8B CB E8 ?? ?? ?? ?? B0 01 48 83 C4 20 5B C3";
const UNIT_CREATE: &str = "48 89 74 24 18 57 48 83 EC 20 48 8B 01 48 8B F2 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 C8 06 00 00 \
     E8 ?? ?? ?? ?? 48 8B F8 48 85 C0 74 35 48 8B D6 48 89 5C 24 38 48 8D 48 08 E8 ?? ?? ?? ?? 48 8B CF E8 ?? ?? ?? ?? 48 8B CF E8 ?? ?? ?? ??";
const UNIT_DESTROY: &str = "40 53 48 83 EC 20 48 8B 01 48 89 44 24 30 E8 ?? ?? ?? ?? 48 8D 4C 24 30 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 67 \
     48 89 7C 24 38 8B 3D ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B 40 08 48 8B 48 10 48 B8 39 8E E3 38 8E E3 38 0E 49 2B C8 48 F7 E9 48 C1 FA 04 \
     48 8B C2 48 C1 E8 3F 48 03 D0 3B FA 73 0E 48 8D 0C FF 48 C1 E1 05 4A 8B 0C 01 EB 02 33 C9 48 8B 01 41 83 C9 FF 45 33 C0 48 8B D3 FF 50 60";
const DISTRICT_CREATE: &str = "48 89 5C 24 10 57 48 83 EC 20 48 8B 01 48 8B FA 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 E8 06 00 \
     00 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 21 48 8B D7 48 8B C8 E8 ?? ?? ?? ?? 48 8B CB E8 ?? ?? ?? ?? 48 8B C3 48 8B 5C \
     24 38 48 83 C4 20 5F C3";
const DISTRICT_DESTROY: &str = "40 53 48 83 EC 20 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 48 8D 4C 24 30 48 8B 98 E8 06 00 00 E8 ?? ?? ?? ?? \
     48 85 C0 74 13 48 8B D0 48 8B CB E8 ?? ?? ?? ?? B0 01 48 83 C4 20 5B C3";
const ROUTE_CREATE: &str = "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 8B 1D ?? ?? ?? ?? 48 8B FA 48 8B F1 E8 ?? ?? ?? ?? 4C 8B 48 08 4C 8B 40 \
     10 48 B8 39 8E E3 38 8E E3 38 0E 4D 2B C1 49 F7 E8 48 C1 FA 04 48 8B C2 48 C1 E8 3F 48 03 D0 3B DA 73 0E 48 8D 0C DB \
     48 C1 E1 05 4A 8B 0C 09 EB 02 33 C9 48 81 C1 C0 00 00 00 4C 8B C7 48 8B D6 48 8B 5C 24 30 48 8B 74 24 38 48 83 C4 20 \
     5F E9 ?? ?? ?? ??";
const ROUTE_DESTROY: &str = "48 89 5C 24 08 57 48 83 EC 20 8B 1D ?? ?? ?? ?? 48 8B F9 E8 ?? ?? ?? ?? 4C 8B 40 08 48 8B 50 10 48 B8 39 8E E3 38 8E \
     E3 38 0E 49 2B D0 48 F7 EA 48 C1 FA 04 48 8B C2 48 C1 E8 3F 48 03 D0 3B DA 73 0E 48 8D 0C DB 48 C1 E1 05 4A 8B 0C 01 \
     EB 02 33 C9 48 81 C1 C0 00 00 00 48 8B D7 48 8B 5C 24 30 48 83 C4 20 5F E9 ?? ?? ?? ??";
const CITY_CREATE: &str = "48 89 74 24 18 57 48 83 EC 20 48 8B 01 48 8B F2 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 D0 06 00 00 \
     E8 ?? ?? ?? ?? 48 8B F8 48 85 C0 74 35 48 8B D6 48 89 5C 24 38 48 8D 48 08 E8 ?? ?? ?? ?? 48 8B CF E8 ?? ?? ?? ?? 48 8B CF E8 ?? ?? ?? ?? \
     48 8B 5C 24 38 48 8D 47 08 48 8B 74 24 40 48 83 C4 20 5F C3";
/// La ville, puis son retrait par son gestionnaire, sans notification (`180264c80`, troisième argument 1).
const CITY_DESTROY: &str = "40 53 48 83 EC 20 48 8B 01 48 8D 4C 24 30 48 89 44 24 30 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 25 8B 88 D8 00 00 00 \
     E8 ?? ?? ?? ?? 41 B0 01 48 8B D3 48 8B 88 D0 06 00 00 E8 ?? ?? ?? ?? B0 01 48 83 C4 20 5B C3";
const CITYBUILD_CREATE: &str = "48 89 5C 24 10 57 48 83 EC 20 48 8B 01 48 8B FA 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 50 06 00 00 \
     48 83 C1 60 E8 ?? ?? ?? ?? 48 8B D8 48 85 C0 74 21 48 8B D7 48 8B C8 E8 ?? ?? ?? ?? 48 8B CB E8 ?? ?? ?? ?? 48 8B C3 48 8B 5C 24 38 \
     48 83 C4 20 5F C3";
const CITYBUILD_DESTROY: &str = "48 83 EC 28 48 8B 01 0F BF C8 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 48 8B 88 50 06 00 00 48 83 C1 60 83 FA FF 74 47 \
     4C 8B 11 48 8B 41 08 49 2B C2 44 0F B7 CA 45 8B C1 48 C1 F8 03 41 C1 E8 03 44 3B C0 73 29 42 8D 04 C5 00 00 00 00 44 2B C8 41 8B C0 \
     4F 8B 04 C2 4F 8D 0C 49 4B 83 3C C8 00 74 0C E8 ?? ?? ?? ?? B0 01 48 83 C4 28 C3";
/// Inscription d'une ville et liaison à son `AI::CityBuild`, s'il existe (`180134720`).
const CITY_REGISTER: &str = "40 53 48 83 EC 20 0F B7 81 D8 00 00 00 48 8B D9 66 89 44 24 30 B8 02 00 00 00 66 89 44 24 32 8B 81 A8 00 00 00 \
     48 83 C1 08 89 44 24 34 48 8B 54 24 30 E8 ?? ?? ?? ?? 8B 8B D8 00 00 00 E8 ?? ?? ?? ?? 8B 93 50 02 00 00 48 8B 88 50 06 00 00 \
     E8 ?? ?? ?? ?? 48 89 83 48 19 00 00 48 85 C0 74 07 48 89 98 90 00 00 00 48 83 C4 20 5B C3";
/// Affichage d'une ville et de ses quartiers (`180135550`) : liste des quartiers en `+0xb48`, qui
/// donne leurs numéros en `+8` et leur nombre en `+0x18` de sa valeur (`+0x10`).
const CITY_SHOW: &str = "48 89 5C 24 10 48 89 6C 24 18 48 89 74 24 20 57 48 83 EC 30 0F B7 81 D8 00 00 00 4C 8D 81 C0 00 00 00 66 89 44 24 40 \
     48 8D 54 24 40 8B 81 A8 00 00 00 48 8B E9 BF 02 00 00 00 C7 44 24 20 59 11 5B FA C7 44 24 24 00 00 00 00 40 B6 01 48 8B 4C 24 20 \
     66 89 7C 24 42 89 44 24 44 E8 ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B C0 8B 90 C8 00 00 00 0F AF 95 C4 00 00 00 48 8B 80 20 01 00 00 \
     03 95 C0 00 00 00 3B 50 08 73 12 48 8B 40 10 0F BF 0C 50 66 85 C9 7E 05 44 8B C7 EB 17 49 8B 80 38 01 00 00 45 33 C0 44 38 04 02 \
     41 0F 95 C0 45 85 C0 74 33 0F B7 85 D8 00 00 00 48 8D 54 24 40 66 89 44 24 40 8B 85 A8 00 00 00 48 C7 44 24 20 83 5E 35 1D \
     48 8B 4C 24 20 89 44 24 44 66 89 7C 24 42 E8 ?? ?? ?? ?? 48 8D 8D 60 09 00 00 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? \
     48 8D 8D 48 0B 00 00 E8 ?? ?? ?? ?? 48 8B F8 48 8B 58 08 8B 48 18 48 8D 0C 8B 48 3B D9 74 2E 8B 13 48 8B CF E8 ?? ?? ?? ?? \
     48 85 C0 74 0B 48 8B C8 E8 ?? ?? ?? ?? 40 22 F0 8B 57 18 48 83 C3 04 48 8B 4F 08 48 8D 14 91 48 3B DA 75 D2";
/// Inscription d'un `AI::CityBuild` et liaison à sa ville, qu'il ne vérifie pas (`1803e7dd0`).
const CITYBUILD_REGISTER: &str = "40 53 48 83 EC 20 0F B7 81 C0 00 00 00 48 8B D9 66 89 44 24 30 B8 43 00 00 00 66 89 44 24 32 8B 81 38 01 00 00 \
     89 44 24 34 48 8B 54 24 30 E8 ?? ?? ?? ?? B2 01 C6 83 80 00 00 00 06 48 8B CB E8 ?? ?? ?? ?? 8B 8B C0 00 00 00 E8 ?? ?? ?? ?? \
     8B 93 A8 00 00 00 48 8B 88 D0 06 00 00 E8 ?? ?? ?? ?? 48 89 83 90 00 00 00 48 89 98 48 19 00 00 48 83 C4 20 5B C3";
/// Mise en place d'un `AI::CityBuild` pour sa ville (`1803e64e0`), troisième argument 1 au chargement
/// d'une partie : elle crée ses tables, que la fabrique laisse vides.
const CITYBUILD_INIT: &str = "48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 70 45 0F B6 E0 C6 45 50 00 44 0F B6 45 50 \
     48 8B DA 48 8B F9 48 8D 55 50 48 81 C1 A0 01 00 00 E8 ?? ?? ?? ??";
/// Ce que le chargement d'une partie fait d'un `AI::CityBuild` après sa lecture (`1803e7180`).
const CITYBUILD_LOADED: &str = "40 53 57 41 54 48 83 EC 30 48 8B 81 90 00 00 00 4C 89 74 24 60 4C 89 7C 24 68 4C 8B F9 48 63 98 D8 00 00 00 \
     E8 ?? ?? ?? ?? 48 8B 40 20 4C 8B 34 D8 49 8B CE E8 ?? ?? ?? ?? 45 33 E4 84 C0";
/// Ce que le chargement d'une partie fait d'un `AI::CityBuild` en dernier (`1803e7580`) : relier ses
/// contrats (`+0x140`, `+0x160`), dont la lecture ne garde que le joueur et le numéro.
const CITYBUILD_CONTRACTS: &str = "48 89 5C 24 08 57 48 83 EC 20 48 8B D9 48 81 C1 40 01 00 00 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? \
                                   48 8D 8B 60 01 00 00 E8 ?? ?? ?? ?? 48 8B 18 8B 78 10 48 C1 E7 04 48 03 FB 48 3B DF 74 12 90 48 8B CB E8 ?? ?? ?? ?? \
                                   48 83 C3 10 48 3B DF 75 EF 48 8B 5C 24 30 48 83 C4 20 5F C3";
/// Même chose pour les contrats d'un arbre (`180540410`, `m_managedContracts`, `+0x378`). Elle a le
/// corps de `CONTRACTS_LINK`.
const TREE_CONTRACTS: &str = "48 89 5C 24 08 57 48 83 EC 20 48 81 C1 78 03 00 00 E8 ?? ?? ?? ?? 48 8B 18 8B 78 10 48 C1 E7 04 48 03 FB \
                              48 3B DF 74 11 48 8B CB E8 ?? ?? ?? ?? 48 83 C3 10 48 3B DF 75 EF 48 8B 5C 24 30 48 83 C4 20 5F C3";
/// Corps commun des fonctions qui relient au chargement les contrats d'une variable d'IA (liste de
/// poignées) : celle des arbres et celles des IA d'un joueur, au décalage de la variable près
/// (`CONTRACTS_LINK_VAR`). Chaque poignée passe par `1803fd8b0` (`CONTRACTS_LINK_ONE`), qui ne relie que
/// celles qui n'ont pas de contrat.
const CONTRACTS_LINK: &str = "48 89 5C 24 08 57 48 83 EC 20 48 81 C1 ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 18 8B 78 10 48 C1 E7 04 48 03 FB \
     48 3B DF 74 11 48 8B CB E8 ?? ?? ?? ?? 48 83 C3 10 48 3B DF 75 EF 48 8B 5C 24 30 48 83 C4 20 5F C3";
const CONTRACTS_LINK_VAR: usize = 0x0d;
const CONTRACTS_LINK_ONE: usize = 0x2b;
/// Ce que le chargement d'une partie fait des IA d'un joueur après leur lecture (`1802f9520`) : relier
/// les contrats de ses arbres, de quatre de ses IA (`+0x658`, `+0x660`, `+0x668`, `+0x688`), de ses
/// `AI::CityBuild` et de son IA religieuse, prise dans la liste de la partie (`+0x250`, `+0x3e0`).
const PLAYER_AI_LOADED: &str = "48 89 5C 24 18 57 48 83 EC 20 48 89 6C 24 30 48 8B E9 48 8B 89 98 06 00 00 E8 ?? ?? ?? ?? \
     48 8B 8D A8 06 00 00 E8 ?? ?? ?? ?? 48 8B 8D 58 06 00 00 E8 ?? ?? ?? ?? 48 8B 8D 60 06 00 00 E8 ?? ?? ?? ?? \
     48 8B 8D 68 06 00 00 E8 ?? ?? ?? ?? 48 8B 8D 70 06 00 00 E8 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 8B 95 D8 00 00 00 \
     48 8B 88 50 02 00 00 48 81 C1 E0 03 00 00 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? 48 8B 8D 88 06 00 00 E8 ?? ?? ?? ??";
/// Dans `PLAYER_AI_LOADED` : (champ du joueur, appel de la fonction qui relie les contrats de cette IA).
const PLAYER_AI_LINKS: [(usize, usize); 4] = [(0x658, 0x31), (0x660, 0x3d), (0x668, 0x49), (0x688, 0x89)];
/// Dans `PLAYER_AI_LOADED` : la partie (`mov rax, [rip+...]`), et l'appel qui relie les contrats de l'IA
/// religieuse.
const PLAYER_AI_GAME: usize = 0x5a;
const PLAYER_AI_RELIGIOUS_LINK: usize = 0x7d;
/// Retire une unité de la liste d'une formation (`1801a4450`, `m_kUnitIDList`), sans détruire la
/// formation vidée : c'est le retrait de l'unité (`18034d4e0`) qui la détruit ensuite.
const FORMATION_QUITTER: &str = "48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8B EC 48 83 EC 70 4C 8B E9 44 8B E2 48 81 C1 \
     28 02 00 00 E8 ?? ?? ?? ?? 49 8D 8D 28 02 00 00 48 8B 58 20 E8 ?? ?? ?? ?? 45 33 FF 8B 78 30 48 8B 40 20 45 8D 77 01 \
     4C 89 7D F4 44 89 7D FC 4C 89 7D E8 48 8D 34 B8 44 89 7D F0 48 89 75 B0";
/// Table d'une ville que le chargement d'une partie dimensionne après la lecture (`180135370`).
const CITY_TABLE: &str = "48 89 5C 24 10 57 48 83 EC 20 48 8B D9 E8 ?? ?? ?? ?? 48 81 C3 50 19 00 00 48 8B 78 08 48 2B 38 48 C1 FF 03 39 7B 08 \
     73 0D 45 33 C0 8B D7 48 8B CB E8 ?? ?? ?? ?? 48 8B 44 24 30 45 33 C0 44 39 43 10 76 22";
/// Début : création d'un modificateur provisoire, lecture, puis création du vrai par la fonction du jeu
/// (`180945f10`), celle du chargement d'une partie et de la réparation d'un modificateur désynchronisé.
const MODIFIER_CREATE: &str = "48 89 5C 24 08 48 89 74 24 10 55 57 41 54 41 56 41 57 48 8D AC 24 E0 FB FF FF 48 81 EC 20 05 00 00 48 8B 0D ?? ?? ?? \
     ?? 48 8B DA E8 ?? ?? ?? ?? 44 0F B6 85 60 04 00 00 48 8D 4D E0 48 8B D0 E8 ?? ?? ?? ?? 48 8B D3 48 8D 4D 28 E8 ?? ?? \
     ?? ?? BA FF FF FF FF 48 8D 4D 28 E8 ?? ?? ?? ?? 48 8B 95 70 01 00 00 48 8D 4C 24 50 48 2B 95 68 01 00 00 0F 57 C0 8B \
     B5 C8 00 00 00 45 33 E4 44 0F B6 B5 F8 00 00 00 44 0F B6 BD E0 00 00 00 48 C1 FA 04 F3 0F 7F 44 24 50 4C 89 64 24 60 \
     E8 ?? ?? ?? ?? 84 C0 74 22 4C 8B 44 24 50 4C 8D 4C 24 50 48 8B 95 70 01 00 00 48 8B 8D 68 01 00 00 E8 ?? ?? ?? ?? 48 \
     89 44 24 58 4C 8B 85 50 01 00 00 0F 57 C0 48 8B 95 48 01 00 00 F3 0F 7F 45 98 4D 85 C0 74 05 F0 41 FF 40 08 48 8D 4D \
     98 E8 ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8D 55 A8 48 8D 4D E0 48 8B 38 E8 ?? ?? ?? ?? 48 8D 55 C0 48 \
     8B D8 48 8D 4D E0 E8 ?? ?? ?? ?? 89 74 24 48 4C 8D 4D 98 44 88 74 24 40 4C 8D 85 28 01 00 00 44 88 7C 24 38 48 8D 55 \
     80 48 89 5C 24 30 48 8B CF 48 89 44 24 28 48 8D 44 24 50 48 89 44 24 20";
const MODIFIER_DESTROY: &str = "40 57 48 83 EC 20 48 8B 01 48 8B 0D ?? ?? ?? ?? 48 89 44 24 30 E8 ?? ?? ?? ?? 8B 54 24 34 4C 8B 08 4D 8B 41 60 49 8B \
     C8 49 8B 40 08 80 78 19 00 75 17 39 50 20 7D 06 48 8B 40 10 EB 06 48 8B C8 48 8B 00 80 78 19 00 74 E9 49 3B C8 74 05 \
     3B 51 20 7D 03 49 8B C8 48 89 5C 24 38 48 89 74 24 40 49 3B C8 74 48 48 8B 79 30 48 8B 71 28 48 85 FF 74 04 F0 FF 47 \
     08 48 85 F6 74 34 48 8B 06 48 8B CE FF 90 A0 00 00 00 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B CE 48 8B 18 48 8B 06 \
     FF 50 08 8B D0 48 8B CB E8 ?? ?? ?? ?? B3 01 EB 04 33 FF 32 DB 48 85 FF 74 2A 83 CE FF 8B C6 F0 0F C1 47 08 83 E8 01 \
     75 1B 48 8B 17 48 8B CF FF 12 F0 0F C1 77 0C 83 FE 01 75 09 48 8B 17 48 8B CF FF 52 08 48 8B 74 24 40 0F B6 C3 48 8B \
     5C 24 38 48 83 C4 20 5F C3";
/// Dernière étape de la création d'un quartier : événements d'affichage (`180192ae0`).
const DISTRICT_SHOW: &str = "48 89 5C 24 10 48 89 74 24 18 57 48 83 EC 40 80 B9 F8 03 00 00 00 48 8B F9 74 07 BE 64 00 00 00 EB 59 8B 99 F0 00 00 \
     00 E8 ?? ?? ?? ?? 48 8D 97 C0 00 00 00 48 8B C8 4C 8B 00 41 FF 50 50 48 8B C8 48 8B 10 FF 52 30 0F BE 48 1C 83 F9 FF \
     74 19 E8 ?? ?? ?? ?? 8B 97 D8 00 00 00 48 8B 88 D0 06 00 00 E8 ?? ?? ?? ?? EB 02 33 C0 48 8D 88 D0 10 00 00 8B D3 E8 \
     ?? ?? ?? ?? 8B F0 E8 ?? ?? ?? ?? 48 8D 97 C0 00 00 00 48 8B C8 4C 8B 00 41 FF 50 50 48 8B C8 48 8B 10 FF 52 30 C7 44 \
     24 30 02 39 18 C3 4C 8D 87 C0 00 00 00 C7 44 24 34 00 00 00 00 48 8D 54 24 50 44 8B CE C7 44 24 20 00 00 00 00 0F BE \
     48 1C B8 03 00 00 00 66 89 44 24 52 8B 87 A0 00 00 00 66 89 4C 24 50 48 8B 4C 24 30 89 44 24 54 E8 ?? ?? ?? ?? 48 8B \
     CF E8 ?? ?? ?? ?? 48 8B 5C 24 58 B0 01 48 8B 74 24 60 48 83 C4 40 5F C3";
/// Dans la prise d'une ville (`1801440af`) : chaque bâtiment qu'elle garde est montré sur la carte par
/// trois événements, « bâtiment ajouté », « bâtiment changé » (fini à 100 %, ville prise : sans le film
/// d'une merveille) et sa visibilité pour le joueur local.
const BUILDING_SHOW: &str = "41 8B D7 49 8B CD E8 ?? ?? ?? ?? 4C 8B 75 80 99 41 F7 7E 28 89 95 90 06 00 00 89 85 94 06 00 00 81 FA F1 D8 FF FF \
     0F 8E ED 00 00 00 3D F1 D8 FF FF 0F 8E E2 00 00 00 48 C7 45 C0 AE 3D C8 07 48 8D 95 90 06 00 00 48 8B 4D C0 45 33 C9 \
     45 8B C7 E8 ?? ?? ?? ?? 0F B7 86 D8 00 00 00 4C 8D 85 90 06 00 00 66 89 44 24 68 48 8D 54 24 68 B8 02 00 00 00 \
     C7 44 24 38 A7 12 60 E6 66 89 44 24 6A 45 8B CF 8B 86 A8 00 00 00 C7 44 24 3C 73 C0 F8 79 48 8B 4C 24 38 89 44 24 6C \
     C7 44 24 20 64 00 00 00 E8 ?? ?? ?? ?? E8 ?? ?? ?? ?? 44 8B 80 C8 00 00 00 44 0F AF 85 94 06 00 00 48 8B 88 20 01 00 00 \
     44 03 85 90 06 00 00 44 3B 41 08 73 16 48 8B 49 10 42 0F BF 14 41 66 85 D2 7E 08 41 B8 02 00 00 00 EB 1A \
     48 8B 80 38 01 00 00 41 8B C8 45 33 C0 44 38 04 01 41 0F 95 C0 45 85 C0 74 1B C7 45 B8 EE 1B 7A 03 48 8D 95 90 06 00 00 \
     44 89 7D BC 48 8B 4D B8 E8 ?? ?? ?? ??";
/// Dans `BUILDING_SHOW`, les appels : événement d'un lieu avec deux valeurs, événement d'une ville, ce
/// que voit le joueur local, événement d'un lieu avec une valeur.
const BUILDING_SHOW_CALLS: [usize; 4] = [0x50, 0xa1, 0xa6, 0x114];
/// Début du retrait de tous les bâtiments d'une ville (`18010cf80`), que fait son destructeur : leur
/// lieu à chacun (`+8`, -1 sans lieu) et leur nombre (`+0x18`).
const BUILDINGS_REMOVE: &str = "40 53 41 55 41 56 41 57 48 83 EC 58 4C 8B F1 33 DB E8 ?? ?? ?? ?? 4D 8B 7E 08 41 8B 46 18 4D 8D 2C 47 4D 3B FD \
     0F 84 32 02 00 00 4C 89 64 24 50 45 33 E4 48 89 AC 24 88 00 00 00 48 89 B4 24 90 00 00 00 48 89 BC 24 98 00 00 00 \
     0F 1F 44 00 00 41 3B 5E 18 0F 83 D4 01 00 00 49 8B 46 08 42 0F B7 3C 60 66 83 FF FF 0F 84 C1 01 00 00";
/// Plus loin dans ce retrait (`18010d10c`) : le lieu garde le numéro de sa merveille (`+0x1e`).
const PLOT_WONDER_CHECK: &str = "0F BF D7 48 8B C8 4C 8B 00 41 FF 50 48 48 8B C8 48 8B F0 E8 ?? ?? ?? ?? 0F BF 48 1E 3B CB 75 28 49 8B 0E 8B B9 D8 00 00 00";
/// Un nouveau tronçon prend son numéro au compteur de son réseau, qu'il pousse (`1803836fd`) : le
/// compteur est à `+0x10` de la table en `+0x90`, juste avant la réserve des tronçons ; la table par
/// numéro, en `+0xc8`.
const ROUTE_NUMBER: &str = "8B 53 10 4D 8B CE 4D 8B C7 48 8B CF 8D 42 01 89 43 10 E8 ?? ?? ?? ?? 8B 97 A0 00 00 00 49 8D 8D C8 00 00 00 \
     4C 8B C7 E8 ?? ?? ?? ??";
/// Plus haut dans la même fonction, la table en `+0x90` du réseau (`180383608`).
const ROUTE_NUMBER_TABLE: &str = "49 8D 9D 90 00 00 00 48 8B 43 08 48 85 C0 0F 84";
const ROUTE_NUMBER_TABLE_BEFORE: usize = 0xf5;
/// Ce vers quoi sautent la création et la destruction d'un tronçon (`180384710`, `180384850`).
const ROUTE_BUILD: &str = "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 48 89 7C 24 20 41 56 48 81 EC 50 02 00 00 48 8B F1 49 8B D8 48 8D 4C 24 \
     40 E8 ?? ?? ?? ?? 48 8B D3 48 8D 4C 24 40 E8 ?? ?? ?? ?? F2 0F 10 84 24 20 02 00 00 48 8D 8E F0 00 00 00 8B 84 24 28 \
     02 00 00 48 8D 54 24 30 F2 0F 11 44 24 30 F2 0F 10 84 24 40 02 00 00 89 44 24 38 8B 84 24 48 02 00 00 F2 0F 11 44 24 \
     20 89 44 24 28 E8 ?? ?? ?? ?? 48 8D 8E 18 01 00 00 48 8B E8 48 8D 54 24 20 E8 ?? ?? ?? ?? 48 8D BE A8 00 00 00 4C 8B \
     F0 48 83 7F 10 00 75 08 48 8B CF E8 ?? ?? ?? ?? 48 8B 5F 10 48 8B 0B FF 07 48 89 4F 10 48 85 DB 74 08 48 8B CB E8 ?? \
     ?? ?? ?? 48 8D 54 24 40 48 8B CB E8 ?? ?? ?? ?? 4C 8B C3 48 8D 54 24 20 48 8B CD E8 ?? ?? ?? ?? 4C 8B C3 48 8D 54 24 \
     30 49 8B CE E8 ?? ?? ?? ?? 8B 93 A0 00 00 00 48 8D 8E C8 00 00 00 4C 8B C3 E8 ?? ?? ?? ?? 48 8D 4C 24 40 E8 ?? ?? ?? \
     ?? 4C 8D 9C 24 50 02 00 00 48 8B C3 49 8B 5B 10 49 8B 6B 18 49 8B 73 20 49 8B 7B 28 49 8B E3 41 5E C3";
const ROUTE_REMOVE: &str = "48 8B 12 48 C1 EA 20 E9 ?? ?? ?? ?? CC";
/// Abonnement d'un arbre aux événements de son joueur (`180540460`).
const SUBSCRIBE: &str = "48 89 5C 24 08 57 48 83 EC 70 48 89 4C 24 20 48 8D 05 ?? ?? ?? ?? 48 89 44 24 28 48 8B F9 0F 10 44 24 20 48 8D 05 ?? ?? ?? ?? \
     48 89 44 24 30 48 8D 44 24 30 48 89 44 24 68 48 8B 81 28 02 00 00 0F 11 44 24 38 48 8B 90 30 03 00 00 48 8B 9A 98 07 00 00 FF 83 D8 01 00 00";
/// Pose le pointeur de l'unité vers les données de son type (`180067b80`).
const UNIT_TYPE: &str = "48 89 5C 24 08 57 48 83 EC 20 8B 99 C8 00 00 00 48 8B F9 E8 ?? ?? ?? ?? 8B D3 48 8B C8 E8 ?? ?? ?? ?? 48 8D 8F B8 00 00 00 \
                         48 85 C0 74 1C 48 89 87 98 00 00 00 8B 58 14 E8 ?? ?? ?? ?? 89 18 48 8B 5C 24 30 48 83 C4 20 5F C3 48 C7 87 98 00 00 00 00 00 00 00 \
                         E8 ?? ?? ?? ?? 48 8B 5C 24 30 C7 00 FF FF FF FF 48 83 C4 20 5F C3";
/// Dans le départ d'une unité de sa case (`1803b10e9`) : l'événement « unité retirée de la carte ».
const UNIT_HIDE: &str = "C7 45 D8 71 FD AD D8 48 8D 55 20 44 89 7D DC 48 8B 4D D8 E8 ?? ?? ?? ??";
const UNIT_HIDE_CALL: usize = 0x13;
/// Retrait d'un objet de son conteneur à places (`180265d80`) : son destructeur, puis sa place libérée.
/// C'est la dernière étape du retrait d'une unité (`18034d4e0`) et de celui d'une ville, sans leurs
/// événements. Les 21 octets où la place libérée passe en tête sont libres : le proxy GameCore les
/// remplace (`places_libres`).
const POOL_REMOVE: &str = "48 89 5C 24 10 48 89 6C 24 18 48 89 74 24 20 41 56 48 83 EC 20 4C 8B 09 45 33 F6 48 8B 41 08 48 8B D9 49 2B \
     C1 0F B7 EA 44 8B C5 48 C1 F8 03 41 C1 E8 03 41 8B F6 44 3B C0 0F 83 B6 00 00 00 8B CD 48 89 7C 24 30 42 8D 04 C5 00 00 \
     00 00 2B C8 48 8D 14 49 4B 8B 0C C1 48 8D 3C D1 48 8B 0C D1 48 85 C9 74 72 48 8B 01 33 D2 FF 10 4C 89 37 48 3B 7B 40 75 \
     21 48 8B 47 08 48 85 C0 74 0E 4C 89 70 10 48 8B 47 08 48 89 43 40 EB 36 4C 89 73 40 4C 89 73 38 EB 2C 48 8B 77 10 48 3B \
     7B 38 75 0E 4C 89 76 08 48 8B 47 10 48 89 43 38 EB 14 48 8B 47 08 48 89 70 10 48 8B 4F 10 48 8B 47 08 48 89 41 08 \
     ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? \
     48 8B 7C 24 30 48 8B C6 48 8B 5C 24 38 48 8B 6C 24 40 48 8B 74 24 48 48 83 C4 20 41 5E C3 48 8B C6 EB E5";
/// Entrée de contrôle à une place donnée (`180400200`) : la fonction de ce conteneur, les autres en
/// diffèrent par la taille de l'objet.
const ENTRY_ALLOC: &str = "48 89 5C 24 20 56 48 83 EC 20 0F B7 F2 48 8B D9 8D 56 01 E8 ?? ?? ?? ?? 4C 8B 1B 44 8B C6 41 C1 E8 03 8B D6 4B 8B 0C C3 \
     42 8D 04 C5 00 00 00 00 2B D0 48 8D 14 52 48 8B 04 D1 48 85 C0 0F 85 C2 01 00 00 44 8B 43 2C 41 83 C9 FF 48 89 6C 24 30 48 89 7C 24 38 41 8B F8 \
     4C 89 74 24 40 41 3B F0 74 2F 0F 1F 40 00 66 66 0F 1F 84 00 00 00 00 00 8B CF 44 8B CF C1 E9 03 8D 04 CD 00 00 00 00 49 8B 0C CB 2B F8 \
     48 8D 14 7F 8B 7C D1 08 3B F7 75 DF 8B D7 8B CF C1 EA 03 8D 04 D5 00 00 00 00 2B C8 49 8B 04 D3 48 8D 0C 49 4C 8D 14 C8 41 3B F8 75 19 44 3B 43 30 \
     75 0A 48 C7 43 2C FF FF FF FF EB 36 41 8B 42 08 89 43 2C EB 2D 41 8B C9 45 8B C1 41 C1 E8 03 42 8D 04 C5 00 00 00 00 2B C8 41 8B 42 08 48 8D 14 49 \
     4B 8B 0C C3 89 44 D1 08 3B 7B 30 75 04 44 89 4B 30 49 8D AA C0 00 00 00 49 89 2A";

// Fabrique : table ; nœud : création, destruction, nom, suivant.
const FACTORY_TABLE: usize = 0x10;
const FACTORY_CREATE: usize = 0x08;
const FACTORY_DESTROY: usize = 0x10;
const FACTORY_NAME: usize = 0x18;
const FACTORY_NAME_END: usize = 0x20;
const FACTORY_NEXT: usize = 0x38;

impl Genre {
    /// Création et destruction dans la fabrique.
    pub(super) fn motifs(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Genre::Unite => (UNIT_CREATE, UNIT_DESTROY),
            Genre::Formation => (FORMATION_CREATE, FORMATION_DESTROY),
            Genre::Ville => (CITY_CREATE, CITY_DESTROY),
            Genre::IaVille => (CITYBUILD_CREATE, CITYBUILD_DESTROY),
            Genre::Loyaute => return None,
            Genre::Quartier => (DISTRICT_CREATE, DISTRICT_DESTROY),
            Genre::Route => (ROUTE_CREATE, ROUTE_DESTROY),
            Genre::Contrat => (CONTRACT_CREATE, CONTRACT_DESTROY),
            Genre::Operation => (OPERATION_CREATE, OPERATION_DESTROY),
            Genre::Arbre => (TREE_CREATE, TREE_DESTROY),
            Genre::Modificateur => (MODIFIER_CREATE, MODIFIER_DESTROY),
        })
    }

    /// Fonctions appelées par la création ou la destruction, vérifiées aussi : (par la destruction,
    /// décalage de l'appel, motif).
    fn suites(self) -> &'static [(bool, usize, &'static str)] {
        match self {
            Genre::Ville => &[(false, 0x49, CITY_REGISTER), (false, 0x51, CITY_SHOW)],
            Genre::IaVille => &[(false, 0x47, CITYBUILD_REGISTER)],
            Genre::Quartier => &[(false, 0x43, DISTRICT_SHOW)],
            Genre::Formation => &[(false, 0x43, FORMATION_LINK)],
            Genre::Route => &[(false, 0x76, ROUTE_BUILD), (true, 0x66, ROUTE_REMOVE)],
            _ => &[],
        }
    }
}

// ------------------------------------------------------------------ pièces de GameCore

#[derive(Clone, Copy)]
pub(super) struct Fabrique {
    pub(super) creer: usize,
    pub(super) detruire: usize,
}

pub(super) struct Outils {
    pub(super) fabrique: HashMap<Genre, Fabrique>,
    pub(super) joueur: usize,
    pub(super) lire: usize,
    /// Donne sa clé à une archive (la création d'un modificateur l'appelle) ; sert aussi au tronçon, que
    /// la fabrique laisse sans clé.
    pub(super) donner_cle: usize,
    pub(super) unite: Unites,
    pub(super) ville: Villes,
    pub(super) ia_ville: IaVilles,
    pub(super) arbre: Arbres,
    pub(super) operation_place: usize,
    /// Retire une unité de la liste de sa formation.
    pub(super) quitter_formation: usize,
    /// Relie à une formation les unités de sa liste (`1801a43a0`, dernière étape de sa création ; sa clé
    /// et son joueur, reposés, ne changent pas).
    pub(super) lier_formation: usize,
    pub(super) contrat: Contrats,
    pub(super) poignees: Poignees,
    pub(super) quartier: Quartiers,
    pub(super) batiment: Batiments,
    pub(super) modificateur: Modificateurs,
    pub(super) troncon: Troncons,
}

pub(super) struct Unites {
    pub(super) place: usize,
    pub(super) typer: usize,
    /// Ce que `typer` appelle : la base des types, et les données d'un type.
    pub(super) base: usize,
    pub(super) donnees: usize,
    pub(super) inscrire: usize,
    pub(super) afficher: usize,
    /// Événement d'une unité, sans autre valeur.
    pub(super) evenement: usize,
    /// Rend sa place au conteneur, sans la mort de l'unité ni ses événements.
    pub(super) liberer: usize,
}

pub(super) struct Villes {
    pub(super) place: usize,
    pub(super) inscrire: usize,
    pub(super) table: usize,
    pub(super) afficher: usize,
}

pub(super) struct IaVilles {
    pub(super) place: usize,
    pub(super) preparer: usize,
    pub(super) charger: usize,
    pub(super) inscrire: usize,
    pub(super) contrats: usize,
}

pub(super) struct Arbres {
    pub(super) place: usize,
    pub(super) liens: usize,
    pub(super) abonner: usize,
    pub(super) entree: usize,
    pub(super) contrats: usize,
}

/// De quoi relier les poignées de contrats des IA, comme le chargement d'une partie.
pub(super) struct Poignees {
    /// Relie une poignée qui n'a pas de contrat (`1803fd8b0`).
    pub(super) relier: usize,
    /// (champ du joueur, décalage de la variable) des IA du joueur.
    pub(super) ia_joueur: Vec<(usize, usize)>,
    /// La partie (variable globale) et le décalage de la variable des IA religieuses.
    pub(super) religieuses: Option<(usize, usize)>,
}

pub(super) struct Contrats {
    pub(super) partie: usize,
    pub(super) variable: usize,
    pub(super) neuf: usize,
    pub(super) ajouter: usize,
}

pub(super) struct Quartiers {
    pub(super) place: usize,
    pub(super) afficher: usize,
    pub(super) carte: usize,
    pub(super) evenement: usize,
}

/// De quoi montrer un bâtiment sur la carte et l'en retirer (`BUILDING_SHOW`).
pub(super) struct Batiments {
    /// Événement d'un lieu : deux valeurs.
    pub(super) ajout: usize,
    /// Événement d'un lieu : une valeur.
    pub(super) lieu: usize,
    /// Ce que voit le joueur local.
    pub(super) vue: usize,
}

pub(super) struct Modificateurs {
    pub(super) partie: usize,
    pub(super) systeme: usize,
}

/// Où la création d'un tronçon trouve son réseau : le numéro de la partie en cours, la liste des
/// instances de partie ; et si le compteur des numéros est bien où on l'attend.
pub(super) struct Troncons {
    pub(super) partie: usize,
    pub(super) instances: usize,
    pub(super) compteur_vu: bool,
}

/// Cherchées une fois par GameCore chargé.
const CHERCHES: [(&str, &str); 16] = [
    ("tree subscription", SUBSCRIBE),
    ("control entry", ENTRY_ALLOC),
    ("unit type", UNIT_TYPE),
    ("city table", CITY_TABLE),
    ("city AI setup", CITYBUILD_INIT),
    ("city AI load", CITYBUILD_LOADED),
    ("city AI contracts", CITYBUILD_CONTRACTS),
    ("tree contracts", TREE_CONTRACTS),
    ("player AI load", PLAYER_AI_LOADED),
    ("formation unit removal", FORMATION_QUITTER),
    ("trade segment number", ROUTE_NUMBER),
    ("pool removal", POOL_REMOVE),
    ("building display", BUILDING_SHOW),
    ("city buildings", BUILDINGS_REMOVE),
    ("plot wonder", PLOT_WONDER_CHECK),
    ("unit hidden", UNIT_HIDE),
];
/// (module, adresses de `CHERCHES`).
static CHERCHEES: Mutex<(usize, [usize; 16])> = Mutex::new((0, [0; 16]));

unsafe fn cherchees(module: usize) -> Result<[usize; 16], String> {
    let mut c = CHERCHEES.lock().unwrap_or_else(|e| e.into_inner());
    // Un autre GameCore a pu être chargé à la même adresse.
    if c.0 != module || CHERCHES.iter().zip(c.1).any(|((_, m), at)| !motifs::correspond(at, &motifs::motif(m))) {
        let mut la = [0; 16];
        for (at, (nom, m)) in la.iter_mut().zip(CHERCHES) {
            match motifs::chercher(module, &motifs::motif(m))[..] {
                [h] => *at = h,
                ref hits => return Err(format!("{nom}: {} matches instead of 1", hits.len())),
            }
        }
        *c = (module, la);
    }
    Ok(c.1)
}

/// Ce que la fabrique a pour ce type.
unsafe fn dans_la_fabrique(fabrique: usize, nom: &str) -> Option<Fabrique> {
    noeuds(fabrique + FACTORY_TABLE, FACTORY_NEXT)
        .into_iter()
        .find(|&n| texte(rd::<usize>(n + FACTORY_NAME), rd::<usize>(n + FACTORY_NAME_END)).as_deref() == Some(nom))
        .map(|n| Fabrique { creer: rd::<usize>(n + FACTORY_CREATE), detruire: rd::<usize>(n + FACTORY_DESTROY) })
}

/// Les pièces, si la fabrique en service est bien celle attendue pour tous nos types.
pub(super) unsafe fn outils() -> Result<Outils, String> {
    let f = rd::<usize>(FACTORY_PTR.load(Ordering::Relaxed));
    if f == 0 {
        return Err("no archive factory".into());
    }
    let mut fabrique = HashMap::new();
    let mut module = 0;
    for g in GENRES {
        let (Some(nom), Some((mc, md))) = (g.nom_fabrique(), g.motifs()) else { continue };
        let e = dans_la_fabrique(f, nom).ok_or_else(|| format!("{nom} not in the archive factory"))?;
        let m = module_de(e.creer)
            .filter(|&m| module_de(e.detruire) == Some(m) && (module == 0 || module == m))
            .ok_or_else(|| format!("{}: functions of another module", g.nom()))?;
        module = m;
        if !motifs::correspond(e.creer, &motifs::motif(mc)) || !motifs::correspond(e.detruire, &motifs::motif(md)) {
            return Err(format!("{}: unexpected bytes", g.nom()));
        }
        for &(detruire, o, m) in g.suites() {
            let f = motifs::cible_rel32(if detruire { e.detruire } else { e.creer } + o);
            if module_de(f) != Some(module) || !motifs::correspond(f, &motifs::motif(m)) {
                return Err(format!("{}: unexpected bytes in a called function", g.nom()));
            }
        }
        fabrique.insert(g, e);
    }
    Ok(pieces(fabrique, cherchees(module)?))
}

/// Les variables de contrats des IA d'un joueur, d'après les fonctions que son chargement appelle :
/// seules celles qui ont bien le corps attendu.
unsafe fn poignees(contrats_arbre: usize, charger: usize) -> Poignees {
    let lien = motifs::motif(CONTRACTS_LINK);
    let variable = |appel: usize| {
        let f = motifs::cible_rel32(charger + appel);
        motifs::correspond(f, &lien).then(|| rd::<u32>(f + CONTRACTS_LINK_VAR) as usize)
    };
    let partie = charger + PLAYER_AI_GAME;
    Poignees {
        relier: motifs::cible_rel32(contrats_arbre + CONTRACTS_LINK_ONE),
        ia_joueur: PLAYER_AI_LINKS.iter().filter_map(|&(champ, appel)| Some((champ, variable(appel)?))).collect(),
        religieuses: variable(PLAYER_AI_RELIGIOUS_LINK)
            .map(|v| ((partie as i64 + 7 + rd::<i32>(partie + 3) as i64) as usize, v)),
    }
}

/// Les fonctions appelées par celles de la fabrique, dont les octets sont vérifiés.
unsafe fn pieces(
    fabrique: HashMap<Genre, Fabrique>,
    [
        abonner, entree, typer, table, preparer, charger, contrats_ia, contrats_arbre, ia_joueur, quitter_formation, numero_troncon,
        liberer, batiment, _, _, cacher,
    ]: [usize; 16],
) -> Outils {
    let appel = |g: Genre, o: usize| motifs::cible_rel32(fabrique[&g].creer + o);
    let globale = |g: Genre, o: usize| {
        let at = fabrique[&g].creer + o;
        (at as i64 + 4 + rd::<i32>(at) as i64) as usize
    };
    let afficher = appel(Genre::Quartier, 0x43);
    let [ajout, _, vue, lieu] = BUILDING_SHOW_CALLS.map(|o| motifs::cible_rel32(batiment + o));
    Outils {
        joueur: appel(Genre::Arbre, 0x1d),
        lire: appel(Genre::Arbre, 0x47),
        donner_cle: appel(Genre::Modificateur, 0x59),
        unite: Unites {
            place: appel(Genre::Unite, 0x28),
            typer,
            base: motifs::cible_rel32(typer + 0x13),
            donnees: motifs::cible_rel32(typer + 0x1d),
            inscrire: appel(Genre::Unite, 0x49),
            afficher: appel(Genre::Unite, 0x51),
            evenement: motifs::cible_rel32(cacher + UNIT_HIDE_CALL),
            liberer,
        },
        ville: Villes {
            place: appel(Genre::Ville, 0x28),
            inscrire: appel(Genre::Ville, 0x49),
            table,
            afficher: appel(Genre::Ville, 0x51),
        },
        ia_ville: IaVilles {
            place: appel(Genre::IaVille, 0x2c),
            preparer,
            charger,
            inscrire: appel(Genre::IaVille, 0x47),
            contrats: contrats_ia,
        },
        arbre: Arbres { place: appel(Genre::Arbre, 0x34), liens: appel(Genre::Arbre, 0x56), abonner, entree, contrats: contrats_arbre },
        poignees: poignees(contrats_arbre, ia_joueur),
        operation_place: appel(Genre::Operation, 0x2f),
        quitter_formation,
        lier_formation: appel(Genre::Formation, 0x43),
        contrat: Contrats {
            partie: globale(Genre::Contrat, 0x25),
            variable: appel(Genre::Contrat, 0x3a),
            neuf: appel(Genre::Contrat, 0x49),
            ajouter: appel(Genre::Contrat, 0x71),
        },
        quartier: Quartiers {
            place: appel(Genre::Quartier, 0x28),
            afficher,
            carte: motifs::cible_rel32(afficher + 0x28),
            evenement: motifs::cible_rel32(afficher + 0xe3),
        },
        batiment: Batiments { ajout, lieu, vue },
        modificateur: Modificateurs {
            partie: globale(Genre::Modificateur, 0x24),
            systeme: appel(Genre::Modificateur, 0x2b),
        },
        troncon: Troncons {
            partie: globale(Genre::Route, 0x11),
            instances: appel(Genre::Route, 0x1b),
            compteur_vu: motifs::correspond(numero_troncon - ROUTE_NUMBER_TABLE_BEFORE, &motifs::motif(ROUTE_NUMBER_TABLE)),
        },
        fabrique,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creation_sur_place::contrats::{CITYBUILD_CONTRACT_LIST, CITYBUILD_WORKING_CONTRACT, TREE_CONTRACT_LIST};

    /// Chaque motif est unique dans le GameCore de Gathering Storm installé.
    #[test]
    fn pieces_in_installed_gamecore() {
        let path = &crate::test_gamecore();
        let Ok(file) = std::fs::read(path) else {
            eprintln!("{path} missing, skipped");
            return;
        };
        let img = Image::file(&file).unwrap();
        let text = img.section(".text").unwrap();
        let code = img.data(&text);
        let uniques = |m: &str| find_pattern(code, &pattern(m)).len();
        // La fabrique n'a pas la loyauté.
        assert_eq!(Genre::Loyaute.motifs(), None);
        let mut motifs: Vec<&str> = CHERCHES.iter().map(|c| c.1).collect();
        for (mc, md) in GENRES.iter().filter_map(|g| g.motifs()) {
            motifs.push(mc);
            if md != ROUTE_DESTROY {
                motifs.push(md);
            }
        }
        for m in motifs {
            assert_eq!(uniques(m), 1, "{m}");
        }
        // Les octets libres du retrait d'un conteneur sont ceux que remplace `places_libres` (proxy
        // GameCore), et eux seuls.
        let p = pattern(POOL_REMOVE);
        let h = find_pattern(code, &p)[0];
        let libres: Vec<u8> = p.iter().enumerate().filter(|(_, o)| o.is_none()).map(|(i, _)| code[h + i]).collect();
        let fin = [0x8B, 0x4B, 0x2C, 0x89, 0x4F, 0x08, 0x83, 0x7B, 0x30, 0xFF, 0x89, 0x6B, 0x2C, 0x75, 0x03, 0x89, 0x6B, 0x30, 0xFF, 0x4B, 0x20];
        assert_eq!(libres, fin);
        // La destruction d'un tronçon a les octets d'une autre fonction, qui saute ailleurs.
        let vers = |h: &usize, o: usize, m: &str| {
            let m = pattern(m);
            let cible = img.rel32_target(text.rva + (h + o) as u32).unwrap();
            let octets = img.at(cible, m.len()).unwrap();
            m.iter().zip(octets).all(|(p, b)| p.is_none_or(|p| p == *b))
        };
        for g in GENRES {
            for &(detruire, o, m) in g.suites() {
                let (mc, md) = g.motifs().unwrap();
                let hits = find_pattern(code, &pattern(if detruire { md } else { mc }));
                assert_eq!(hits.iter().filter(|h| vers(h, o, m)).count(), 1, "{g:?} {o:#x}");
            }
        }
        // Les décalages lus par `pieces` tombent sur des `call`.
        for (g, o) in [
            (Genre::Unite, 0x28),
            (Genre::Unite, 0x49),
            (Genre::Unite, 0x51),
            (Genre::Ville, 0x28),
            (Genre::Ville, 0x49),
            (Genre::Ville, 0x51),
            (Genre::IaVille, 0x2c),
            (Genre::IaVille, 0x47),
            (Genre::Arbre, 0x1d),
            (Genre::Arbre, 0x34),
            (Genre::Arbre, 0x47),
            (Genre::Arbre, 0x56),
            (Genre::Operation, 0x2f),
            (Genre::Contrat, 0x3a),
            (Genre::Contrat, 0x49),
            (Genre::Contrat, 0x71),
            (Genre::Quartier, 0x28),
            (Genre::Quartier, 0x43),
            (Genre::Formation, 0x43),
            (Genre::Route, 0x1b),
            (Genre::Modificateur, 0x2b),
            (Genre::Modificateur, 0x59),
        ] {
            let p = pattern(g.motifs().unwrap().0);
            assert_eq!(&p[o..o + 5], &[Some(0xe8), None, None, None, None], "{g:?} {o:#x}");
        }
        let p = pattern(DISTRICT_SHOW);
        for o in [0x28, 0xe3] {
            assert_eq!(&p[o..o + 5], &[Some(0xe8), None, None, None, None], "{o:#x}");
        }
        // Les bâtiments : les appels de la prise d'une ville, dont l'événement d'une ville que l'affichage d'un
        // quartier appelle aussi ; le retrait de ceux d'une ville, que fait son destructeur, au même décalage.
        let p = pattern(BUILDING_SHOW);
        let cible = |m: &str, o: usize| {
            let [h] = find_pattern(code, &pattern(m))[..] else { panic!("{m}") };
            img.rel32_target(text.rva + (h + o) as u32).unwrap()
        };
        for o in BUILDING_SHOW_CALLS {
            assert_eq!(&p[o..o + 5], &[Some(0xe8), None, None, None, None], "{o:#x}");
        }
        assert_eq!(cible(BUILDING_SHOW, BUILDING_SHOW_CALLS[1]), cible(DISTRICT_SHOW, 0xe3));
        let retrait = cible("48 8D 8B B0 0C 00 00 E8 ?? ?? ?? ?? 48 8D 8B A0 0C 00 00 E8 ?? ?? ?? ??", 0x07);
        let retrait = img.rel32_target(retrait + 0x27).unwrap();
        assert_eq!(find_pattern(code, &pattern(BUILDINGS_REMOVE)), [(retrait - text.rva) as usize]);
        assert_eq!((CITY_BUILDING_PLOTS, CITY_BUILDING_COUNT), (0xcb0 + 0x08, 0xcb0 + 0x18));
        // Une unité cachée : l'appel. Le type d'un quartier, que son affichage lit.
        assert_eq!(pattern(UNIT_HIDE)[UNIT_HIDE_CALL..], [Some(0xe8), None, None, None, None]);
        assert_eq!(pattern(UNIT_HIDE)[3..7], (UNIT_REMOVED as u32).to_le_bytes().map(Some));
        assert_eq!(pattern(DISTRICT_SHOW)[0x22..0x28], pattern("8B 99 F0 00 00 00"));
        assert_eq!(DISTRICT_TYPE, 0xf0);
        // Les tronçons : le numéro de la partie, la taille d'une instance, le réseau, puis le compteur.
        let p = pattern(ROUTE_CREATE);
        assert_eq!(&p[0x0f..0x15], &[Some(0x8b), Some(0x1d), None, None, None, None]);
        assert!(ROUTE_CREATE.contains("48 8D 0C DB 48 C1 E1 05") && ROUTE_INSTANCE_SIZE == 9 << 5);
        assert!(ROUTE_CREATE.contains("48 81 C1 C0 00 00 00") && ROUTE_NETWORK == 0xc0);
        assert!(ROUTE_NUMBER_TABLE.starts_with("49 8D 9D 90 00 00 00") && ROUTE_NUMBER.starts_with("8B 53 10"));
        assert_eq!(ROUTE_COUNTER, 0x90 + 0x10);
        let [n] = find_pattern(code, &pattern(ROUTE_NUMBER))[..] else { panic!("trade segment number") };
        assert_eq!(find_pattern(code, &pattern(ROUTE_NUMBER_TABLE)), [n - ROUTE_NUMBER_TABLE_BEFORE]);
        for (m, o) in [(CONTRACT_CREATE, 0x22), (MODIFIER_CREATE, 0x21)] {
            let p = pattern(m);
            assert_eq!(&p[o..o + 7], &[Some(0x48), Some(0x8b), Some(0x0d), None, None, None, None], "{o:#x}");
        }
        // Les contrats : les fonctions qui les relient ont le corps attendu et les variables connues.
        let p = pattern(PLAYER_AI_LOADED);
        assert_eq!(&p[PLAYER_AI_GAME..PLAYER_AI_GAME + 3], &[Some(0x48), Some(0x8b), Some(0x05)]);
        let lien = pattern(CONTRACTS_LINK);
        assert_eq!(&lien[CONTRACTS_LINK_ONE..CONTRACTS_LINK_ONE + 5], &[Some(0xe8), None, None, None, None]);
        assert_eq!(&lien[CONTRACTS_LINK_VAR - 3..CONTRACTS_LINK_VAR], &[Some(0x48), Some(0x81), Some(0xc1)]);
        let [h] = find_pattern(code, &p)[..] else { panic!("player AI load") };
        let mut variables = Vec::new();
        for o in PLAYER_AI_LINKS.iter().map(|l| l.1).chain([PLAYER_AI_RELIGIOUS_LINK]) {
            assert_eq!(p[o], Some(0xe8), "{o:#x}");
            let f = img.rel32_target(text.rva + (h + o) as u32).unwrap();
            let octets = img.at(f, lien.len()).unwrap();
            assert!(lien.iter().zip(octets).all(|(p, b)| p.is_none_or(|p| p == *b)), "{o:#x}");
            variables.push(u32::from_le_bytes(octets[CONTRACTS_LINK_VAR..CONTRACTS_LINK_VAR + 4].try_into().unwrap()));
        }
        assert_eq!(variables, [0x218, 0x6158, 0x268, 0x178, 0x180]);
        for (m, var) in [(TREE_CONTRACTS, TREE_CONTRACT_LIST as u32)] {
            let p = pattern(m);
            assert_eq!(&p[CONTRACTS_LINK_ONE..CONTRACTS_LINK_ONE + 5], &[Some(0xe8), None, None, None, None]);
            let v = &p[CONTRACTS_LINK_VAR..CONTRACTS_LINK_VAR + 4];
            assert_eq!(v, var.to_le_bytes().map(Some));
        }
        let p = pattern(CITYBUILD_CONTRACTS);
        for (o, var) in [(0x10, CITYBUILD_WORKING_CONTRACT as u32), (0x24, CITYBUILD_CONTRACT_LIST as u32)] {
            assert_eq!(&p[o..o + 4], var.to_le_bytes().map(Some), "{o:#x}");
        }
        // La liste d'unités d'une formation, et leur nombre que lit le retrait d'une unité (`18034d4e0`).
        let p = pattern(FORMATION_QUITTER);
        assert_eq!(&p[0x20..0x24], (FORMATION_UNITS as u32).to_le_bytes().map(Some));
        assert_eq!(FORMATION_UNIT_COUNT, 0x268);
        assert_eq!(FORMATION_UNIT_LIST, 0x258);
    }
}
