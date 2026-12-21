//! Règle de `numeros_serie`, commune à Windows (numeros_serie.rs, qui dit pourquoi) et au Mac
//! (numeros_serie_mac.rs) : avec les correctifs POL et son bit, en réseau, la série d'un nouvel objet
//! est au moins la base du tour (`PAR_TOUR` séries par tour, jusqu'au tour `DERNIER_TOUR`). Même
//! compteur des deux côtés (`+0x28` du conteneur, `0x10000` par objet pris).

use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) const POOL_SERIE: usize = 0x28;
/// Séries réservées à chaque tour.
pub const PAR_TOUR: u32 = 16;
/// Dernier tour qui a une base : la plus haute reste sous `0x4000`.
pub const DERNIER_TOUR: i32 = (0x4000 / PAR_TOUR) as i32 - 1;

/// Séries relevées à la base du tour depuis le début de la partie.
static RELEVEES: AtomicU32 = AtomicU32::new(0);
const MAX_LOGS: u32 = 5;

unsafe fn rd<T: Copy>(at: usize) -> T {
    std::ptr::read_unaligned(at as *const T)
}

unsafe fn wr<T: Copy>(at: usize, v: T) {
    std::ptr::write_unaligned(at as *mut T, v)
}

/// Le compteur après une prise de place : une série de plus, et avec la règle (`tour` donné) au moins
/// la base de ce tour.
pub fn suivant(ancien: u32, tour: Option<i32>) -> u32 {
    let serie = ((ancien >> 16) + 1) & 0xffff;
    let serie = match tour {
        Some(t) if (0..=DERNIER_TOUR).contains(&t) => serie.max(t as u32 * PAR_TOUR),
        _ => serie,
    };
    (serie << 16) | (ancien & 0xffff)
}

/// Le compteur du conteneur après une prise de place, écrit et rendu : `suivant`, avec `tour` si la
/// règle s'applique (correctifs POL, son bit, en réseau, tour lisible).
pub(crate) unsafe fn numero(conteneur: usize, tour: Option<i32>, log: fn(&str)) -> u32 {
    let ancien = rd::<u32>(conteneur + POOL_SERIE);
    let nouveau = suivant(ancien, tour);
    if nouveau != suivant(ancien, None) {
        let n = RELEVEES.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= MAX_LOGS {
            log(&format!(
                "numéros : série {:#x} relevée à {:#x}, base du tour {} ({n})",
                ((ancien >> 16) + 1) & 0xffff,
                nouveau >> 16,
                tour.unwrap_or(-1)
            ));
        }
    }
    wr::<u32>(conteneur + POOL_SERIE, nouveau);
    nouveau
}

/// Nouvelle partie : les journaux recommencent.
pub(crate) fn reset() {
    RELEVEES.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sans la règle : une série de plus, comme le jeu. Avec : au moins la base du tour.
    #[test]
    fn next_serial() {
        assert_eq!(suivant(0x0007_0000, None), 0x0008_0000);
        assert_eq!(suivant(0xFFFF_0000, None), 0);
        assert_eq!(suivant(0x0007_0000, Some(10)), 160 << 16);
        assert_eq!(suivant((200 << 16) | 5, Some(10)), (201 << 16) | 5);
        // Au-delà du dernier tour, ou sans tour lisible : comme le jeu.
        assert_eq!(suivant(0x0007_0000, Some(DERNIER_TOUR + 1)), 0x0008_0000);
        assert_eq!(suivant(0x0007_0000, Some(-1)), 0x0008_0000);
        assert_eq!(suivant(0, Some(DERNIER_TOUR)), (DERNIER_TOUR as u32 * PAR_TOUR) << 16);
        assert!(suivant(0, Some(DERNIER_TOUR)) < 0x4000_0000);
    }

    /// Le cas du rechargement : au tour 147, le client prend deux objets de plus que l'hôte dans un
    /// conteneur (détruits ensuite par la réparation). Au premier objet du tour 148, les deux prennent
    /// la même série, et la gardent ensemble.
    #[test]
    fn counters_meet_again_at_the_next_turn() {
        let (mut hote, mut client) = (0u32, 0u32);
        for _ in 0..3 {
            hote = suivant(hote, Some(147));
            client = suivant(client, Some(147));
        }
        client = suivant(suivant(client, Some(147)), Some(147));
        assert_ne!(hote, client);
        hote = suivant(hote, Some(148));
        client = suivant(client, Some(148));
        assert_eq!(hote, client);
        for _ in 0..5 {
            hote = suivant(hote, Some(148));
            client = suivant(client, Some(148));
        }
        assert_eq!(hote, client);
        // Croissants dans le temps.
        assert!(suivant(hote, Some(149)) > hote);
    }

    /// `numero` écrit le compteur qu'il rend ; sans tour, comme le jeu.
    #[test]
    fn writes_what_it_returns() {
        let mut conteneur = [0u32; 16];
        conteneur[POOL_SERIE / 4] = (3 << 16) | 7;
        let c = conteneur.as_mut_ptr() as usize;
        assert_eq!(unsafe { numero(c, None, |_| {}) }, (4 << 16) | 7);
        assert_eq!(conteneur[POOL_SERIE / 4], (4 << 16) | 7);
        assert_eq!(unsafe { numero(c, Some(2), |_| {}) }, (32 << 16) | 7);
        assert_eq!(conteneur[POOL_SERIE / 4], (32 << 16) | 7);
    }
}
