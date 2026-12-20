//! Santé des flux : repère ceux qui ne répondent plus ou ne publient plus.

use crate::f;
use crate::langue::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const JOUR: i64 = 86_400;
/// Une panne plus courte peut n'être qu'un incident.
const PANNE: i64 = 3 * JOUR;
const SILENCE: i64 = 180 * JOUR;

/// Ce qu'on retient d'un flux d'un lancement à l'autre.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suivi {
    /// Dernière lecture réussie.
    pub reussi: Option<i64>,
    /// Début de la panne en cours.
    pub panne: Option<i64>,
    pub erreur: String,
}

pub type Suivis = BTreeMap<String, Suivi>;

#[derive(Clone, Debug, PartialEq)]
pub enum Sante {
    /// Pas encore lu.
    Inconnue,
    Actif,
    /// Erreur récente, peut-être passagère.
    Panne(String),
    NeRepondPlus(i64, String),
    /// Date du dernier article, s'il y en a eu un.
    Silencieux(Option<i64>),
}

impl Sante {
    pub fn mort(&self) -> bool {
        matches!(self, Sante::NeRepondPlus(..) | Sante::Silencieux(_))
    }
}

/// Le site a répondu, et la réponse condamne l'adresse : ce n'est pas un problème de connexion.
fn du_site(erreur: &str) -> bool {
    erreur.starts_with("Le site répond") || erreur.starts_with("Cette adresse ne contient")
}

pub fn reussite(s: &mut Suivis, url: &str, t: i64) {
    s.insert(url.into(), Suivi { reussi: Some(t), panne: None, erreur: String::new() });
}

/// À la fin d'une actualisation. Quand tout échoue, c'est sans doute la connexion :
/// seules les erreurs venues des sites comptent.
pub fn echecs<'a>(s: &mut Suivis, erreurs: impl Iterator<Item = (&'a String, &'a String)>, tout_echoue: bool, t: i64) {
    for (u, e) in erreurs {
        if !tout_echoue || du_site(e) {
            let x = s.entry(u.clone()).or_default();
            x.panne.get_or_insert(t);
            x.erreur = e.clone();
        }
    }
}

pub fn sante(s: Option<&Suivi>, dernier_article: Option<i64>, t: i64) -> Sante {
    if let Some((x, debut)) = s.and_then(|x| Some((x, x.panne?))) {
        // introuvable ou retiré : inutile d'attendre
        let perdu = x.erreur.contains("erreur 404") || x.erreur.contains("erreur 410");
        return if perdu || t - debut >= PANNE { Sante::NeRepondPlus(debut, x.erreur.clone()) } else { Sante::Panne(x.erreur.clone()) };
    }
    let lu = s.is_some_and(|x| x.reussi.is_some());
    match dernier_article {
        Some(d) if t - d >= SILENCE => Sante::Silencieux(Some(d)),
        Some(_) => Sante::Actif,
        None if lu => Sante::Silencieux(None),
        None => Sante::Inconnue,
    }
}

/// « 3 jours », « 8 mois », « 2 ans ».
pub fn duree(s: i64) -> String {
    match s.max(0) {
        0..=3599 => tr("moins d’une heure").into(),
        3600..=7199 => tr("1 heure").into(),
        7200..=86_399 => f!("{} heures", s / 3600),
        s if s < 2 * JOUR => tr("1 jour").into(),
        s if s < 61 * JOUR => f!("{} jours", s / JOUR),
        s if s < 730 * JOUR => f!("{} mois", s / (30 * JOUR + JOUR / 2)),
        s => f!("{} ans", s / (365 * JOUR)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: i64 = 1_000 * JOUR;

    #[test]
    fn pannes() {
        let mut s = Suivis::new();
        let (u, v) = ("u".to_string(), "v".to_string());
        let (coupe, e500, e404) = ("Site injoignable.".to_string(), "Le site répond par une erreur 500.".to_string(), "Le site répond par une erreur 404.".to_string());
        // connexion coupée : rien n'est retenu contre le flux
        echecs(&mut s, [(&u, &coupe)].into_iter(), true, T);
        assert!(s.is_empty());
        echecs(&mut s, [(&u, &coupe), (&v, &e404)].into_iter(), false, T);
        assert_eq!(sante(s.get("u"), Some(T), T), Sante::Panne(coupe));
        assert!(sante(s.get("v"), Some(T), T).mort());
        // la panne garde sa date de début
        echecs(&mut s, [(&u, &e500)].into_iter(), true, T + 4 * JOUR);
        assert_eq!(sante(s.get("u"), Some(T), T + 4 * JOUR), Sante::NeRepondPlus(T, e500));
        reussite(&mut s, "u", T + 5 * JOUR);
        assert_eq!(sante(s.get("u"), Some(T), T + 5 * JOUR), Sante::Actif);
    }

    #[test]
    fn silences() {
        let mut s = Suivis::new();
        assert_eq!(sante(None, None, T), Sante::Inconnue);
        reussite(&mut s, "u", T);
        assert!(!sante(s.get("u"), Some(T - 100 * JOUR), T).mort());
        assert_eq!(sante(s.get("u"), Some(T - 200 * JOUR), T), Sante::Silencieux(Some(T - 200 * JOUR)));
        assert!(sante(s.get("u"), None, T).mort());
    }

    #[test]
    fn durees() {
        assert_eq!(duree(60), "moins d’une heure");
        assert_eq!(duree(JOUR), "1 jour");
        assert_eq!(duree(200 * JOUR), "6 mois");
        assert_eq!(duree(800 * JOUR), "2 ans");
    }
}
