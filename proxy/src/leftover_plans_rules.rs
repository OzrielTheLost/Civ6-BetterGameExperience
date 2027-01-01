//! Plans an AI left behind in a seat that a human plays. POL fix with its own bit
//! (`POL_BIT_LEFTOVER_PLANS`, version.rs), so only when every player has it.
//!
//! When a human takes the seat of an AI, as after a drop or in a match that goes on from a game of AIs,
//! the plans the AI had begun ("settle a city") stay and go on at the end of each of the human's turns.
//!
//! Each group of units in such a plan counts how many units of every kind it has; the count is not in
//! the save. So for whoever joins or loads in the middle of the turn a group seems empty and takes a unit
//! it does not need, which the running game leaves alone: units and operations of that seat differ at the
//! next check. The game counts again once a group took a unit; with this fix it also does before it looks
//! for one.

/// Group, operation (-1: drop no unit), strength wanted, target, looking for units, start over.
pub type Count = unsafe extern "system" fn(usize, i32, *const i32, usize, u32, u32) -> i32;

/// The units of the group counted again, as the game does after it took one.
pub unsafe fn count(group: usize, strength: *const i32, target: usize, game: Count) {
    // The second address is what the group needs; the game looks for no unit without it.
    if *(group as *const usize) != 0 && *((group + 8) as *const usize) != 0 {
        let strength = *strength;
        game(group, -1, &strength, target, 1, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTED: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn counts(group: usize, operation: i32, strength: *const i32, target: usize, looking: u32, over: u32) -> i32 {
        assert_eq!((operation, *strength, target, looking, over), (-1, 7, 9, 1, 0));
        COUNTED.store(group, Ordering::Relaxed);
        0
    }

    #[test]
    fn only_a_group_with_needs_is_counted() {
        let (bare, group) = ([1usize, 0], [1usize, 2]);
        unsafe {
            count(bare.as_ptr() as usize, &7, 9, counts);
            assert_eq!(COUNTED.load(Ordering::Relaxed), 0);
            count(group.as_ptr() as usize, &7, 9, counts);
        }
        assert_eq!(COUNTED.load(Ordering::Relaxed), group.as_ptr() as usize);
    }
}
