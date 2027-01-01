//! The raid of the free cities starts alike for a player who joined in the middle of the turn. POL fix with
//! its own bit (`POL_BIT_FREE_CITIES_RAID`, version.rs), so only when every player has it.
//!
//! When somebody attacks a free city, the free cities start a raid at once, in the turn of the attacker.
//! The AI takes the target from a list it makes in its own turns. The list is not in the save. So for
//! whoever joined or loaded since the last turn of the free cities it is empty, and no raid starts there,
//! while it does for everybody else: other fights, other random numbers, a desync.
//!
//! For barbarians the game knows this: if the raid does not start, it makes the list again and tries once
//! more. With this fix it does the same for the free cities.

/// Where the game keeps things, in bytes.
pub struct Offsets {
    /// Of a player's operations: set while the list must not be made.
    pub busy: usize,
    /// Of the object behind the game's pointer: the jobs to wait for.
    pub jobs: usize,
}

/// Operations of the player, kind, place, begun by an event.
pub type Start = unsafe extern "system" fn(usize, i32, *const i32, u32) -> usize;
/// Makes the list of targets; waits for jobs.
pub type Call = unsafe extern "system" fn(usize);

/// The operation begun, or 0.
pub unsafe fn start(at: &Offsets, game: Start, targets: Call, wait: Call, jobs: usize, operations: usize, kind: i32, place: *const i32, event: u32) -> usize {
    // The game writes into the place.
    let mut first = [*place, *place.add(1)];
    let begun = game(operations, kind, place, event);
    if begun != 0 || *((operations + at.busy) as *const u8) != 0 {
        return begun;
    }
    targets(operations);
    wait(*((*(jobs as *const usize) + at.jobs) as *const usize));
    game(operations, kind, first.as_mut_ptr(), event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local!(static CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) });
    fn called(what: usize) -> usize {
        CALLS.with(|c| {
            c.borrow_mut().push(what);
            c.borrow().len()
        })
    }
    /// Starts once the list is there: `operations[1]`.
    unsafe extern "system" fn game(operations: usize, kind: i32, place: *const i32, event: u32) -> usize {
        called(1);
        assert_eq!((kind, *place, *place.add(1), event), (7, 8, 24, 1));
        *(place as *mut i32) = 0;
        *((operations + 8) as *const usize)
    }
    unsafe extern "system" fn targets(operations: usize) {
        called(2);
        *((operations + 8) as *mut usize) = 5;
    }
    unsafe extern "system" fn wait(jobs: usize) {
        called(jobs);
    }

    #[test]
    fn a_missing_list_is_made_once() {
        let at = Offsets { busy: 0, jobs: 8 };
        let object = [0usize, 9];
        let pointer = object.as_ptr() as usize;
        for (busy, list, begun, calls) in [(0, 5, 5, vec![1]), (0, 0, 5, vec![1, 2, 9, 1]), (1, 0, 0, vec![1])] {
            CALLS.with(|c| c.borrow_mut().clear());
            let mut operations = [busy as usize, list];
            let mut place = [8, 24];
            let got = unsafe { start(&at, game, targets, wait, &pointer as *const usize as usize, operations.as_mut_ptr() as usize, 7, place.as_mut_ptr(), 1) };
            assert_eq!(got, begun);
            CALLS.with(|c| assert_eq!(*c.borrow(), calls));
        }
    }
}
