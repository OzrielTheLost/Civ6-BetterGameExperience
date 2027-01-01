//! `trade_window` on Windows: see trade_window.rs for the cause and the rule, trade_window_mac.rs for the
//! same fix on macOS.
//!
//! No bit and no agreement in the lobby: it only undoes what this machine alone did to its copy of the
//! AI. Network games only; `trade_window=off` in `rollover_proxy.cfg` turns it off.
//!
//! GameCore_XP2 1.0.12.74: `18058b960` (action, from, to, deal, only here) treats a deal; `18058bff0`,
//! called by `SendWorkingDeal`, gives 1 as the fifth argument only for what stays on this machine.
//! `1803f5d90` (list, key) adds a city to the list of an AI or renews it. `1806d1b30` is
//! `DealManager.GetPossibleDealItems`, the list of everything that could be traded.
//!
//! The turns of the AIs add cities to the same list on the thread of GameCore, so its lock is held from
//! the note to the putting back: the engine's object `180b8aa80`, virtual functions `+40h` (take) and
//! `+38h` (give back). The same thread can take it again.

use crate::trade_window::{Snapshot, LISTS};
use crate::{detours, log, pe, pol};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const LEARN: &str = "48 89 74 24 10 57 48 81 EC 10 01 00 00 48 8B F9 48 8B CA E8 ?? ?? ?? ?? 48 8B F0 48 85 C0 0F 84 ?? ?? ?? ?? 48 8B C8 48 89 9C 24 20 01 00 00";
const ITEMS: &str = "48 89 5C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 83 EC 50 33 ED 0F 57 C0 48 8B F9 48 89 6C 24 40 F3 0F 7F 44 24 30 8D 55 01";
const PROCESS: &str = "48 89 5C 24 10 48 89 6C 24 18 48 89 74 24 20 57 48 83 EC 20 8B FA 49 63 D8 8B F1 83 F9 08";
/// Whole instructions, none relative, at the start of all three.
const PROLOGUE: usize = 16;
/// In the two functions that add a city: a list of the entry it copied is freed (`mov rcx, [rsp+F0h] ; mov [rdi+10h], eax ;
/// add rbx, [rdi] ; call`).
const FREES: &str = "48 8B 8C 24 F0 00 00 00 89 47 10 48 03 1F E8";
const FREES_CALL: usize = 14;
/// In two small functions that take the lock: `mov rcx, [engine] ; mov esi, r8d ; mov edi, edx ; mov rax, [rcx] ; call [rax+40h]`.
const LOCKS: &str = "48 8B 0D ?? ?? ?? ?? 41 8B F0 8B FA 48 8B 01 FF 50 40 32 DB 83 FF FF 74 18 E8";
const TAKE: usize = 0x40;
const GIVE_BACK: usize = 0x38;

static NEXT_LEARN: AtomicUsize = AtomicUsize::new(0);
static NEXT_ITEMS: AtomicUsize = AtomicUsize::new(0);
static NEXT_PROCESS: AtomicUsize = AtomicUsize::new(0);
static FREE: AtomicUsize = AtomicUsize::new(0);
static ENGINE: AtomicUsize = AtomicUsize::new(0);
static REMOVED: AtomicUsize = AtomicUsize::new(0);
/// Lines written: the window rates again at every change of the offer.
static LINES: AtomicUsize = AtomicUsize::new(0);
const MAX_LINES: usize = 40;
static ENABLED: AtomicBool = AtomicBool::new(true);

thread_local! {
    /// The lists noted during the rating in progress on this thread, None outside one.
    static RATING: RefCell<Option<Vec<Snapshot>>> = const { RefCell::new(None) };
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// The lock of GameCore, held from its creation to its end.
struct Lock;

impl Lock {
    fn call(function: usize) {
        unsafe {
            let engine: usize = std::ptr::read(ENGINE.load(Ordering::Relaxed) as *const usize);
            let f: unsafe extern "system" fn(usize) = std::ptr::read((std::ptr::read(engine as *const usize) + function) as *const _);
            f(engine)
        }
    }

    fn take() -> Self {
        Self::call(TAKE);
        Lock
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        Self::call(GIVE_BACK);
    }
}

/// From its creation to its end the lists of cities are noted, and then put back.
struct Rating {
    what: &'static str,
    /// Given back after `drop` below. None only in the tests.
    _lock: Option<Lock>,
}

impl Rating {
    /// None in a rating already begun on this thread, and outside a network game.
    fn begin(what: &'static str) -> Option<Self> {
        (pol::partie_reseau() && RATING.with_borrow_mut(|e| if e.is_none() { *e = Some(Vec::new()); true } else { false }))
            .then(|| Rating { what, _lock: Some(Lock::take()) }) // not then_some: a Rating built and dropped would end the outer one
    }
}

/// Frees what an entry holds.
unsafe fn free(entry: usize) {
    let free: unsafe extern "system" fn(usize) = std::mem::transmute(FREE.load(Ordering::Relaxed));
    for (list, _) in LISTS {
        free(std::ptr::read_unaligned((entry + list) as *const usize));
    }
}

impl Drop for Rating {
    fn drop(&mut self) {
        for snapshot in RATING.take().unwrap_or_default() {
            let line = match unsafe { snapshot.put_back(|e| free(e)) } {
                Some(n) => {
                    let total = REMOVED.fetch_add(n, Ordering::Relaxed) + n;
                    format!("trade window, {}: {n} city(ies) the AI did not know taken out again, {total} so far", self.what)
                }
                None => format!("trade window, {}: the AI's list of cities shrank, left as it is", self.what),
            };
            if LINES.fetch_add(1, Ordering::Relaxed) < MAX_LINES {
                log(&line);
            }
        }
    }
}

/// `DealManager.GetPossibleDealItems`: a Lua function, which can end with an error.
unsafe extern "system-unwind" fn on_items(lua: usize) -> i32 {
    let original: unsafe extern "system-unwind" fn(usize) -> i32 = std::mem::transmute(NEXT_ITEMS.load(Ordering::Acquire));
    let _rating = Rating::begin("list of items");
    original(lua)
}

unsafe extern "system-unwind" fn on_process(action: i32, from: i32, to: i32, deal: usize, only_here: u8) -> usize {
    let original: unsafe extern "system-unwind" fn(i32, i32, i32, usize, u8) -> usize = std::mem::transmute(NEXT_PROCESS.load(Ordering::Acquire));
    let _rating = if only_here != 0 { Rating::begin("offer") } else { None };
    original(action, from, to, deal, only_here)
}

unsafe extern "system-unwind" fn on_learn(list: usize, key: usize) -> usize {
    let original: unsafe extern "system-unwind" fn(usize, usize) -> usize = std::mem::transmute(NEXT_LEARN.load(Ordering::Acquire));
    RATING.with_borrow_mut(|e| {
        if let Some(e) = e {
            if !e.iter().any(|r| r.is(list)) {
                e.push(Snapshot::new(list));
            }
        }
    });
    original(list, key)
}

#[derive(Debug, PartialEq)]
struct Places {
    learn: u32,
    items: u32,
    process: u32,
    free: u32,
    engine: u32,
}

fn find(image: &pe::Image) -> Result<Places, String> {
    let text = image.section(".text").ok_or("no .text")?;
    let code = image.data(&text);
    // What every place with these bytes points to, `offset` bytes in: the same everywhere.
    let target = |what: &str, pattern: &str, offset: usize| {
        let mut all: Vec<u32> = pe::find_pattern(code, &pe::pattern(pattern))
            .iter()
            .map(|i| i + offset)
            .map(|i| text.rva.wrapping_add(i as u32 + 4).wrapping_add(u32::from_le_bytes(code[i..i + 4].try_into().unwrap())))
            .collect();
        all.dedup();
        if let [one] = all[..] { Ok(one) } else { Err(format!("{what}: {} found instead of one", all.len())) }
    };
    Ok(Places {
        learn: detours::unique(image, "city an AI learns", LEARN)?,
        items: detours::unique(image, "list of items", ITEMS)?,
        process: detours::unique(image, "deal", PROCESS)?,
        free: target("function that frees", FREES, FREES_CALL + 1)?,
        engine: target("lock of the game", LOCKS, 3)?,
    })
}

/// Nothing else depends on it: without it the POL fixes stay available.
pub unsafe fn on_gamecore_loaded(base: usize) {
    if !ENABLED.load(Ordering::Relaxed) {
        return log("trade window: trade_window=off");
    }
    match install(base) {
        Ok(()) => log("trade window: installed (multiplayer)"),
        Err(e) => log(&format!("trade window: {e}, not installed")),
    }
}

unsafe fn install(base: usize) -> Result<(), String> {
    let p = find(&pe::Image::mapped(base).ok_or("GameCore unreadable")?)?;
    FREE.store(base + p.free as usize, Ordering::Relaxed);
    ENGINE.store(base + p.engine as usize, Ordering::Relaxed);
    let hook = |name, at: u32, hook: *const (), next| detours::install_whole(name, base + at as usize, PROLOGUE, hook as usize, next);
    hook("trade window, city", p.learn, on_learn as *const (), &NEXT_LEARN)?;
    hook("trade window, items", p.items, on_items as *const (), &NEXT_ITEMS)?;
    hook("trade window, deal", p.process, on_process as *const (), &NEXT_PROCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second rating inside the first neither starts nor ends anything.
    #[test]
    fn a_rating_in_a_rating() {
        let begun = || RATING.with_borrow(|e| e.is_some());
        RATING.set(Some(Vec::new()));
        assert!(Rating::begin("inner").is_none());
        assert!(begun(), "the outer one goes on");
        drop(Rating { what: "outer", _lock: None });
        assert!(!begun());
    }

    #[test]
    fn places_in_installed_gamecore() {
        let Ok(bytes) = std::fs::read(crate::patch::test_gamecore()) else {
            eprintln!("GameCore missing, test skipped");
            return;
        };
        let p = find(&pe::Image::file(&bytes).unwrap()).unwrap();
        let expected = crate::patch::of_build_for_tests(
            &bytes,
            Places { learn: 0x3f_5d90, items: 0x6d_1b30, process: 0x58_b960, free: 0x99_0950, engine: 0xb8_aa80 },
            Places { learn: 0x3f_5db0, items: 0x6d_1af0, process: 0x58_b920, free: 0x99_08f0, engine: 0xb8_aa80 },
            Places { learn: 0x3f_2c80, items: 0x6d_0d90, process: 0x58_b9f0, free: 0x98_ff20, engine: 0xb8_aa80 },
        );
        assert_eq!(p, expected);
    }
}
