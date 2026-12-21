//! La règle de l'ordre des écouteurs `LuaEvents` (voir l'en-tête d'ecouteurs_lua.rs), commune à
//! Windows (ecouteurs_lua.rs) et macOS (macos_ecouteurs_lua.rs) : ce que rendent `#t` à la création
//! d'une liste et `next` dans l'appel de l'événement. Chaque côté les appelle depuis ses propres
//! redirections, avec le `next` d'origine, et journalise dans sa langue.

/// Valeur Lua de HavokScript (`HksObject`) : type dans les 4 bits bas, puis la valeur. La même sous
/// Windows et macOS (arm64).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Objet {
    pub genre: u32,
    pub _r: u32,
    pub valeur: u64,
}

impl Objet {
    pub const NIL: Objet = Objet { genre: 0, _r: 0, valeur: 0 };
}

pub(crate) const GENRE: u32 = 0xf;
pub(crate) const NIL: u32 = 0;
/// Un nombre : un double.
pub(crate) const NOMBRE: u32 = 3;
/// Au-delà, la table n'est pas celle d'un événement : chemin d'origine.
const MAX_ENTREES: usize = 1 << 16;

/// L'indice d'une clé : un entier de 1 à 2^53.
pub(crate) fn indice(o: &Objet) -> Option<f64> {
    if o.genre & GENRE != NOMBRE {
        return None;
    }
    let v = f64::from_bits(o.valeur);
    (v >= 1.0 && v <= 9_007_199_254_740_992.0 && v.fract() == 0.0).then_some(v)
}

/// Une entrée de la table : (indice, clé, valeur).
pub(crate) type Entree = (f64, Objet, Objet);

/// Les entrées de la table, par le `next` d'origine (`next(clé, valeur)` sur la table) ; None si une
/// clé n'est pas un indice.
pub(crate) unsafe fn entrees(mut next: impl FnMut(*mut Objet, *mut Objet)) -> Option<Vec<Entree>> {
    let (mut k, mut v) = (Objet::NIL, Objet::NIL);
    let mut out = Vec::new();
    loop {
        next(&mut k, &mut v);
        if k.genre & GENRE == NIL {
            return Some(out);
        }
        if out.len() == MAX_ENTREES {
            return None;
        }
        out.push((indice(&k)?, k, v));
    }
}

/// Le plus grand indice (0 si la table est vide) : la création range la nouvelle liste juste après.
pub(crate) fn plus_grand(e: &[Entree]) -> usize {
    e.iter().map(|x| x.0).fold(0.0, f64::max) as usize
}

/// L'entrée de plus petit indice après `seuil`.
pub(crate) fn apres(e: &[Entree], seuil: f64) -> Option<&Entree> {
    e.iter().filter(|x| x.0 > seuil).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Le `next` d'origine les donne-t-il dans l'ordre des indices ?
pub(crate) fn dans_l_ordre(e: &[Entree]) -> bool {
    e.windows(2).all(|w| w[0].0 < w[1].0)
}

/// `#t` quand la création range une nouvelle liste, `n` étant celui du jeu : le plus grand indice de
/// la table, et le nombre de listes quand il diffère de `n`. Une clé qui n'est pas un indice : `n`.
pub(crate) unsafe fn taille(n: usize, next: impl FnMut(*mut Objet, *mut Objet)) -> (usize, Option<usize>) {
    match entrees(next) {
        Some(e) => {
            let m = plus_grand(&e);
            (m, (m != n).then_some(e.len()))
        }
        None => (n, None),
    }
}

/// Ce qu'a fait un pas du parcours.
#[derive(Debug, PartialEq)]
pub(crate) enum Pas {
    /// Une clé n'est pas un indice : au `next` d'origine.
    Origine,
    /// Fait. `desordre` : au premier pas, le nombre de listes, quand l'ordre de la table n'est pas
    /// celui des indices.
    Fait { desordre: Option<usize> },
}

/// Un pas du parcours des listes d'un événement, après la clé `*k` (nil au premier) : la liste de plus
/// petit indice après elle, dans `*k` et `*v`, ou la clé nil à la fin. Chaque pas relit la table :
/// une liste créée pendant le parcours passe à sa fin.
pub(crate) unsafe fn suivant(k: *mut Objet, v: *mut Objet, next: impl FnMut(*mut Objet, *mut Objet)) -> Pas {
    let seuil = if (*k).genre & GENRE == NIL { Some(0.0) } else { indice(&*k) };
    let Some(seuil) = seuil else { return Pas::Origine };
    let Some(e) = entrees(next) else { return Pas::Origine };
    let desordre = (seuil == 0.0 && !dans_l_ordre(&e)).then_some(e.len());
    match apres(&e, seuil) {
        Some(&(_, cle, valeur)) => {
            *k = cle;
            *v = valeur;
        }
        None => *k = Objet::NIL,
    }
    Pas::Fait { desordre }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nombre(v: f64) -> Objet {
        Objet { genre: NOMBRE, _r: 0, valeur: v.to_bits() }
    }

    /// Une table factice : ses entrées dans l'ordre de « la mémoire ».
    struct Table(Vec<(Objet, Objet)>);

    impl Table {
        /// Son `next` : l'entrée qui suit la clé, dans l'ordre de la table.
        fn next(&self) -> impl FnMut(*mut Objet, *mut Objet) + '_ {
            move |k, v| unsafe {
                let i = if (*k).genre & GENRE == NIL { 0 } else { self.0.iter().position(|e| e.0 == *k).unwrap() + 1 };
                match self.0.get(i) {
                    Some(&(cle, valeur)) => {
                        *k = cle;
                        *v = valeur;
                    }
                    None => *k = Objet::NIL,
                }
            }
        }
    }

    /// Les valeurs d'un parcours par `suivant`, à partir de la clé nil.
    fn parcours(t: &Table) -> (Vec<u64>, Option<usize>) {
        let (mut k, mut v, mut vus, mut premier) = (Objet::NIL, Objet::NIL, Vec::new(), None);
        loop {
            match unsafe { suivant(&mut k, &mut v, t.next()) } {
                Pas::Fait { desordre } if vus.is_empty() => premier = desordre,
                Pas::Fait { desordre } => assert_eq!(desordre, None),
                Pas::Origine => panic!("chemin d'origine"),
            }
            if k.genre & GENRE == NIL {
                return (vus, premier);
            }
            vus.push(v.valeur);
        }
    }

    /// Indices dans le désordre de la mémoire, avec un trou : parcourus dans l'ordre croissant ;
    /// la création suivante va après le plus grand.
    #[test]
    fn lists_in_creation_order() {
        let table = Table(vec![(nombre(3.0), nombre(30.0)), (nombre(1.0), nombre(10.0)), (nombre(5.0), nombre(50.0))]);
        assert_eq!(parcours(&table), (vec![10f64.to_bits(), 30f64.to_bits(), 50f64.to_bits()], Some(3)));
        assert_eq!(unsafe { taille(2, table.next()) }, (5, Some(3)));
        assert_eq!(unsafe { taille(5, table.next()) }, (5, None));
        let rangee = Table(vec![(nombre(1.0), nombre(10.0)), (nombre(2.0), nombre(20.0))]);
        assert_eq!(parcours(&rangee).1, None);
        assert_eq!(plus_grand(&[]), 0);
        assert_eq!(parcours(&Table(vec![])), (vec![], None));
    }

    /// Une clé qui n'est pas un entier positif : chemin d'origine.
    #[test]
    fn other_keys_keep_the_game_order() {
        for cle in [nombre(1.5), nombre(0.0), nombre(-2.0), Objet { genre: 4, _r: 0, valeur: 0x1234 }] {
            let table = Table(vec![(nombre(1.0), nombre(10.0)), (cle, nombre(20.0))]);
            assert_eq!(unsafe { entrees(table.next()) }, None);
            assert_eq!(unsafe { taille(7, table.next()) }, (7, None));
            let (mut k, mut v) = (Objet::NIL, Objet::NIL);
            assert_eq!(unsafe { suivant(&mut k, &mut v, table.next()) }, Pas::Origine);
            let (mut k, mut v) = (cle, Objet::NIL);
            assert_eq!(unsafe { suivant(&mut k, &mut v, Table(vec![]).next()) }, Pas::Origine, "clé courante");
        }
        assert_eq!(indice(&nombre(2.0)), Some(2.0));
        assert_eq!(indice(&nombre(9_007_199_254_740_994.0)), None);
    }
}
