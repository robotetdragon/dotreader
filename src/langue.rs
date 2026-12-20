//! La langue de l'appli. Le texte français sert de clé ; ce qui manque s'affiche en français.

use crate::textes::TEXTES;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Langue {
    Fr,
    En,
    Es,
    De,
}

impl Langue {
    pub const TOUTES: [(Self, &'static str); 4] = [(Self::Fr, "Français"), (Self::En, "English"), (Self::Es, "Español"), (Self::De, "Deutsch")];

    pub fn code(self) -> &'static str {
        ["fr", "en", "es", "de"][self as usize]
    }

    /// Celle du système, ou l'anglais s'il parle une autre langue.
    pub fn du_systeme() -> Self {
        Self::depuis(&crate::systeme::langue())
    }

    fn depuis(code: &str) -> Self {
        let debut = code.get(..2).unwrap_or_default().to_lowercase();
        Self::TOUTES.iter().map(|(l, _)| *l).find(|l| l.code() == debut).unwrap_or(Self::En)
    }
}

static COURANTE: AtomicU8 = AtomicU8::new(0);

pub fn choisit(l: Option<Langue>) {
    COURANTE.store(l.unwrap_or_else(Langue::du_systeme) as u8, Ordering::Relaxed);
}

pub fn courante() -> Langue {
    Langue::TOUTES[COURANTE.load(Ordering::Relaxed) as usize].0
}

pub fn tr(fr: &'static str) -> &'static str {
    dans(courante(), fr).unwrap_or(fr)
}

fn dans(l: Langue, fr: &str) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static [&'static str; 4]>> = OnceLock::new();
    INDEX.get_or_init(|| TEXTES.iter().map(|x| (x[0], x)).collect()).get(fr).map(|x| x[l as usize])
}

/// Comme `format!`, avec un texte traduit. Les valeurs remplacent les `{}` dans l'ordre.
#[macro_export]
macro_rules! f {
    ($fr:literal $(, $v:expr)* $(,)?) => {
        $crate::langue::remplit($crate::langue::tr($fr), &[$(&$v as &dyn std::fmt::Display),*])
    };
}

pub fn remplit(modele: &str, valeurs: &[&dyn Display]) -> String {
    let mut s = String::new();
    for (i, bout) in modele.split("{}").enumerate() {
        if i > 0 {
            if let Some(v) = valeurs.get(i - 1) {
                s += &v.to_string();
            }
        }
        s += bout;
    }
    s
}

/// Traduit une panne. Elle est née, et parfois enregistrée, en français.
pub fn erreur(fr: &str) -> String {
    erreur_en(courante(), fr)
}

fn erreur_en(l: Langue, fr: &str) -> String {
    if let Some(t) = dans(l, fr) {
        return t.into();
    }
    // les pannes ont au plus une valeur, et finissent par un point
    let trouve = TEXTES.iter().filter(|x| x[0].ends_with('.') || x[0].ends_with(": {}")).find_map(|x| {
        let (avant, apres) = x[0].split_once("{}")?;
        let v = fr.strip_prefix(avant)?.strip_suffix(apres).filter(|_| avant.len() + apres.len() > 8)?;
        (!apres.contains("{}")).then(|| remplit(x[l as usize], &[&v]))
    });
    trouve.unwrap_or_else(|| fr.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memes_valeurs_partout() {
        let mut vus = std::collections::HashSet::new();
        for x in TEXTES {
            assert!(vus.insert(x[0]), "en double : {}", x[0]);
            for t in x {
                assert!(!t.is_empty() && t.matches("{}").count() == x[0].matches("{}").count(), "{x:?}");
                assert!(t.matches('{').count() == t.matches("{}").count(), "{x:?}");
            }
        }
    }

    /// Un texte passé à `tr("…")` ou `f!("…")` sans traduction resterait en français sans prévenir.
    #[test]
    fn tout_est_traduit() {
        let mut dossiers = vec![std::path::PathBuf::from("src")];
        let mut n = 0;
        while let Some(d) = dossiers.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    dossiers.push(e);
                    continue;
                }
                if e.ends_with("langue.rs") {
                    continue;
                }
                let s = std::fs::read_to_string(&e).unwrap();
                for debut in ["tr(\"", "f!(\""] {
                    for (i, _) in s.match_indices(debut) {
                        if s[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let fr = s[i + debut.len()..].split('"').next().unwrap();
                        assert!(dans(Langue::En, fr).is_some(), "{} : {fr}", e.display());
                        n += 1;
                    }
                }
            }
        }
        assert!(n > 150, "{n}");
    }

    #[test]
    fn langues_et_pannes() {
        assert_eq!(Langue::depuis("de_AT.UTF-8"), Langue::De);
        assert_eq!(Langue::depuis("FR-ca"), Langue::Fr);
        assert_eq!(Langue::depuis("ja"), Langue::En);
        assert_eq!(Langue::depuis("C"), Langue::En);
        assert_eq!(erreur_en(Langue::En, "Le site répond par une erreur 404."), "The site replies with error 404.");
        assert_eq!(erreur_en(Langue::De, "Google Drive ne répond pas."), "Google Drive antwortet nicht.");
        assert_eq!(erreur_en(Langue::Es, "Site injoignable. Vérifie l’adresse et ta connexion."), "No se puede acceder al sitio. Comprueba la dirección y tu conexión.");
        assert_eq!(erreur_en(Langue::En, "texte inconnu"), "texte inconnu");
        assert_eq!(erreur_en(Langue::Fr, "Le site répond par une erreur 404."), "Le site répond par une erreur 404.");
    }
}
