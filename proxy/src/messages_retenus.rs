//! GameCore arrête de vider sa file de messages tant que des événements attendent leurs écouteurs
//! Lua, pour que ceux-ci tournent au même point de la partie sur toutes les machines. Les événements
//! sont comptés par le proxy de démarrage (`attente_ecouteurs`), qui dit par son export
//! `BgdEvenementsEnAttente` s'il faut retenir le prochain message : son correctif POL à bit actif
//! (`POL_BIT_ATTENTE_ECOUTEURS`, version.rs) en partie réseau, événement rangé mais pas encore
//! distribué par l'application. Voir son en-tête.
//!
//! **Le site.** La boucle qui vide la file des messages (`ProcessMessages`, `1800372f0`, appelée une
//! fois par tâche de GameCore) compte les messages de la liste avant chacun d'eux, et sort quand il
//! n'y en a plus : `test ecx,ecx ; je sortie`, puis la copie du message et l'appel de la réception
//! (`call` que trouve `executions`). Le site est ce test, 26h octets avant cet appel, vérifié par
//! motif. Posé avant `executions`, qui redirige cet appel. Il est remplacé par un saut vers un relais
//! qui refait le test, demande au proxy de démarrage s'il faut retenir le message, sort de la boucle
//! si oui (comme une liste vide : le message reste en tête, la tâche suivante le prendra), sinon
//! refait les deux instructions écrasées et reprend juste après. Les registres que la boucle lit
//! ensuite sont non volatils ou rechargés par ces deux instructions.
//!
//! À chaque nouveau contexte de partie (`DllCreateGameContext`, au début de chaque chargement), ce
//! module le dit au proxy de démarrage par son export `BgdEvenementsNouvellePartie` : ses comptes
//! repartent de zéro avant le premier événement de la partie.
//!
//! Correctif POL : sans le site posé (GameCore inattendu, mémoire refusée) ou sans l'export (proxy
//! de démarrage plus ancien), cette machine laisserait les écouteurs au moment d'origine pendant que
//! les autres attendent : `ST_POL` est retiré, elle n'annonce pas les correctifs POL. Après les
//! modules qui posent `ST_POL`. Sans proxy de démarrage du tout (le test hors jeu `check_hooks.py`),
//! rien n'est posé et `ST_POL` reste : `pol::actifs` coupe déjà les correctifs POL, et le test
//! vérifie les autres. Journal : `messages retenus : ...`.

use crate::pe::{find_pattern, pattern, Image};
use crate::{log, win};
use std::sync::atomic::{AtomicUsize, Ordering};

/// `test ecx,ecx ; je sortie ; mov r8d,[rbx+20h] ; lea rcx,[rsp+30h] ; sub r8d,[rbx+18h] ;
/// mov rdx,[rbx+18h] ; call copie ; mov ecx,[rbx+10h] ; lea rdx,[rsp+30h]`, puis l'appel de la
/// réception.
const BOUCLE: &str = "85 C9 0F 84 ?? ?? ?? ?? 44 8B 43 20 48 8D 4C 24 30 44 2B 43 18 48 8B 53 18 E8 ?? ?? ?? ?? 8B 4B 10 48 8D 54 24 30";
/// Les deux instructions refaites par le relais, et où il reprend.
const REFAITES: (usize, usize) = (8, 0x11);
/// `jmp [rip+0]` suivi de l'adresse : ce qu'écrit le site.
const SAUT: usize = 14;

/// En adresses relatives.
#[derive(Debug, PartialEq)]
pub struct Sites {
    /// Le test du nombre de messages.
    pub test: u32,
    /// La sortie de la boucle.
    pub sortie: u32,
}

pub fn locate(img: &Image) -> Result<Sites, String> {
    let appel = crate::executions::locate(img)?.call;
    let m = pattern(BOUCLE);
    let test = appel.checked_sub(m.len() as u32).ok_or("réception trop près du début")?;
    let octets = img.at(test, m.len()).ok_or("boucle illisible")?;
    if find_pattern(octets, &m) != [0] {
        return Err(format!("boucle des messages {test:#x} : octets inattendus"));
    }
    let rel = i32::from_le_bytes(octets[4..8].try_into().unwrap());
    Ok(Sites { test, sortie: (test as i64 + 8 + rel as i64) as u32 })
}

/// Le relais : refait le test, appelle `retenir` (sans argument, rend un u32), sort de la boucle si
/// la liste est vide ou si le message est retenu, sinon refait `refaites` et saute à `suite`.
fn relais(retenir: u64, refaites: &[u8], suite: u64, sortie: u64) -> Vec<u8> {
    let mut c = vec![0x85, 0xc9, 0x74, 0]; // test ecx,ecx ; je sortie
    let je = c.len() - 1;
    c.extend_from_slice(&[0x48, 0x83, 0xec, 0x20]); // sub rsp,20h (pile alignée : 16 au site)
    c.extend_from_slice(&[0x48, 0xb8]); // mov rax,retenir
    c.extend_from_slice(&retenir.to_le_bytes());
    c.extend_from_slice(&[0xff, 0xd0]); // call rax
    c.extend_from_slice(&[0x48, 0x83, 0xc4, 0x20]); // add rsp,20h
    c.extend_from_slice(&[0x85, 0xc0, 0x75, 0]); // test eax,eax ; jne sortie
    let jne = c.len() - 1;
    c.extend_from_slice(refaites);
    c.extend_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    c.extend_from_slice(&suite.to_le_bytes());
    let etiquette = c.len();
    c[je] = (etiquette - (je + 1)) as u8;
    c[jne] = (etiquette - (jne + 1)) as u8;
    c.extend_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    c.extend_from_slice(&sortie.to_le_bytes());
    c
}

/// Le site posé, et ses octets d'origine, pour le déchargement.
static SITE: AtomicUsize = AtomicUsize::new(0);
static mut ORIGINE: [u8; SAUT] = [0; SAUT];

unsafe fn ecrire(at: usize, octets: &[u8]) -> bool {
    let mut old = 0u32;
    if win::VirtualProtect(at as *mut _, octets.len(), win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(octets.as_ptr(), at as *mut u8, octets.len());
    win::VirtualProtect(at as *mut _, octets.len(), old, &mut old);
    win::FlushInstructionCache(win::GetCurrentProcess(), at as *const _, octets.len());
    true
}

/// Nouveau contexte de partie (`forward`, `DllCreateGameContext`) : les comptes du proxy de démarrage
/// repartent de zéro. Sans l'export (proxy de démarrage plus ancien), rien.
pub fn nouvelle_partie() {
    unsafe {
        let m = crate::pol::startup_module();
        let f = if m.is_null() { std::ptr::null_mut() } else { win::GetProcAddress(m, b"BgdEvenementsNouvellePartie\0".as_ptr()) };
        if !f.is_null() {
            let f: extern "system" fn() = std::mem::transmute(f);
            f();
        }
    }
}

/// Sans site posé, la machine n'applique pas cette règle : elle ne doit pas annoncer les correctifs POL.
fn sans_pol(raison: &str) {
    crate::STATUS.fetch_and(!crate::ST_POL, Ordering::Relaxed);
    log(&format!("messages retenus : {raison}, rien n'est posé (correctifs POL indisponibles)"));
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    let m = crate::pol::startup_module();
    if m.is_null() {
        // Les correctifs POL sont déjà coupés (`pol::actifs`) : rien à retirer.
        log("messages retenus : proxy de démarrage absent, rien n'est posé");
        return;
    }
    let retenir = win::GetProcAddress(m, b"BgdEvenementsEnAttente\0".as_ptr());
    if retenir.is_null() {
        return sans_pol("proxy de démarrage sans l'export BgdEvenementsEnAttente");
    }
    let Some(img) = Image::mapped(base) else {
        return sans_pol("image de GameCore illisible");
    };
    let s = match locate(&img) {
        Ok(s) => s,
        Err(e) => return sans_pol(&format!("GameCore inattendu ({e})")),
    };
    let test = base + s.test as usize;
    let refaites = std::slice::from_raw_parts((test + REFAITES.0) as *const u8, REFAITES.1 - REFAITES.0).to_vec();
    let code = relais(retenir as u64, &refaites, (test + REFAITES.1) as u64, (base + s.sortie as usize) as u64);
    let page = win::VirtualAlloc(std::ptr::null_mut(), code.len(), win::MEM_COMMIT | win::MEM_RESERVE, win::PAGE_EXECUTE_READWRITE) as *mut u8;
    if page.is_null() {
        return sans_pol("VirtualAlloc a échoué");
    }
    std::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len());
    let mut saut = [0u8; SAUT];
    saut[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    saut[6..].copy_from_slice(&(page as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(test as *const u8, std::ptr::addr_of_mut!(ORIGINE) as *mut u8, SAUT);
    if !ecrire(test, &saut) {
        return sans_pol("VirtualProtect a échoué");
    }
    SITE.store(test, Ordering::Relaxed);
    log(&format!(
        "messages retenus : la file des messages attend les écouteurs Lua des événements suivis (test {:#x})",
        s.test as u64 + crate::patch::IMAGE_BASE
    ));
}

/// Le proxy est déchargé, l'originale reste : le test d'origine est remis.
pub unsafe fn on_proxy_unload() {
    let test = SITE.swap(0, Ordering::Relaxed);
    if test != 0 {
        ecrire(test, &*std::ptr::addr_of!(ORIGINE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le relais : sauts courts vers la sortie, instructions refaites, puis la suite.
    #[test]
    fn relay_layout() {
        let refaites = [0x44, 0x8b, 0x43, 0x20, 0x48, 0x8d, 0x4c, 0x24, 0x30];
        let c = relais(0x1122_3344_5566_7788, &refaites, 0xaaaa, 0xbbbb);
        let sortie = c.len() - SAUT;
        assert_eq!(&c[sortie..sortie + 6], &[0xff, 0x25, 0, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(c[sortie + 6..].try_into().unwrap()), 0xbbbb);
        assert_eq!(c[3] as usize + 4, sortie, "je");
        let jne = c.iter().position(|&b| b == 0x75).unwrap();
        assert_eq!(c[jne + 1] as usize + jne + 2, sortie, "jne");
        assert_eq!(&c[jne + 2..jne + 2 + refaites.len()], &refaites);
        assert_eq!(u64::from_le_bytes(c[sortie - 8..sortie].try_into().unwrap()), 0xaaaa);
        assert_eq!(u64::from_le_bytes(c[10..18].try_into().unwrap()), 0x1122_3344_5566_7788);
    }

    /// GameCore 1.0.12.58, 1.0.12.74 et, pour Epic Games, 1.0.12.54 : le test de la boucle et sa sortie.
    #[test]
    fn sites_in_known_gamecores() {
        let installed = r"C:\Program Files (x86)\Steam\steamapps\common\Sid Meier's Civilization VI\DLC\Expansion2\Binaries\Win64";
        let mut dirs: Vec<String> = vec![installed.to_string()];
        dirs.extend(std::env::var("CIV6_EXE_74_DIR").map(|d| format!(r"{d}\..\..\..\DLC\Expansion2\Binaries\Win64")));
        dirs.extend(std::env::var("CIV6_EXE_58_DIR"));
        dirs.push(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/1.0.12.58").to_string());
        dirs.push(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/1.0.12.58_gamecore_2024-06-26").to_string());
        dirs.push(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/1.0.12.74").to_string());
        dirs.push(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/1.0.12.54").to_string());
        let mut seen = 0;
        for dir in dirs {
            let path = std::path::Path::new(&dir).join(crate::noms::GAMECORE);
            let Ok(file) = std::fs::read(&path) else { continue };
            let nt = u32::from_le_bytes(file[0x3c..0x40].try_into().unwrap()) as usize;
            let known = match u32::from_le_bytes(file[nt + 8..nt + 12].try_into().unwrap()) {
                0x654e_cd4e | 0x667c_6f5b | 0x6af3_bcb5 => Sites { test: 0x3_732d, sortie: 0x3_73c7 },
                0x64ef_b90c => Sites { test: 0x3_661d, sortie: 0x3_66b7 },
                _ => continue,
            };
            seen += 1;
            let img = Image::file(&file).unwrap();
            let s = locate(&img).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(s, known, "{}", path.display());
        }
        if seen == 0 {
            eprintln!("aucun GameCore trouvé, test sauté");
        }
    }
}
