//! `trade_window`: an open trade window teaches an AI nothing. The rule, without an address of the
//! game.
//!
//! While a player puts a deal together with an AI, the AI rates it on that player's machine only
//! (actions 3 to 7 of a deal; proposing, accepting and refusing go to every machine). To rate, it adds
//! every city of the partner it does not know yet to its list of cities (`AI::Targets
//! .m_knowledgeBase`) and renews the ones it knows. So the AI knows a city on one machine that it does
//! not know on the others, and its archive differs until the end of the match.
//!
//! The same happens when the trade screen opens and asks for all that could be traded.
//!
//! The list is noted when the first city is added during such a rating, and put back once the rating
//! is over. The rating itself, and so the answer the player sees, stays as it is.

/// Size of an entry, and in it: 7 lists of (address, room, number), each with the size of its items.
const ENTRY: usize = 0xe0;
pub const LISTS: [(usize, usize); 7] = [(0x30, 4), (0x48, 0x20), (0x60, 4), (0x78, 1), (0x90, 1), (0xa8, 4), (0xc0, 4)];
const ROOM: usize = 8;
const COUNT: usize = 16;

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

struct Entry {
    /// The bytes of the entry; addresses and rooms of the lists are not put back.
    bytes: [u8; ENTRY],
    lists: [Vec<u8>; 7],
}

/// The list of an AI as it was: a vector (address, room, number) of entries.
pub struct Snapshot {
    vector: usize,
    entries: Vec<Entry>,
}

impl Snapshot {
    pub unsafe fn new(vector: usize) -> Self {
        let (start, count): (usize, u32) = (rd(vector), rd(vector + COUNT));
        let entry = |i: usize| {
            let e = start + i * ENTRY;
            let lists = LISTS.map(|(l, size)| {
                let (a, n): (usize, u32) = (rd(e + l), rd(e + l + COUNT));
                if a == 0 { Vec::new() } else { std::slice::from_raw_parts(a as *const u8, n as usize * size).to_vec() }
            });
            Entry { bytes: rd(e), lists }
        };
        Snapshot { vector, entries: (0..count as usize).map(entry).collect() }
    }

    pub fn is(&self, vector: usize) -> bool {
        self.vector == vector
    }

    /// Puts the list back; `free` frees what an entry holds. The number of entries taken out,
    /// None if the list shrank meanwhile (then it stays as it is).
    pub unsafe fn put_back(self, free: impl Fn(usize)) -> Option<usize> {
        let (start, count): (usize, u32) = (rd(self.vector), rd(self.vector + COUNT));
        let added = (count as usize).checked_sub(self.entries.len())?;
        for (i, before) in self.entries.iter().enumerate() {
            let e = start + i * ENTRY;
            // Same entry (owner, kind, number) and still room for what it held: nothing removes any.
            let fits = rd::<[u8; 8]>(e) == before.bytes[..8]
                && LISTS.iter().zip(&before.lists).all(|((l, size), o)| rd::<u32>(e + l + ROOM) as usize * size >= o.len());
            if !fits {
                continue;
            }
            let mut bytes = before.bytes;
            for ((l, _), o) in LISTS.iter().zip(&before.lists) {
                let a: usize = rd(e + l);
                if !o.is_empty() {
                    std::ptr::copy_nonoverlapping(o.as_ptr(), a as *mut u8, o.len());
                }
                bytes[*l..l + ROOM + 4].copy_from_slice(&rd::<[u8; ROOM + 4]>(e + l));
            }
            std::ptr::write_unaligned(e as *mut [u8; ENTRY], bytes);
        }
        for i in self.entries.len()..count as usize {
            free(start + i * ENTRY);
        }
        std::ptr::write_unaligned((self.vector + COUNT) as *mut u32, self.entries.len() as u32);
        Some(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn write<T>(m: &mut [u8], at: usize, v: T) {
        unsafe { std::ptr::write_unaligned(m.as_mut_ptr().add(at) as *mut T, v) }
    }

    #[test]
    fn the_list_comes_back() {
        let mut numbers = vec![1u32, 2, 3, 4];
        let mut larger = vec![7u32; 8];
        let mut entries = vec![0u8; 3 * ENTRY];
        write(&mut entries, 0, [5u16, 2]);
        write(&mut entries, 4, 65536u32);
        write(&mut entries, 0x18, 81i32);
        write(&mut entries, 0xa8, numbers.as_mut_ptr() as usize);
        write(&mut entries, 0xa8 + ROOM, 4u32);
        write(&mut entries, 0xa8 + COUNT, 2u32);
        write(&mut entries, 0xd8, 9u32);
        let mut vector = [entries.as_mut_ptr() as usize, 3, 1];
        let v = vector.as_mut_ptr() as usize;
        let r = unsafe { Snapshot::new(v) };
        assert!(r.is(v) && !r.is(v + 8));
        // The rating: the known city is renewed, its list moves and grows, a city is added.
        write(&mut entries, 0x18, 82i32);
        write(&mut entries, 0xd8, 1u32);
        write(&mut entries, 0xa8, larger.as_mut_ptr() as usize);
        write(&mut entries, 0xa8 + ROOM, 8u32);
        write(&mut entries, 0xa8 + COUNT, 5u32);
        write(&mut entries, ENTRY, [0u16, 2]);
        vector[2] = 2;
        let freed = RefCell::new(Vec::new());
        assert_eq!(unsafe { r.put_back(|e| freed.borrow_mut().push(e)) }, Some(1));
        let e = entries.as_ptr() as usize;
        assert_eq!((vector[2] as u32, freed.into_inner()), (1, vec![e + ENTRY]));
        unsafe {
            assert_eq!((rd::<i32>(e + 0x18), rd::<u32>(e + 0xd8)), (81, 9));
            assert_eq!((rd::<usize>(e + 0xa8), rd::<u32>(e + 0xb0), rd::<u32>(e + 0xb8)), (larger.as_ptr() as usize, 8, 2), "the list keeps its new place");
        }
        assert_eq!(larger[..2], [1, 2]);
        assert_eq!(numbers[0], 1);
    }

    #[test]
    fn a_list_that_shrank() {
        let mut entries = vec![0u8; 2 * ENTRY];
        let mut vector = [entries.as_mut_ptr() as usize, 2, 2];
        let r = unsafe { Snapshot::new(vector.as_mut_ptr() as usize) };
        vector[2] = 1;
        assert_eq!(unsafe { r.put_back(|_| panic!()) }, None);
        assert_eq!(vector[2], 1);
    }
}
