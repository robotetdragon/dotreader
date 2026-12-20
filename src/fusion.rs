//! Réunit les abonnements de deux machines sans rien écraser.
//!
//! `base` est le dernier état commun. Les retraits sont notés à part : un fichier partagé écrasé par
//! une autre machine au mauvais moment n'est jamais pris pour un retrait, et se répare à l'échange suivant.

use crate::modele::{Abonnements, Flux};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Un article lu depuis plus longtemps est oublié s'il n'est plus dans la liste.
const OUBLI: i64 = 180 * 86_400;

pub fn fusionne(local: &Abonnements, distant: &Abonnements, base: Option<&Abonnements>) -> Abonnements {
    // lu quelque part, lu partout, sauf s'il a été remis en non lu depuis
    let (mut lus, mut non_lus) = (distant.lus.clone(), distant.non_lus.clone());
    for (tous, ici) in [(&mut lus, &local.lus), (&mut non_lus, &local.non_lus)] {
        for (id, t) in ici {
            tous.entry(id.clone()).and_modify(|x| *x = (*x).max(*t)).or_insert(*t);
        }
    }
    lus.retain(|id, t| non_lus.get(id).map_or(true, |n| *n <= *t));
    non_lus.retain(|id, _| !lus.contains_key(id));

    // retiré d'un côté depuis le dernier état commun ; gardé de nouveau depuis, il reste
    let retire = |id: &String, par: &Abonnements| par.retires.contains_key(id) && base.is_some_and(|b| b.sauvegardes.contains(id));
    let (l, d) = (&local.sauvegardes, &distant.sauvegardes);
    let sauvegardes: BTreeSet<String> = l
        .union(d)
        .filter(|id| match (l.contains(*id), d.contains(*id)) {
            (true, false) => !retire(id, distant),
            (false, _) => !retire(id, local),
            _ => true,
        })
        .cloned()
        .collect();
    let mut retires = distant.retires.clone();
    for (id, t) in &local.retires {
        retires.entry(id.clone()).and_modify(|x| *x = (*x).max(*t)).or_insert(*t);
    }
    retires.retain(|id, _| !sauvegardes.contains(id));

    let index = |a: &Abonnements| a.flux.iter().map(|f| (f.url.clone(), f.clone())).collect::<HashMap<String, Flux>>();
    let (fl, fd, fb) = (index(local), index(distant), base.map(index).unwrap_or_default());

    // une suppression l'emporte sur un ajout plus ancien
    let mut supprimes: BTreeMap<String, i64> = distant.supprimes.clone();
    for (u, t) in &local.supprimes {
        supprimes.entry(u.clone()).and_modify(|x| *x = (*x).max(*t)).or_insert(*t);
    }
    let ajoute = |u: &str| fl.get(u).into_iter().chain(fd.get(u)).map(|f| f.ajoute).max();

    let mut flux = vec![];
    for u in ordre(local, distant, base) {
        let Some(t) = ajoute(&u) else { continue };
        if supprimes.get(&u).is_some_and(|s| *s > t) {
            continue;
        }
        supprimes.remove(&u);
        let f = match (fl.get(&u), fd.get(&u)) {
            (Some(l), Some(d)) => {
                let b = fb.get(&u);
                // changé ici depuis la dernière synchro : notre valeur ; sinon celle des autres
                let titre = if b.is_some_and(|b| b.titre != l.titre) { &l.titre } else { &d.titre };
                let dossier = if b.is_some_and(|b| b.dossier != l.dossier) { &l.dossier } else { &d.dossier };
                Flux { url: u, titre: titre.clone(), dossier: dossier.clone(), ajoute: t }
            }
            (Some(f), None) | (None, Some(f)) => Flux { ajoute: t, ..f.clone() },
            (None, None) => continue,
        };
        flux.push(f);
    }
    let mut a = Abonnements { flux, supprimes, lus, non_lus, sauvegardes, retires };
    a.regroupe();
    a
}

/// L'ordre des flux : le nôtre s'il a changé ici, sinon celui des autres. Les nouveaux vont à la fin.
fn ordre(local: &Abonnements, distant: &Abonnements, base: Option<&Abonnements>) -> Vec<String> {
    let urls = |a: &Abonnements| a.flux.iter().map(|f| f.url.clone()).collect::<Vec<_>>();
    let (l, d) = (urls(local), urls(distant));
    let change = base.is_some_and(|b| {
        let b = urls(b);
        let (el, eb): (HashSet<&String>, HashSet<&String>) = (l.iter().collect(), b.iter().collect());
        !l.iter().filter(|u| eb.contains(u)).eq(b.iter().filter(|u| el.contains(u)))
    });
    let (premiers, suite) = if change { (l, d) } else { (d, l) };
    let mut vus = HashSet::new();
    premiers.into_iter().chain(suite).filter(|u| vus.insert(u.clone())).collect()
}

/// Oublie les vieux articles lus et les vieux retraits, pour que le fichier ne grossisse pas sans fin.
pub fn oublie(a: &mut Abonnements, presents: &HashSet<String>, t: i64) {
    a.lus.retain(|id, lu| t - *lu < OUBLI || presents.contains(id));
    a.retires.retain(|_, r| t - *r < OUBLI);
    a.non_lus.retain(|id, n| t - *n < OUBLI || presents.contains(id));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(u: &str, ajoute: i64) -> Flux {
        Flux { url: u.into(), titre: u.to_uppercase(), ajoute, dossier: None }
    }
    fn abos(flux: &[(&str, i64)]) -> Abonnements {
        Abonnements { flux: flux.iter().map(|(u, t)| f(u, *t)).collect(), ..Default::default() }
    }
    fn urls(a: &Abonnements) -> String {
        a.flux.iter().map(|f| f.url.as_str()).collect()
    }

    #[test]
    fn remis_en_non_lu() {
        let mut base = abos(&[]);
        assert!(base.marque_lu("a") && base.marque_lu("b"));
        let (mut l, mut d) = (base.clone(), base.clone());
        assert!(l.marque_non_lu("a"));
        // l'autre machine ne le remet pas en lu, dans un sens comme dans l'autre
        for m in [fusionne(&l, &d, Some(&base)), fusionne(&d, &l, Some(&base))] {
            assert!(!m.lus.contains_key("a") && m.lus.contains_key("b"));
            d = m;
        }
        // relu ensuite ailleurs : lu partout
        assert!(d.marque_lu("a") && !d.marque_lu("a"));
        let m = fusionne(&l, &d, Some(&base));
        assert!(m.lus.contains_key("a") && m.non_lus.is_empty());
    }

    #[test]
    fn lus_et_plus_tard() {
        let mut base = abos(&[]);
        base.sauvegardes = ["garde", "retire ici", "retire là-bas"].map(String::from).into();
        let (mut l, mut d) = (base.clone(), base.clone());
        l.lus = [("a".into(), 5), ("b".into(), 9)].into();
        d.lus = [("b".into(), 7), ("c".into(), 1)].into();
        assert!(l.retire("retire ici"));
        assert!(d.retire("retire là-bas"));
        l.sauvegardes.insert("neuf ici".into());
        d.sauvegardes.insert("neuf là-bas".into());
        let m = fusionne(&l, &d, Some(&base));
        assert_eq!(m.lus, [("a".into(), 5), ("b".into(), 9), ("c".into(), 1)].into());
        assert_eq!(m.sauvegardes, ["garde", "neuf ici", "neuf là-bas"].map(String::from).into());
        assert_eq!(m.retires.len(), 2);
        // gardé de nouveau : il revient partout
        let mut encore = m.clone();
        encore.garde("retire ici".into());
        assert!(fusionne(&m, &encore, Some(&m)).sauvegardes.contains("retire ici"));
        // fichier partagé écrasé par une machine en retard : rien ne se perd
        let vieux = Abonnements { sauvegardes: ["garde".to_string()].into(), ..abos(&[]) };
        let r = fusionne(&m, &vieux, Some(&m));
        assert_eq!((r.sauvegardes, r.lus), (m.sauvegardes.clone(), m.lus.clone()));
        // première synchro : rien ne se perd
        assert_eq!(fusionne(&l, &d, None).sauvegardes.len(), 5);
    }

    #[test]
    fn ajouts_et_suppressions() {
        let base = abos(&[("a", 1), ("b", 1), ("c", 1)]);
        let mut l = abos(&[("a", 1), ("c", 1), ("n", 8)]);
        l.supprimes.insert("b".into(), 5);
        let d = abos(&[("a", 1), ("b", 1), ("c", 1), ("m", 7)]);
        let m = fusionne(&l, &d, Some(&base));
        assert_eq!((urls(&m).as_str(), m.supprimes.get("b")), ("acmn", Some(&5)));
        // ajouté de nouveau après la suppression : il revient
        let d = abos(&[("a", 1), ("b", 6), ("c", 1)]);
        let m = fusionne(&l, &d, Some(&base));
        assert!(m.contient("b") && m.supprimes.is_empty());
    }

    #[test]
    fn nouvelle_machine() {
        // les flux de départ, datés de 0, ne ressuscitent pas ce qui a été supprimé ailleurs
        let l = abos(&[("a", 0), ("b", 0), ("c", 0)]);
        let mut d = abos(&[("c", 0), ("z", 9), ("a", 0)]);
        d.supprimes.insert("b".into(), 5);
        d.flux[0].titre = "Mon nom".into();
        d.flux[0].dossier = Some("Tech".into());
        let m = fusionne(&l, &d, None);
        assert_eq!(urls(&m), "zac");
        assert_eq!((m.flux[2].titre.as_str(), m.flux[2].dossier.as_deref()), ("Mon nom", Some("Tech")));
    }

    #[test]
    fn noms_dossiers_et_ordre() {
        let base = abos(&[("a", 1), ("b", 1), ("c", 1)]);
        let (mut l, mut d) = (base.clone(), base.clone());
        l.flux[0].titre = "Ici".into();
        d.flux[1].titre = "Là-bas".into();
        d.flux[0].dossier = Some("D".into());
        l.flux.swap(1, 2);
        let m = fusionne(&l, &d, Some(&base));
        assert_eq!(urls(&m), "cba");
        assert_eq!((m.flux[2].titre.as_str(), m.flux[1].titre.as_str(), m.flux[2].dossier.as_deref()), ("Ici", "Là-bas", Some("D")));
        // l'ordre changé ailleurs arrive ici
        assert_eq!(urls(&fusionne(&base, &l, Some(&base))), "acb");
    }

    #[test]
    fn stable() {
        // deux machines qui se synchronisent à tour de rôle finissent d'accord
        let base = abos(&[("a", 1), ("b", 1), ("c", 1)]);
        let (mut l, mut d) = (base.clone(), base.clone());
        l.flux.swap(0, 2);
        l.flux.push(f("n", 4));
        d.flux.remove(1);
        d.supprimes.insert("b".into(), 3);
        d.flux.push(f("m", 4));
        let un = fusionne(&l, &d, Some(&base));
        let deux = fusionne(&d, &un, Some(&d));
        assert_eq!(un, deux);
        assert_eq!(fusionne(&un, &un, Some(&un)), un);
    }

    #[test]
    fn oubli() {
        let mut a = abos(&[]);
        a.lus = [("vieux".into(), 0), ("vieux présent".into(), 0), ("récent".into(), OUBLI)].into();
        oublie(&mut a, &["vieux présent".to_string()].into(), OUBLI + 5);
        assert_eq!(a.lus.into_keys().collect::<Vec<_>>(), ["récent", "vieux présent"]);
    }
}
