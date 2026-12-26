//! Copies de sécurité : un fichier par copie, une copie automatique par jour.

use crate::modele::{self, Abonnements, Article, Reglages};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Copies gardées par machine.
const GARDEES: usize = 10;
const FORMAT: u32 = 1;
const JOUR: i64 = 86_400;
const HORODATAGE: &str = "%Y%m%d-%H%M%S";

/// Le texte des articles sauvegardés est inclus : leur site peut les avoir retirés.
#[derive(Serialize, Deserialize)]
pub struct Copie {
    pub format: u32,
    pub date: i64,
    pub machine: String,
    pub abonnements: Abonnements,
    pub articles: Vec<Article>,
    pub reglages: Reglages,
}

/// Ce que la page de réglages affiche d'une copie.
#[derive(Clone, Debug)]
pub struct Info {
    pub chemin: PathBuf,
    pub date: i64,
    pub machine: String,
    pub flux: usize,
    pub sauvegardes: usize,
}

pub fn machine() -> String {
    let nom = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).unwrap_or_default();
    let nom: String = nom.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
    if nom.is_empty() { "machine".into() } else { nom }
}

/// Les copies d'une machine, de la plus ancienne à la plus récente. Ne retient que les noms écrits par Oto Reader.
fn de_la_machine(dossier: &Path, machine: &str) -> Vec<(NaiveDateTime, PathBuf)> {
    let debut = format!("dotreader-copie-{machine}-");
    let mut v: Vec<_> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nom = e.file_name().into_string().ok()?;
            let d = nom.strip_prefix(&debut)?.strip_suffix(".json")?;
            let d = (d.len() == 15).then(|| NaiveDateTime::parse_from_str(d, HORODATAGE).ok())??;
            Some((d, e.path()))
        })
        .collect();
    v.sort();
    v
}

/// Vrai si la dernière copie de cette machine a plus d'un jour, ou s'il n'y en a pas.
pub fn a_faire(dossier: &Path, machine: &str) -> bool {
    let derniere = de_la_machine(dossier, machine).last().and_then(|(d, _)| Local.from_local_datetime(d).earliest());
    derniere.map_or(true, |d| !(0..JOUR).contains(&(modele::maintenant() - d.timestamp())))
}

pub fn cree(dossier: &Path, machine: &str, abos: &Abonnements, articles: &[Article], reg: &Reglages) -> std::io::Result<()> {
    let c = Copie {
        format: FORMAT,
        date: modele::maintenant(),
        machine: machine.into(),
        abonnements: abos.clone(),
        articles: articles.iter().filter(|a| abos.sauvegardes.contains(&a.id)).cloned().collect(),
        reglages: reg.clone(),
    };
    let nom = format!("dotreader-copie-{machine}-{}.json", Local::now().format(HORODATAGE));
    modele::ecrit(&dossier.join(nom), &c)?;
    let v = de_la_machine(dossier, machine);
    for (_, vieux) in v.iter().take(v.len().saturating_sub(GARDEES)) {
        let _ = std::fs::remove_file(vieux);
    }
    Ok(())
}

pub fn lit(chemin: &Path) -> Option<Copie> {
    let c: Copie = serde_json::from_slice(&std::fs::read(chemin).ok()?).ok()?;
    (c.format == FORMAT).then_some(c)
}

/// Toutes les copies lisibles du dossier, la plus récente d'abord.
pub fn liste(dossier: &Path) -> Vec<Info> {
    let mut v: Vec<Info> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let nom = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            nom.starts_with("dotreader-copie-") && nom.ends_with(".json")
        })
        .filter_map(|p| {
            let c = lit(&p)?;
            Some(Info { date: c.date, machine: c.machine, flux: c.abonnements.flux.len(), sauvegardes: c.abonnements.sauvegardes.len(), chemin: p })
        })
        .collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.chemin.cmp(&a.chemin)));
    v
}

/// Revient à l'état de la copie, en datant les différences pour la synchro.
pub fn restaure(abos: &mut Abonnements, articles: &mut Vec<Article>, c: Copie) {
    let t = modele::maintenant();
    let mut neufs = c.abonnements;
    for f in &mut neufs.flux {
        if !abos.contient(&f.url) {
            f.ajoute = t.max(abos.supprimes.get(&f.url).copied().unwrap_or(0));
        }
        neufs.supprimes.remove(&f.url);
    }
    for f in &abos.flux {
        if !neufs.contient(&f.url) {
            neufs.supprimes.insert(f.url.clone(), t.max(f.ajoute + 1));
        }
    }
    for id in abos.sauvegardes.difference(&neufs.sauvegardes) {
        neufs.retires.insert(id.clone(), t);
    }
    // lus et non lus aussi, sinon le fichier partagé remettrait l'état d'avant
    for (id, lu) in &abos.lus {
        if !neufs.lus.contains_key(id) {
            neufs.non_lus.insert(id.clone(), t.max(lu + 1));
        }
    }
    for (id, lu) in &mut neufs.lus {
        if let Some(n) = abos.non_lus.get(id) {
            *lu = t.max(*n);
        }
    }
    let connus: HashSet<String> = articles.iter().map(|a| a.id.clone()).collect();
    articles.extend(c.articles.into_iter().filter(|a| !connus.contains(&a.id)));
    articles.retain(|a| neufs.contient(&a.flux) || neufs.sauvegardes.contains(&a.id));
    articles.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
    *abos = neufs;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::Flux;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dotreader-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn article(id: &str, flux: &str) -> Article {
        Article { id: id.into(), flux: flux.into(), source: "S".into(), titre: id.into(), lien: None, date: 1, html: "<p>x</p>".into(), complet: None, image: None }
    }

    #[test]
    fn aller_retour() {
        let d = dossier("copie");
        let mut abos = Abonnements::depart();
        let korben = abos.flux[2].url.clone();
        abos.lus.insert("lu".into(), 1);
        abos.sauvegardes.insert("garde".into());
        let mut articles = vec![article("garde", &korben), article("autre", &korben)];
        assert!(a_faire(&d, "pc"));
        cree(&d, "pc", &abos, &articles, &Reglages::default()).unwrap();
        assert!(!a_faire(&d, "pc"));
        assert!(a_faire(&d, "portable"));

        // tout change, puis on restaure
        abos.flux.remove(2);
        abos.supprimes.insert(korben.clone(), 5);
        abos.flux.push(Flux { url: "https://neuf.fr/f".into(), titre: "Neuf".into(), ajoute: 5, dossier: None });
        abos.lus.clear();
        abos.sauvegardes.clear();
        articles = vec![article("n", "https://neuf.fr/f")];
        let l = liste(&d);
        assert_eq!((l.len(), l[0].flux, l[0].sauvegardes), (1, 3, 1));
        restaure(&mut abos, &mut articles, lit(&l[0].chemin).unwrap());
        assert!(abos.contient(&korben) && !abos.contient("https://neuf.fr/f"));
        assert!(!abos.supprimes.contains_key(&korben) && abos.supprimes.contains_key("https://neuf.fr/f"));
        assert!(abos.flux[2].ajoute > 5);
        assert!(abos.lus.contains_key("lu"));
        assert_eq!(articles.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["garde"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn la_synchro_garde_les_lus_restaures() {
        let d = dossier("lus");
        let mut abos = Abonnements::depart();
        abos.lus.insert("remis".into(), 1);
        cree(&d, "pc", &abos, &[], &Reglages::default()).unwrap();
        // depuis la copie : un article remis en non lu, un autre lu
        abos.marque_non_lu("remis");
        abos.marque_lu("depuis");
        let partage = abos.clone();
        restaure(&mut abos, &mut vec![], lit(&liste(&d)[0].chemin).unwrap());
        let m = crate::fusion::fusionne(&abos, &partage, Some(&partage));
        assert_eq!(m.lus.keys().collect::<Vec<_>>(), ["remis"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn rotation_sans_toucher_au_reste() {
        let d = dossier("rotation");
        for j in 1..=12 {
            std::fs::write(d.join(format!("dotreader-copie-pc-202601{j:02}-120000.json")), "{}").unwrap();
        }
        for autre in ["dotreader-copie-pc-2-20250101-120000.json", "notes.json", "dotreader-copie-pc-perso.json"] {
            std::fs::write(d.join(autre), "{}").unwrap();
        }
        cree(&d, "pc", &Abonnements::depart(), &[], &Reglages::default()).unwrap();
        assert_eq!(de_la_machine(&d, "pc").len(), GARDEES);
        assert!(!d.join("dotreader-copie-pc-20260101-120000.json").exists());
        assert!(d.join("notes.json").exists() && d.join("dotreader-copie-pc-perso.json").exists());
        assert!(d.join("dotreader-copie-pc-2-20250101-120000.json").exists());
        // un fichier vide ou abîmé n'est jamais proposé
        assert_eq!(liste(&d).len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}
