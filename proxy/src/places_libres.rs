//! Places libres des conteneurs à places de GameCore (unités, formations, villes, quartiers, IA de
//! ville, opérations, arbres de comportement…). Correctif POL à bit (`POL_BIT_PLACES_LIBRES`,
//! version.rs) : il change la simulation, il n'est appliqué que si tous les joueurs ont le proxy et
//! ce correctif (`pol::bit` ; le Mac ne l'a qu'en arm64, avec `macos_essai=on` ou son bit dans
//! `MAC_SANS_ESSAI`, places_libres_mac.rs), et seulement en réseau. Règle commune avec le Mac :
//! places_libres_regle.rs.
//!
//! Un conteneur range ses objets dans des morceaux de huit places {objet, suivante, précédente}
//! (`0x18` octets) et tient la liste de ses places libres : tête `+0x2c`, queue `+0x30`, nombre
//! d'objets `+0x20`, et pour une place libre le numéro de la suivante en `+8` (-1 à la fin). Le
//! numéro d'un objet est celui de sa place, avec un compteur au-dessus. Un nouvel objet prend la
//! place de tête (`180563070` pour les arbres) ; un objet détruit rend la sienne en tête, par l'une
//! des huit fonctions de libération, une par type de conteneur (`180564c30` pour les arbres). La
//! liste dépend donc de l'ordre des destructions. Elle est dans la sauvegarde (lecture `180561f60`),
//! pas dans l'instantané de synchronisation : un rechargement complet la remet comme chez l'hôte.
//!
//! Le client qui répare sur place détruit les objets que l'hôte n'a pas à un autre moment que lui :
//! leurs places passent en tête chez lui seulement. Ses nouveaux objets prennent alors d'autres places
//! que ceux de l'hôte, donc d'autres numéros : le contrôle suivant les trouve d'un seul côté, la
//! réparation recommence, et ainsi à chaque tour (arbres de comportement d'une IA qui en crée un par
//! tour, par exemple), jusqu'à ce que les deux listes se rejoignent par hasard.
//!
//! Avec les correctifs POL, en réseau, une place rendue prend son rang dans la liste, triée par
//! numéro. La liste ne dépend plus que des places libres, que la réparation rend égales à celles de
//! l'hôte, et un nouvel objet prend la plus petite. Les autres chemins la gardent triée : la prise
//! d'une place (tête, ou une place donnée au chargement), l'agrandissement (places nouvelles en
//! queue, dans l'ordre) et le vidage (toutes les places, dans l'ordre). Une liste chargée d'une
//! sauvegarde faite sans ce correctif est triée à la première place rendue. Sans les correctifs POL,
//! la place passe en tête comme dans le jeu d'origine.
//!
//! Les huit fonctions finissent par les mêmes 21 octets (conteneur `rbx`, place `rdi`, numéro
//! `ebp`), relevés sur 1.0.12.72 et 1.0.12.74, cherchés dans `.text`. Chacun est remplacé par
//! l'appel d'un relais, qui passe ces trois registres à [`rendre`], puis un saut après eux. Aucun
//! saut ne vise l'intérieur de ces octets, et ni `rax`, ni `rcx`, ni `rdx`, ni `r8` à `r11` ne
//! servent après eux.

use crate::places_libres_regle as regle;
use crate::{log, pe, pol, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// `mov ecx,[rbx+2Ch] ; mov [rdi+8],ecx ; cmp dword [rbx+30h],-1 ; mov [rbx+2Ch],ebp ; jne +3 ;
/// mov [rbx+30h],ebp ; dec dword [rbx+20h]` : la place `ebp` passe en tête.
const FIN: [u8; 21] = [
    0x8B, 0x4B, 0x2C, 0x89, 0x4F, 0x08, 0x83, 0x7B, 0x30, 0xFF, 0x89, 0x6B, 0x2C, 0x75, 0x03, 0x89, 0x6B, 0x30, 0xFF, 0x4B, 0x20,
];
/// Une par type de conteneur.
const SITES: usize = 8;


/// Sites remplacés, pour remettre leurs octets d'origine au déchargement.
static POSES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static RELAIS: AtomicUsize = AtomicUsize::new(0);

/// À la place des 21 octets : la place `p`, de numéro `numero`, redevient libre
/// (places_libres_regle.rs).
unsafe extern "system" fn rendre(conteneur: usize, p: usize, numero: u32) {
    let trie = pol::bit(crate::version::POL_BIT_PLACES_LIBRES) && pol::partie_reseau();
    regle::rendre(conteneur, p, numero, trie, log);
}

/// Relais : aligne la pile, passe `rbx`, `rdi`, `ebp` à `rendre` et revient au site.
fn relais(cible: usize) -> Vec<u8> {
    let mut code = vec![
        0x41, 0x54, // push r12
        0x49, 0x89, 0xE4, // mov r12,rsp
        0x48, 0x83, 0xE4, 0xF0, // and rsp,-16
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0x48, 0x89, 0xD9, // mov rcx,rbx
        0x48, 0x89, 0xFA, // mov rdx,rdi
        0x41, 0x89, 0xE8, // mov r8d,ebp
        0xFF, 0x15, 0x06, 0x00, 0x00, 0x00, // call [rip+6]
        0x4C, 0x89, 0xE4, // mov rsp,r12
        0x41, 0x5C, // pop r12
        0xC3, // ret
    ];
    code.extend_from_slice(&(cible as u64).to_le_bytes());
    code
}

/// Les 21 octets d'un site : `call relais`, `jmp` après eux, le reste en `int3`.
fn remplacement(rel: i32) -> [u8; 21] {
    let mut o = [0xCCu8; 21];
    o[0] = 0xE8;
    o[1..5].copy_from_slice(&rel.to_le_bytes());
    o[5] = 0xEB;
    o[6] = (FIN.len() - 7) as u8;
    o
}

unsafe fn ecrire(at: usize, octets: &[u8]) -> bool {
    let mut old = 0u32;
    if win::VirtualProtect(at as *mut c_void, octets.len(), win::PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(octets.as_ptr(), at as *mut u8, octets.len());
    win::VirtualProtect(at as *mut c_void, octets.len(), old, &mut old);
    win::FlushInstructionCache(win::GetCurrentProcess(), at as *const c_void, octets.len());
    true
}

/// Sans site posé, la machine n'applique pas cette règle : elle ne doit pas annoncer les correctifs POL.
fn sans_pol(raison: &str) {
    crate::STATUS.fetch_and(!crate::ST_POL, Ordering::Relaxed);
    log(&format!("places libres : {raison}, aucune fin remplacée (correctifs POL indisponibles)"));
}

pub unsafe fn on_gamecore_loaded(base: usize) {
    let Some(image) = pe::Image::mapped(base) else {
        return sans_pol("image de GameCore illisible");
    };
    let sites: Vec<usize> = image.find(".text", &FIN).into_iter().map(|r| base + r as usize).collect();
    if sites.len() != SITES {
        return sans_pol(&format!("{} fin(s) de libération trouvée(s), {SITES} attendues", sites.len()));
    }
    let Some(stub) = crate::patch::alloc_near(base) else {
        return sans_pol("pas de mémoire à moins de 2 Go de GameCore");
    };
    let code = relais(rendre as *const () as usize);
    std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
    RELAIS.store(stub, Ordering::Relaxed);
    let Some(rels) = sites.iter().map(|&s| crate::patch::rel32(s, stub)).collect::<Option<Vec<i32>>>() else {
        return sans_pol("relais hors de portée");
    };
    let mut poses = POSES.lock().unwrap_or_else(|e| e.into_inner());
    for (&s, rel) in sites.iter().zip(rels) {
        if !ecrire(s, &remplacement(rel)) {
            // Les fins déjà remplacées restent : elles suivent la même règle.
            drop(poses);
            return sans_pol(&format!("écriture impossible en {s:#x}"));
        }
        poses.push(s);
    }
    let rva: Vec<String> = sites.iter().map(|s| format!("{:#x}", s - base)).collect();
    log(&format!("places libres : {SITES} fins de libération remplacées ({}), place rendue à son rang (POL, en réseau)", rva.join(", ")));
}

/// Le proxy est déchargé alors que l'originale reste en mémoire : on remet les octets d'origine.
pub unsafe fn on_proxy_unload() {
    let mut poses = POSES.lock().unwrap_or_else(|e| e.into_inner());
    for s in poses.drain(..) {
        ecrire(s, &FIN);
    }
}

/// Nouvelle partie : les journaux recommencent.
pub fn reset() {
    regle::reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le relais appelle `rendre` par `[rip+6]` (l'adresse suit le `ret`) ; le site saute juste après
    /// les 21 octets.
    #[test]
    fn stub_and_site_bytes() {
        let r = relais(0x1122_3344_5566_7788);
        let call = r.windows(2).position(|w| w == [0xFF, 0x15]).unwrap();
        let apres = call + 6;
        let disp = i32::from_le_bytes(r[call + 2..call + 6].try_into().unwrap()) as usize;
        assert_eq!(u64::from_le_bytes(r[apres + disp..apres + disp + 8].try_into().unwrap()), 0x1122_3344_5566_7788);
        assert_eq!(r[apres + disp - 1], 0xC3);
        let s = remplacement(0x10);
        assert_eq!(&s[..7], &[0xE8, 0x10, 0, 0, 0, 0xEB, 14]);
        assert_eq!(7 + s[6] as usize, FIN.len());
    }

    /// Le GameCore installé a les huit fins, ni plus ni moins ; ceux de `binaires_jeu` aussi (1.0.12.58,
    /// 1.0.12.74 et, pour Epic Games, 1.0.12.54).
    #[test]
    fn eight_sites_in_installed_gamecores() {
        let mut vus = 0;
        let autres = ["1.0.12.58", "1.0.12.58_gamecore_2024-06-26", "1.0.12.74", "1.0.12.54"]
            .map(|d| format!(concat!(env!("CARGO_MANIFEST_DIR"), "/../binaires_jeu/{}/GameCore_XP2_FinalRelease.dll"), d));
        for chemin in std::iter::once(crate::patch::test_gamecore()).chain(autres) {
            let Ok(octets) = std::fs::read(&chemin) else { continue };
            let image = pe::Image::file(&octets).unwrap();
            assert_eq!(image.find(".text", &FIN).len(), SITES, "{chemin}");
            vus += 1;
        }
        if vus == 0 {
            eprintln!("GameCore missing, test skipped");
        }
    }
}
