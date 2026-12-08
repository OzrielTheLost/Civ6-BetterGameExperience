//! Places libres des conteneurs à places de GameCore (unités, formations, villes, quartiers, IA de
//! ville, opérations, arbres de comportement…). Correctif POL : il change la simulation, il n'est
//! appliqué que si tous les joueurs ont le proxy (voir `pol`), et seulement en réseau.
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

use crate::{log, pe, pol, win};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

/// `mov ecx,[rbx+2Ch] ; mov [rdi+8],ecx ; cmp dword [rbx+30h],-1 ; mov [rbx+2Ch],ebp ; jne +3 ;
/// mov [rbx+30h],ebp ; dec dword [rbx+20h]` : la place `ebp` passe en tête.
const FIN: [u8; 21] = [
    0x8B, 0x4B, 0x2C, 0x89, 0x4F, 0x08, 0x83, 0x7B, 0x30, 0xFF, 0x89, 0x6B, 0x2C, 0x75, 0x03, 0x89, 0x6B, 0x30, 0xFF, 0x4B, 0x20,
];
/// Une par type de conteneur.
const SITES: usize = 8;

const POOL_CHUNKS: usize = 0x00;
const POOL_CHUNKS_END: usize = 0x08;
const POOL_COUNT: usize = 0x20;
const POOL_HEAD: usize = 0x2c;
const POOL_TAIL: usize = 0x30;
const SLOT_SIZE: usize = 0x18;
const SLOT_NEXT: usize = 0x08;
const FIN_LISTE: u32 = u32::MAX;

/// Sites remplacés, pour remettre leurs octets d'origine au déchargement.
static POSES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// Places rendues ailleurs qu'en tête depuis le début de la partie.
static RANGEES: AtomicU32 = AtomicU32::new(0);
/// Listes illisibles (place hors du conteneur, boucle) : la place est rendue en tête.
static ILLISIBLES: AtomicU32 = AtomicU32::new(0);
static RELAIS: AtomicUsize = AtomicUsize::new(0);
const MAX_LOGS: u32 = 5;

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

unsafe fn wr<T: Copy>(at: usize, v: T) {
    std::ptr::write_unaligned(at as *mut T, v)
}

/// La place de numéro `k`.
unsafe fn place(conteneur: usize, k: u32) -> usize {
    rd::<usize>(rd::<usize>(conteneur + POOL_CHUNKS) + (k as usize / 8) * 8) + (k as usize % 8) * SLOT_SIZE
}

/// Le jeu d'origine : la place passe en tête.
unsafe fn rendre_en_tete(conteneur: usize, p: usize, numero: u32) {
    wr::<u32>(p + SLOT_NEXT, rd::<u32>(conteneur + POOL_HEAD));
    if rd::<u32>(conteneur + POOL_TAIL) == FIN_LISTE {
        wr::<u32>(conteneur + POOL_TAIL, numero);
    }
    wr::<u32>(conteneur + POOL_HEAD, numero);
}

/// La place prend son rang dans la liste, triée par numéro (triée en entier si elle ne l'était pas).
/// Faux, sans rien changer, si la liste est illisible : une place hors du conteneur, ou plus de
/// places que le conteneur n'en a (boucle), ou la place déjà libre.
unsafe fn rendre_trie(conteneur: usize, numero: u32) -> bool {
    let debut = rd::<usize>(conteneur + POOL_CHUNKS);
    let fin = rd::<usize>(conteneur + POOL_CHUNKS_END);
    if debut == 0 || fin < debut {
        return false;
    }
    let places = (fin - debut) / 8 * 8;
    if numero as usize >= places {
        return false;
    }
    let mut libres = Vec::new();
    let mut k = rd::<u32>(conteneur + POOL_HEAD);
    while k != FIN_LISTE {
        if k as usize >= places || libres.len() >= places || k == numero {
            return false;
        }
        libres.push(k);
        k = rd::<u32>(place(conteneur, k) + SLOT_NEXT);
    }
    libres.push(numero);
    libres.sort_unstable();
    for w in libres.windows(2) {
        wr::<u32>(place(conteneur, w[0]) + SLOT_NEXT, w[1]);
    }
    let dernier = libres[libres.len() - 1];
    wr::<u32>(place(conteneur, dernier) + SLOT_NEXT, FIN_LISTE);
    wr::<u32>(conteneur + POOL_HEAD, libres[0]);
    wr::<u32>(conteneur + POOL_TAIL, dernier);
    true
}

/// À la place des 21 octets : la place `p`, de numéro `numero`, redevient libre.
unsafe extern "system" fn rendre(conteneur: usize, p: usize, numero: u32) {
    let tete = rd::<u32>(conteneur + POOL_HEAD);
    if pol::actifs() && pol::partie_reseau() {
        if rendre_trie(conteneur, numero) {
            if tete != FIN_LISTE && numero > tete {
                let n = RANGEES.fetch_add(1, Ordering::Relaxed) + 1;
                if n <= MAX_LOGS {
                    log(&format!("places libres : place {numero:#x} rendue à son rang, pas en tête (tête {tete:#x}) ({n})"));
                }
            }
        } else {
            let n = ILLISIBLES.fetch_add(1, Ordering::Relaxed) + 1;
            if n <= MAX_LOGS {
                log(&format!("places libres : liste illisible, place {numero:#x} rendue en tête ({n})"));
            }
            rendre_en_tete(conteneur, p, numero);
        }
    } else {
        rendre_en_tete(conteneur, p, numero);
    }
    wr::<u32>(conteneur + POOL_COUNT, rd::<u32>(conteneur + POOL_COUNT).wrapping_sub(1));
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
    RANGEES.store(0, Ordering::Relaxed);
    ILLISIBLES.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un conteneur de deux morceaux ; `libres` : la liste, de la tête à la queue.
    struct Faux {
        morceaux: Vec<[u64; 24]>,
        table: Vec<usize>,
        conteneur: [u64; 9],
    }

    impl Faux {
        fn new(libres: &[u32]) -> Box<Faux> {
            let mut f = Box::new(Faux { morceaux: vec![[0u64; 24]; 2], table: Vec::new(), conteneur: [0; 9] });
            f.table = f.morceaux.iter().map(|m| m.as_ptr() as usize).collect();
            let c = f.conteneur.as_mut_ptr() as usize;
            unsafe {
                wr::<usize>(c + POOL_CHUNKS, f.table.as_ptr() as usize);
                wr::<usize>(c + POOL_CHUNKS_END, f.table.as_ptr() as usize + 16);
                wr::<u32>(c + POOL_COUNT, 16 - libres.len() as u32);
                for (i, &k) in libres.iter().enumerate() {
                    wr::<u32>(place(c, k) + SLOT_NEXT, libres.get(i + 1).copied().unwrap_or(FIN_LISTE));
                }
                wr::<u32>(c + POOL_HEAD, libres.first().copied().unwrap_or(FIN_LISTE));
                wr::<u32>(c + POOL_TAIL, libres.last().copied().unwrap_or(FIN_LISTE));
            }
            f
        }

        fn c(&self) -> usize {
            self.conteneur.as_ptr() as usize
        }

        fn libres(&self) -> Vec<u32> {
            let mut v = Vec::new();
            unsafe {
                let mut k = rd::<u32>(self.c() + POOL_HEAD);
                while k != FIN_LISTE && v.len() < 16 {
                    v.push(k);
                    k = rd::<u32>(place(self.c(), k) + SLOT_NEXT);
                }
                assert_eq!(rd::<u32>(self.c() + POOL_TAIL), v.last().copied().unwrap_or(FIN_LISTE));
            }
            v
        }
    }

    /// La place prend son rang ; une liste qui ne l'était pas est triée ; une liste vide la reçoit seule.
    #[test]
    fn freed_slot_takes_its_rank() {
        let f = Faux::new(&[2, 5, 9]);
        assert!(unsafe { rendre_trie(f.c(), 7) });
        assert_eq!(f.libres(), [2, 5, 7, 9]);
        assert!(unsafe { rendre_trie(f.c(), 12) });
        assert_eq!(f.libres(), [2, 5, 7, 9, 12]);
        assert!(unsafe { rendre_trie(f.c(), 0) });
        assert_eq!(f.libres(), [0, 2, 5, 7, 9, 12]);
        let f = Faux::new(&[9, 3, 5]);
        assert!(unsafe { rendre_trie(f.c(), 4) });
        assert_eq!(f.libres(), [3, 4, 5, 9]);
        let f = Faux::new(&[]);
        assert!(unsafe { rendre_trie(f.c(), 6) });
        assert_eq!(f.libres(), [6]);
    }

    /// Le cas de la boucle de réparation : chez l'hôte, l'IA a pris 5 puis 9 ; chez le client, la
    /// réparation détruit son objet en 9 et crée celui de l'hôte en 5. Les deux listes restent égales.
    #[test]
    fn same_list_whatever_the_order_of_frees() {
        let hote = Faux::new(&[1, 5, 9, 14]);
        let client = Faux::new(&[1, 5, 9, 14]);
        unsafe {
            // Hôte : détruit 1, puis 14 ; client : 14, puis 1.
            rendre_trie(hote.c(), 3);
            rendre_trie(hote.c(), 11);
            rendre_trie(client.c(), 11);
            rendre_trie(client.c(), 3);
        }
        assert_eq!(hote.libres(), client.libres());
        assert_eq!(hote.libres(), [1, 3, 5, 9, 11, 14]);
    }

    /// Liste illisible : rien ne change, l'appelant rend la place en tête.
    #[test]
    fn unreadable_list_is_left_alone() {
        let f = Faux::new(&[2, 5]);
        unsafe {
            // Place hors du conteneur, place déjà libre, boucle.
            assert!(!rendre_trie(f.c(), 16));
            assert!(!rendre_trie(f.c(), 5));
            wr::<u32>(place(f.c(), 5) + SLOT_NEXT, 2);
            assert!(!rendre_trie(f.c(), 7));
            wr::<u32>(place(f.c(), 5) + SLOT_NEXT, FIN_LISTE);
        }
        assert_eq!(f.libres(), [2, 5]);
    }

    /// Le jeu d'origine : en tête, et en queue aussi si la liste était vide.
    #[test]
    fn stock_puts_it_first() {
        let f = Faux::new(&[2, 5]);
        unsafe { rendre_en_tete(f.c(), place(f.c(), 9), 9) };
        assert_eq!(f.libres(), [9, 2, 5]);
        let f = Faux::new(&[]);
        unsafe { rendre_en_tete(f.c(), place(f.c(), 4), 4) };
        assert_eq!(f.libres(), [4]);
    }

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

    /// Le GameCore installé a les huit fins, ni plus ni moins ; un autre aussi, nommé par
    /// `CIV6_GAMECORE_AUTRE` (celui de 1.0.12.72, par exemple).
    #[test]
    fn eight_sites_in_installed_gamecores() {
        let mut vus = 0;
        let autre = std::env::var("CIV6_GAMECORE_AUTRE").ok();
        for chemin in std::iter::once(crate::patch::tests::installed_gamecore()).chain(autre) {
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
