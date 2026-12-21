//! Sync check notes shared by Windows (sync_notes.rs) and macOS (macos_sync_notes.rs): what
//! differed for a client at a turn-end check, for `partie.lua`, and the check's repair volume.

use std::collections::HashMap;

/// City loyalty: a small archive per city, not counted in the check's repaired archives (one wrong
/// input can make it differ in every city of an empire), only in its bytes.
const LOYALTY: &str = "City::CulturalIdentity";
/// Notes kept while `partie.lua` does not read them.
pub(crate) const MAX_NOTES: usize = 64;

/// The `sync_notes` setting (last occurrence wins; `on` by default).
pub(crate) fn enabled(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("sync_notes=")).last().map(str::trim) != Some("off")
}

/// What a differing archive is called in the chat, or `None` for those the game repairs silently
/// all the time (AI caches, visibility, modifiers) and for city loyalty, which the game itself never
/// compares (`loyaute`).
pub fn category(type_name: &str) -> Option<&'static str> {
    if type_name.starts_with("AI::")
        || type_name.starts_with("Visibility")
        || type_name.starts_with("DynamicModifier")
        || type_name == LOYALTY
    {
        return None;
    }
    Some(match type_name {
        "Unit" | "Formation" | "Player::Units" => "units",
        "Control::Contract" => "contracts",
        "Map" => "map",
        t if t.starts_with("City") || t.starts_with("District") || t == "Player::Cities" => "cities",
        t if t.starts_with("Player") => "players",
        _ => "game state",
    })
}

/// The check being handled.
pub(crate) struct Check {
    player: i32,
    /// The client has the sync level: it builds its objects on one side in place (`creation_sur_place`).
    in_place: bool,
    major: u32,
    categories: Vec<&'static str>,
    /// Objects the host has and the client not, and the other way round.
    missing: u32,
    extra: u32,
    /// Every repaired archive (silent ones included) and the bytes of their deltas.
    archives: u32,
    bytes: u64,
}

#[derive(Default)]
pub(crate) struct Notes {
    current: Option<Check>,
    /// Per client, checks in a row with a difference.
    streaks: HashMap<i32, u32>,
    /// For `partie.lua`: "player|major archives|checks in a row|missing|extra|category, category".
    notes: Vec<String>,
}

impl Notes {
    pub(crate) fn begin(&mut self, player: i32) {
        self.current = Some(Check { player, in_place: false, major: 0, categories: Vec::new(), missing: 0, extra: 0, archives: 0, bytes: 0 });
    }

    /// The client builds its objects on one side in place (it has the sync level, `loyaute`).
    pub(crate) fn builds_in_place(&mut self) {
        if let Some(c) = self.current.as_mut() {
            c.in_place = true;
        }
    }

    /// One archive's delta added to the repair.
    pub(crate) fn repaired(&mut self, type_name: Option<&str>, bytes: u64) {
        let Some(c) = self.current.as_mut() else { return };
        c.archives += u32::from(type_name != Some(LOYALTY));
        c.bytes += bytes;
    }

    pub(crate) fn differs(&mut self, type_name: &str) {
        let Some(c) = self.current.as_mut() else { return };
        if let Some(name) = category(type_name) {
            c.major += 1;
            if !c.categories.contains(&name) {
                c.categories.push(name);
            }
        }
    }

    /// An object on one side only: `missing` on the client, otherwise extra on it.
    pub(crate) fn one_sided(&mut self, missing: bool) {
        let Some(c) = self.current.as_mut() else { return };
        if missing {
            c.missing += 1;
        } else {
            c.extra += 1;
        }
    }

    /// The check is over; `handled` is false when the handler kept it queued (nothing compared).
    /// Returns (player, repaired archives, bytes) of a handled check.
    pub(crate) fn end(&mut self, handled: bool) -> Option<(i32, u32, u64)> {
        let c = self.current.take()?;
        if !handled {
            return None;
        }
        // Objects built in place make a big repair by nature (their creation data, the modifiers built
        // again, the AI deltas that come with them), and `creation_sur_place` judges whether it holds.
        let volume = if c.in_place && c.missing + c.extra > 0 { Some((c.player, 0, 0)) } else { Some((c.player, c.archives, c.bytes)) };
        if c.major == 0 && c.missing == 0 && c.extra == 0 {
            self.streaks.remove(&c.player);
            return volume;
        }
        let streak = self.streaks.entry(c.player).or_insert(0);
        *streak += 1;
        if self.notes.len() < MAX_NOTES {
            self.notes.push(format!("{}|{}|{streak}|{}|{}|{}", c.player, c.major, c.missing, c.extra, c.categories.join(", ")));
        }
        volume
    }

    pub(crate) fn take(&mut self) -> String {
        std::mem::take(&mut self.notes).join(";")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_and_major_archives() {
        for silent in ["AI::CityBuild", "AI::CultureAi", "Visibility::Instance", "DynamicModifier"] {
            assert_eq!(category(silent), None, "{silent}");
        }
        assert_eq!(category("Unit"), Some("units"));
        assert_eq!(category("Player::Units"), Some("units"));
        assert_eq!(category("Control::Contract"), Some("contracts"));
        assert_eq!(category("City"), Some("cities"));
        assert_eq!(category("PlayerCulture"), Some("players"));
        assert_eq!(category("Game::Instance"), Some("game state"));
    }

    #[test]
    fn notes_only_major_differences() {
        let mut n = Notes::default();
        n.begin(3);
        n.differs("AI::CityBuild");
        n.differs("Visibility::Instance");
        n.end(true);
        assert_eq!(n.take(), "", "silent repairs are not noted");
        n.begin(3);
        n.differs("Unit");
        n.differs("Unit");
        n.differs("Control::Contract");
        n.differs("AI::Operation");
        n.end(true);
        n.begin(3);
        n.differs("City");
        n.end(true);
        assert_eq!(n.take(), "3|3|1|0|0|units, contracts;3|1|2|0|0|cities");
        n.begin(3);
        n.differs("Unit");
        n.end(false);
        assert_eq!(n.take(), "", "a check kept queued was not compared");
        n.begin(3);
        n.end(true);
        n.begin(3);
        n.differs("Unit");
        n.end(true);
        assert_eq!(n.take(), "3|1|1|0|0|units", "a clean check ends the streak");
    }

    /// Every repaired archive counts in the volume, silent ones too; a check kept queued gives none.
    #[test]
    fn volume_of_a_check() {
        let mut n = Notes::default();
        n.begin(6);
        n.differs("AI::CityBuild");
        n.repaired(Some("Unit"), 70_000);
        n.differs("Unit");
        n.repaired(None, 1_000);
        assert_eq!(n.end(true), Some((6, 2, 71_000)));
        n.begin(6);
        n.repaired(Some("AI::Operation"), 5);
        assert_eq!(n.end(false), None);
        n.begin(2);
        assert_eq!(n.end(true), Some((2, 0, 0)), "a clean check still reports");
        n.repaired(Some("Unit"), 9);
        assert_eq!(n.end(true), None, "outside a check nothing is counted");
    }

    /// A client with the sync level builds its objects on one side in place: that check hands no
    /// volume. Its checks with deltas only, and the checks of a client without the level, still do.
    #[test]
    fn objects_built_in_place_hand_no_volume() {
        let mut n = Notes::default();
        n.begin(1);
        n.builds_in_place();
        n.one_sided(true);
        n.repaired(Some("Unit"), 700_000);
        n.repaired(Some("AI::CityBuild"), 9_000);
        assert_eq!(n.end(true), Some((1, 0, 0)));
        n.begin(1);
        n.builds_in_place();
        n.repaired(Some("AI::CityBuild"), 600_000);
        assert_eq!(n.end(true), Some((1, 1, 600_000)), "deltas only");
        n.begin(2);
        n.one_sided(false);
        n.repaired(Some("Unit"), 9);
        assert_eq!(n.end(true), Some((2, 1, 9)), "a client without the level");
        n.builds_in_place();
        assert_eq!(n.end(true), None, "outside a check nothing is noted");
    }

    #[test]
    fn objects_on_one_side_are_noted() {
        let mut n = Notes::default();
        n.begin(1);
        n.differs("AI::Operation");
        n.one_sided(true);
        n.one_sided(true);
        n.one_sided(false);
        n.end(true);
        assert_eq!(n.take(), "1|0|1|2|1|", "noted even without a major repair");
        n.one_sided(true);
        assert_eq!(n.take(), "", "outside a check nothing is counted");
    }

    #[test]
    fn setting() {
        assert!(enabled(""));
        assert!(!enabled("sync_notes=off\r\n"));
        assert!(enabled("sync_notes=off\nsync_notes=on\n"), "the last occurrence wins");
    }
}
