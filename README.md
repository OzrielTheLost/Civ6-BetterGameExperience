# BetterGameExperience (BGE)

[Français](README.fr.md)

Fixes and speed-ups for **Civilization VI: Gathering Storm**, delivered as two DLLs placed next to
the game files. No game file is replaced, so Steam file checks and game updates leave it alone.
The startup DLL also writes the team ping artwork and audio to `DLC\BGEPings` when the game starts.

- Faster turns: the war-declaration cascades and AI checks that slow down big multiplayer turns are
  batched and cached, with results identical to the base game.
- Fixes for long-standing game bugs: worked tiles, attack buttons hidden behind unit flags, production
  turn counter, wonders dropped from the queue, stale top bar, Envoys screen, Enter key, and more.
- **No First/Last moves**: a game setting, on by default, that makes every player start and end each
  turn at the same moment.
- Popular interface mods built in and fixed: Better Report Screen, Extended Policy Cards, TopPanel
  Extension Pro, NotificationClear, Better Builder Charges Tracking, Team Resource Visibility Sharing.
- Works with DirectX 11 and DirectX 12, [Better Balanced Game](https://steamcommunity.com/sharedfiles/filedetails/?id=2865001760),
  Better Spectator Mod and MPH.
- Available in the 11 languages of Better Balanced Game: English, Français, Deutsch, Español,
  Italiano, 日本語, 한국어, Polski, Português (Brasil), Русский and 简体中文.

The full list of changes is in the [changelog](CHANGELOG.md), also available in
[Français](changelog/fr.md), [Deutsch](changelog/de.md), [Español](changelog/es.md),
[Italiano](changelog/it.md), [日本語](changelog/ja.md), [한국어](changelog/ko.md),
[Polski](changelog/pl.md), [Português (Brasil)](changelog/pt-BR.md), [Русский](changelog/ru.md) and
[简体中文](changelog/zh-CN.md).

## Install

### Windows

1. Close Civilization VI.
2. Download `BetterGameExperience_V<version>_Windows.zip` from the [latest release](https://github.com/OzrielTheLost/Civ6-BetterGameExperience/releases/latest),
   extract it, and run `BetterGameExperience_V<version>.exe`, the only file inside. The same
   `BetterGameExperience_V<version>.exe` is also on the release page, if your browser lets you
   download it directly.
3. Click **Install**. The installer finds the game in your Steam libraries, downloads the release,
   and checks its signature and the SHA-256 of every file before copying anything. Windows may ask
   for administrator rights if the game is in `Program Files`.

That's it: start the game as usual. A **BetterGameExperience** tab now appears in the game Options.

**Updates.** When a new version is out, the game's main menu offers it. **Update** closes the game,
installs it and offers to restart. You can also run the installer again at any time: a newer installer
removes the older ones from its folder.

**Uninstall.** Run the installer and click **Uninstall**. The game gets its original files back.

### Linux (Steam Play / Proton)

BGE works with the Windows version of the game, run through Proton. The native Linux version of
Civilization VI is not supported.

1. Close Civilization VI.
2. In a terminal, run:
   ```sh
   curl -fsSL https://github.com/OzrielTheLost/Civ6-BetterGameExperience/releases/latest/download/install.sh | sh
   ```
   The installer finds the game in your Steam libraries, downloads the release, and checks its
   signature and the SHA-256 of every file before copying anything. If the installer cannot locate
   the game, add this argument to the end of your command:
   `| sh -s -- --game-dir "/path/to/Sid Meier's Civilization VI"`
3. In Steam, right-click Civilization VI, then **Properties**:
   - In **General**, set **Launch Options** to:
     ```
     WINEDLLOVERRIDES="winmm=n,b" %command%
     ```
     If the field already has text, put `WINEDLLOVERRIDES="winmm=n,b"` at the very start, before
     any other variable and before `%command%`. Arguments for the game stay after `%command%`.
     For example, `MANGOHUD=1 %command% -windowed` becomes:
     ```
     WINEDLLOVERRIDES="winmm=n,b" MANGOHUD=1 %command% -windowed
     ```
     Without it, Proton uses its own `winmm.dll` and BGE does not load.
   - In **Compatibility**, force a Proton version for the game.

That's it: start the game from Steam. A **BetterGameExperience** tab now appears in the game Options.

**Updates.** When a new version is out, the game's main menu offers it. **Update** closes the game
and installs the new version. The game does not restart on its own: once the desktop notification
says the update is installed, start the game again from Steam. If the update fails, an error
message says why, and the previous version stays in place. You can also run the install command
again at any time.

**Uninstall.** Run the install command with `uninstall` at the end:
```sh
curl -fsSL https://github.com/OzrielTheLost/Civ6-BetterGameExperience/releases/latest/download/install.sh | sh -s -- uninstall
```
The game gets its original files back, and the installer removes its own files.

For a menu (status, reinstall, pre-release channel), run
`~/.local/share/BetterGameExperience/BetterGameExperience` in a terminal.

### macOS (preview)

The macOS version is still being tested. Every **[all players]** fix is ported, so Mac and Windows
players can play together with them on. Most interface additions are Windows only for now.
[Map pin hotkeys](map_pins/README.md) are available in the Mac preview. Shift+A, Shift+D and
Shift+S still need confirmation in game.

1. Close Civilization VI.
2. Download `BetterGameExperience_V<version>_macOS.zip` from the [latest release](https://github.com/OzrielTheLost/Civ6-BetterGameExperience/releases/latest)
   and open it: you get `BetterGameExperience.app`.
3. The app is not notarized by Apple, so macOS refuses to open it with a double-click. Right-click it,
   then **Open**, and confirm (or **System Settings > Privacy & Security > Open Anyway**).
4. Click **Install**. The installer finds the game in your Steam libraries, downloads the release and
   checks its signature and the SHA-256 of every file. Nothing is written inside the game: BGE goes
   to `~/Library/Application Support/BetterGameExperience`, and the installer sets the game's Steam
   launch options so that BGE loads. If Steam is open, it offers to restart it.

That's it: start the game from Steam. A **BetterGameExperience** tab now appears in the game Options.

**Updates.** Each time you start the game, BGE checks for a new version and installs it.

**Uninstall.** Run the installer again and click **Uninstall**.

## In multiplayer

Most of BetterGameExperience only affects your own machine: you can play with people who don't have it, and
nothing desyncs.

A few fixes change the game rules. They're marked **[all players]** in the changelog, and they only
turn on when every human player has the same BetterGameExperience version. The lobby checks this on its
own. When the game starts, a `BGE -` message in the chat says whether these fixes are on, and who is
missing the mod. Players without the mod read these messages in English. Players who have it see
them in their own language.

One of them also works between different versions: when a player disconnects, their seat stays
human, so the AI doesn't take over their units, and the host ends their turns for them. Every human
player needs a version that handles disconnections the same way (the changelog says when a version
changes it). Up to 0.15.0, this needs everyone on the same version, like the other fixes.

**No First/Last moves (BGE)** is ticked by default in the game options; the host can untick it before
launching. Every player needs BetterGameExperience, at the same version.

**Disable Advanced UI indicators (BGE)**, just below, is unticked by default. When the host ticks it,
no player sees the research and civic progress (**x/y (+z)**) or the stored production of cities,
whatever their own settings.

**Fair Wonders & Great People (BGE)** is unticked by default. When several players finish the same world
wonder at the same turn change, it goes to the one with the most excess production, and a Great Person is
offered to the player with the most points. A culture victory is checked only once per turn change, after
every player has received their culture and tourism, so an attacker no longer gains from sitting before the
defender in the lobby. If several players qualify, the largest lead in tourists wins. Without the option, the
game follows the lobby order; with it, that order only breaks ties. The host must tick it before launching,
and every player needs BetterGameExperience, at the same version.

**Minimum War Duration (BGE)** is a drop-down menu: how long a war must last before peace can be made, from 5
to 20 turns at online speed. By default, the value of the game or of its mods is kept: 8 turns in the base
game, 12 with Better Balanced Game. At other speeds, the duration follows the game speed. The host must
choose it before launching, and every player needs BetterGameExperience, at the same version. Not tried in a
match yet.

**Accept teammates' delegations (BGE)** is off by default. In team games, a delegation sent by a
human teammate is accepted at once, without opening the leader screen, for every player with
BetterGameExperience. The host can turn it on in game setup.

**Team pings (BGE)** is off by default for new network games. The host can turn it on in game setup.
It uses the same lobby version check as No First/Last moves, including connected observers.
The host must select it before starting the game; it is locked for games already started,
including loaded saves. In a mixed lobby, unavailable POL options can be switched off but cannot
be switched on. Disable Advanced UI indicators and Accept teammates' delegations do not require POL.
Tap **X** over the map to mark a tile, or hold **X**, move toward a call and release. Up is danger,
right is on my way, down is assist, and left is enemy missing. **Alt+1–4** send missing, danger,
on my way and assist directly. Change the wheel or individual shortcuts in **Options → Key Bindings**. Teammates see the sender’s name for four seconds. Spectators see both teams.
Adjust **Team ping volume** under **Audio**. Type `/mute name` or `/unmute name` in chat to control
both chat and pings from that player. A blocked ping gives a silent local animation.
BGE ships the wheel artwork, transparent markers and sound cues. The host adds them
to the game when it launches, only if every player has BGE, so players without BGE can still join
the lobby.
[Editing ping types, icons and sounds](proxy/src/mods/pings/README.md).

## Settings

Everything can be changed in **Options → BetterGameExperience**: one setting per feature, and a master
switch that turns the whole mod off without uninstalling it. Hover a setting to see what it does.
The settings are stored in `rollover_proxy.cfg`, next to `BGD_GameCore_XP2.dll`.

## Something went wrong?

- The log is at `%LOCALAPPDATA%\Civ6RolloverProxy\RolloverProxy.log`. Please attach it to any bug
  report, with the game's `Lua.log` if the problem is in the interface.
- After a game update, BetterGameExperience turns off the affected features on its own until it is updated.
  The log says so.
- Report bugs and translation fixes in the [issues](https://github.com/Goaterino/Civ6-BetterGameExperience/issues).
  How the translations work: [textes/README.md](textes/README.md).

## Credits

The built-in interface mods build on the work of their authors:

- Better Report Screen, Real Modifier Analysis and ReportsList Loader: Infixo. Original Units and
  Deals tabs: Greg Miller. Thanks: nightfearer, Tyolan, copysoul, RohBang, Gorlod, Zergus, Rac,
  Aristos.
- Extended Policy Cards: Aristos.
- TopPanel Extension Pro: 号码菌 (Azukii). Thanks: JNNR.
- NotificationClear: 336tarot.
- Better Builder Charges Tracking: wltk. Thanks: DeepLogic, 小小雨10101.
- Team Resource Visibility Sharing: 号码菌.

## For developers

The technical index of the repository is in French: [SOMMAIRE.md](SOMMAIRE.md). It covers the
proxies, how they hook the game, the analyses behind each fix, and how to build, test and release.
Releases are built and signed by GitHub Actions only ([release/README.md](release/README.md)).

License: [MIT](LICENSE).
