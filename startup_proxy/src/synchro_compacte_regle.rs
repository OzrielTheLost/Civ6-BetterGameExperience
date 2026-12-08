//! Règles du contrôle de synchro compact et des réparations compressées (`synchro_compacte.rs`),
//! indépendantes de l'exe : SHA-256, tables de contrôle au format du jeu, trames échangées,
//! esquisse des différences, reconstruction de la table d'un client, réglages et liste des joueurs
//! équipés.

use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4)

const K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01,
    0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc,
    0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147,
    0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
    0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116, 0x1e37_6c08,
    0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3, 0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208,
    0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
];
const H0: [u32; 8] = [0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19];

/// Calcul incrémental d'un SHA-256.
#[derive(Clone)]
pub struct Sha256 {
    etat: [u32; 8],
    bloc: [u8; 64],
    rempli: usize,
    total: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256 { etat: H0, bloc: [0; 64], rempli: 0, total: 0 }
    }
}

impl Sha256 {
    pub fn ajouter(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(data.len() as u64);
        while !data.is_empty() {
            let n = (64 - self.rempli).min(data.len());
            self.bloc[self.rempli..self.rempli + n].copy_from_slice(&data[..n]);
            self.rempli += n;
            data = &data[n..];
            if self.rempli == 64 {
                compresser(&mut self.etat, &self.bloc);
                self.rempli = 0;
            }
        }
    }

    pub fn fin(mut self) -> [u8; 32] {
        let bits = self.total.wrapping_mul(8);
        self.ajouter(&[0x80]);
        while self.rempli != 56 {
            self.ajouter(&[0]);
        }
        self.ajouter(&bits.to_be_bytes());
        let mut out = [0u8; 32];
        for (i, v) in self.etat.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }
}

fn compresser(etat: &mut [u32; 8], bloc: &[u8; 64]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes(bloc[4 * i..4 * i + 4].try_into().unwrap());
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *etat;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (s, v) in etat.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut s = Sha256::default();
    s.ajouter(data);
    s.fin()
}

// ---------------------------------------------------------------------------------------------
// Tables de contrôle au format du jeu

/// Bornes d'une table lue : lignes, variables par ligne, taille d'une trame.
pub const MAX_LIGNES: usize = 1 << 20;
pub const MAX_VARS: usize = 1 << 16;
pub const MAX_TRAME: usize = 16 << 20;

/// Une ligne du contrôle d'un client : la clé d'une archive, son hachage, et les indices des
/// variables que le client a modifiées.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligne {
    pub cle: u64,
    pub hachage: u32,
    pub vars: Vec<u32>,
}

struct Curseur<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Curseur<'a> {
    fn octets(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.octets(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.octets(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.octets(8)?.try_into().ok()?))
    }
    fn fini(&self) -> bool {
        self.i == self.b.len()
    }
}

fn lire_lignes(c: &mut Curseur) -> Option<Vec<Ligne>> {
    let n = c.u32()? as usize;
    // Au moins 16 octets par ligne : un compte impossible est refusé avant toute allocation.
    if n > MAX_LIGNES || n > (c.b.len() - c.i) / 16 {
        return None;
    }
    let mut lignes = Vec::with_capacity(n);
    for _ in 0..n {
        let (cle, hachage, m) = (c.u64()?, c.u32()?, c.u32()? as usize);
        if m > MAX_VARS {
            return None;
        }
        let brut = c.octets(m.checked_mul(4)?)?;
        let vars = brut.chunks_exact(4).map(|v| u32::from_le_bytes(v.try_into().unwrap())).collect();
        lignes.push(Ligne { cle, hachage, vars });
    }
    Some(lignes)
}

fn ecrire_lignes(out: &mut Vec<u8>, lignes: &[Ligne]) {
    out.extend_from_slice(&(lignes.len() as u32).to_le_bytes());
    for l in lignes {
        out.extend_from_slice(&l.cle.to_le_bytes());
        out.extend_from_slice(&l.hachage.to_le_bytes());
        out.extend_from_slice(&(l.vars.len() as u32).to_le_bytes());
        for v in &l.vars {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// Clés toutes différentes (lignes triées par clé).
fn cles_distinctes(lignes: &[Ligne]) -> bool {
    lignes.windows(2).all(|w| w[0].cle < w[1].cle)
}

/// Table telle que le jeu l'écrit : u32 n, puis n lignes (u64 clé, u32 hachage, u32 m, m × u32).
/// Toute la tranche, rien de plus ; rendue triée par clé, clés distinctes.
pub fn lire_table(b: &[u8]) -> Option<Vec<Ligne>> {
    let mut c = Curseur { b, i: 0 };
    let mut lignes = lire_lignes(&mut c)?;
    if !c.fini() {
        return None;
    }
    lignes.sort_unstable_by_key(|l| l.cle);
    cles_distinctes(&lignes).then_some(lignes)
}

/// Table au format du jeu, pour sa propre lecture.
pub fn ecrire_table(lignes: &[Ligne]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + lignes.len() * 16);
    ecrire_lignes(&mut out, lignes);
    out
}

/// Empreinte d'une table : SHA-256 de (u32 n, puis u64 clé et u32 hachage de chaque ligne, par
/// clé croissante). Les variables modifiées n'en font pas partie : l'hôte ne les lit que pour une
/// archive dont le hachage diffère du sien ou vaut 0.
pub fn empreinte(paires: &[(u64, u32)]) -> [u8; 32] {
    let mut s = Sha256::default();
    s.ajouter(&(paires.len() as u32).to_le_bytes());
    for (cle, hachage) in paires {
        s.ajouter(&cle.to_le_bytes());
        s.ajouter(&hachage.to_le_bytes());
    }
    s.fin()
}

pub fn paires(lignes: &[Ligne]) -> Vec<(u64, u32)> {
    lignes.iter().map(|l| (l.cle, l.hachage)).collect()
}

// ---------------------------------------------------------------------------------------------
// Trames

/// Premier mot d'une trame, à la place du nombre de lignes d'une table de contrôle ou du nombre
/// d'archives d'un delta : aucune table n'en a autant.
pub const MAGIC_CONTROLE: u32 = 0xb6e5_c701;
pub const MAGIC_INSTANTANE: u32 = 0xb6e5_c702;

/// Ce qu'un contrôle compact transporte, à la place de la table (après magic et longueur).
#[derive(Clone, Debug, PartialEq)]
pub enum Trame {
    /// Client → hôte : le contrôle. `nulles` : ses lignes de hachage 0, en entier.
    Empreinte { id: u64, lignes: u32, empreinte: [u8; 32], nulles: Vec<Ligne> },
    /// Hôte → client : les blocs `[debut, fin)` de l'esquisse de sa table.
    DemandeEsquisse { id: u64, debut: u32, fin: u32 },
    /// Client → hôte : ces blocs.
    Esquisse { id: u64, debut: u32, fin: u32, cellules: Vec<Cellule> },
    /// Hôte → client : les lignes de ces clés.
    DemandeLignes { id: u64, cles: Vec<u64> },
    /// Client → hôte : ces lignes (une clé absente n'y est pas).
    Lignes { id: u64, lignes: Vec<Ligne> },
    /// Hôte → client : renvoie ce contrôle en entier, au format du jeu (`id` 0 : le dernier).
    DemandeComplete { id: u64 },
    /// Client → hôte : ce contrôle n'est plus gardé ici, l'esquisse ou les lignes demandées ne
    /// viendront pas. L'hôte abandonne l'échange et demande la table entière.
    NonGarde { id: u64 },
}

const T_EMPREINTE: u8 = 1;
const T_DEMANDE_ESQUISSE: u8 = 2;
const T_ESQUISSE: u8 = 3;
const T_DEMANDE_LIGNES: u8 = 4;
const T_LIGNES: u8 = 5;
const T_DEMANDE_COMPLETE: u8 = 6;
const T_NON_GARDE: u8 = 7;

impl Trame {
    pub fn id(&self) -> u64 {
        match self {
            Trame::Empreinte { id, .. }
            | Trame::DemandeEsquisse { id, .. }
            | Trame::Esquisse { id, .. }
            | Trame::DemandeLignes { id, .. }
            | Trame::Lignes { id, .. }
            | Trame::DemandeComplete { id }
            | Trame::NonGarde { id } => *id,
        }
    }

    pub fn nom(&self) -> &'static str {
        match self {
            Trame::Empreinte { .. } => "digest",
            Trame::DemandeEsquisse { .. } => "sketch request",
            Trame::Esquisse { .. } => "sketch",
            Trame::DemandeLignes { .. } => "rows request",
            Trame::Lignes { .. } => "rows",
            Trame::DemandeComplete { .. } => "full table request",
            Trame::NonGarde { .. } => "not kept",
        }
    }

    /// La trame entière : magic, longueur du corps, corps.
    pub fn octets(&self) -> Vec<u8> {
        let mut c = Vec::new();
        let entete = |t: u8, id: u64, c: &mut Vec<u8>| {
            c.push(t);
            c.extend_from_slice(&id.to_le_bytes());
        };
        match self {
            Trame::Empreinte { id, lignes, empreinte, nulles } => {
                entete(T_EMPREINTE, *id, &mut c);
                c.extend_from_slice(&lignes.to_le_bytes());
                c.extend_from_slice(empreinte);
                ecrire_lignes(&mut c, nulles);
            }
            Trame::DemandeEsquisse { id, debut, fin } => {
                entete(T_DEMANDE_ESQUISSE, *id, &mut c);
                c.extend_from_slice(&debut.to_le_bytes());
                c.extend_from_slice(&fin.to_le_bytes());
            }
            Trame::Esquisse { id, debut, fin, cellules } => {
                entete(T_ESQUISSE, *id, &mut c);
                c.extend_from_slice(&debut.to_le_bytes());
                c.extend_from_slice(&fin.to_le_bytes());
                for x in cellules {
                    c.extend_from_slice(&x.compte.to_le_bytes());
                    c.extend_from_slice(&x.hachages.to_le_bytes());
                    c.extend_from_slice(&x.cles.to_le_bytes());
                    c.extend_from_slice(&x.controle.to_le_bytes());
                }
            }
            Trame::DemandeLignes { id, cles } => {
                entete(T_DEMANDE_LIGNES, *id, &mut c);
                c.extend_from_slice(&(cles.len() as u32).to_le_bytes());
                for k in cles {
                    c.extend_from_slice(&k.to_le_bytes());
                }
            }
            Trame::Lignes { id, lignes } => {
                entete(T_LIGNES, *id, &mut c);
                ecrire_lignes(&mut c, lignes);
            }
            Trame::DemandeComplete { id } => entete(T_DEMANDE_COMPLETE, *id, &mut c),
            Trame::NonGarde { id } => entete(T_NON_GARDE, *id, &mut c),
        }
        let mut out = Vec::with_capacity(8 + c.len());
        out.extend_from_slice(&MAGIC_CONTROLE.to_le_bytes());
        out.extend_from_slice(&(c.len() as u32).to_le_bytes());
        out.extend_from_slice(&c);
        out
    }

    /// Le corps d'une trame (après magic et longueur), en entier et rien de plus.
    pub fn lire(corps: &[u8]) -> Option<Trame> {
        let mut c = Curseur { b: corps, i: 0 };
        let (t, id) = (c.u8()?, c.u64()?);
        let trame = match t {
            T_EMPREINTE => {
                let lignes = c.u32()?;
                let empreinte: [u8; 32] = c.octets(32)?.try_into().ok()?;
                let mut nulles = lire_lignes(&mut c)?;
                nulles.sort_unstable_by_key(|l| l.cle);
                if !cles_distinctes(&nulles) || nulles.iter().any(|l| l.hachage != 0) || nulles.len() > lignes as usize {
                    return None;
                }
                Trame::Empreinte { id, lignes, empreinte, nulles }
            }
            T_DEMANDE_ESQUISSE => {
                let (debut, fin) = (c.u32()?, c.u32()?);
                if debut >= fin || fin > BLOCS_MAX {
                    return None;
                }
                Trame::DemandeEsquisse { id, debut, fin }
            }
            T_ESQUISSE => {
                let (debut, fin) = (c.u32()?, c.u32()?);
                if debut >= fin || fin > BLOCS_MAX {
                    return None;
                }
                let n = (fin - debut) as usize * CELLULES_PAR_BLOC;
                let mut cellules = Vec::with_capacity(n);
                for _ in 0..n {
                    cellules.push(Cellule { compte: c.u32()? as i32, hachages: c.u32()?, cles: c.u64()?, controle: c.u64()? });
                }
                Trame::Esquisse { id, debut, fin, cellules }
            }
            T_DEMANDE_LIGNES => {
                let n = c.u32()? as usize;
                if n > MAX_LIGNES || n > (corps.len() - c.i) / 8 {
                    return None;
                }
                let cles = (0..n).map(|_| c.u64()).collect::<Option<Vec<_>>>()?;
                Trame::DemandeLignes { id, cles }
            }
            T_LIGNES => {
                let mut lignes = lire_lignes(&mut c)?;
                lignes.sort_unstable_by_key(|l| l.cle);
                if !cles_distinctes(&lignes) {
                    return None;
                }
                Trame::Lignes { id, lignes }
            }
            T_DEMANDE_COMPLETE => Trame::DemandeComplete { id },
            T_NON_GARDE => Trame::NonGarde { id },
            _ => return None,
        };
        c.fini().then_some(trame)
    }
}

// ---------------------------------------------------------------------------------------------
// Réparations compressées

/// Après le magic : taille brute, taille compressée, SHA-256 du brut.
pub const ENTETE_INSTANTANE: usize = 4 + 4 + 32;
pub const MAX_BRUT: usize = 64 << 20;
/// En dessous, une réparation part telle quelle (une réparation vide fait 50 octets).
pub const MIN_COMPRESSION: usize = 512;

/// Les parties d'une réparation (`brut`, au format du jeu) en trame compressée : magic, tailles,
/// SHA-256, deflate. `None` si elle ne gagne rien.
pub fn compresser_instantane(brut: &[u8]) -> Option<Vec<u8>> {
    if brut.len() < MIN_COMPRESSION || brut.len() > MAX_BRUT {
        return None;
    }
    let comp = miniz_oxide::deflate::compress_to_vec(brut, 6);
    if comp.len() + 4 + ENTETE_INSTANTANE >= brut.len() {
        return None;
    }
    let mut out = Vec::with_capacity(4 + ENTETE_INSTANTANE + comp.len());
    out.extend_from_slice(&MAGIC_INSTANTANE.to_le_bytes());
    out.extend_from_slice(&(brut.len() as u32).to_le_bytes());
    out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    out.extend_from_slice(&sha256(brut));
    out.extend_from_slice(&comp);
    Some(out)
}

/// L'en-tête lu après le magic : (taille brute, taille compressée, SHA-256), si les tailles sont
/// possibles.
pub fn entete_instantane(b: &[u8; ENTETE_INSTANTANE]) -> Option<(usize, usize, [u8; 32])> {
    let brut = u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
    let comp = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    (brut > 0 && brut <= MAX_BRUT && comp > 0 && comp <= MAX_BRUT).then(|| (brut, comp, b[8..40].try_into().unwrap()))
}

/// Les parties d'origine, si la décompression rend exactement `brut` octets de ce SHA-256.
pub fn decompresser_instantane(brut: usize, sha: &[u8; 32], comp: &[u8]) -> Option<Vec<u8>> {
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(comp, brut).ok()?;
    (out.len() == brut && sha256(&out) == *sha).then_some(out)
}

// ---------------------------------------------------------------------------------------------
// Esquisse des différences (IBLT sans taux fixe)
//
// Chaque élément (clé, hachage) est ajouté à la cellule 0, puis à des cellules de plus en plus
// espacées : il est dans la cellule i avec la probabilité 2 / (i + 2). Un préfixe de n'importe
// quelle longueur est donc une esquisse complète ; l'hôte en demande 4, 8 puis 16 blocs de
// 48 cellules (1152 octets), retranche la sienne et épluche la différence. Les écarts sont tirés
// en arithmétique entière, les mêmes sur toutes les machines.

pub const CELLULES_PAR_BLOC: usize = 48;
pub const BLOCS_MAX: u32 = 16;
/// La première demande. Chaque demande de plus coûte un aller-retour avant que l'hôte puisse
/// comparer, et le tour suivant attend ce client : 4 blocs (4,6 Ko, une centaine de différences)
/// décodent la plupart des tours en un seul, et le pire cas en fait trois au lieu de cinq.
pub const BLOCS_PREMIERS: u32 = 4;

/// Le nombre de blocs à demander quand `fin` blocs ne se décodent pas : le double, jusqu'à
/// [`BLOCS_MAX`] ; `None` au-delà.
pub fn blocs_suivants(fin: u32) -> Option<u32> {
    (fin < BLOCS_MAX).then(|| (2 * fin).min(BLOCS_MAX))
}

/// 24 octets : nombre d'éléments (client + 1, hôte − 1), et XOR de leurs hachages, de leurs clés
/// et d'un contrôle de chaque élément.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cellule {
    pub compte: i32,
    pub hachages: u32,
    pub cles: u64,
    pub controle: u64,
}

fn melange(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn controle(cle: u64, hachage: u32) -> u64 {
    melange(cle ^ melange(0x9e37_79b9_7f4a_7c15 ^ hachage as u64))
}

/// Indice suivant après `i`, pour un tirage `u` dans 1..=2^32 : le plus petit j > i tel que
/// (j + 1)(j + 2)·u > (i + 1)(i + 2)·2^32.
fn suivant(i: u64, u: u64) -> u64 {
    const LOIN: u64 = 1 << 40;
    let t = ((i as u128 + 1) * (i as u128 + 2)) << 32;
    let f = |j: u64| (j as u128 + 1) * (j as u128 + 2) * u as u128;
    let estime = ((t as f64) / (u as f64)).sqrt() - 1.5;
    if !(estime < LOIN as f64) {
        return LOIN;
    }
    let mut j = (estime as u64).saturating_sub(1).max(i + 1);
    while f(j) <= t {
        j += 1;
    }
    while j > i + 1 && f(j - 1) > t {
        j -= 1;
    }
    j
}

/// Les cellules d'un élément, d'indice inférieur à `fin`, croissantes.
pub struct Indices {
    etat: u64,
    prochain: u64,
    fin: u64,
}

impl Iterator for Indices {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        if self.prochain >= self.fin {
            return None;
        }
        let i = self.prochain;
        self.etat = self.etat.wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.prochain = suivant(i, (melange(self.etat) >> 32) + 1);
        Some(i as usize)
    }
}

pub fn indices(cle: u64, hachage: u32, fin: usize) -> Indices {
    Indices { etat: melange(cle ^ (hachage as u64).rotate_left(32) ^ 0x6a09_e667_f3bc_c908), prochain: 0, fin: fin as u64 }
}

fn appliquer(c: &mut Cellule, cle: u64, hachage: u32, signe: i32) {
    c.compte = c.compte.wrapping_add(signe);
    c.hachages ^= hachage;
    c.cles ^= cle;
    c.controle ^= controle(cle, hachage);
}

/// Les cellules `[debut, fin)` de l'esquisse d'un ensemble d'éléments.
pub fn esquisse(elements: &[(u64, u32)], debut: usize, fin: usize) -> Vec<Cellule> {
    let mut c = vec![Cellule::default(); fin.saturating_sub(debut)];
    for &(k, h) in elements {
        for i in indices(k, h, fin) {
            if i >= debut {
                appliquer(&mut c[i - debut], k, h, 1);
            }
        }
    }
    c
}

/// `a` − `b`, cellule par cellule.
pub fn soustraire(a: &mut [Cellule], b: &[Cellule]) {
    for (x, y) in a.iter_mut().zip(b) {
        x.compte = x.compte.wrapping_sub(y.compte);
        x.hachages ^= y.hachages;
        x.cles ^= y.cles;
        x.controle ^= y.controle;
    }
}

/// Épluche une différence (client − hôte) : (éléments du client seul, éléments de l'hôte seul),
/// ou `None` si elle ne se décode pas entièrement.
pub fn eplucher(mut d: Vec<Cellule>) -> Option<(Vec<(u64, u32)>, Vec<(u64, u32)>)> {
    let n = d.len();
    let pure = |c: &Cellule| (c.compte == 1 || c.compte == -1) && c.controle == controle(c.cles, c.hachages);
    let mut file: Vec<usize> = (0..n).filter(|&i| pure(&d[i])).collect();
    let (mut client, mut hote) = (Vec::new(), Vec::new());
    let mut garde = 4 * n + 64;
    while let Some(i) = file.pop() {
        if !pure(&d[i]) {
            continue;
        }
        garde = garde.checked_sub(1)?;
        let c = d[i];
        let (k, h, s) = (c.cles, c.hachages, c.compte);
        if s == 1 {
            client.push((k, h));
        } else {
            hote.push((k, h));
        }
        for j in indices(k, h, n) {
            appliquer(&mut d[j], k, h, -s);
            if pure(&d[j]) {
                file.push(j);
            }
        }
    }
    d.iter().all(|c| *c == Cellule::default()).then_some((client, hote))
}

// ---------------------------------------------------------------------------------------------
// Reconstruction chez l'hôte

/// La table du client, reconstruite à partir de celle de l'hôte (`hote`, triée par clé) : moins
/// les éléments de l'hôte seul, plus les lignes reçues du client, avec les variables de ses lignes
/// de hachage 0. Rendue triée par clé, seulement si elle a le nombre de lignes et l'empreinte que
/// le client a annoncés.
pub fn reconstruire(
    hote: &[(u64, u32)],
    hote_seuls: &[(u64, u32)],
    recues: &[Ligne],
    nulles: &[Ligne],
    lignes: u32,
    attendue: &[u8; 32],
) -> Option<Vec<Ligne>> {
    let mut table: HashMap<u64, Ligne> = hote.iter().map(|&(cle, hachage)| (cle, Ligne { cle, hachage, vars: Vec::new() })).collect();
    for &(cle, hachage) in hote_seuls {
        if table.get(&cle).is_some_and(|l| l.hachage == hachage) {
            table.remove(&cle);
        }
    }
    for l in recues {
        table.insert(l.cle, l.clone());
    }
    for n in nulles {
        let l = table.get_mut(&n.cle)?;
        if l.hachage != 0 {
            return None;
        }
        l.vars = n.vars.clone();
    }
    let mut out: Vec<Ligne> = table.into_values().collect();
    out.sort_unstable_by_key(|l| l.cle);
    (out.len() == lignes as usize && empreinte(&paires(&out)) == *attendue).then_some(out)
}

// ---------------------------------------------------------------------------------------------
// Réglages et joueurs équipés

/// `controle_compact=on|off` (on par défaut, la dernière ligne l'emporte) : cette machine, cliente,
/// envoie ses contrôles en empreinte à un hôte équipé.
pub fn controle_compact(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("controle_compact=")).last().map(str::trim) != Some("off")
}

/// `reparations_compressees=on|off` (on par défaut) : cette machine, hôte, compresse ses
/// réparations pour un client équipé.
pub fn reparations_compressees(cfg: &str) -> bool {
    cfg.lines().filter_map(|l| l.trim().strip_prefix("reparations_compressees=")).last().map(str::trim) != Some("off")
}

/// "1,3,5" (partie.lua) → masque des joueurs, identifiants 0 à 63 ; le reste est ignoré.
pub fn masque_joueurs(texte: &str) -> u64 {
    texte.split(',').filter_map(|t| t.trim().parse::<u32>().ok()).filter(|&j| j < 64).fold(0, |m, j| m | 1 << j)
}

/// Le protocole de ces trames. Annoncé dans le salon (`BGD_SYNCHRO_COMPACTE`, salon.lua), à part de
/// la version : une machine n'est comptée comme équipée que si elle annonce le même. Un changement
/// des trames ou des réparations compressées change ce numéro.
pub const PROTOCOLE: u32 = 1;

/// Le protocole annoncé : 0 quand les détours ne sont pas en place, et personne ne compte alors
/// cette machine comme équipée. La version annoncée, elle, ne change pas : un exe où les sites ne
/// sont pas trouvés garde les correctifs POL avec les autres.
pub fn protocole(poses: bool) -> u32 {
    if poses {
        PROTOCOLE
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn sha256_vecteurs() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let mut s = Sha256::default();
        for _ in 0..1000 {
            s.ajouter(&[b'a'; 1000]);
        }
        assert_eq!(hex(&s.fin()), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
        // Découpage quelconque.
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut s = Sha256::default();
        for part in data.chunks(37) {
            s.ajouter(part);
        }
        assert_eq!(s.fin(), sha256(&data));
    }

    fn ligne(cle: u64, hachage: u32, vars: &[u32]) -> Ligne {
        Ligne { cle, hachage, vars: vars.to_vec() }
    }

    #[test]
    fn table_du_jeu() {
        let t = vec![ligne(9, 1, &[]), ligne(3, 0, &[4, 5]), ligne(7, 2, &[1])];
        let b = ecrire_table(&t);
        assert_eq!(b.len(), 4 + 3 * 16 + 3 * 4);
        let mut triee = t.clone();
        triee.sort_by_key(|l| l.cle);
        assert_eq!(lire_table(&b), Some(triee));
        assert_eq!(lire_table(&b[..b.len() - 1]), None, "tronquée");
        let mut plus = b.clone();
        plus.push(0);
        assert_eq!(lire_table(&plus), None, "octets en trop");
        assert_eq!(lire_table(&ecrire_table(&[ligne(1, 1, &[]), ligne(1, 2, &[])])), None, "clé en double");
        assert_eq!(lire_table(&u32::MAX.to_le_bytes()), None, "compte impossible");
        assert_eq!(lire_table(&ecrire_table(&[])), Some(vec![]));
    }

    #[test]
    fn trames_aller_retour() {
        let trames = [
            Trame::Empreinte { id: 7, lignes: 3, empreinte: [5; 32], nulles: vec![ligne(2, 0, &[1, 2])] },
            Trame::DemandeEsquisse { id: 7, debut: 1, fin: 2 },
            Trame::Esquisse { id: 7, debut: 0, fin: 1, cellules: vec![Cellule { compte: -1, hachages: 3, cles: 4, controle: 5 }; 48] },
            Trame::DemandeLignes { id: 7, cles: vec![1, 2, 3] },
            Trame::Lignes { id: 7, lignes: vec![ligne(1, 9, &[]), ligne(4, 0, &[7])] },
            Trame::DemandeComplete { id: 0 },
            Trame::NonGarde { id: 7 },
        ];
        for t in trames {
            let b = t.octets();
            assert_eq!(u32::from_le_bytes(b[0..4].try_into().unwrap()), MAGIC_CONTROLE);
            assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, b.len() - 8);
            assert_eq!(Trame::lire(&b[8..]).as_ref(), Some(&t), "{}", t.nom());
            assert_eq!(Trame::lire(&b[8..b.len() - 1]), None, "{} tronquée", t.nom());
        }
        // Incohérences refusées.
        let refusees = [
            Trame::Empreinte { id: 1, lignes: 0, empreinte: [0; 32], nulles: vec![ligne(2, 0, &[])] },
            Trame::Empreinte { id: 1, lignes: 5, empreinte: [0; 32], nulles: vec![ligne(2, 4, &[])] },
            Trame::DemandeEsquisse { id: 1, debut: 2, fin: 2 },
            Trame::DemandeEsquisse { id: 1, debut: 0, fin: 17 },
        ];
        for t in refusees {
            assert_eq!(Trame::lire(&t.octets()[8..]), None, "{t:?}");
        }
        assert_eq!(Trame::lire(&[99, 0, 0, 0, 0, 0, 0, 0, 0]), None, "type inconnu");
        assert_eq!(Trame::lire(&[]), None);
    }

    #[test]
    fn instantane_compresse() {
        let brut: Vec<u8> = (0..20_000u32).flat_map(|i| (i % 97).to_le_bytes()).collect();
        let t = compresser_instantane(&brut).unwrap();
        assert!(t.len() < brut.len() / 4, "{} octets", t.len());
        assert_eq!(u32::from_le_bytes(t[0..4].try_into().unwrap()), MAGIC_INSTANTANE);
        let (n, c, sha) = entete_instantane(t[4..4 + ENTETE_INSTANTANE].try_into().unwrap()).unwrap();
        assert_eq!((n, c), (brut.len(), t.len() - 4 - ENTETE_INSTANTANE));
        let comp = &t[4 + ENTETE_INSTANTANE..];
        assert_eq!(decompresser_instantane(n, &sha, comp), Some(brut.clone()));
        assert_eq!(decompresser_instantane(n - 1, &sha, comp), None, "taille annoncée fausse");
        assert_eq!(decompresser_instantane(n, &[0; 32], comp), None, "empreinte fausse");
        let mut abime = comp.to_vec();
        abime[comp.len() / 2] ^= 0x55;
        assert_eq!(decompresser_instantane(n, &sha, &abime), None, "données abîmées");
        assert_eq!(compresser_instantane(&[0; 100]), None, "trop petite");
        let bruit: Vec<u8> = (0..4096u64).map(|i| (melange(i) >> 7) as u8).collect();
        assert_eq!(compresser_instantane(&bruit), None, "incompressible");
        let mut e = [0u8; ENTETE_INSTANTANE];
        e[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        e[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(entete_instantane(&e), None, "taille impossible");
    }

    #[test]
    fn ecarts_des_indices() {
        // Tirage maximal : l'indice suivant ; minimal : très loin.
        assert_eq!(suivant(0, 1 << 32), 1);
        assert_eq!(suivant(5, 1 << 32), 6);
        assert!(suivant(0, 1) > 10_000);
        // Définition exacte, pour quelques tirages.
        for i in [0u64, 1, 7, 100, 700] {
            for u in [1u64, 3, 1 << 10, 123_456_789, (1 << 32) - 1, 1 << 32] {
                let j = suivant(i, u);
                let t = ((i as u128 + 1) * (i as u128 + 2)) << 32;
                let f = |j: u64| (j as u128 + 1) * (j as u128 + 2) * u as u128;
                assert!(j > i && f(j) > t && (j == i + 1 || f(j - 1) <= t), "i {i} u {u} j {j}");
            }
        }
        // Densité : en moyenne, environ 2·ln(n) cellules sur les n premières.
        let n = 768;
        let total: usize = (0..2000u64).map(|k| indices(melange(k), k as u32, n).count()).sum();
        let moyenne = total as f64 / 2000.0;
        assert!((9.0..16.0).contains(&moyenne), "{moyenne}");
        assert!(indices(5, 6, n).all(|i| i < n));
        assert_eq!(indices(5, 6, n).next(), Some(0), "chaque élément est dans la cellule 0");
    }

    /// `n` éléments distincts, des clés propres à chaque graine.
    fn elements(n: u64, graine: u64) -> Vec<(u64, u32)> {
        (0..n).map(|i| (melange(i | graine << 40), melange(!(i | graine << 40)) as u32)).collect()
    }

    /// Différences de `d` éléments de chaque côté : décodée avec `blocs` blocs ?
    fn essai(d: u64, blocs: usize) -> Option<(Vec<(u64, u32)>, Vec<(u64, u32)>)> {
        let communs = elements(3000, 1);
        let mut client = communs.clone();
        let mut hote = communs;
        client.extend(elements(d, 2));
        hote.extend(elements(d, 3));
        let n = blocs * CELLULES_PAR_BLOC;
        // Le client envoie ses blocs un à un ; l'hôte les met bout à bout.
        let mut c = Vec::new();
        for b in 0..blocs {
            c.extend(esquisse(&client, b * CELLULES_PAR_BLOC, (b + 1) * CELLULES_PAR_BLOC));
        }
        assert_eq!(c, esquisse(&client, 0, n));
        soustraire(&mut c, &esquisse(&hote, 0, n));
        eplucher(c)
    }

    #[test]
    fn esquisse_et_epluchage() {
        let (mut c, mut h) = essai(5, 1).expect("5 + 5 éléments en un bloc");
        c.sort_unstable();
        h.sort_unstable();
        let mut ec = elements(5, 2);
        let mut eh = elements(5, 3);
        ec.sort_unstable();
        eh.sort_unstable();
        assert_eq!((c, h), (ec, eh));
        assert!(essai(0, 1).is_some_and(|(c, h)| c.is_empty() && h.is_empty()), "aucune différence");
        assert!(essai(200, 1).is_none(), "trop de différences pour un bloc");
        assert!(essai(200, 16).is_some(), "400 éléments en 16 blocs");
        assert!(essai(50, BLOCS_PREMIERS as usize).is_some(), "100 éléments dès la première demande");
        // Même clé, autre hachage : un élément de chaque côté.
        let mut client = elements(100, 1);
        let hote = client.clone();
        client[10].1 ^= 1;
        let mut d = esquisse(&client, 0, 48);
        soustraire(&mut d, &esquisse(&hote, 0, 48));
        let (c, h) = eplucher(d).unwrap();
        assert_eq!((c, h), (vec![client[10]], vec![hote[10]]));
    }

    #[test]
    fn demandes_d_esquisse() {
        // 4, 8 puis 16 blocs : trois demandes au plus, chacune après l'échec de la précédente.
        let mut demandes = vec![BLOCS_PREMIERS];
        while let Some(f) = blocs_suivants(*demandes.last().unwrap()) {
            demandes.push(f);
        }
        assert_eq!(demandes, [4, 8, 16]);
        assert_eq!(blocs_suivants(3), Some(6));
        assert_eq!(blocs_suivants(12), Some(16));
    }

    #[test]
    fn reconstruction() {
        let client = vec![ligne(1, 10, &[]), ligne(2, 0, &[3, 4]), ligne(5, 50, &[1]), ligne(6, 60, &[])];
        let emp = empreinte(&paires(&client));
        let nulles = vec![ligne(2, 0, &[3, 4])];
        // Mêmes paires : rien à demander.
        let hote = paires(&client);
        let r = reconstruire(&hote, &[], &[], &nulles, 4, &emp).unwrap();
        assert_eq!(r[1], ligne(2, 0, &[3, 4]), "variables de la ligne nulle");
        assert_eq!(r[2].vars, Vec::<u32>::new(), "variables d'une ligne égale : inutiles");
        assert_eq!(reconstruire(&hote, &[], &[], &nulles, 5, &emp), None, "nombre de lignes");
        // L'hôte : la 5 avec un autre hachage, une 7 en plus, pas de 6.
        let hote = vec![(1, 10), (2, 0), (5, 51), (7, 70)];
        let hote_seuls = vec![(5, 51), (7, 70)];
        let recues = vec![ligne(5, 50, &[1]), ligne(6, 60, &[])];
        let r = reconstruire(&hote, &hote_seuls, &recues, &nulles, 4, &emp).unwrap();
        assert_eq!(r, client);
        assert_eq!(reconstruire(&hote, &hote_seuls[..1], &recues, &nulles, 4, &emp), None, "la 7 restée : refusée");
        assert_eq!(reconstruire(&hote, &[], &[], &[ligne(9, 0, &[])], 4, &emp), None, "ligne nulle absente");
    }

    #[test]
    fn reglages_et_joueurs() {
        assert!(controle_compact(""));
        assert!(!controle_compact("controle_compact=off\r\n"));
        assert!(controle_compact("controle_compact=off\ncontrole_compact=on"));
        assert!(reparations_compressees("x=1"));
        assert!(!reparations_compressees(" reparations_compressees=off "));
        assert_eq!(masque_joueurs("1,3, 5"), 0b10_1010);
        assert_eq!(masque_joueurs(""), 0);
        assert_eq!(masque_joueurs("x,64,-1,2"), 0b100);
        assert_eq!(protocole(true), PROTOCOLE);
        assert_eq!(protocole(false), 0);
    }
}
