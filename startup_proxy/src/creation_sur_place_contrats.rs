//! Les contrats (`Control::Contract`) de `creation_sur_place.rs` et les poignées des IA qui les
//! tiennent : la liste d'un joueur, un contrat en trop mis de côté puis le contrat de l'hôte créé, et
//! ce qui suit le gestionnaire d'origine (contrat en trop encore tenu, poignées relues sans contrat).

use super::*;
use crate::archives::{AR_MGR, AR_REGISTERED, MGR_REGISTER, MGR_UNREGISTER};
use std::collections::HashSet;

// Gestionnaire de contrôle d'un joueur : ses contrats et leur nombre.
const CONTROL_CONTRACTS: usize = 0x170;
const CONTROL_CONTRACT_COUNT: usize = 0x180;
// Contrat : son archive, son numéro, son joueur, le nombre de ses références ; compteur commun.
const CONTRACT_ARCHIVE: usize = 0x08;
const CONTRACT_ID: usize = 0x110;
const CONTRACT_OWNER: usize = 0x140;
const CONTRACT_REFS: usize = 0x160;
// Liste de poignées de contrats : nombre (dans la valeur de sa variable). Poignée : contrat (ni écrit ni
// lu, relié au chargement), joueur, numéro.
const HANDLES_COUNT: usize = 0x10;
const HANDLE_SIZE: usize = 0x10;
const HANDLE_PLAYER: usize = 0x08;
const HANDLE_ID: usize = 0x0c;
// Contrats d'un arbre (`m_managedContracts`), d'un `AI::CityBuild` (`m_managedWorkingContract`, seul, et
// `m_managedContracts`) : les décalages de `TREE_CONTRACTS` et `CITYBUILD_CONTRACTS`.
pub(super) const TREE_CONTRACT_LIST: usize = 0x378;
pub(super) const CITYBUILD_WORKING_CONTRACT: usize = 0x140;
pub(super) const CITYBUILD_CONTRACT_LIST: usize = 0x160;
const GAME_FACTORIES: usize = 0x250;
const CONTRACT_COUNTER: usize = 0x168;
// Partie : ses IA religieuses {début, fin} (voir `PLAYER_AI_LOADED`).
const GAME_RELIGION: usize = 0x250;
const RELIGION_AIS: usize = 0x3e0;

// ------------------------------------------------------------------ contrats d'un joueur

/// Tableau et nombre.
pub(super) unsafe fn contrats(controle: usize) -> (usize, usize) {
    (rd::<usize>(controle + CONTROL_CONTRACTS), rd::<u32>(controle + CONTROL_CONTRACT_COUNT) as usize)
}

pub(super) unsafe fn contrat(controle: usize, id: u32) -> Option<usize> {
    let (t, n) = contrats(controle);
    (0..n).map(|i| rd::<usize>(t + 8 * i)).find(|&c| c != 0 && rd::<u32>(c + CONTRACT_ID) == id)
}

/// La liste est toujours dans l'ordre des numéros : le contrat ajouté à la fin prend sa place.
unsafe fn ranger_dernier_contrat(controle: usize) {
    let (t, n) = contrats(controle);
    for i in (1..n).rev() {
        let (a, b) = (rd::<usize>(t + 8 * (i - 1)), rd::<usize>(t + 8 * i));
        if a == 0 || b == 0 || rd::<i32>(a + CONTRACT_ID) <= rd::<i32>(b + CONTRACT_ID) {
            break;
        }
        wr::<usize>(t + 8 * (i - 1), b);
        wr::<usize>(t + 8 * i, a);
    }
}

/// Retire ce contrat de la liste, sans le détruire. Faux s'il n'y est pas.
unsafe fn oter_contrat(controle: usize, c: usize) -> bool {
    let (t, n) = contrats(controle);
    let Some(i) = (0..n).find(|&i| rd::<usize>(t + 8 * i) == c) else { return false };
    for j in i + 1..n {
        wr::<usize>(t + 8 * (j - 1), rd::<usize>(t + 8 * j));
    }
    wr::<u32>(controle + CONTROL_CONTRACT_COUNT, n as u32 - 1);
    true
}

/// Les poignées encore sur `ancien`, un contrat que celui de l'hôte a remplacé dans la liste de son
/// joueur. Leur archive ne garde que le joueur et le numéro, les mêmes que chez l'hôte : aucun delta ne
/// les a relues, et chez l'hôte elles tiennent le contrat de ce numéro, celui qui vient d'être créé.
/// Chacune lâche l'ancien et passe à celui de la liste (`controle` : le gestionnaire de contrôle d'un
/// joueur, 0 sans lui ; `relier` : la liaison du jeu, qui compte la référence). Rend combien ont changé.
unsafe fn repointer(poignees: &[usize], ancien: usize, controle: impl Fn(i32) -> usize, relier: impl Fn(usize)) -> usize {
    let mut n = 0;
    for &h in poignees {
        if rd::<usize>(h) != ancien {
            continue;
        }
        let c = controle(rd::<i32>(h + HANDLE_PLAYER));
        if c == 0 || contrat(c, rd::<u32>(h + HANDLE_ID)).is_none_or(|nouveau| nouveau == ancien) {
            continue;
        }
        let refs = rd::<i32>(ancien + CONTRACT_REFS);
        if refs <= 0 {
            break;
        }
        // Lâchée ici : lâchée par le jeu, la dernière poignée détruirait l'ancien avant l'appelant.
        wr::<i32>(ancien + CONTRACT_REFS, refs - 1);
        wr::<usize>(h, 0);
        relier(h);
        n += (rd::<usize>(h) != 0) as usize;
    }
    n
}

/// Les poignées qu'un delta a relues sur un autre contrat : l'archive ne garde que le joueur et le
/// numéro, et l'adresse reste celle de l'ancien, qui garde sa référence (un contrat que l'hôte n'a plus
/// reste ainsi tenu). Chacune lâche l'ancien comme une affectation du jeu (`detruire` : celui qui n'est
/// plus tenu) puis se relie par son joueur et son numéro comme au chargement (`relier`, sans gestionnaire
/// de contrôle : la poignée reste vide). Rend combien ont été relues, et combien ont retrouvé un contrat.
unsafe fn relire_poignees(
    poignees: &[usize],
    controle: impl Fn(i32) -> usize,
    relier: impl Fn(usize),
    detruire: impl Fn(usize),
) -> (usize, usize) {
    let (mut n, mut relies) = (0, 0);
    for &h in poignees {
        let c = rd::<usize>(h);
        let (j, id) = (rd::<i32>(h + HANDLE_PLAYER), rd::<u32>(h + HANDLE_ID));
        if c == 0 || (rd::<i32>(c + CONTRACT_OWNER), rd::<u32>(c + CONTRACT_ID)) == (j, id) {
            continue;
        }
        let refs = rd::<i32>(c + CONTRACT_REFS);
        if refs <= 0 {
            continue;
        }
        wr::<i32>(c + CONTRACT_REFS, refs - 1);
        wr::<usize>(h, 0);
        if refs == 1 {
            detruire(c);
        }
        n += 1;
        if controle(j) != 0 {
            relier(h);
            relies += (rd::<usize>(h) != 0) as usize;
        }
    }
    (n, relies)
}

/// Une référence de plus sur chaque contrat que tient une de ces poignées, une seule fois par contrat, sauf
/// ceux d'`exclus`. Rend les contrats tenus ainsi.
unsafe fn tenir(poignees: &[usize], exclus: &HashSet<usize>) -> Vec<usize> {
    let mut tenus = Vec::new();
    let mut vus = HashSet::new();
    for &h in poignees {
        let c = rd::<usize>(h);
        if c == 0 || exclus.contains(&c) || !vus.insert(c) {
            continue;
        }
        let refs = rd::<i32>(c + CONTRACT_REFS);
        if refs <= 0 {
            continue;
        }
        wr::<i32>(c + CONTRACT_REFS, refs + 1);
        tenus.push(c);
    }
    tenus
}

/// Rend la référence que [`tenir`] a donnée ; celui que plus rien ne tient est détruit, comme quand le jeu
/// lâche sa dernière poignée (`detruire`). Rend combien ont été détruits.
unsafe fn lacher(tenus: &[usize], detruire: impl Fn(usize)) -> usize {
    let mut n = 0;
    for &c in tenus {
        let refs = rd::<i32>(c + CONTRACT_REFS) - 1;
        wr::<i32>(c + CONTRACT_REFS, refs);
        if refs <= 0 {
            detruire(c);
            n += 1;
        }
    }
    n
}

/// Son destructeur retire de la liste de son joueur le premier contrat qui a son numéro, peut-être un
/// autre : sans joueur, il n'y touche pas.
unsafe fn detruire_contrat(controle: usize, c: usize) {
    if controle != 0 {
        oter_contrat(controle, c);
    }
    wr::<i32>(c + CONTRACT_OWNER, -1);
    vfn::<FnU32>(c, 0)(c, 1);
}

impl Chantier<'_> {
    /// Un contrat en trop peut encore être tenu par un arbre qui reste : il n'est que désinscrit avant le
    /// gestionnaire d'origine, et une référence de plus le garde en vie jusqu'à `terminer_contrats`.
    pub(super) unsafe fn retirer_contrat(&self, cle: u64, archive: usize, suite: &mut Suite) -> Result<(), String> {
        let g = rd::<usize>(archive + AR_MGR);
        if g == 0 {
            return Err("archive without manager".into());
        }
        vfn::<Fn2>(g, MGR_UNREGISTER)(g, archive);
        wr::<u8>(archive + AR_REGISTERED, 0);
        // Une référence de plus : il ne meurt pas avant `terminer_contrats`.
        let refs = archive - CONTRACT_ARCHIVE + CONTRACT_REFS;
        wr::<i32>(refs, rd::<i32>(refs) + 1);
        suite.contrats.push((cle, archive - CONTRACT_ARCHIVE));
        Ok(())
    }

    pub(super) unsafe fn creer_contrat(&self, x: &Objet, flux: &mut Flux, suite: &mut Suite) -> Result<usize, String> {
        let controle = self.champ(x.cle, PLAYER_CONTROL)?;
        if let Some(c) = contrat(controle, numero_contrat(x.cle)) {
            if !suite.contrats.iter().any(|&(_, r)| r == c) {
                return Err("another contract has its number".into());
            }
            oter_contrat(controle, c);
            suite.ecartes.insert(c);
        }
        let partie = rd::<usize>(self.o.contrat.partie);
        let fabriques = if partie == 0 { 0 } else { rd::<usize>(partie + GAME_FACTORIES) };
        if fabriques == 0 {
            return Err("no contract counter".into());
        }
        let compteur = fonction::<Fn1>(self.o.contrat.variable)(fabriques + CONTRACT_COUNTER);
        let avant = rd::<u32>(compteur);
        let c = fonction::<FnU32>(self.o.contrat.neuf)(compteur, numero(x.cle) >> 16);
        // Le compteur est archivé : les deltas apportent celui de l'hôte.
        wr::<u32>(compteur, avant);
        let c = non_nul(c)?;
        self.lire(c + CONTRACT_ARCHIVE, flux);
        fonction::<Fn2>(self.o.contrat.ajouter)(controle, c);
        ranger_dernier_contrat(controle);
        suite.contrats_crees.insert((joueur(x.cle), numero_contrat(x.cle)));
        Ok(c + CONTRACT_ARCHIVE)
    }

    /// Les contrats mis de côté par `retirer_contrat` : détruits, ou encore tenus.
    pub(super) unsafe fn terminer_contrats(&self, suite: &Suite, recharger: &mut Option<String>) {
        for &(cle, c) in &suite.contrats {
            let Ok(controle) = self.champ(cle, PLAYER_CONTROL) else { continue };
            let ecarte = suite.ecartes.contains(&c);
            let (t, n) = contrats(controle);
            // Déjà détruit.
            if !ecarte && !(0..n).any(|i| rd::<usize>(t + 8 * i) == c) {
                continue;
            }
            let refs = rd::<i32>(c + CONTRACT_REFS) - 1;
            wr::<i32>(c + CONTRACT_REFS, refs);
            if refs <= 0 {
                detruire_contrat(controle, c);
                continue;
            }
            // Encore tenu, et celui de l'hôte a pris son numéro dans la liste du joueur : il n'y revient pas
            // (deux contrats d'un même numéro), et sans joueur, sa mort n'y touchera pas. Les poignées qui le
            // tiennent encore passent à celui de l'hôte (`repointer`).
            if ecarte {
                wr::<i32>(c + CONTRACT_OWNER, -1);
                let relier = self.o.poignees.relier;
                let n = repointer(&self.poignees(), c, |j| self.controle(j), |h| {
                    fonction::<Fn1>(relier)(h);
                });
                let refs = rd::<i32>(c + CONTRACT_REFS);
                if n != 0 {
                    log_limited(&format!(
                        "Control::Contract {}-{:x}: {n} handle(s) moved to the host's contract of the same number",
                        joueur(cle),
                        numero(cle)
                    ));
                }
                if refs <= 0 {
                    detruire_contrat(controle, c);
                    continue;
                }
                recharger.get_or_insert(format!(
                    "Control::Contract {}-{:x} replaced but still held by {refs} reference(s) ({n} handle(s) moved)",
                    joueur(cle),
                    numero(cle)
                ));
                continue;
            }
            // Encore tenu : il redevient visible, le prochain contrôle décidera.
            let archive = c + CONTRACT_ARCHIVE;
            let g = rd::<usize>(archive + AR_MGR);
            if g != 0 && vfn::<Fn2>(g, MGR_REGISTER)(g, archive) as u8 != 0 {
                wr::<u8>(archive + AR_REGISTERED, 1);
            }
            log_limited(&format!("Control::Contract {}-{:x}: still held by {refs} reference(s), kept", joueur(cle), numero(cle)));
        }
    }

    /// Les poignées de contrats des IA de tous les joueurs : arbres, `AI::CityBuild`, IA du joueur et
    /// IA religieuses, celles que le chargement d'une partie relie.
    unsafe fn poignees(&self) -> Vec<usize> {
        let mut v = Vec::new();
        let liste = |var: usize, v: &mut Vec<usize>| {
            let debut = rd::<usize>(var + VAR_VALUE);
            if debut != 0 {
                v.extend((0..rd::<u32>(var + VAR_VALUE + HANDLES_COUNT) as usize).map(|i| debut + i * HANDLE_SIZE));
            }
        };
        let inscrits = |(champ, o): (usize, usize), p: usize| {
            let c = rd::<usize>(p + champ);
            let t = if c == 0 { Vec::new() } else { objets(c + o) };
            t.into_iter().filter(|&a| rd::<u8>(a + AR_REGISTERED) != 0)
        };
        let ia = &self.o.poignees;
        for j in 0..64 {
            let p = fonction::<FnJoueur>(self.o.joueur)(j);
            if p == 0 {
                continue;
            }
            for (g, var) in [(Genre::Arbre, TREE_CONTRACT_LIST), (Genre::IaVille, CITYBUILD_CONTRACT_LIST)] {
                for a in inscrits(g.conteneur().unwrap(), p) {
                    liste(a + var, &mut v);
                    if g == Genre::IaVille {
                        v.push(a + CITYBUILD_WORKING_CONTRACT + VAR_VALUE);
                    }
                }
            }
            for &(champ, var) in &ia.ia_joueur {
                let o = rd::<usize>(p + champ);
                if o != 0 {
                    liste(o + var, &mut v);
                }
            }
        }
        if let Some((partie, var)) = ia.religieuses {
            let g = rd::<usize>(partie);
            let r = if g == 0 { 0 } else { rd::<usize>(g + GAME_RELIGION) };
            if r != 0 {
                let (debut, fin) = (rd::<usize>(r + RELIGION_AIS), rd::<usize>(r + RELIGION_AIS + 8));
                if debut != 0 && fin >= debut && (fin - debut) / 8 <= 64 {
                    for k in 0..(fin - debut) / 8 {
                        let o = rd::<usize>(debut + 8 * k);
                        if o != 0 {
                            liste(o + var, &mut v);
                        }
                    }
                }
            }
        }
        v
    }

    /// Les poignées sans contrat avant le gestionnaire d'origine (une poignée lâchée attend d'être
    /// retirée de sa liste).
    pub(super) unsafe fn sans_contrat(&self) -> HashSet<(usize, i32, u32)> {
        let cle = |h: usize| (h, rd::<i32>(h + HANDLE_PLAYER), rd::<u32>(h + HANDLE_ID));
        self.poignees().into_iter().filter(|&h| rd::<usize>(h) == 0).map(cle).collect()
    }

    /// Le gestionnaire de contrôle d'un joueur, 0 sans lui.
    unsafe fn controle(&self, j: i32) -> usize {
        if !(0..64).contains(&j) {
            return 0;
        }
        let p = fonction::<FnJoueur>(self.o.joueur)(j);
        if p == 0 {
            0
        } else {
            rd::<usize>(p + PLAYER_CONTROL)
        }
    }

    /// Relie les poignées que les relectures du gestionnaire d'origine ont refaites sans leur contrat,
    /// comme le chargement d'une partie : sinon l'arbre les retire à son prochain passage et échoue faute
    /// de contrat, et les autres IA en signent d'autres. Une poignée déjà sans contrat avant lui ne l'est
    /// que si cette réparation a créé le contrat de son joueur et de son numéro (`crees`) : son contrat
    /// manquait, et chez l'hôte elle le tient. Rend combien ont retrouvé leur contrat, dont combien de
    /// celles-là.
    pub(super) unsafe fn relier_contrats(&self, avant: &HashSet<(usize, i32, u32)>, crees: &HashSet<(i32, u32)>) -> (usize, usize) {
        let (mut n, mut anciennes) = (0, 0);
        for h in self.poignees() {
            let (j, id) = (rd::<i32>(h + HANDLE_PLAYER), rd::<u32>(h + HANDLE_ID));
            if rd::<usize>(h) != 0 || !(0..64).contains(&j) {
                continue;
            }
            let ancienne = avant.contains(&(h, j, id));
            if ancienne && !crees.contains(&(j, id)) {
                continue;
            }
            // La fonction lit le gestionnaire de contrôle du joueur sans vérifier qu'il existe.
            if self.controle(j) == 0 {
                continue;
            }
            fonction::<Fn1>(self.o.poignees.relier)(h);
            if rd::<usize>(h) != 0 {
                n += 1;
                anciennes += ancienne as usize;
            }
        }
        (n, anciennes)
    }

    /// Avant le gestionnaire d'origine : voir [`tenir`]. Sa lecture d'une liste de poignées
    /// (`1803da260`) lâche d'abord toutes celles en place (`1803fda30`), et le jeu détruit un contrat que
    /// cette liste tenait seule, quand celle de l'hôte le tient encore : la poignée neuve ne trouverait
    /// plus rien. Ceux que `retirer_contrat` a mis de côté ont déjà leur référence.
    pub(super) unsafe fn tenir_contrats(&self, suite: Option<&Suite>) -> Vec<usize> {
        let exclus: HashSet<usize> = suite.map(|s| s.contrats.iter().map(|&(_, c)| c).collect()).unwrap_or_default();
        tenir(&self.poignees(), &exclus)
    }

    /// Après `relier_contrats` : voir [`lacher`]. Rend combien ont été détruits.
    pub(super) unsafe fn lacher_contrats(&self, tenus: &[usize]) -> usize {
        lacher(tenus, |c| detruire_contrat(self.controle(rd::<i32>(c + CONTRACT_OWNER)), c))
    }

    /// Voir [`relire_poignees`] : avant `relier_contrats` et `terminer_contrats`. Rend combien ont été
    /// relues, et combien ont retrouvé un contrat.
    pub(super) unsafe fn relire_contrats(&self) -> (usize, usize) {
        let relier = self.o.poignees.relier;
        relire_poignees(
            &self.poignees(),
            |j| self.controle(j),
            |h| {
                fonction::<Fn1>(relier)(h);
            },
            |c| detruire_contrat(self.controle(rd::<i32>(c + CONTRACT_OWNER)), c),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le contrat ajouté à la fin prend sa place dans l'ordre des numéros.
    #[test]
    fn contract_list() {
        let mut objets = [[0u8; 0x200]; 4];
        for (o, id) in objets.iter_mut().zip([3u32, 8, 9, 5]) {
            unsafe { wr::<u32>(o.as_mut_ptr() as usize + CONTRACT_ID, id) };
        }
        let at = |i: usize| objets[i].as_ptr() as usize;
        let mut liste = [at(0), at(1), at(2), at(3)];
        let mut controle = [0u8; 0x190];
        let c = controle.as_mut_ptr() as usize;
        unsafe {
            wr::<usize>(c + CONTROL_CONTRACTS, liste.as_mut_ptr() as usize);
            wr::<u32>(c + CONTROL_CONTRACT_COUNT, 4);
            ranger_dernier_contrat(c);
            let (t, n) = contrats(c);
            assert_eq!((0..n).map(|i| rd::<u32>(rd::<usize>(t + 8 * i) + CONTRACT_ID)).collect::<Vec<_>>(), [3, 5, 8, 9]);
            assert_eq!(contrat(c, 8), Some(at(1)));
            assert_eq!(contrat(c, 4), None);
            assert!(oter_contrat(c, at(1)));
            assert!(!oter_contrat(c, at(1)));
            let (t, n) = contrats(c);
            assert_eq!((0..n).map(|i| rd::<u32>(rd::<usize>(t + 8 * i) + CONTRACT_ID)).collect::<Vec<_>>(), [3, 5, 9]);
        }
    }

    thread_local! {
        static DETRUITS: std::cell::RefCell<Vec<(usize, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    unsafe extern "system-unwind" fn faux_destructeur(c: usize, libere: u32) -> usize {
        assert_eq!(rd::<i32>(c + CONTRACT_OWNER), -1);
        DETRUITS.with_borrow_mut(|d| d.push((c, libere)));
        c
    }

    /// Le contrat détruit quitte la liste, pas celui de l'hôte, qui a le même numéro.
    #[test]
    fn contract_with_a_shared_number() {
        let vt = [faux_destructeur as *const () as usize];
        let mut objets = [[0u64; 0x40]; 2];
        let at: Vec<usize> = objets.iter_mut().map(|o| o.as_mut_ptr() as usize).collect();
        let mut liste = [at[0], at[1]];
        let mut controle = [0u64; 0x32];
        let c = controle.as_mut_ptr() as usize;
        unsafe {
            for &x in &at {
                wr::<usize>(x, vt.as_ptr() as usize);
                wr::<u32>(x + CONTRACT_ID, 7);
                wr::<i32>(x + CONTRACT_OWNER, 2);
            }
            wr::<usize>(c + CONTROL_CONTRACTS, liste.as_mut_ptr() as usize);
            wr::<u32>(c + CONTROL_CONTRACT_COUNT, 2);
            detruire_contrat(c, at[1]);
            assert_eq!(contrats(c).1, 1);
            assert_eq!(contrat(c, 7), Some(at[0]));
            assert_eq!(rd::<i32>(at[0] + CONTRACT_OWNER), 2);
        }
        DETRUITS.with_borrow(|d| assert_eq!(*d, [(at[1], 1)]));
    }

    /// Les poignées restées sur le contrat remplacé passent à celui de l'hôte, qui a le même numéro ; pas
    /// celles d'un autre contrat, ni celles d'un joueur sans gestionnaire.
    #[test]
    fn handles_move_to_the_hosts_contract() {
        let mut objets = [[0u64; 0x40]; 3];
        let at: Vec<usize> = objets.iter_mut().map(|o| o.as_mut_ptr() as usize).collect();
        let (ancien, nouveau, autre) = (at[0], at[1], at[2]);
        let mut liste = [nouveau, autre];
        let mut controle = [0u64; 0x32];
        let c = controle.as_mut_ptr() as usize;
        let mut poignees = [[0u64; 2]; 4];
        let h: Vec<usize> = poignees.iter_mut().map(|p| p.as_mut_ptr() as usize).collect();
        unsafe {
            for (&x, id) in [ancien, nouveau, autre].iter().zip([7u32, 7, 9]) {
                wr::<u32>(x + CONTRACT_ID, id);
            }
            wr::<usize>(c + CONTROL_CONTRACTS, liste.as_mut_ptr() as usize);
            wr::<u32>(c + CONTROL_CONTRACT_COUNT, 2);
            // Trois sur l'ancien (la dernière d'un joueur sans gestionnaire), une sur l'autre.
            for (&p, (x, j)) in h.iter().zip([(ancien, 2), (autre, 2), (ancien, 2), (ancien, 3)]) {
                wr::<usize>(p, x);
                wr::<i32>(p + HANDLE_PLAYER, j);
                wr::<u32>(p + HANDLE_ID, rd::<u32>(x + CONTRACT_ID));
            }
            wr::<i32>(ancien + CONTRACT_REFS, 3);
            wr::<i32>(nouveau + CONTRACT_REFS, 1);
            let relier = |p: usize| {
                if let Some(x) = contrat(c, rd::<u32>(p + HANDLE_ID)) {
                    wr::<i32>(x + CONTRACT_REFS, rd::<i32>(x + CONTRACT_REFS) + 1);
                    wr::<usize>(p, x);
                }
            };
            let n = repointer(&h, ancien, |j| if j == 2 { c } else { 0 }, relier);
            assert_eq!(n, 2);
            assert_eq!(h.iter().map(|&p| rd::<usize>(p)).collect::<Vec<_>>(), [nouveau, autre, nouveau, ancien]);
            assert_eq!((rd::<i32>(ancien + CONTRACT_REFS), rd::<i32>(nouveau + CONTRACT_REFS)), (1, 3));
            // Plus rien ne le remplace : rien ne bouge.
            wr::<u32>(c + CONTROL_CONTRACT_COUNT, 0);
            assert_eq!(repointer(&h, ancien, |_| c, relier), 0);
        }
    }

    /// Une référence de plus par contrat tenu, une seule fois, sauf pour ceux mis de côté et ceux que rien
    /// ne tient ; rendue ensuite, elle détruit celui que la relecture a lâché et que rien n'a repris.
    #[test]
    fn contracts_held_through_the_handler() {
        let mut objets = [[0u64; 0x40]; 4];
        let at: Vec<usize> = objets.iter_mut().map(|o| o.as_mut_ptr() as usize).collect();
        let (seul, partage, ecarte, orphelin) = (at[0], at[1], at[2], at[3]);
        let mut poignees = [[0u64; 2]; 5];
        let h: Vec<usize> = poignees.iter_mut().map(|p| p.as_mut_ptr() as usize).collect();
        unsafe {
            for (&p, x) in h.iter().zip([seul, partage, partage, ecarte, 0]) {
                wr::<usize>(p, x);
            }
            for (&x, refs) in [seul, partage, ecarte, orphelin].iter().zip([1, 2, 2, 0]) {
                wr::<i32>(x + CONTRACT_REFS, refs);
            }
            let exclus = HashSet::from([ecarte]);
            let tenus = tenir(&h, &exclus);
            assert_eq!(tenus, [seul, partage]);
            let refs = |x: usize| rd::<i32>(x + CONTRACT_REFS);
            assert_eq!([seul, partage, ecarte, orphelin].map(refs), [2, 3, 2, 0]);
            // La relecture lâche toutes les poignées de la liste ; celle de l'hôte ne reprend que le partagé.
            for &x in &[seul, partage, partage] {
                wr::<i32>(x + CONTRACT_REFS, refs(x) - 1);
            }
            assert_eq!([seul, partage].map(refs), [1, 1]);
            wr::<i32>(partage + CONTRACT_REFS, 2);
            let detruits = std::cell::RefCell::new(Vec::new());
            assert_eq!(lacher(&tenus, |x| detruits.borrow_mut().push(x)), 1);
            assert_eq!(*detruits.borrow(), [seul]);
            assert_eq!([seul, partage].map(refs), [0, 1]);
        }
    }

    /// Une poignée relue sur un autre numéro lâche l'ancien contrat (détruit s'il n'est plus tenu) et se
    /// relie à celui de son numéro ; pas celles qui tiennent le bon, ni les vides.
    #[test]
    fn handles_read_again_on_another_contract() {
        let mut objets = [[0u64; 0x40]; 3];
        let at: Vec<usize> = objets.iter_mut().map(|o| o.as_mut_ptr() as usize).collect();
        let (ancien, nouveau, garde) = (at[0], at[1], at[2]);
        let mut liste = [ancien, nouveau, garde];
        let mut controle = [0u64; 0x32];
        let c = controle.as_mut_ptr() as usize;
        let mut poignees = [[0u64; 2]; 5];
        let h: Vec<usize> = poignees.iter_mut().map(|p| p.as_mut_ptr() as usize).collect();
        let detruits = std::cell::RefCell::new(Vec::new());
        unsafe {
            for (&x, id) in [ancien, nouveau, garde].iter().zip([0x3fu32, 0x52, 0x40]) {
                wr::<u32>(x + CONTRACT_ID, id);
                wr::<i32>(x + CONTRACT_OWNER, 3);
            }
            wr::<usize>(c + CONTROL_CONTRACTS, liste.as_mut_ptr() as usize);
            wr::<u32>(c + CONTROL_CONTRACT_COUNT, 3);
            // Relues : sur l'ancien vers 0x52, sur le gardé vers 0x52, sur le gardé vers un joueur sans
            // gestionnaire. Justes : une sur le gardé. Vide : une.
            for (&p, (x, j, id)) in h.iter().zip([(ancien, 3, 0x52), (garde, 3, 0x52), (garde, 4, 0x40), (garde, 3, 0x40), (0, 3, 0x3f)]) {
                wr::<usize>(p, x);
                wr::<i32>(p + HANDLE_PLAYER, j);
                wr::<u32>(p + HANDLE_ID, id);
            }
            wr::<i32>(ancien + CONTRACT_REFS, 1);
            wr::<i32>(nouveau + CONTRACT_REFS, 0);
            wr::<i32>(garde + CONTRACT_REFS, 3);
            let relier = |p: usize| {
                if let Some(x) = contrat(c, rd::<u32>(p + HANDLE_ID)) {
                    wr::<i32>(x + CONTRACT_REFS, rd::<i32>(x + CONTRACT_REFS) + 1);
                    wr::<usize>(p, x);
                }
            };
            let detruire = |x: usize| detruits.borrow_mut().push(x);
            let r = relire_poignees(&h, |j| if j == 3 { c } else { 0 }, relier, detruire);
            assert_eq!(r, (3, 2));
            assert_eq!(h.iter().map(|&p| rd::<usize>(p)).collect::<Vec<_>>(), [nouveau, nouveau, 0, garde, 0]);
            let refs: Vec<i32> = [ancien, nouveau, garde].iter().map(|&x| rd::<i32>(x + CONTRACT_REFS)).collect();
            assert_eq!(refs, [0, 2, 1]);
            assert_eq!(*detruits.borrow(), [ancien]);
            // Tout est juste : rien ne bouge.
            assert_eq!(relire_poignees(&h, |_| c, relier, detruire), (0, 0));
        }
    }
}
