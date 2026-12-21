//! Règle de `places_libres`, commune à Windows (places_libres.rs, qui dit pourquoi) et au Mac
//! (places_libres_mac.rs) : avec les correctifs POL et son bit, en réseau, une place rendue prend son
//! rang dans la liste des places libres, triée par numéro ; sinon elle passe en tête, comme dans le
//! jeu d'origine. Même conteneur des deux côtés (GameCore Windows 1.0.12.74, Mac arm64 1.4.6) :
//! table des morceaux en `+0`/`+8`, huit places de `0x18` octets par morceau, nombre d'objets
//! `+0x20`, tête `+0x2c`, queue `+0x30`, suivante d'une place libre en `+8`.

use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) const POOL_CHUNKS: usize = 0x00;
pub(crate) const POOL_CHUNKS_END: usize = 0x08;
pub(crate) const POOL_COUNT: usize = 0x20;
pub(crate) const POOL_HEAD: usize = 0x2c;
pub(crate) const POOL_TAIL: usize = 0x30;
pub(crate) const SLOT_SIZE: usize = 0x18;
pub(crate) const SLOT_NEXT: usize = 0x08;
pub(crate) const FIN_LISTE: u32 = u32::MAX;

/// Places rendues ailleurs qu'en tête depuis le début de la partie.
static RANGEES: AtomicU32 = AtomicU32::new(0);
/// Listes illisibles (place hors du conteneur, boucle) : la place est rendue en tête.
static ILLISIBLES: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 5;

pub(crate) unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

pub(crate) unsafe fn wr<T: Copy>(at: usize, v: T) {
    std::ptr::write_unaligned(at as *mut T, v)
}

/// La place de numéro `k`.
pub(crate) unsafe fn place(conteneur: usize, k: u32) -> usize {
    rd::<usize>(rd::<usize>(conteneur + POOL_CHUNKS) + (k as usize / 8) * 8) + (k as usize % 8) * SLOT_SIZE
}

/// Le jeu d'origine : la place passe en tête.
pub(crate) unsafe fn rendre_en_tete(conteneur: usize, p: usize, numero: u32) {
    wr::<u32>(p + SLOT_NEXT, rd::<u32>(conteneur + POOL_HEAD));
    if rd::<u32>(conteneur + POOL_TAIL) == FIN_LISTE {
        wr::<u32>(conteneur + POOL_TAIL, numero);
    }
    wr::<u32>(conteneur + POOL_HEAD, numero);
}

/// La place prend son rang dans la liste, triée par numéro (triée en entier si elle ne l'était pas).
/// Faux, sans rien changer, si la liste est illisible : une place hors du conteneur, ou plus de
/// places que le conteneur n'en a (boucle), ou la place déjà libre.
pub(crate) unsafe fn rendre_trie(conteneur: usize, numero: u32) -> bool {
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

/// La place `p`, de numéro `numero`, redevient libre : à son rang si `trie` (en tête si la liste est
/// illisible), sinon en tête. Le nombre d'objets du conteneur baisse de un, comme dans le jeu.
pub(crate) unsafe fn rendre(conteneur: usize, p: usize, numero: u32, trie: bool, log: fn(&str)) {
    let tete = rd::<u32>(conteneur + POOL_HEAD);
    if trie {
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

/// Nouvelle partie : les journaux recommencent.
pub(crate) fn reset() {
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

    /// `rendre` : à son rang avec la règle, en tête sans elle ; un objet de moins dans les deux cas.
    #[test]
    fn count_drops_by_one() {
        let f = Faux::new(&[2, 9]);
        unsafe { rendre(f.c(), place(f.c(), 5), 5, true, |_| {}) };
        assert_eq!(f.libres(), [2, 5, 9]);
        assert_eq!(unsafe { rd::<u32>(f.c() + POOL_COUNT) }, 13);
        let f = Faux::new(&[2, 9]);
        unsafe { rendre(f.c(), place(f.c(), 5), 5, false, |_| {}) };
        assert_eq!(f.libres(), [5, 2, 9]);
        assert_eq!(unsafe { rd::<u32>(f.c() + POOL_COUNT) }, 13);
    }
}
