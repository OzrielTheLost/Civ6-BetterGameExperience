//! Host only: notes what differed for a client at a turn-end sync check, for `partie.lua`: the major
//! objects repaired, and the objects that exist on one side only (a client's game cannot repair
//! those; `reload_all.rs`). Nothing the host sends is changed.
//!
//! Hooks (`EXES`): the call to the host's check handler (which client), the handler's call that
//! adds one differing archive to the repair (which object), and its two calls that record an object
//! missing on the host (delete list) or on the client (create entry). AI caches, visibility and
//! modifiers are repaired silently by the game every few turns: they are not counted as major. Test
//! checks are left alone. Every repaired archive, and the size of its delta, also count in the
//! check's volume, handed to `resynchro_volume` once the check is handled. A check with objects on one
//! side for a client with the sync level hands none: that client builds them in place
//! (`creation_sur_place`), which follows that repair itself.
//!
//! Setting `sync_notes=off` in `rollover_proxy.cfg` installs nothing. Addresses of both exes of
//! 2026-11-05, checked at startup.

use crate::exe::rd;
use crate::{log, patch, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use crate::sync_notes_texte::{enabled, Notes};

/// Base of the exe's Ghidra addresses.
const BASE: u64 = 0x1_4000_0000;

struct Exe {
    name: &'static str,
    /// The call to the host's handler in the loop over received checks, and the handler.
    check_call: u64,
    handler: u64,
    /// The handler's call that adds one archive to the repair, and that function.
    repair_call: u64,
    add_repair: u64,
    /// The handler's insert into its delete list (an object the client has, the host not), and the
    /// map insert it calls.
    extra_call: u64,
    map_insert: u64,
    /// The handler's call that adds a create entry (an object the host has, the client not).
    missing_call: u64,
    add_create: u64,
}

const EXES: [Exe; 6] = [
    Exe {
        name: "DX12 1.0.12.74",
        check_call: 0x1_407f_9d26,
        handler: 0x1_407f_65e0,
        repair_call: 0x1_407f_71ad,
        add_repair: 0x1_407f_8a20,
        extra_call: 0x1_407f_6cb9,
        map_insert: 0x1_407f_2460,
        missing_call: 0x1_407f_76cf,
        add_create: 0x1_407f_88f0,
    },
    Exe {
        name: "DX11 1.0.12.74",
        check_call: 0x1_407f_8b16,
        handler: 0x1_407f_53d0,
        repair_call: 0x1_407f_5f9d,
        add_repair: 0x1_407f_7810,
        extra_call: 0x1_407f_5aa9,
        map_insert: 0x1_407f_1260,
        missing_call: 0x1_407f_64bf,
        add_create: 0x1_407f_76e0,
    },
    Exe {
        name: "DX12 1.0.12.58",
        check_call: 0x1_407f_42b6,
        handler: 0x1_407f_0b70,
        repair_call: 0x1_407f_173d,
        add_repair: 0x1_407f_2fb0,
        extra_call: 0x1_407f_1249,
        map_insert: 0x1_407e_ca80,
        missing_call: 0x1_407f_1c5f,
        add_create: 0x1_407f_2e80,
    },
    Exe {
        name: "DX11 1.0.12.58",
        check_call: 0x1_407f_3d76,
        handler: 0x1_407f_0630,
        repair_call: 0x1_407f_11fd,
        add_repair: 0x1_407f_2a70,
        extra_call: 0x1_407f_0d09,
        map_insert: 0x1_407e_c4d0,
        missing_call: 0x1_407f_171f,
        add_create: 0x1_407f_2940,
    },
    Exe {
        name: "DX12 1.0.12.54",
        check_call: 0x1_407c_cc56,
        handler: 0x1_407c_9510,
        repair_call: 0x1_407c_a0dd,
        add_repair: 0x1_407c_b950,
        extra_call: 0x1_407c_9be9,
        map_insert: 0x1_407c_51f0,
        missing_call: 0x1_407c_a5ff,
        add_create: 0x1_407c_b820,
    },
    Exe {
        name: "DX11 1.0.12.54",
        check_call: 0x1_407c_9ee6,
        handler: 0x1_407c_67a0,
        repair_call: 0x1_407c_736d,
        add_repair: 0x1_407c_8be0,
        extra_call: 0x1_407c_6e79,
        map_insert: 0x1_407c_2760,
        missing_call: 0x1_407c_788f,
        add_create: 0x1_407c_8ab0,
    },
];

/// Around the handler call: `mov rdx,rdi ; mov rcx,rsi`, then `test al,al ; jz`.
const CHECK_BEFORE: [u8; 6] = [0x48, 0x8b, 0xd7, 0x48, 0x8b, 0xce];
const CHECK_AFTER: [u8; 4] = [0x84, 0xc0, 0x0f, 0x84];
/// Before the add call, its arguments: `mov rax,[rbx+8] ; lea r9,[r14+10h] ; mov rsi,[rbp+3b0h] ;
/// lea r8,[rbp-20h] ; mov [rsp+28h],rax ; lea rdx,[rbp+230h] ; mov rax,[rbx] ; mov rcx,rsi ;
/// mov [rsp+20h],rax`. After it, `mov rdi,[rbp+3b8h]`: its result is not used.
const REPAIR_BEFORE: [u8; 42] = [
    0x48, 0x8b, 0x43, 0x08, 0x4d, 0x8d, 0x4e, 0x10, 0x48, 0x8b, 0xb5, 0xb0, 0x03, 0x00, 0x00, 0x4c, 0x8d, 0x45, 0xe0, 0x48, 0x89,
    0x44, 0x24, 0x28, 0x48, 0x8d, 0x95, 0x30, 0x02, 0x00, 0x00, 0x48, 0x8b, 0x03, 0x48, 0x8b, 0xce, 0x48, 0x89, 0x44, 0x24, 0x20,
];
const REPAIR_AFTER: [u8; 7] = [0x48, 0x8b, 0xbd, 0xb8, 0x03, 0x00, 0x00];
/// Delete list insert: `mov rax,[r14] ; lea rdx,[rbp+3c0h] ; lea rcx,[rbp+290h] ; mov [rbp+3c0h],rax`,
/// then `mov rdi,[rbp+3b8h] ; mov [rax+10h],r13d`.
const EXTRA_BEFORE: [u8; 24] = [
    0x49, 0x8b, 0x06, 0x48, 0x8d, 0x95, 0xc0, 0x03, 0x00, 0x00, 0x48, 0x8d, 0x8d, 0x90, 0x02, 0x00, 0x00, 0x48, 0x89, 0x85, 0xc0, 0x03,
    0x00, 0x00,
];
const EXTRA_AFTER: [u8; 11] = [0x48, 0x8b, 0xbd, 0xb8, 0x03, 0x00, 0x00, 0x44, 0x89, 0x68, 0x10];
/// Create entry: `mov rax,[rdi+8] ; lea r8,[rbp-20h] ; mov r9,[rdi] ; lea rdx,[rbp+230h] ;
/// mov rcx,[rbp+3b0h] ; mov [rsp+20h],rax`, then `mov r10,[rbp+3b0h] ; mov rbx,[rbp+3b8h]`.
const MISSING_BEFORE: [u8; 30] = [
    0x48, 0x8b, 0x47, 0x08, 0x4c, 0x8d, 0x45, 0xe0, 0x4c, 0x8b, 0x0f, 0x48, 0x8d, 0x95, 0x30, 0x02, 0x00, 0x00, 0x48, 0x8b, 0x8d, 0xb0,
    0x03, 0x00, 0x00, 0x48, 0x89, 0x44, 0x24, 0x20,
];
const MISSING_AFTER: [u8; 12] = [0x4c, 0x8b, 0x95, 0xb0, 0x03, 0x00, 0x00, 0x48, 0x8b, 0x9d, 0xb8, 0x03];
/// First bytes of the handler, the add function, the map insert and the create function.
const HANDLER_START: [u8; 15] = [0x48, 0x89, 0x54, 0x24, 0x10, 0x48, 0x89, 0x4c, 0x24, 0x08, 0x55, 0x56, 0x57, 0x41, 0x56];
const ADD_START: [u8; 16] = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x57];
const INSERT_START: [u8; 16] = [0x40, 0x53, 0x56, 0x57, 0x48, 0x83, 0xec, 0x60, 0x44, 0x8b, 0x51, 0x10, 0x48, 0x8b, 0xfa, 0x48];
const CREATE_START: [u8; 16] = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x6c, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x4c];
/// In the add function, the serializer (`r8`, kept in `rsi`) is rewound (`call [rax+18h]`, edx = 0),
/// the delta is written into it, then its size is read for the copy into the repair:
/// `mov rax,[rsi] ; call [rax+10h] ; mov rcx,rsi ; mov rdi,rax`. After the call, the same virtual
/// gives the size of this archive's delta (`resynchro_volume`). Same offsets in the four exes.
const ADD_REWIND_AT: u64 = 0x31;
const ADD_REWIND: [u8; 3] = [0xff, 0x50, 0x18];
const ADD_SIZE_AT: u64 = 0x87;
const ADD_SIZE: [u8; 12] = [0x48, 0x8b, 0x06, 0xff, 0x50, 0x10, 0x48, 0x8b, 0xce, 0x48, 0x8b, 0xf8];
const SERIALIZER_SIZE: usize = 0x10;

/// The check message: the client's player ID, and the test flag.
const MSG_PLAYER: usize = 0x24;
const MSG_TEST: usize = 0x38;
/// The archive: begin and end of its type name.
const ARCHIVE_NAME: usize = 0x60;
const ARCHIVE_NAME_END: usize = 0x68;

static HANDLER: AtomicUsize = AtomicUsize::new(0);
static ADD_REPAIR: AtomicUsize = AtomicUsize::new(0);
static MAP_INSERT: AtomicUsize = AtomicUsize::new(0);
static ADD_CREATE: AtomicUsize = AtomicUsize::new(0);
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// The calls redirected here (call site, the game's function), for modules that redirect the same
/// calls afterwards and chain to this one (`reparation_synchro`).
static REDIRECTED: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
static NOTES: Mutex<Option<Notes>> = Mutex::new(None);

/// The game's function that `call` reached before this module redirected it.
pub fn original_target(call: usize) -> Option<usize> {
    REDIRECTED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|&&(c, _)| c == call).map(|&(_, t)| t)
}

/// Are the hooks in place (the host can tell which clients have objects on one side only)?
pub fn installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

fn with_notes<R>(f: impl FnOnce(&mut Notes) -> R) -> R {
    let mut guard = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Notes::default))
}

/// An archive sent as creation data outside the handler's own calls (a modifier the client builds
/// again, `reparation_synchro`): counted like a repaired one.
pub fn rebuilt(type_name: &str, bytes: u64) {
    with_notes(|n| {
        n.differs(type_name);
        n.repaired(Some(type_name), bytes);
    });
}

/// Bytes a serializer holds.
pub unsafe fn written(serializer: usize) -> u64 {
    if serializer == 0 {
        return 0;
    }
    let size: unsafe extern "system" fn(usize) -> u64 = std::mem::transmute(rd::<usize>(rd::<usize>(serializer) + SERIALIZER_SIZE));
    u64::from(size(serializer) as u32)
}

/// A new game (the in-game interface loads).
pub fn new_game() {
    *NOTES.lock().unwrap_or_else(|e| e.into_inner()) = None;
    crate::resynchro_volume::nouvelle_partie();
}

/// `Civ6Proxy_SyncNotes()` → the notes since the last call, separated by ";" (empty when none).
/// Only the host has any.
pub(crate) unsafe extern "C-unwind" fn lua_notes(l: *mut c_void) -> i32 {
    let Some(h) = crate::options::hks() else { return 0 };
    crate::options::push_str(h, l, &with_notes(Notes::take));
    1
}

type Handler = unsafe extern "system" fn(usize, usize) -> u64;
type AddRepair = unsafe extern "system" fn(usize, usize, usize, usize, u64, usize);
type MapInsert = unsafe extern "system" fn(usize, usize) -> usize;
type AddCreate = unsafe extern "system" fn(usize, usize, usize, u64, usize);

/// The archive's type name, "Control::Contract" for example.
unsafe fn type_name(archive: usize) -> Option<String> {
    if archive == 0 {
        return None;
    }
    let begin = rd::<usize>(archive + ARCHIVE_NAME);
    let end = rd::<usize>(archive + ARCHIVE_NAME_END);
    if begin == 0 || end < begin || end - begin > 128 {
        return None;
    }
    Some(String::from_utf8_lossy(std::slice::from_raw_parts(begin as *const u8, end - begin)).into_owned())
}

/// Replaces the loop's call to the host's handler of one client's check.
unsafe extern "system" fn on_check(sync: usize, message: usize) -> u64 {
    let original: Handler = std::mem::transmute(HANDLER.load(Ordering::Relaxed));
    if rd::<u8>(message + MSG_TEST) != 0 {
        return original(sync, message);
    }
    // `loyaute` notes the client's level before this call and forgets it after.
    let in_place = crate::loyaute::client_au_niveau();
    with_notes(|n| {
        n.begin(rd::<i32>(message + MSG_PLAYER));
        if in_place {
            n.builds_in_place();
        }
    });
    let result = original(sync, message);
    // Outside the notes' lock: a reload of everyone may start from here.
    if let Some((player, archives, bytes)) = with_notes(|n| n.end(result as u8 != 0)) {
        // A compact sync fallback can hand the host the state it has just compared a second time: one
        // state, one count, or `resynchro_volume` would see two checks in a row over its limits.
        if crate::synchro_compacte::table_deja_comparee() {
            if archives > 0 {
                log(&format!("resync volume: player {player}: same table as the last one compared, not counted again ({archives} archive(s), {} KB)", bytes / 1024));
            }
        } else {
            crate::resynchro_volume::apres_controle(player, archives, bytes);
        }
        crate::baisse_bits::apres_controle(player);
    }
    result
}

/// Replaces the handler's call that adds one differing archive to the repair.
unsafe extern "system" fn on_repair(sync: usize, repair: usize, serializer: usize, entry: usize, key: u64, archive: usize) {
    let original: AddRepair = std::mem::transmute(ADD_REPAIR.load(Ordering::Relaxed));
    let name = type_name(archive);
    if let Some(name) = &name {
        with_notes(|n| n.differs(name));
    }
    original(sync, repair, serializer, entry, key, archive);
    let bytes = written(serializer);
    with_notes(|n| n.repaired(name.as_deref(), bytes));
}

/// Replaces the handler's insert into its delete list: the client has an object the host has not.
unsafe extern "system" fn on_extra(map: usize, key: usize) -> usize {
    let original: MapInsert = std::mem::transmute(MAP_INSERT.load(Ordering::Relaxed));
    with_notes(|n| n.one_sided(false));
    original(map, key)
}

/// Replaces the handler's call that adds a create entry: the client lacks one of the host's objects.
unsafe extern "system" fn on_missing(sync: usize, repair: usize, serializer: usize, key: u64, archive: usize) {
    let original: AddCreate = std::mem::transmute(ADD_CREATE.load(Ordering::Relaxed));
    with_notes(|n| n.one_sided(true));
    original(sync, repair, serializer, key, archive)
}

/// Checks that each call and each function is where and what this table says; `read(address, n)`
/// returns n bytes (fewer when out of the image).
fn fingerprint<'a>(exe: &Exe, read: impl Fn(u64, usize) -> &'a [u8]) -> Result<(), String> {
    let calls: [(&str, u64, u64, &[u8], &[u8]); 4] = [
        ("check call", exe.check_call, exe.handler, &CHECK_BEFORE, &CHECK_AFTER),
        ("repair call", exe.repair_call, exe.add_repair, &REPAIR_BEFORE, &REPAIR_AFTER),
        ("delete list call", exe.extra_call, exe.map_insert, &EXTRA_BEFORE, &EXTRA_AFTER),
        ("create call", exe.missing_call, exe.add_create, &MISSING_BEFORE, &MISSING_AFTER),
    ];
    for (name, call, target, before, after) in calls {
        if read(call - before.len() as u64, before.len()) != before {
            return Err(format!("{name}: unexpected bytes before {call:#x}"));
        }
        let bytes = read(call, 5);
        if bytes.len() != 5 || bytes[0] != 0xe8 {
            return Err(format!("{name}: no call at {call:#x}"));
        }
        let rel = i32::from_le_bytes(bytes[1..5].try_into().unwrap());
        if (call + 5).wrapping_add_signed(i64::from(rel)) != target {
            return Err(format!("{name}: {call:#x} does not call {target:#x}"));
        }
        if read(call + 5, after.len()) != after {
            return Err(format!("{name}: unexpected bytes after {call:#x}"));
        }
    }
    for (name, at, start) in [
        ("handler", exe.handler, &HANDLER_START[..]),
        ("add function", exe.add_repair, &ADD_START[..]),
        ("map insert", exe.map_insert, &INSERT_START[..]),
        ("create function", exe.add_create, &CREATE_START[..]),
    ] {
        if read(at, start.len()) != start {
            return Err(format!("{name}: unexpected bytes at {at:#x}"));
        }
    }
    if read(exe.add_repair + ADD_REWIND_AT, ADD_REWIND.len()) != ADD_REWIND || read(exe.add_repair + ADD_SIZE_AT, ADD_SIZE.len()) != ADD_SIZE {
        return Err("add function: serializer size call not where expected".to_string());
    }
    Ok(())
}

/// Called by DllMain, before the game runs: redirects both calls.
pub unsafe fn install() {
    let cfg = crate::options::read_config().map(|(t, _)| t).unwrap_or_default();
    if crate::salon::actif_off(&cfg) {
        log("sync notes: not installed (actif=off)");
        return;
    }
    if !enabled(&cfg) {
        log("sync notes: turned off (sync_notes=off)");
        return;
    }
    let module = win::GetModuleHandleW(std::ptr::null()) as usize;
    let image = |address: u64| module + (address - BASE) as usize;
    let mut reasons = Vec::new();
    let Some(exe) = EXES.iter().find(|exe| {
        crate::exe::for_this_game(exe.name) && fingerprint(exe, |address, n| std::slice::from_raw_parts(image(address) as *const u8, n))
            .map_err(|e| reasons.push(format!("{}: {e}", exe.name)))
            .is_ok()
    }) else {
        log(&format!("sync notes: unknown exe ({}), not installed", crate::exe::no_table(&reasons)));
        return;
    };
    let Some(page) = patch::alloc_near(module) else {
        log("sync notes: no memory within 2 GB of the exe, not installed");
        return;
    };
    let calls = [
        (exe.check_call, on_check as *const () as usize),
        (exe.repair_call, on_repair as *const () as usize),
        (exe.extra_call, on_extra as *const () as usize),
        (exe.missing_call, on_missing as *const () as usize),
    ];
    let mut rels = [0i32; 4];
    for (i, (call, hook)) in calls.iter().enumerate() {
        // Relay: jmp [rip+0] ; hook. A jump, not a call: the hook gets the original call's stack.
        let relay = page + i * 0x20;
        let mut code = vec![0xff, 0x25, 0, 0, 0, 0];
        code.extend_from_slice(&(*hook as u64).to_le_bytes());
        std::ptr::copy_nonoverlapping(code.as_ptr(), relay as *mut u8, code.len());
        let Some(rel) = patch::rel32(image(*call), relay) else {
            log("sync notes: relay out of range, not installed");
            return;
        };
        rels[i] = rel;
    }
    HANDLER.store(image(exe.handler), Ordering::Relaxed);
    ADD_REPAIR.store(image(exe.add_repair), Ordering::Relaxed);
    MAP_INSERT.store(image(exe.map_insert), Ordering::Relaxed);
    ADD_CREATE.store(image(exe.add_create), Ordering::Relaxed);
    let targets = [exe.handler, exe.add_repair, exe.map_insert, exe.add_create];
    let mut redirected = REDIRECTED.lock().unwrap_or_else(|e| e.into_inner());
    for (((call, _), rel), target) in calls.iter().zip(rels).zip(targets) {
        redirected.push((image(*call), image(target)));
        patch::write_rel32(image(*call), rel);
    }
    drop(redirected);
    INSTALLED.store(true, Ordering::Relaxed);
    log(&format!("sync notes: installed ({})", exe.name));
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE_DIR: &str = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\Base\Binaries\Win64Steam";
    const FILES: [&str; 6] = ["CivilizationVI_DX12.exe", "CivilizationVI.exe", "CivilizationVI_DX12.exe", "CivilizationVI.exe", "CivilizationVI_DX12.exe", "CivilizationVI.exe"];

    /// File offset of a virtual address, from the PE section table.
    fn offset(file: &[u8], address: u64) -> Option<usize> {
        let rd32 = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap()) as usize;
        let rd16 = |o: usize| u16::from_le_bytes(file[o..o + 2].try_into().unwrap()) as usize;
        let nt = rd32(0x3c);
        let sections = nt + 24 + rd16(nt + 20);
        let rva = (address - BASE) as usize;
        (0..rd16(nt + 6)).map(|i| sections + 40 * i).find_map(|s| {
            let (va, size, raw) = (rd32(s + 12), rd32(s + 16), rd32(s + 20));
            (rva >= va && rva < va + size).then(|| rva - va + raw)
        })
    }

    /// Each table matches its own installed exe, and only that one.
    #[test]
    fn bytes_in_installed_exes() {
        for (i, name) in FILES.iter().enumerate() {
            let Ok(file) = std::fs::read(crate::test_exe(EXE_DIR, i, name)) else {
                eprintln!("{name} missing, test skipped");
                continue;
            };
            let read = |address: u64, n: usize| offset(&file, address).map_or(&[][..], |o| &file[o..][..n]);
            for (j, exe) in EXES.iter().enumerate() {
                let r = fingerprint(exe, read);
                if i == j {
                    assert_eq!(r, Ok(()), "{} on {name}", exe.name);
                } else {
                    assert!(r.is_err(), "the {} table must not match {name}", exe.name);
                }
            }
        }
    }
}
