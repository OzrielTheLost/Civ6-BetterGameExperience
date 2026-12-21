//! Niveau de synchro commun : `creation_sur_place` et `loyaute` n'agissent chez un client que si l'hôte
//! a une version de BGE qui les prend en charge au même niveau. Sinon, tout se passe comme sans eux : un
//! objet d'un seul côté demande un rechargement complet, la loyauté des villes n'est pas comparée.
//!
//! **Les autres joueurs ne comptent pas.** Le contrôle de fin de tour compare un client à l'hôte, jamais
//! deux clients : l'hôte traite chaque contrôle à part et n'y compare que la loyauté qu'il contient ; un
//! client ne répare que sa propre partie, sans rien envoyer aux autres. L'hôte compte, lui : sans la
//! loyauté qu'il compare, un client qui crée un objet au lieu de recharger garderait celle de l'écart
//! dans ses villes jusqu'au prochain rechargement.
//!
//! Chaque machine annonce son niveau dans le salon (`BGD_SYNCHRO = "<niveau>#<jeton personnel>"`,
//! `salon.lua`). En partie, le `partie.lua` du client relit l'annonce de l'hôte à chaque changement des
//! joueurs et à chaque début de tour, et donne l'hôte à [`lua_fixer`] si elle est là, -1 sinon ; un
//! nouvel hôte (migration) n'est donc pas celui reconnu tant que la sienne n'a pas été relue.
//!
//! Le client décide, l'hôte suit : deux machines qui l'apprennent l'une après l'autre ne divergent pas.

use crate::log;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// Niveau annoncé : l'augmenter quand ce que ces modules comparent ou réparent change.
pub const NIVEAU_SYNCHRO: u32 = 1;

/// L'hôte qui a notre niveau, -1 sinon.
static HOTE: AtomicI32 = AtomicI32::new(-1);
static POSE: AtomicBool = AtomicBool::new(false);
/// Entrée « joueur hôte » de la table virtuelle de la partie réseau.
const NET_HOST: usize = 0x150;

type FnHote = unsafe extern "system-unwind" fn(usize) -> i32;

/// Les deux modules sont posés : cette machine annonce son niveau.
pub fn poser() {
    POSE.store(true, Ordering::Relaxed);
}

/// (Numéro de la partie réseau, joueur hôte) du gestionnaire de synchro `mgr`.
pub unsafe fn partie(mgr: usize) -> Option<(u32, i32)> {
    if !POSE.load(Ordering::Relaxed) {
        return None;
    }
    let (id, net) = crate::creation_sur_place::partie_de(mgr)?;
    let hote = crate::exe::rd::<usize>(crate::exe::rd::<usize>(net) + NET_HOST);
    Some((id, std::mem::transmute::<usize, FnHote>(hote)(net)))
}

fn actif(hote: i32, reconnu: i32) -> bool {
    hote >= 0 && hote == reconnu
}

/// L'hôte de la partie de `mgr` a notre niveau, et n'a pas refusé la loyauté de nos villes : sans sa
/// comparaison, un client qui crée un objet au lieu de recharger garderait celle de l'écart.
pub unsafe fn avec_hote(mgr: usize) -> bool {
    partie(mgr).is_some_and(|p| actif(p.1, HOTE.load(Ordering::Relaxed)) && !crate::loyaute::refusees_par(p))
}

/// `Civ6Proxy_NiveauSynchro()` → `NIVEAU_SYNCHRO`, ou nil si les modules ne sont pas posés : la machine
/// n'annonce alors rien.
pub(crate) unsafe extern "C-unwind" fn lua_niveau(l: *mut std::ffi::c_void) -> i32 {
    let Some(h) = crate::options::hks() else { return 0 };
    if !POSE.load(Ordering::Relaxed) {
        return 0;
    }
    (h.push_integer)(l, NIVEAU_SYNCHRO as i32);
    1
}

/// `Civ6Proxy_FixerSynchro(joueur)` : l'hôte qui a notre niveau, -1 sinon.
pub(crate) unsafe extern "C-unwind" fn lua_fixer(l: *mut std::ffi::c_void) -> i32 {
    let hote = crate::salon::arg_str(l, 1).and_then(|v| v.trim().parse::<f64>().ok()).map_or(-1, |v| v as i32);
    if hote < 0 {
        crate::loyaute::oublier_refus();
    }
    if HOTE.swap(hote, Ordering::Relaxed) != hote {
        log(&match hote {
            0.. => format!("sync level: the host (player {hote}) has level {NIVEAU_SYNCHRO}, in-place creation and city loyalty on"),
            _ => "sync level: off".to_string(),
        });
    }
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_host_only() {
        assert!(super::actif(0, 0));
        assert!(!super::actif(1, 0), "another host");
        assert!(!super::actif(0, -1), "host without it");
        assert!(!super::actif(-1, -1), "no host");
    }
}
