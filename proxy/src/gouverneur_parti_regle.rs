//! Un gouverneur qui change de ville reste un gouverneur. Correctif POL à son propre bit
//! (`POL_BIT_GOUVERNEUR_PARTI`, version.rs). Windows : gouverneur_parti.rs, macOS :
//! gouverneur_parti_mac.rs.
//!
//! Quand un gouverneur quitte une ville, même pour une autre, le jeu lui retire ses promotions, puis
//! annonce que cet objet n'existe plus. Tous les modificateurs qui portent sur « les gouverneurs de la
//! joueuse » le rayent alors de leur liste. Il n'y revient que si le modificateur est réactivé (carte
//! doctrinale remise, par exemple) ; celui des Mapuches, toujours actif, ne l'est jamais. Une partie
//! chargée refait ces listes avec tous les gouverneurs. Qui revient en cours de partie en compte donc
//! plus que les autres : la loyauté des villes diffère à chaque tour (Toqui des Mapuches, carte Bureau
//! des communications), puis l'IA qui en dépend, et l'hôte finit par recharger tout le monde.
//!
//! Avec ce correctif, cette annonce n'est pas faite. Ses promotions lui sont toujours retirées, par
//! l'appel d'avant, et il les retrouve une fois établi dans sa nouvelle ville.

use std::sync::atomic::{AtomicBool, Ordering};

static VU: AtomicBool = AtomicBool::new(false);

/// Faut-il annoncer que le gouverneur n'existe plus ? Avec une ligne de journal la première fois que
/// non.
pub fn annoncer(actif: bool) -> (bool, Option<String>) {
    if !actif {
        return (true, None);
    }
    let premier = !VU.swap(true, Ordering::Relaxed);
    (false, premier.then(|| "governor: left a city, kept in the lists of the modifiers (first time)".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annonce_retenue_si_actif() {
        assert_eq!(annoncer(false), (true, None));
        assert!(matches!(annoncer(true), (false, Some(_))));
        assert_eq!(annoncer(true), (false, None), "une seule ligne");
        assert_eq!(annoncer(false), (true, None));
    }
}
