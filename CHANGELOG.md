# Changelog

Other languages: [Français](changelog/fr.md) · [Deutsch](changelog/de.md) · [Español](changelog/es.md) ·
[Italiano](changelog/it.md) · [日本語](changelog/ja.md) · [한국어](changelog/ko.md) · [Polski](changelog/pl.md) ·
[Português (Brasil)](changelog/pt-BR.md) · [Русский](changelog/ru.md) · [简体中文](changelog/zh-CN.md)

## BetterGameExperience 0.18.3 (OzrielTheLost fork)

Release of the OzrielTheLost fork: its 0.18.2 plus one fix for a reload that could follow when a player
rejoined a game. Its Windows files carry no Authenticode signature, so SmartScreen or an antivirus may
warn on the first launch.

Multiplayer games need every human player on this release for the **[all players]** fixes: it
announces the lobby version 0.18.3-fork, so a lobby that mixes it with the fork's 0.18.2, with
upstream's 0.18.0, or with any other build, turns them off.

### Fixed
- **Governors who change cities** [all players] ([#83](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/83)): when a governor moved to another city, the
  game dropped it from the effects that count all your governors, while a player who loaded the game
  still had it there. After someone rejoined, city loyalty then differed between players every turn,
  until the host reloaded everyone. A governor now keeps counting after a move. This matters in games
  with the Mapuche (+4 loyalty near their governors) or the Communications Office policy card: these
  bonuses could be lost after a move, and now they stay, as their descriptions say. It covers every PC
  version of the game, Epic included, and Macs.

## BetterGameExperience 0.18.2 (OzrielTheLost fork)

Release of the OzrielTheLost fork: upstream's main branch on 2027-01-01 (2efb8e8), which is 0.18.0
plus the fixes merged since, and vonox7's three open pull requests ([#79](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/79), [#80](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/80), [#81](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/81)).
The installer and the in-game update check of this release follow this fork's releases. Its Windows
files carry no Authenticode signature, so SmartScreen or an antivirus may warn on the first launch.

Multiplayer games need every human player on this release for the **[all players]** fixes: it
announces the lobby version 0.18.2-fork, so a lobby that mixes it with the fork's 0.17.1, with
upstream's 0.18.0, or with any other build, turns them off.

### New from vonox7's open pull requests
- **Free cities' raid** [all players] ([#80](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/80)): when a free city was attacked just after a
  player had rejoined, the free cities started their raid on every machine except that player's.
  Units and fights then differed. The raid now starts for everyone.
- **Plans left by an AI** [all players] ([#79](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/79)): when a human takes over an AI's seat, the
  plans that AI had begun go on. If someone rejoined in the middle of a turn, one of that seat's units
  could get a different order on their machine. Each group of units is now counted again first.
- **Trade window on Windows** ([#81](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/81)): opening the trade window with an AI taught it cities
  it did not know, on that player's machine only. That is now undone. `trade_window=off` in
  `rollover_proxy.cfg` turns the fix off.

These three were played by their author between a PC and a Mac or between two Macs, not between two PCs.

On a PC, the newest **[all players]** fixes only work with game version 1.0.12.74 (Steam). If one player is
on the Epic version or an older one, they are off for everyone; the older fixes stay on.

### Fixed in this fork
- **Macs with Apple silicon keep the [all players] fixes**: since the arithmetic change below ([#77](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/77)), such
  a Mac failed one of its own checks when a game loaded. It played the first game without one of these
  fixes, then announced none of them in later lobbies until Civ VI was restarted, which turned them off
  for everyone. Upstream's main branch has this bug too.

### Merged upstream since 0.18.0
- **Coming back to a game** [all players] ([#69](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/69), [#70](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/70), [#73](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/73), [#75](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/75), [#76](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/76)): a player who rejoins remembers
  the same roads, razed cities, barbarian raids and shared sight as the others, so these no longer
  cause desyncs.
- **City-state improvements** [all players] ([#78](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/78)): a unit standing on one, such as the
  Alcázar, gets its bonus at once for everyone. Before, only a player who loaded the game had it.
- **Free cities near a city-state** [all players] ([#74](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/74)): no more desync at every check
  between a PC and a Mac.
- **Mac and PC together** ([#67](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/67), [#68](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/68), [#70](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/70), [#71](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/71), [#77](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/77)): same starting map, same result after a World
  Congress ban on clearing woods, and the same arithmetic on Apple silicon as on a PC.
- **Sync fixes on Mac** ([#60](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/60)): objects created or removed in place, city loyalty, repairs
  that hold, smaller checks and a Mac host that adapts when someone joins with fewer fixes.
- **Lobby**: with the PPL presets the host no longer moves to the second slot on its own (change slots by
  hand), and two machines no longer rewrite each other's announcement without end. PPL Duel and
  PPL Team now set Better Balanced Map's ridges to Classic.
- **Freezes and crashes**: no more freeze on every map pin or pause for players with many Steam friends
  ([#61](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/61)), no more crash when a player with a random leader founds their first city ([#62](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/62)).
- **Better Spectator Mod**: F1, F2 and F4 no longer close their screen right away ([#64](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/64)).

### Changed since the fork's 0.17.1
- **Everything in upstream 0.18.0** (section below), including the fixes the fork's 0.17.1 already had.
- **Teammates' delegations**: the game option is now off by default, as upstream. The host can turn it
  on in the game setup screen.

## BetterGameExperience 0.18.0

Multiplayer games need every human player on 0.18.0 for the **[all players]** fixes: a lobby that
mixes 0.17.0 and 0.18.0 turns them off.

### Game options, chosen by the host
- **Fair Wonders & Great People (BGE)** [all players], off by default: when several players finish
  the same world wonder at the same turn change, it goes to the one with the most excess production,
  and a Great Person is offered to the player with the most points. It also changes the culture
  victory: defense always goes before attack. Everyone's culture is counted first, then everyone's
  tourism, and only then does the game check for a winner; if several players qualify, the largest
  lead in tourists wins. The lobby order only breaks ties. Not yet tried in a real game.
- **Minimum War Duration (BGE)** [all players]: how long a war must last before peace can be made,
  from 5 to 20 turns at online speed. By default, the value of the game or of its mods is kept. Not
  yet tried in a real game.
- **Accept teammates' delegations (BGE)**, off by default: in team games, a delegation from a human
  teammate is accepted at once, without opening the leader screen. No effect for Mac players yet.
  Contributed by KiWidaSmil3r.

### Multiplayer fixes [all players]
- **City AI and desyncs**: the AI rated some buildings (the Pyramids, or a mod's Panama Canal) from
  data that was changing meanwhile, differently on each machine. It now reads the state at the start
  of the turn. Contributed by KiWidaSmil3r.
- **Mod scripts and desyncs**: scripts that react to game events now run in the same order and at
  the same moment on every machine. Turns take slightly longer. Contributed by KiWidaSmil3r.
- **World Congress after a load**: the AIs no longer forget how they wanted to vote when a player
  reloads or comes back. Contributed by vonox7.

### Multiplayer
- **Fewer full reloads** (Windows, with a Windows host): a unit, city, district or trade route that
  exists on one machine only is now created or removed during the sync check, without reloading the
  game. City loyalty is checked and repaired too. Repairs hold only if every human player is on
  0.18.0. Contributed by KiWidaSmil3r.
- **Repairs that last** (Windows): after a repair, ships can enter cities again, the AI keeps its
  plans, and differences that came back every turn stay repaired. Contributed by KiWidaSmil3r.
- **Faster turn ends** (Windows): the sync check sends a short digest instead of the whole table.
  Mostly noticeable with many mods. Contributed by KiWidaSmil3r.
- **Reload of everyone**: the host now starts it only after two oversized repairs in a row. A player
  who had finished loading could be ignored afterwards, and the turn never ended: fixed. Contributed
  in part by KiWidaSmil3r.
- **Hosting a second game** (Windows): sync checks left over from the previous game no longer cause
  false desyncs in the next one. Contributed by KiWidaSmil3r.
- **First turn after a load**: an ended turn can be taken back once the timer has run out, and the
  turn timer is kept after a reload of everyone.
- **Lobby**: the first "Ready" holds. Contributed by vonox7.
- **World Congress**: players who left show as "Absent" on the waiting screen, instead of seeming to
  hold up the vote.

### Interface and speed
- **Map pin hotkeys**: Shift+A places or edits a pin, Shift+D deletes yours, Shift+S hides or shows
  them all, and a double click on an icon confirms. Enter in the pin window no longer ends the turn.
  Contributed by Rettend.
- **Rivers in 3D**: rivers that do not end in water are now drawn.
- **Menus** (Windows): opening a lobby or returning to the menu is faster, and the list of games no
  longer freezes the menu when many arrive at once.
- **Notifications**: fixed a hang or crash when a full list is rebuilt, at the end of autoplay for
  example. Contributed by vonox7.

### macOS
Contributed mostly by vonox7 and KiWidaSmil3r.
- **Apple Silicon**: the host's sync repair and the sync check cache were never active; they now are.
- **Crashes and desyncs**: fixed a crash in the game's background jobs, and a desync after opening the
  trade screen with an AI.
- **New [all players] fixes**: on by default on Apple Silicon, not yet tried between a Mac and a PC.
  On an Intel Mac, the city AI and mod script fixes are off, and so they are for everyone in a game
  with one. In-place repairs may not hold in that game either.
- **Faster loading**: shorter pauses, faster file name conversion, startup logos skipped by default
  (their hang was fixed by theflogat), and the list of games redrawn once per frame.
- **Autosave in the background**, off by default: `background_saves=on` in `rollover_proxy.cfg`.

## BetterGameExperience 0.17.1 (OzrielTheLost fork)

Release of the OzrielTheLost fork: upstream 0.17.0 (f11ee18), plus the eight pull requests open
upstream, at their current state ([#31](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/31), [#32](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/32), [#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34), [#35](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/35), [#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36), [#37](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/37), [#40](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/40) and [#41](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/41)).
The installer and the in-game update check of this release follow this fork's releases. Its Windows
files carry no Authenticode signature, so SmartScreen or an antivirus may warn on the first launch.

Multiplayer games need every human player on this release for the **[all players]** fixes: it
announces the lobby version 0.17.1-fork, so a lobby that mixes it with the fork's 0.16.1, with
upstream's 0.17.0, or with any other build, turns them off.

### Since the fork's 0.16.1
- **Everything in upstream 0.17.0** (section below): Epic Games Store support, the religious AI
  desync fix, games stuck on a dead player's turn, kicked players who keep a human seat, and many
  additions on macOS.
- **Teammates' delegations** ([#41](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/41)): in a team game, a delegation from a human
  teammate is accepted at once, without the leader screen. New option in the game setup screen,
  **Accept teammates' delegations (BGE)**, on by default; the host's choice applies to everyone.
- **Repairs show on the map** ([#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34)): a unit, district, city or wonder built,
  removed or changed by a repair now looks the same as on the host, without a reload.
- **Fights, storms and popups** ([#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36)): one that stays on screen for more than 2 s
  no longer makes Lua scripts run at a different moment on that machine. This caused desyncs with
  mods such as RHAI.
- **Epic Games and 1.0.12.58**: the pull requests' fixes cover these versions too, not only
  1.0.12.74. A game was played on 1.0.12.58 (DirectX 11). The Epic version hasn't been tried in a
  real game.
- **Removed: joining without BetterGameExperience** ([#33](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/33), closed). When someone joins a game
  in progress without BetterGameExperience, the host no longer turns the **[all players]** fixes off
  for everyone: the host sees a warning, and that player can desync every turn. A player who leaves
  and comes back without it may crash while joining. Everyone should install this release before
  joining.

### Multiplayer fixes [all players]
- **Objects on one side only** ([#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34)): when a unit, city, district, trade route, AI
  object or modifier exists on only one machine, the client builds or removes it during the turn-end
  check instead of reloading the whole game. City loyalty is compared and repaired too.
- **Repairs that hold** ([#32](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/32)): after a repair, ships enter cities again, and the AI
  keeps its city sites, plans, operations and research tree. Map, research, religion and city AI
  desyncs no longer come back every turn.
- **City analysis** ([#40](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/40)): the AI rates the buildings its cities could make from the
  state at the start of the turn, the same on every machine (the Pyramids, and mods that let
  districts go on features, such as the Panama Canal mod).
- **Lua listeners** ([#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36)): scripts and mods that change the game from Lua events run
  in the same order and at the same moment on every machine, for about 1% of game speed.

### Sync checks
- **Smaller checks, no long freeze** ([#37](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/37)): at each turn end a client sends a small
  digest instead of the whole sync table, repairs are compressed, and with a large mod list the turn
  end no longer freezes for 15 to 20 s.
- **Reload of everyone after two big checks in a row** ([#31](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/31)): one big repair that
  works no longer reloads everyone. A Mac host now follows this rule too.
- **Leaving as host** ([#35](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/35)): hosting a new game after leaving one, without restarting
  Civ VI, no longer carries the old game's checks into the new one.

## BetterGameExperience 0.17.0

Multiplayer games need every human player on 0.17.0 for the **[all players]** fixes: a lobby that
mixes 0.16.0 and 0.17.0 turns them off.

### Installation and updates
- **Epic Games Store (preview)**: BetterGameExperience now supports the Epic Games version of the game
  (1.0.12.54). The installer finds it through the Epic launcher and puts its files next to the game's
  exe. Two network additions stay Steam only, as the Epic transport does not need or allow them: the
  split of large messages and the relay of a lost link through the host. Not yet tried in a real
  game: tell us what you see.
- **macOS launch from Steam**: the game did not start from the Steam launch option, because Steam
  passes the app bundle instead of its executable. The launcher now starts the bundle's executable.
  Contributed by theflogat.
- **Installer**: fewer antivirus false positives (the installer no longer deletes older installers in
  your download folder and detects the running game in a simpler way), the BetterGameExperience logo
  as its icon on Windows and macOS, and the Windows installer is also published on its own next to its
  zip.

### Multiplayer fixes [all players]
- **Religious AI and desyncs**: every turn, each machine rebuilt the religious AI's conversion targets
  for every civilization, humans included, at a moment that depends on the machine. This list was
  almost all of the desyncs in the bug reports, and only the AI uses it. It is no longer computed for
  human players; AI players keep it. Windows and macOS.

### Multiplayer
- **Game stuck on a dead player's turn**: a civilization that had died could have its turn made active
  again, and nobody ended it, so the game turn never ended. The host now ends it like an absent
  player's turn.
- **Kicked players keep a human seat**: a kicked player was handed to the AI, which every machine then
  played on its own. They are now kept human like a player who drops, and the host ends their turns
  until they come back. The disconnection handling changed, so a lobby that mixes 0.16.0 and 0.17.0
  no longer shares it: everyone needs 0.17.0 for it.
- **"Game settings differ from the host's" between Mac and PC**: this warning showed in every lobby
  that mixed Mac and Windows players, because three BetterGameExperience options were counted on
  Windows only. They are now counted everywhere. Contributed by theflogat.
- **Pings stuck at 0 ms on the Epic and crossplay transport**: the fix that keeps pings measured on
  Steam now also covers this transport.
- **Multiplayer Helper presets**: the PPL presets are corrected (PPL Team in Small, sea level,
  Pangaea Ultima, goody huts, French name), PPL Team no longer forces 12 city-states, and the city-
  state count chosen by the host is kept when the map size changes. With the CWC, CivFR Squadrons,
  CPL Premier League, PPL Duel and PPL Team presets, the slots get their teams in order (1-2-2-1 in
  2v2), and with PPL Duel and PPL Team the host moves to the 2nd slot (setting **Automatic teams and
  host slot for MPH presets**, on by default). Windows and macOS.

### macOS
Most additions that were Windows only are now on Mac too. Contributed in part by theflogat.
- **Interface**: tech and civic progress as x/y (+z), district badge and stored production in the city
  banner, trade route turns on unit flags, production turns with flat government bonuses, empire
  yields refreshed after governors and great people, minimap and camera over the whole map from the
  start, faster nuclear strike animation, team pings, the built-in interface mods (city banner,
  policies, reports…) and the text fixes of Windows. The BetterGameExperience version shows in the
  main menu and in bug reports.
- **Network and sync**: guard against malformed network messages, the host's sync check and repair,
  lost links relayed through the host, unanswered pings resent, no deal to a human during turn
  processing, and the lighter first load with Multiplayer Helper.
- **Speed**: faster turn processing (city and diplomacy updates grouped, faster map triangulation,
  cached plot yields, faster improvement checks).

## BetterGameExperience 0.16.1 (OzrielTheLost fork)

Release of the OzrielTheLost fork: upstream 0.16.0 (efed9a5), plus the eight pull requests still open
upstream that the fork's 0.16.0 already had, at their current state ([#31](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/31), [#32](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/32), [#33](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/33), [#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34), [#35](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/35), [#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36), [#37](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/37) and [#40](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/40)).
The installer and the in-game update check of this release follow this fork's releases. Its files
carry no Authenticode signature, so Windows SmartScreen or an antivirus may warn on the first launch.
This release has the Windows files only: no macOS files and no Linux installer, so the macOS
launcher and `install.sh` find nothing to install from it.

Multiplayer games need every human player on this release for the **[all players]** fixes: it
announces the lobby version 0.16.1-fork, so a lobby that mixes it with the fork's 0.16.0, with
upstream's 0.16.0, or with any other build, turns them off.

### Since the fork's 0.16.0
- **Same math in every game** (upstream 0.16.0): the setting that makes every processor compute the
  same way now applies in every game, even when the **[all players]** fixes are off.
- **Installer next to its zip** (upstream 0.16.0): `BetterGameExperience_V0.16.1.exe` is on the
  release page too, for browsers that let you download it directly.
- **Leaving as host** ([#35](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/35)): reading the queued checks no longer faults when the game has
  already freed their memory.
- **One switch per fix**: the fixes from [#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34), [#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36) and [#40](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/40) each have their own POL bit. A build
  that lacks one of them (the Mac, for now) turns off only that fix, and a player who joins a game
  in progress with fewer of them turns those off for everyone.
- The macOS 0.16.0 changes are in the code, but this release ships no macOS files.

### Multiplayer fixes [all players]
- **Objects on one side only** ([#34](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/34)): when a unit, city, district, trade route, AI object or
  modifier exists on only one machine, the client builds or removes it during the turn-end check
  instead of reloading the whole game. City loyalty is now compared and repaired too.
- **Repairs that hold** ([#32](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/32)): after a repair, ships enter cities again, and the AI keeps its city
  sites, plans, operations and research tree. Map, research, religion and city AI desyncs no longer
  come back every turn.
- **City analysis** ([#40](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/40)): the AI rates the buildings its cities could make from the state at the
  start of the turn, the same on every machine (the Pyramids, and mods that let districts go on
  features, such as the Panama Canal mod).
- **Lua listeners** ([#36](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/36)): scripts and mods that change the game from Lua events run in the same
  order and at the same moment on every machine, for about 1% of game speed.

### Sync checks
- **Smaller checks, no long freeze** ([#37](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/37)): at each turn end a client sends a small digest instead
  of the whole sync table, repairs are compressed, and with a large mod list the turn end no longer
  freezes for 15 to 20 s.
- **Reload of everyone after two big checks in a row** ([#31](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/31)): one big repair that works no
  longer reloads everyone.
- **Leaving as host** ([#35](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/35)): hosting a new game after leaving one, without restarting Civ VI, no
  longer carries the old game's checks into the new one.

### Joins and the lobby
- **Joining without BetterGameExperience** ([#33](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/33)): a player who joins a game in progress without
  it now turns the POL fixes off for everyone, with one reload, instead of desyncing every turn. A
  player who leaves and comes back on the stock game no longer crashes while joining.
- **Lobby loop with a Mac** ([#31](https://github.com/Goaterino/Civ6-BetterGameExperience/pull/31)): a Mac in the lobby no longer sets off an endless loop of player
  info broadcasts.

## BetterGameExperience 0.16.0

Multiplayer games need every human player on 0.16.0 for the **[all players]** fixes: a lobby that
mixes 0.15.0 and 0.16.0 turns them off.

### Installation and updates
- **macOS (preview)**: BetterGameExperience now runs on Mac, Apple Silicon and Intel. The installer
  app (`BetterGameExperience_V0.16.0_macOS.zip`) finds the game in your Steam libraries, downloads
  the release, checks its signature and sets the game's Steam launch options (see the README). Every
  **[all players]** fix is ported, so Mac and Windows players can play together with them on. The
  BetterGameExperience tab is in the game options; most interface additions are Windows only for
  now. Contributed by theflogat.
- **Windows installer in a zip**: the installer is now published as
  `BetterGameExperience_V0.16.0_Windows.zip`, so browsers no longer block the download. Unzip it and
  run the installer inside.

### Multiplayer fixes [all players]
- **Unit upgraded in the build queue**: when the game replaced the unit at the head of a city's queue
  with its upgrade, the old unit was left with negative progress. This leftover is now cleared, and
  negative progress already in a save is reset.

### Multiplayer
- **Disconnections between versions**: a player who disconnects now keeps a human seat (no AI plays
  their units, the host ends their turns) even when players have different BetterGameExperience
  versions, as long as they all handle disconnections the same way. This works from 0.16.0 on: with
  0.15.0 or older, everyone still needs the same version. Contributed by OzrielTheLost.
- **Doubled moves after a disconnection (Multiplayer Helper)**: MPH set a leaving player's moves to 0
  and added them back on return, on top of a new turn's moves: a player who dropped during loading
  came back with a 4-move settler. When the seat stays human, MPH no longer touches these units.
- **Lost link between two players**: when two players lost their direct connection while both still
  reached the host, the host dropped them. Their messages now go through the host until the next turn
  start links them again. Windows only for now, and not yet seen in a real game: tell us what you see.
- **No reload of everyone in a departure turn**: when a player left during the turn, the host no longer
  reloads the game for everyone in that turn; only the player concerned is repaired or reloaded.
- **Stuck reload of everyone**: the host could wait forever after a reload of everyone. Contributed by
  yodha.
- **Absent player's turn and the World Congress**: an absent player's turn reopened by the World
  Congress in the same turn is ended again. Contributed by yodha.
- **Simultaneous start**: a player still waiting resends their ready signal every 10 s, and a host that
  already started answers again, which also covers a lost start signal.
- **Gifts on the first turn after a reload**: the deal guard refused gifts for the whole first turn
  after a reload, because the turn timer was elapsed although that turn never ends on its own. It now
  only blocks when the game is really about to end the turn.
- **Same math in every game**: the setting that makes every processor compute the same way now applies
  in every game, even when the **[all players]** fixes are off. Mac players no longer turn the fixes
  off for this reason.
- **Faster leader choice in the lobby**: picking a leader took 540 to 600 ms per click, now about
  100 ms (Windows).

### Interface
- **Leader search**: a search field at the top of the leader lists, in solo setup and in multiplayer
  lobbies, with or without Multiplayer Helper. It ignores case and accents. Contributed by Rettend.
- **Skip startup logos**: the game goes straight to the main menu, without the two logo videos. On by
  default on Windows and Linux, off on Mac; takes effect after a restart. Contributed by Rettend.
- **Untradeable luxuries in deals**: in the deal screen, a luxury a player holds but cannot trade
  (received from another deal or a city-state) is shown greyed in the available column, and its
  tooltip says where the copies come from. On by default. Contributed by huchenlei.
- **Team resources**: a resource a teammate can see but you cannot yet is shown on the map with a faded
  icon. Built in from Team Resource Visibility Sharing by 号码菌; the Workshop mod is turned off while
  the setting is on. On by default.

## BetterGameExperience 0.15.0

Multiplayer games need every human player on 0.15.0 for the **[all players]** fixes: a lobby that
mixes 0.14.0 and 0.15.0 turns them off.

### Installation and updates
- **Linux (Steam Play / Proton)**: BetterGameExperience can now be installed and updated on Linux,
  for the Windows version of the game run through Proton. One terminal command downloads the
  release, checks its signature and the SHA-256 of every file, then installs it (see the README).
  Contributed by etbala.
- **Update check without curl**: the update check and bug reports now use Windows' own network
  functions instead of curl.exe, so they also work under Wine and Proton. Contributed by etbala.

### Game versions
- **Civilization VI 1.0.12.72 is no longer supported**: its players have moved to 1.0.12.74. On
  1.0.12.72, BetterGameExperience installs no fix at all and says so on the main menu, in the lobby
  and on the bug report button.
- **1.0.12.58 with the June 2024 game files**: since 0.14.0, this combination got no fix at all. It
  is recognized again.

### Multiplayer fixes [all players]
- **Absent player's turn**: when another player ended an absent player's turn, the game could reopen
  it on its own (a unit with moves left), and nobody was left to end it: the turn was stuck. A turn
  ended by another player now stays ended.
- **City-state vision after a war**: a player who became suzerain of a city-state again after a war
  with it (common in Teamer games) never got its vision back. The vision now comes back, and games
  already affected are repaired at the next turn.
- **Invisible goody huts after a reload**: since 0.14.0, goody huts in the fog disappeared from the
  map after a reload or a resync. They show again.
- **Bigger network pieces**: large network messages (saves, sync checks) are now sent in 16 KB pieces
  instead of 1.2 KB, only in a game where every connected player has 0.15.0. A player without
  BetterGameExperience, or with another version, brings back the game's size at once.

### Multiplayer
- **Faster sync checks on the host**: at the end of each turn, the host no longer recomputes the same
  sync data for every player. Only the host needs 0.15.0 for this.
- **Automatic reload when a player stays out of sync**: when one sync check would send a player more than
  500 KB of repairs, or repair 30 objects (a player who rejoined mid-turn could get almost 6 MB at every
  turn), the host now reloads the game for everyone. At most once every 10 turns; beyond that, the chat
  says so.
- **Long turn changes after a rejoin**: the three changes above target the long turn changes seen after
  a player rejoins (up to 45 s per turn). The gain still has to be confirmed in real games: tell us
  what you see.
- **Fewer desyncs after a repair**: when the host sends an object again to repair a desync, the
  player's game now reads it back exactly as the host wrote it. Unit operations, AI research and
  culture boosts and a World Congress analysis kept part of their old content, and AI behavior trees
  stayed unlinked. In a test with AI civs, full reloads went from 2 to 0. Only the player needs
  0.15.0 for this. Setting in the advanced options, on by default. Contributed by OzrielTheLost.
- **Seat swap with a player without BetterGameExperience**: swapping seats in the lobby could make the
  host count a player without BetterGameExperience as equipped, and turn the fixes on for them. Each
  announcement is now tied to the player's Steam account.
- **Ready kept in the lobby**: a host change that leaves the game settings as they were no longer
  clears the players' Ready. When a player's settings still differ from the host's once the host is
  Ready, the chat says so and asks that player to rejoin.
- **Lobby after a cancelled restart (MPH)**: after a restart from the lobby was cancelled, the next
  game created or loaded from the lobby made every player load it twice. It now loads once.
- **Lobby of a saved game**: joining it could show "invalid player options" for DLC or mod leaders
  until the game setup was reopened. The player list is now rebuilt.

### World Congress
- **Second return to the vote**: a player who went back to the vote a second time could no longer
  cast all their votes. The votes already sent are now kept.

### Faster loading
- **Loading screen CPU use**: since 0.14.0, the loading screen could keep running without frame pause
  or VSync after the map was ready, at full CPU. This fast phase now ends as soon as the terrain is
  ready (3 s at most).

### Interface
- **Spy success chance**: the chance shown when choosing a spy mission now counts the escape: a
  success that requires an escape only pays off if the spy gets away. It assumes the best escape
  route and no counterspy, like the game. On by default (Interface settings).
- **Team pings**: the ping volume and key bindings are kept across game loads and restarts.
- **Settings tab**: reopening the BetterGameExperience tab could show old values.

## BetterGameExperience 0.14.0

Multiplayer games need every human player on 0.14.0 for the **[all players]** fixes: a lobby that
mixes 0.13.0 and 0.14.0 turns them off.

### Installation and updates
- **Signed files**: the installer and both BetterGameExperience DLLs now carry a code signing
  certificate (Certum, open source developer). Windows shows the publisher in the file properties and
  in the installer prompt, and SmartScreen and antivirus warnings should become rarer.

### Game versions
- **Civilization VI 1.0.12.58**: BetterGameExperience now recognizes this older version of the game,
  DX12 and DX11. Each game version uses its own addresses, and a game whose files do not match its
  version installs no fix at all.
- **Unsupported game version**: a player whose game version is not supported by BetterGameExperience
  is announced in the chat on arrival (the message used to say the copy was not the current Steam
  version).

### Multiplayer fixes [all players]
- **Fewer desyncs after a reload**: a game loaded on one machine computed slightly differently from
  the game running on the others. Players' remembered improvements were rewritten at load, event
  listeners ran in another order, the AI kept its leader's preferences for good (Sejong: -75% Great
  Prophet points), and the units given when a district is created (AI difficulty bonuses, later era
  starts) were created in another order. A loaded game now computes like a running one. Contributed
  by OzrielTheLost.
- **Same math on every processor**: some calculations (exponentials, powers) could round differently
  on processors with and without FMA3 instructions. Every machine now computes them the same way.
  Contributed by OzrielTheLost.
- **Unit swap**: swapping two units could leave one of them halfway, stacked on a tile with another
  unit (a swordsman on a crouching tiger). Both units now finish their move.

### Multiplayer
- **Desyncs repaired without a reload**: when an object stays out of sync, the host now sends all of
  its data, and the player's game repairs it in place instead of drifting until a full reload. Only
  the host needs 0.14.0 for this. Contributed by OzrielTheLost.

### World Congress
- **Congress turn after a forced turn end**: when the simultaneous turn end forced a player's turn to
  end, the congress turn could end two seconds after it opened, without a vote. The congress turn now
  starts with a full timer, the vote window reopens when the turn ended without a vote, and the
  congress button shows the current session.

### Faster loading
- **Faster reloads**: when the mods are the same, a reload keeps the configuration step and leaves the
  mods' texts as they are, the last loading phase no longer waits between steps, and the VSync wait
  is lifted on DX11 too. Measured on a small map: 13 s down to 9 s. Settings in the advanced options,
  on by default. Contributed by OzrielTheLost.

### Interface
- **Deal screen shortcuts**: in the "available" column, Shift+click adds as much as the deal accepts
  and Ctrl+click adds ten times a click, on resources, gold, gold per turn and favor. On by default.
  Contributed by huchenlei.
- **District discount badge**: after a discounted district was placed in one city, another city
  already viewed kept showing the discount while it cost the full price.
- **Production overflow**: the "+N" on the city banner stayed after the turn had spent it.

### Settings
- **New interface additions from updates**: a new setting at the top of the Interface section. Set
  to "Disabled", the interface additions brought by later updates arrive turned off, and the ones you
  have keep their current state.

## BetterGameExperience 0.13.0

Multiplayer games need every human player on 0.13.0 for the **[all players]** fixes: a lobby that
mixes 0.12.0 and 0.13.0 turns them off.

### Game update 1.0.12.74
- **Civilization VI update of 19 November (1.0.12.74)**: BetterGameExperience now recognizes the
  updated game, DX12 and DX11. Earlier versions install none of their fixes on it. Contributed by
  yodha.

### Multiplayer fixes [all players]
- **Player who drops**: the game handed a player who dropped to the AI on each machine separately,
  with no message between them, so the machines could play that turn differently and desync. The
  slot now stays human, and the host ends the absent player's turn once every connected human has
  ended theirs. A kicked player is still taken over by the AI. Contributed by yodha.
- **Reload of everyone**: when a player's game no longer matches, the host now starts the reload
  itself and every player loads the same copy of its game; the turn starts only once every player
  has loaded it and their game has been checked. A player who still differs is reloaded once more.
  Contributed by yodha.

## BetterGameExperience 0.12.0

Multiplayer games need every human player on 0.12.0 for the **[all players]** fixes: a lobby that
mixes 0.11.0 and 0.12.0 turns them off.

### Multiplayer fixes [all players]
- **Desync after a rejoin**: a player who rejoined, or was reloaded alone, ran a freshly loaded game
  against the others' running ones. The two differ in data the sync check does not cover, so the
  game drifted again and reloaded that player over and over. Now, when a player's game no longer
  matches, the host says why in the chat and everyone reloads the host's game at once; the host
  waits for every player's check of the reloaded game, then the turn starts for everyone.
  Contributed by yodha.
- **Rejoin at the end of a turn**: a player who rejoined during a turn end was checked against the
  next turn, which caused a needless repair then a reload every two turns. Contributed by yodha.
- **Multiplayer Helper remap**: after a remap, the host ran the newly generated game while every
  other player ran it loaded from the host's save, and the AI made slightly different choices on
  each side (repairs of several MB per turn in a game of 8 players). The host now loads its own save
  too, so every machine runs the same game. Cost: one extra loading screen for the host, once per
  remap. Contributed by yodha.
- **Each game starts clean**: some of the game's counters carried over from one game to the next in
  the same session, so objects were numbered differently from the other players'. Contributed by
  yodha.

### Multiplayer
- **Double load when a saved game is launched**: the host no longer sends a second copy of the game
  to players still loading, which made some of them load twice. When one is still turned down, the
  chat says "Double load prevented". Contributed by yodha.
- **Damaged network messages**: a message that would wipe the game settings is now refused too. The
  chat names the player and what was prevented ("Game freeze prevented", "Game settings wipe
  prevented"). Contributed by yodha.
- **Messages cut at the end of a load**: a message queued during a load is no longer glued to a
  message still arriving in pieces. Contributed by yodha.
- **BetterGameExperience fixes decided at load**: the decision to turn the **[all players]** fixes
  on is checked again at load and when the loading screen closes, a new host after a host migration
  takes it over (players joining after a migration used to play without them), and muted players
  stay muted after a reload. Contributed by yodha.
- **Outdated copy of the game**: a player whose game is not the current Steam version is announced
  in the chat on arrival, since BetterGameExperience's network fixes cannot work on their PC.
- **Game paused popup**: it no longer piles up during loads nor shows over the loading screen.
- **Game setup**: team pings can no longer be turned on or off once the game has started (the
  change did nothing, or left pings running), saved games included. No First/Last moves and team
  pings can no longer be turned on in a lobby where a player lacks BetterGameExperience or the right
  version, but can still be turned off. Contributed by mariusbw.

### No First/Last moves
- The option stays on once turned on. The host no longer waits for a player who was not ready two
  turns in a row, and says so in the chat. A player whose host sends no start signal for 75 s starts
  their turn alone. Contributed by yodha.
- **Quieter chat**: the activation message is down to "No First/Last moves enabled.", and the
  "Orders held" / "go!" lines show once per game instead of every turn. The "has
  BetterGameExperience enabled" announcement is sent once per lobby, not every time the lobby
  screen opens again.

### Faster loading
- New settings in the BetterGameExperience tab, all on by default, that shorten loads without
  changing the game: faster asset lookup (several seconds from the main menu), gameplay database and
  mods' texts kept between loads when the mods are the same (about 1.5 s each), no VSync wait on
  loading screens (about 2 s, only when VSync is on), one Lua cleanup when the interface closes
  (about 2 s before a remap), a lighter first load for the host at a remap (about 10 s), and a faster
  choke point analysis when a map is generated (about 2 s, same result). The AI choke point log
  (AI_ChokePoint.csv, 12 MB) is no longer written by default.
- **Job threads**: idle threads waste less processor time while waiting (settings in the same tab).

### Interface
- **Highest unit formation first**: in the production list, a unit's main button trains the highest
  formation the city can train (army, else corps; armada, else fleet at sea), and the single unit
  moves to the drop-down under it. Gold and faith purchases are unchanged. On by default.
  Contributed by huchenlei.
- **Early housing warning**: your city banners show an orange house one housing below the cap
  (growth -50%) and the red house as soon as the city reaches it (-75%); the game only showed the
  red house once over the cap. On by default. Contributed by huchenlei.
- **Policy cards**: their effects no longer disappear for the rest of the game when the government
  screen is first drawn at a bad moment (seen after reloading a game); they used to come back only
  after another reload.
- **Unit flags**: combat units with charges (Roman legion, toa, nau…) show their promotions again
  instead of their charges; builders, military engineers and other civilians and support units
  still show their charges.

### Bug report
- Logs holding sign-in tokens (FiraxisLive.log, EOS.log) are left out, and long logs keep their
  beginning and end. Contributed by yodha.

## BetterGameExperience 0.11.0

Multiplayer games need every human player on 0.11.0 for the **[all players]** fixes: a lobby that
mixes 0.10.0 and 0.11.0 turns them off.

### Multiplayer fixes [all players]
- **Unit production bonuses that wear away**: removing a percentage bonus to unit production (the
  +30% to Builders from Ilkum, or a city's bonus to a unit type) took away slightly more than it had
  added, about 0.4% each time, and the loss grew with every swap of the card. Removing a bonus now
  takes away exactly what it added. Saves keep the loss already built up. Contributed by Serianol.

### Multiplayer
- **Game frozen right after loading in**: a player on a slow connection could receive the game a
  second time from the host just after their own load ended, reload it from the map and freeze. That
  late second copy is now turned down; joining, reconnecting and resyncs work as before.
- **Crash when loading a save after another game**: the reconnection of players relayed through the
  host (0.10.0) could read the previous game's connection, already closed, and crash the game while
  the next one loaded. Contributed by yodha.
- **Game setup**: the game options added by BetterGameExperience are greyed out when the host has
  BetterGameExperience turned off.

### Team pings
- New artwork and sounds for the wheel, the markers and each call, installed with
  BetterGameExperience. They are only added to a game when the host turns team pings on and every
  player has BetterGameExperience, so a player without it can still join the lobby. Contributed by
  mariusbw.
- **Team ping volume** sits right under sound effects in the audio options, at the main menu as well
  as in a game, and the ping shortcuts stay listed in the key binding options. Contributed by
  mariusbw.

### Settings
- **BetterGameExperience tab**: turning BetterGameExperience on or off always asks to restart the
  game. Switching a setting back to its previous value without reopening the screen is saved again;
  it used to be ignored.

## BetterGameExperience 0.10.0

Multiplayer games need every human player on 0.10.0 for the **[all players]** fixes and for team
pings: a lobby that mixes 0.9.x and 0.10.0 turns them off.

### Multiplayer fixes [all players]
- **Players stuck on "not ready"**: a diplomatic action (an embassy, a deal) received right as the
  turn ended could make the host start the next turn too early. Some players then began it already
  marked as done and could not get ready again. The next turn now waits for the game's own check,
  and the action is still applied.
- **Spectators (Better Spectator Mod)**: the spectator rework from 0.9.0 is suspended until it has
  been tested more thoroughly, because games with a spectator were less stable. BetterGameExperience
  no longer changes the spectators' civilization level and no longer replaces Better Spectator
  Mod's scripts, and the « Better Spectator Mod for spectators » setting is gone for now. Spectators count again as major civilizations for
  scripts, victories and score, as with Better Spectator Mod alone. Tourism and World Congress votes
  still leave them out.
- **Kept for spectators**: changing the player a spectator watches still does not desync the game,
  and the spectator's turn still ends on its own after an MPH pause. Both fixes now apply to Better
  Spectator Mod's own scripts.

### New
- **Team pings (BGE)**: mark a tile for your team with **X**, or hold **X** for a wheel of calls
  (danger, on my way, assist, enemy missing); **Alt+1–4** send them directly. Teammates see and hear
  the ping with the sender's name, spectators see both teams. Off by default: the host ticks **Team
  pings (BGE)** in game setup. Shortcuts in **Options → Key Bindings**, volume under **Audio**,
  `/mute name` blocks a player's chat and pings. Contributed by mariusbw.

### Multiplayer
- **Players relayed through the host**: two players whose direct connection failed when joining
  go through the host for the rest of the game, and are both dropped if the host leaves. During the
  simultaneous turn start, BetterGameExperience now tries to connect them directly again (up to
  three tries) and says so in the chat. Contributed by yodha.
- **Pings stuck at 0 ms**: the ping of a player in the player list no longer stays frozen at 0 ms
  after joining; it is measured again every 5 seconds. Leaving and rejoining to "fix" it, which
  often caused a desync, is no longer needed. Contributed by yodha.
- **Damaged network messages**: the protection added in 0.9.0 now also works with the DirectX 11
  version of the game. Contributed by yodha.
- **Players without BetterGameExperience**: the in-game warning about a player who joined without
  BetterGameExperience no longer stops on a script error. Contributed by yodha.

### Installer
- The installer downloads and relaunches the game without starting hidden helper programs, and
  carries version information: antivirus software should flag it less often.

## BetterGameExperience 0.9.1

Compatible with 0.9.0 in multiplayer: players on 0.9.0 and 0.9.1 play together with every fix on.

### Interface fixes
- **Report screen**: the Yields and Cities tabs work again. The policy card effect calculation,
  loaded in the same screen, replaced some of the screen's own data and broke them. The Policies and
  City-States tabs no longer fail on a row with great person points, and sorting a column of the
  Cities tab no longer fails when the Yields tab was not opened first.
- **Discounted districts**: the discount shown is now the one the game applies. The game updates a
  district's cost only at certain moments (a new technology or civic, a new city, a district of the
  same type placed or completed), so the list could show a discount the game only gave a few turns
  later.

## BetterGameExperience 0.9.0

Includes everything from the 0.8.1 pre-release. Multiplayer games need every human player on 0.9.0
for the **[all players]** fixes: a lobby that mixes 0.8.x and 0.9.0 turns them off.

### Multiplayer fixes [all players]
- **Spectators (Better Spectator Mod)** no longer count as major civilizations: they are out of the
  player lists used by scripts, victories and score. BetterGameExperience now ships its own versions
  of Better Spectator Mod's scripts, made for this. Contributed by banipouz.
- **Desync caused by a spectator**: changing the player a spectator watches no longer desyncs the
  game (Better Spectator Mod wrote it into the game's data, on the spectator's machine only).
- **Spectators in the leader ribbon**: players no longer see spectators in the ribbon at the top
  right, where they appeared as an AI, with a « ? » portrait, their name and yields.
- **Spectator's turn after a pause**: after an MPH pause, the spectator's turn ends on its own
  again, instead of waiting for the spectator to end it by hand.

### Multiplayer
- **Damaged network messages**: a damaged message, seen when a player disconnected, could freeze the
  game until it ran out of memory minutes later. Impossible values in such a message are now dropped
  and the game goes on, and a line in the chat tells everyone. A damaged game or player
  configuration is no longer applied, instead of erasing the configuration. This protects the
  players who have BetterGameExperience. Contributed by yodha.
- **No First/Last moves with a spectator host**: the turn now starts as soon as the players are
  ready, instead of holding them until the safety delay.

### New
- **Research and civic progress**: in the top-left panel, next to the name of the current
  technology and civic, **x/y** shows the science (culture) already put in and the total cost,
  followed by **(+z)** when the game keeps science (culture) in excess from a technology (civic)
  finished with more than its cost. A setting turns it off.
- **Disable Advanced UI indicators (BGE)**: a new game option, just below No First/Last moves,
  unticked by default. When the host ticks it, no player sees the research and civic progress
  (**x/y (+z)**) or the stored production of cities, whatever their own settings. It is read again
  for each game, so moving on to a game without it, without restarting Civ VI, shows them again.
- **Cancel production from the city banner**: right-click the production icon on the banner of
  one of your cities to remove the item being produced, as in the production panel.
- **Discounted districts**: in the production list, a district whose cost is reduced (you have fewer
  of that district than your average) shows its discount, for example **-40%**. It updates as soon
  as a district is placed, since placing one can end the discount. Districts that do not count in
  the average, such as Vietnam's Thành, are shown too.
- **Stored production**: a city's banner, the city panel and the production panel show the
  production the city keeps in reserve (overflow from a finished item, or a turn spent without
  producing; the game keeps at most one turn), which is added to its production next turn. On the
  banner of a city without production it appears as **+N**.
- **BGE Check**: in a multiplayer lobby, the host has a **BGE CHECK** button, next to MPH's MOD
  CHECK, which asks every player for their BetterGameExperience version and posts the result in
  the chat: same version, other version, installed but disabled, or no answer.
- **Arrival message**: when you open a lobby with BetterGameExperience enabled, the chat says so,
  with your exact version.

### Interface fixes
- **City panel after removing the production**: the panel at the bottom right now updates when the
  only item in the queue is removed, instead of still showing it.
- **Right-click on the current production**: it now removes it from the Production tab too, not
  only when the queue is open.
- **MPH lobby**: outside a draft, the player list moves back up into the empty space MPH keeps
  for its draft, and the stray « . » shown above it in a reloaded game is gone.
- **Diplomacy screen**: after meeting a player whose team was missing from the game's team list, the
  leader icons failed every turn, and opening the diplomacy screen could hide the whole interface
  for good. The icons work again, and if the diplomacy screen fails to open, the interface comes
  back.
- **Imhotep**: his effect now shows the amount at the game's speed (87, or 175 for an Ancient or
  Classical wonder, at Online speed), in the Great People screen and the Civilopedia, instead of 175
  in every case.
- **MPH pause**: the MULTIPLAYER HELPER menu and the remap vote now show above MPH's pause screen,
  with buttons you can click.
- **Top panel**: the average amenities per city are rounded to the nearest whole number instead of
  down.
- **Report a bug (BGE)**: the save is now attached to the report; only the autosaves were sent.

### Settings
- The new interface features (cancel from the banner, discounted districts, stored production,
  research and civic progress) and Better Spectator Mod's scripts each have a setting in the
  BetterGameExperience tab, on by default.

## BetterGameExperience 0.8.0

Multiplayer games need every human player on 0.8.0. The end-of-turn deal fix only protects the
players who have it: a single player still on 0.7.x can bring the stuck turn back for everyone. In
the lobby, the host sees in red who has another version, and a lobby that mixes 0.7.x and 0.8.0
turns the **[all players]** fixes off.

### Multiplayer fixes [all players]
- **Turn stuck in a loop after a deal between humans**: a deal proposed or accepted just as your
  turn ended could reach the host after the end of the turn. The next turn then kept restarting for
  some players, a return to the lobby was needed, and the game often desynced. Such a deal is no
  longer sent once your timer has run out, or when no human still has their turn active: a line in
  your chat tells you so. Deals with AIs are unchanged.

### New
- **Report a bug (BGE)** button in the Esc menu, under Options. Describe the problem: BGE sends a
  save, the latest autosaves and the game logs (your Windows user name removed), and a line in your
  chat gives the report number. The other players see in the chat that a report is being sent. If
  sending fails, the zip is copied to your Desktop.

### Interface fixes
- **Policy card effects**: Rationalism, Grand Opera, Simultaneum and Free Market now also count the
  flat yields added to the buildings they boost (governors…), not only the buildings' base yield.
  City-state bonuses on these buildings stay out, as in the game, which does not multiply them.
- **Trade route chooser**: for a domestic route, the Gold that Poundmaker's ability gives the
  destination city (+1 per Camp and per Pasture) is now shown, with a tooltip line naming the city.
- **Top panel**: the population button also shows the average net amenities per city (green from
  +3, red below 0).
- **Main menu**: the version of BetterGameExperience is shown in the bottom-left corner, after the
  game's and MPH's (`… - MPH / … - BGE / 0.8.0`).

### Settings
- **"No First/Last moves (BGE)"** game option: now checked by default. The host can still uncheck it.

## BetterGameExperience 0.7.0

Multiplayer games need every human player on 0.7.0 for the **[all players]** fixes: a lobby that
mixes 0.6.x and 0.7.0 turns them off.

### Gameplay fixes [all players]
- **Stacked units**: two military units of the same class can end up on the same tile (unit bought in
  an occupied city, interrupted move, teleport…). The extra unit no longer counts in flanking and
  support bonuses: two stacked units next to the target give +2, not +4. City defense is unchanged.

### World Congress
- **Removed**: the 0.6.x fixes that kept the turn from ending during the vote (no automatic end of
  turn, no forced end of turn on an empty list of resolutions, 240 s on MPH's timer). The game's
  and MPH's timer and end of turn apply again during the vote. The **Back to the vote** button,
  the welcome screen once per session and the luxuries recalculation stay.

### Interface fixes
- **City-States screen**: envoys you have placed but not confirmed yet are no longer lost when the
  screen refreshes (another player's envoy, a quest, a war or a peace). They are only removed if
  the city-state is destroyed or your team declares war on it.
- **Deal screen**: the available Gold button works again. It could stay unclickable after an earlier
  deal (game bug).
- **Whole map from the start** (on by default): the minimap and the camera cover the whole map
  from the first turn, so you no longer need map pins at the edges of the map. Unexplored areas stay
  hidden. Purely local.
- **Movement range of a unit on an enemy district**: no more lag spike when you select it (unfinished
  enemy encampment), zones of control (red tiles) are shown, and water tiles the
  unit can't enter yet (coast before embarkation, ocean before Cartography) are no longer offered.

### Settings
- **Reset BGE** button in the BetterGameExperience tab: puts every setting back to its default
  value.
- New advanced diagnostic setting, off by default: **Measure movement range cost (in time)**.

## BetterGameExperience 0.6.1

Includes everything from the 0.6.0 pre-release. Multiplayer games need every human player on 0.6.0
or 0.6.1 for the **[all players]** fixes: a lobby that mixes 0.5.0 and 0.6.x turns them off.

### Installation and updates
- The installer no longer shows the Steam launch option after installing: it just tells you
  everything is in place, and you can close it. The game's update notice is enough to stay up to
  date. A launch option you already added keeps working.
- The installer is now named `BetterGameExperience_V<version>.exe`. When you run it, it deletes the
  older installers from the same folder (usually Downloads).

### Multiplayer
- **"No First/Last moves (BGE)"** **[all players]**: you now stay on the turn processing screen,
  End Turn button included, until the host starts the turn, instead of seeing your turn open with
  your orders refused.

### World Congress
- *(experimental)* **[all players]** While you wait for the other players, a **Back to the vote**
  button reopens the vote window with your votes and the right amount of Diplomatic Favor.
- *(experimental)* The turn no longer ends against your will during the vote: no automatic end of
  turn, no forced end of turn on an empty list of resolutions, and MPH's timer gives the planned
  240 s for the vote.
- *(experimental)* **[all players]** The luxuries affected by a ban are recalculated at each session.
- The World Congress welcome screen and its sound show only once per session, instead of coming
  back each time another player returns to the vote.

### Interface fixes
- With Better Spectator Mod, the top bar shows your teammates' strategic resources again, and the
  resources a teammate unlocks.

## BetterGameExperience 0.6.0 (pre-release)

Multiplayer games need every human player on 0.6.0 for the **[all players]** fixes: a lobby that
mixes 0.5.0 and 0.6.0 turns them off.

### Installation and updates
- The installer no longer shows the Steam launch option after installing: it just tells you
  everything is in place, and you can close it. The game's update notice is enough to stay up to
  date. A launch option you already added keeps working.
- The installer is now named `BetterGameExperience_V<version>.exe`. When you run it, it deletes the
  older installers from the same folder (usually Downloads).

### Multiplayer
- **"No First/Last moves (BGE)"** **[all players]**: you now stay on the turn processing screen until
  the host starts the turn, instead of seeing your turn open with your orders refused.

### World Congress [all players]
- *(experimental)* While you wait for the other players, a **Back to the vote** button reopens the
  vote window with your votes and the right amount of Diplomatic Favor.
- *(experimental)* The turn no longer ends against your will during the vote: no automatic end of
  turn, no forced end of turn on an empty list of resolutions, and MPH's timer gives the planned
  240 s for the vote.
- *(experimental)* The luxuries affected by a ban are recalculated at each session.

### Interface fixes
- With Better Spectator Mod, the top bar shows your teammates' strategic resources again, and the
  resources a teammate unlocks.

## BetterGameExperience 0.5.0: first public release

BetterGameExperience (BGE) fixes and speeds up Civilization VI: Gathering Storm with two DLLs placed next to
the game files. **No game file is replaced**, so Steam file checks and game updates don't remove
it. Works with DirectX 11 and DirectX 12, BBG, Better Spectator Mod and MPH.

Every change is listed below, grouped by category. Changes marked **[all players]** change the game
rules: they only turn on when every human player in the lobby has the same BetterGameExperience version.
Everything else only affects your own machine. It is safe to play with people who don't have the mod.

### Installation and updates
- `BetterGameExperience.exe` installer: install, update, repair and uninstall. It finds the game in your
  Steam libraries, and checks the signed release manifest and the SHA-256 of every file before
  copying anything.
- Two files are added next to the game files: `winmm.dll` and `BGD_GameCore_XP2.dll`. Older
  installs (0.3.0 and before) are cleaned up automatically. A `winmm.dll` from another mod is never
  overwritten.
- In-game update notice in the main menu, including MPH's menu. **Update** closes the game, installs
  the new version and offers to restart the game.
- "Pre-release" checkbox in the installer to test upcoming versions, with a one-click return to the
  stable release.
- Optional Steam launch option that checks for updates every time you start the game.
- Installer in 11 languages, the ones Better Balanced Game supports. It follows the Windows language,
  and you can pick another one at the bottom of the window.

### Settings
- New **BetterGameExperience** tab in the game Options. It has a master switch that turns everything off
  without uninstalling, a setting for every feature, and advanced options hidden by default. It tells
  you when a change needs a restart.
- Credits for the authors of the built-in interface mods.
- All in-game text is available in the 11 languages of Better Balanced Game: English, French, German,
  Spanish, Italian, Japanese, Korean, Polish, Brazilian Portuguese, Russian and Simplified Chinese.

### Multiplayer
- **Lobby check**: every machine reports its BetterGameExperience version, and the host decides for
  everyone. Chat messages prefixed `BGE -` tell who is missing the mod or has another version.
  Rejoining players are handled. If someone joins without the mod while **[all players]** fixes are
  on, the host gets a warning.
- `BGE -` chat messages are sent in English, so players without the mod can read them. Players who
  have the mod see them in their own game language.
- **"No First/Last moves (BGE)" game option** **[all players]**:
  - Every player starts their turn together. Orders are held, and the timer stays stopped, until
    everyone has finished loading (60 s at most).
  - The turn ends for everyone when the host's timer runs out.
  - MPH's old turn sync is turned off.
- Loaded games in MPH's lobby: city-states no longer cause "Invalid player options" and a greyed-out
  Ready button.

### Gameplay fixes [all players]
- Worked tiles: a city no longer works a 2/1 tile while a 2/2 tile is free (Food and Production
  focus).
- Better Spectator Mod spectators no longer count in tourism. They can't vote in the World Congress
  and can't be the target of a resolution. They can still view the Congress screen.
- Naval units can teleport to a city from any naval district (Harbor, Water Park, Canal…), not only from
  a city center, just like they could teleport from a city to any naval district. (no more admiral stuck on a one tile lake)

### Interface fixes
- Attack buttons (city, encampment, nuclear strike from a silo) are drawn above unit flags, where you
  can click them.
- Ranged attack from a city that isn't selected takes one click, not two.
- In city/district ranged attack targeting mode, clicking an enemy unit's flag fires at it.
- The camera no longer recenters when you click an attack button (this can be turned back on).
- The production turn counter now includes government bonuses: Fascism, Autocracy and Merchant
  Republic.
- A wonder dropped from the production queue after two swaps is put back.
- The current production properly updates when you switch to another city.
- The top bar's empire yields update after a governor action or a great person.
- *(experimental)* Keyboard shortcuts no longer stop working after a diplomacy screen closes the Esc
  menu, or after a double Congress popup.
- Esc now closes the Envoys screen properly, so pending envoys no longer block the end of the turn.
- *(experimental)* The Settler lens is redrawn after a city is founded, and tiles too close to a city
  are shown as forbidden.
- Enter follows your "Next action" key binding, meaning you can remove it for another keybind. Shift+Enter still forces the end of the turn.
- The movement range now shows for a unit on an enemy defensible district.
- *(experimental)* Map pins are no longer rebuilt when nothing changed, which means less lag in multiplayer.

### Built-in interface mods
Each one can be turned off in the BetterGameExperience tab. If you also have the Workshop mod, the built-in
version from BGE replaces it.
- **Builder charges** on unit flags (from Better Builder Charges Tracking, by wltk).
- **Trade route turns remaining** on your traders' flags (new).
- **Clear notifications** button (from NotificationClear, by 336tarot).
- **Extended top panel**: food, production, population and luxuries, with details per city (from
  TopPanel Extension Pro, by 号码菌 / Azukii).
- **Policy card effects**: each card shows its actual gain for your empire (from Extended Policy
  Cards, by Aristos). Better Report Screen is no longer needed. Fixed values for:
  - Raj, Medina Quarter, Monasticism and Civil Prestige;
  - Conscription and Levée en Masse;
  - the Praetorium and Colonial Taxes cards;
  - great person points, now shown as [icon]+x.
- **Better report screen** with Deals, Units, Policies, City-States and Cities tabs (from Better
  Report Screen, by Infixo), with the same fixes.

### Performance and comfort
- Faster turn processing:
  - During a cascade of war declarations, city and diplomacy updates happen only once. The measured
    turn was 2.4 s faster (−82 % on the cascade). => drastically reduced lag from city-states switching sides in a war.
  - Two caches speed up the AI's turn: buildable improvements and tile yields.
  - Results are identical to the base game, so these are safe with players who don't have the mod.
- Nuclear strike animation runs 20× faster when Quick Combat is on: about 0.6 s instead of 11 s.
  Display only.
- The frame limiter offers 45, 75, 90 and 100 FPS.

### Known limitations
- The mod targets the current official game build. After a game update, the affected features turn off on
  their own until BetterGameExperience is updated.
- A player who joins mid-game without the mod while **[all players]** fixes are on will desync. The
  host is warned.
- Fixes marked *(experimental)* haven't been tested in a real game yet, or their impact has yet to be fully measured.
- Translations other than English and French were made without a native speaker's review. Corrections
  are welcome.
