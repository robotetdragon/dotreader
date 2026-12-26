//! Les données : abonnements, articles en cache, réglages, et leur stockage en JSON.

use crate::suivi::Suivis;
use crate::synchro::Compte;
use crate::langue::{self, Langue};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Articles gardés par flux, en plus des sauvegardés.
const MAX_PAR_FLUX: usize = 200;

pub fn maintenant() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flux {
    pub url: String,
    pub titre: String,
    /// Date d'ajout, pour la fusion entre machines.
    pub ajoute: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dossier: Option<String>,
}

/// Ce qui est synchronisé entre machines.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Abonnements {
    pub flux: Vec<Flux>,
    /// Flux supprimés, avec la date de suppression.
    pub supprimes: BTreeMap<String, i64>,
    /// Articles lus, avec la date de lecture.
    #[serde(deserialize_with = "lit_lus")]
    pub lus: BTreeMap<String, i64>,
    /// Articles remis en non lu, avec la date : une autre machine ne doit pas les remarquer lus.
    pub non_lus: BTreeMap<String, i64>,
    pub sauvegardes: BTreeSet<String>,
    /// Articles retirés de « À lire plus tard », avec la date.
    pub retires: BTreeMap<String, i64>,
}

/// Les premiers fichiers ne dataient pas les lectures.
fn lit_lus<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, i64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lus {
        Dates(BTreeMap<String, i64>),
        Liste(Vec<String>),
    }
    Ok(match Lus::deserialize(d)? {
        Lus::Dates(m) => m,
        Lus::Liste(v) => v.into_iter().map(|id| (id, maintenant())).collect(),
    })
}

impl Abonnements {
    /// Les flux proposés au premier lancement. Datés de 0 : une suppression faite ailleurs l'emporte.
    pub fn depart() -> Self {
        let flux: &[_] = match langue::courante() {
            Langue::Fr => &[("https://next.ink/feed/", "Next"), ("https://linuxfr.org/news.atom", "LinuxFr.org"), ("https://korben.info/feed", "Korben")],
            Langue::En => &[("https://feeds.arstechnica.com/arstechnica/index", "Ars Technica"), ("https://lwn.net/headlines/rss", "LWN.net"), ("https://news.ycombinator.com/rss", "Hacker News")],
            Langue::Es => &[("https://www.xataka.com/feedburner.xml", "Xataka"), ("https://www.genbeta.com/feedburner.xml", "Genbeta"), ("https://www.microsiervos.com/index.xml", "Microsiervos")],
            Langue::De => &[("https://www.heise.de/rss/heise-atom.xml", "heise online"), ("https://rss.golem.de/rss.php?feed=RSS2.0", "Golem.de"), ("https://netzpolitik.org/feed/", "netzpolitik.org")],
        };
        let flux = flux.iter().map(|&(u, t)| Flux { url: u.into(), titre: t.into(), ajoute: 0, dossier: None }).collect();
        Self { flux, ..Default::default() }
    }

    pub fn contient(&self, url: &str) -> bool {
        self.flux.iter().any(|f| f.url == url)
    }

    /// Date un ajout. Même si l'horloge d'une autre machine avance, il l'emporte sur sa suppression.
    pub fn date_ajout(&mut self, url: &str) -> i64 {
        maintenant().max(self.supprimes.remove(url).unwrap_or(0))
    }

    /// Note une suppression, toujours après l'ajout.
    pub fn note_suppression(&mut self, url: &str, ajoute: i64) {
        self.supprimes.insert(url.into(), maintenant().max(ajoute + 1));
    }

    /// Faux si l'article était déjà lu.
    pub fn marque_lu(&mut self, id: &str) -> bool {
        if self.lus.contains_key(id) {
            return false;
        }
        let t = self.non_lus.remove(id).map_or(0, |t| t + 1);
        self.lus.insert(id.into(), maintenant().max(t));
        true
    }

    /// Faux si l'article n'était pas lu.
    pub fn marque_non_lu(&mut self, id: &str) -> bool {
        let Some(t) = self.lus.remove(id) else { return false };
        self.non_lus.insert(id.into(), maintenant().max(t + 1));
        true
    }

    /// Garde un article pour plus tard.
    pub fn garde(&mut self, id: String) {
        self.retires.remove(&id);
        self.sauvegardes.insert(id);
    }

    /// Faux si l'article n'était pas gardé.
    pub fn retire(&mut self, id: &str) -> bool {
        let y = self.sauvegardes.remove(id);
        if y {
            self.retires.insert(id.into(), maintenant());
        }
        y
    }

    /// Les dossiers, dans l'ordre où ils s'affichent.
    pub fn dossiers(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for d in self.flux.iter().filter_map(|f| f.dossier.as_ref()) {
            if !v.contains(d) {
                v.push(d.clone());
            }
        }
        v
    }

    /// Regroupe les flux : d'abord ceux sans dossier, puis chaque dossier.
    pub fn regroupe(&mut self) {
        let d = self.dossiers();
        self.regroupe_selon(&d);
    }

    fn regroupe_selon(&mut self, ordre: &[String]) {
        self.flux.sort_by_key(|f| f.dossier.as_ref().map(|d| ordre.iter().position(|o| o == d)));
    }

    pub fn deplace_dossier(&mut self, nom: &str, haut: bool) {
        let mut d = self.dossiers();
        let Some(i) = d.iter().position(|x| x == nom) else { return };
        let j = if haut { i.wrapping_sub(1) } else { i + 1 };
        if j < d.len() {
            d.swap(i, j);
            self.regroupe_selon(&d);
        }
    }

    /// Un nom de dossier propre. Reprend celui qui existe déjà, aux majuscules près.
    pub fn nom_dossier(&self, saisi: &str) -> Option<String> {
        let n: String = saisi.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
        let n = n.trim_end().to_string();
        if n.is_empty() {
            return None;
        }
        let existe = self.dossiers().into_iter().find(|d| d.to_lowercase() == n.to_lowercase());
        Some(existe.unwrap_or(n))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Article {
    /// Adresse du flux + identifiant donné par le site.
    pub id: String,
    pub flux: String,
    pub source: String,
    pub titre: String,
    pub lien: Option<String>,
    pub date: i64,
    pub html: String,
    /// Texte complet tiré de la page du site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complet: Option<String>,
    /// Adresse de l'image montrée dans la liste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// Un article tel qu'il arrive du réseau, avant fusion avec le cache.
#[derive(Clone, Debug)]
pub struct Brut {
    pub id: String,
    pub titre: String,
    pub lien: Option<String>,
    pub date: Option<i64>,
    pub html: String,
    pub image: Option<String>,
}

/// Ajoute ou met à jour les articles d'un flux, puis trie et limite le cache.
pub fn fusionne(cache: &mut Vec<Article>, flux: &Flux, recus: Vec<Brut>, gardes: &BTreeSet<String>) {
    let index: HashMap<String, usize> = cache.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
    let mut vus = HashSet::new();
    for b in recus {
        let id = format!("{}|{}", flux.url, b.id);
        if !vus.insert(id.clone()) {
            continue;
        }
        if let Some(&i) = index.get(&id) {
            let a = &mut cache[i];
            a.titre = b.titre;
            a.lien = b.lien;
            a.html = b.html;
            // celle du texte complet reste si le flux n'en donne pas
            a.image = b.image.or(a.image.take());
            a.source = flux.titre.clone();
            // sans date fournie, on garde celle de la première lecture
            if let Some(d) = b.date {
                a.date = d;
            }
        } else {
            cache.push(Article {
                id,
                flux: flux.url.clone(),
                source: flux.titre.clone(),
                titre: b.titre,
                lien: b.lien,
                date: b.date.unwrap_or_else(maintenant),
                html: b.html,
                complet: None,
                image: b.image,
            });
        }
    }
    cache.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
    let mut n = 0;
    cache.retain(|a| {
        if a.flux != flux.url || gardes.contains(&a.id) {
            return true;
        }
        n += 1;
        n <= MAX_PAR_FLUX
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Sombre,
    /// « Te » dans les réglages écrits avant la version 0.1.2.
    #[serde(alias = "Te")]
    Clair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Police {
    Technique,
    Livre,
    Lisible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Densite {
    Compacte,
    Normale,
    Aeree,
}

/// Bornes des largeurs des colonnes des flux et des articles, en pixels.
pub const COLONNES: [(f32, f32); 2] = [(160.0, 480.0), (220.0, 900.0)];

/// Bornes du confort de lecture : taille du texte, interligne et largeur du texte.
pub const TAILLES: (f32, f32) = (13.0, 26.0);
pub const INTERLIGNES: (f32, f32) = (1.2, 2.2);
pub const LARGEURS: (f32, f32) = (360.0, 1000.0);

/// Réglages propres à cette machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Celle du système tant qu'elle n'a pas été choisie.
    pub langue: Option<Langue>,
    pub theme: Theme,
    pub police: Police,
    pub taille: f32,
    pub interligne: f32,
    pub largeur: f32,
    pub densite: Densite,
    pub minutes: u32,
    pub fenetre: [f32; 2],
    /// Largeurs des colonnes des flux et des articles, choisies à la souris, en part de la largeur
    /// disponible pour qu'elles suivent la fenêtre ; 0 laisse la largeur automatique.
    pub colonnes: [f32; 2],
    /// Colonnes des flux et des articles repliées à la souris.
    pub colonnes_repliees: [bool; 2],
    pub images: bool,
    pub vignettes: bool,
    /// Clics des molettes, du curseur et des touches.
    pub sons: bool,
    /// Laisser les articles lus dans les listes.
    pub montre_lus: bool,
    /// Règles CSS ajoutées à l'affichage des articles (voir `css`).
    pub css: String,
    /// Mots qui masquent un article quand son titre les contient.
    pub mots: Vec<String>,
    /// Chercher une nouvelle version au démarrage.
    pub cherche_versions: bool,
    /// Dossiers de flux repliés.
    pub replies: BTreeSet<String>,
    /// Dossier des copies de sécurité, s'il a été choisi.
    pub copies: Option<PathBuf>,
    /// Dossier des articles exportés, demandé au premier export.
    pub notes: Option<PathBuf>,
    /// Compte Nextcloud relié à cette machine.
    pub synchro: Option<Compte>,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            langue: None,
            theme: Theme::Sombre,
            police: Police::Technique,
            taille: 17.0,
            interligne: 1.6,
            largeur: 560.0,
            densite: Densite::Normale,
            minutes: 30,
            fenetre: [1280.0, 800.0],
            colonnes: [0.0, 0.0],
            colonnes_repliees: [false, false],
            images: true,
            vignettes: true,
            sons: true,
            montre_lus: false,
            css: String::new(),
            mots: vec![],
            cherche_versions: true,
            replies: BTreeSet::new(),
            copies: None,
            notes: None,
            synchro: None,
        }
    }
}

impl Reglages {
    /// Remet le confort de lecture d'origine, sans toucher au reste.
    pub fn retablit_lecture(&mut self) {
        let d = Self::default();
        self.police = d.police;
        self.taille = d.taille;
        self.interligne = d.interligne;
        self.largeur = d.largeur;
        self.densite = d.densite;
    }

    pub fn zoom(&mut self, pas: f32) {
        self.taille = (self.taille + pas).clamp(TAILLES.0, TAILLES.1);
    }

    /// Ramène des valeurs aberrantes (fichier modifié à la main) dans les bornes.
    pub fn borne(mut self) -> Self {
        let d = Self::default();
        let ok = |v: f32, min: f32, max: f32, def: f32| if v.is_finite() { v.clamp(min, max) } else { def };
        self.taille = ok(self.taille, TAILLES.0, TAILLES.1, d.taille);
        self.interligne = ok(self.interligne, INTERLIGNES.0, INTERLIGNES.1, d.interligne);
        self.largeur = ok(self.largeur, LARGEURS.0, LARGEURS.1, d.largeur);
        self.minutes = self.minutes.clamp(5, 1440);
        // une part hors de ]0, 1[ (ou une ancienne largeur en pixels) redevient automatique
        self.colonnes = self.colonnes.map(|v| if v.is_finite() && v > 0.0 && v < 1.0 { v.clamp(0.05, 0.7) } else { 0.0 });
        self.fenetre = [ok(self.fenetre[0], 1000.0, 8000.0, d.fenetre[0]), ok(self.fenetre[1], 600.0, 5000.0, d.fenetre[1])];
        self
    }
}

/// Le dossier de données et ses fichiers.
pub struct Coffre {
    dossier: PathBuf,
    /// Présents mais impossibles à lire (tenus par un autre programme) : ne pas les écraser.
    proteges: RefCell<HashSet<PathBuf>>,
    /// Tenu tant que l'appli est ouverte.
    verrou: Option<File>,
}

impl Coffre {
    pub fn ouvre() -> Self {
        // DOTREADER_DONNEES : dossier séparé pour les essais
        let dossier = std::env::var_os("DOTREADER_DONNEES")
            .map(PathBuf::from)
            .or_else(|| dirs::data_dir().map(|d| d.join("DotReader")))
            .unwrap_or_else(|| PathBuf::from("DotReader"));
        Self { dossier, proteges: Default::default(), verrou: None }
    }

    #[cfg(test)]
    pub fn dans(dossier: PathBuf) -> Self {
        Self { dossier, proteges: Default::default(), verrou: None }
    }

    /// Faux si Oto Reader est déjà ouvert sur ces données : deux fenêtres s'effaceraient l'une l'autre.
    pub fn reserve(&mut self) -> bool {
        let f = std::fs::create_dir_all(&self.dossier).and_then(|_| File::create(self.dossier.join("verrou")));
        // sans verrou possible (disque réseau…), mieux vaut s'ouvrir quand même
        let Ok(f) = f else { return true };
        if matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
            return false;
        }
        self.verrou = Some(f);
        true
    }
    pub fn libere(&mut self) {
        self.verrou = None;
    }

    /// Les abonnements, et vrai si le fichier existait mais était illisible.
    pub fn abonnements(&self) -> (Abonnements, bool) {
        let existe = self.existe();
        match self.lit::<Abonnements>(&self.dossier.join("dotreader.json")) {
            Some(mut a) => {
                a.regroupe();
                (a, false)
            }
            None => (Abonnements::depart(), existe),
        }
    }
    pub fn existe(&self) -> bool {
        self.dossier.join("dotreader.json").exists()
    }
    pub fn images(&self) -> PathBuf {
        self.dossier.join("images")
    }
    /// Dossier des copies de sécurité quand aucun autre n'est choisi.
    pub fn copies(&self) -> PathBuf {
        self.dossier.join("copies")
    }
    pub fn articles(&self) -> Vec<Article> {
        self.lit(&self.dossier.join("articles.json")).unwrap_or_default()
    }
    pub fn reglages(&self) -> Reglages {
        self.lit::<Reglages>(&self.dossier.join("reglages.json")).unwrap_or_default().borne()
    }
    pub fn suivis(&self) -> Suivis {
        self.lit(&self.dossier.join("suivi.json")).unwrap_or_default()
    }
    /// La clé Google choisie dans les réglages.
    pub fn cle_google(&self) -> PathBuf {
        self.dossier.join("google.json")
    }
    /// Dernier état commun avec les autres machines.
    pub fn commun(&self) -> Option<Abonnements> {
        self.lit(&self.dossier.join("synchro.json"))
    }
    pub fn ecrit_commun(&self, a: Option<&Abonnements>) -> std::io::Result<()> {
        let f = self.dossier.join("synchro.json");
        match a {
            Some(a) => self.ecrit(&f, a),
            None => std::fs::remove_file(f),
        }
    }
    pub fn ecrit_cle_google(&self, c: &[u8]) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dossier)?;
        ecrit_octets(&self.cle_google(), c)
    }
    pub fn ecrit_suivis(&self, s: &Suivis) -> std::io::Result<()> {
        self.ecrit(&self.dossier.join("suivi.json"), s)
    }
    pub fn ecrit_abonnements(&self, a: &Abonnements) -> std::io::Result<()> {
        self.ecrit(&self.dossier.join("dotreader.json"), a)
    }
    pub fn ecrit_articles(&self, a: &[Article]) -> std::io::Result<()> {
        self.ecrit(&self.dossier.join("articles.json"), a)
    }
    pub fn ecrit_reglages(&self, r: &Reglages) -> std::io::Result<()> {
        self.ecrit(&self.dossier.join("reglages.json"), r)
    }

    fn lit<T: DeserializeOwned>(&self, chemin: &Path) -> Option<T> {
        let r = lit(chemin);
        if r.is_err() {
            self.proteges.borrow_mut().insert(chemin.into());
        }
        r.ok().flatten()
    }
    fn ecrit<T: Serialize + ?Sized>(&self, chemin: &Path, v: &T) -> std::io::Result<()> {
        if self.proteges.borrow().contains(chemin) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        ecrit(chemin, v)
    }
}

/// `None` si le fichier n'existe pas ou s'il est abîmé : il est alors mis de côté, jamais écrasé.
/// Une erreur s'il est là mais ne se laisse pas ouvrir, après plusieurs essais.
fn lit<T: DeserializeOwned>(chemin: &Path) -> std::io::Result<Option<T>> {
    let mut essais = 5;
    let texte = loop {
        match std::fs::read(chemin) {
            Ok(t) => break t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if essais == 0 => return Err(e),
            Err(_) => {
                essais -= 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    };
    Ok(match serde_json::from_slice(&texte) {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = std::fs::rename(chemin, chemin.with_extension(format!("illisible-{}", maintenant())));
            None
        }
    })
}

/// Écrit à côté puis renomme : une coupure ne laisse jamais un fichier à moitié écrit.
pub fn ecrit<T: Serialize + ?Sized>(chemin: &Path, v: &T) -> std::io::Result<()> {
    ecrit_octets(chemin, &serde_json::to_vec(v)?)
}

fn ecrit_octets(chemin: &Path, octets: &[u8]) -> std::io::Result<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = chemin.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(octets)?;
    // sur le disque pour de bon avant de remplacer l'ancien
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, chemin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dossiers() {
        let f = |u: &str, d: Option<&str>| Flux { url: u.into(), titre: u.into(), ajoute: 0, dossier: d.map(Into::into) };
        let mut a = Abonnements { flux: vec![f("a", Some("Tech")), f("b", None), f("c", Some("Presse")), f("d", Some("Tech"))], ..Default::default() };
        let ordre = |a: &Abonnements| a.flux.iter().map(|f| f.url.as_str()).collect::<String>();
        a.regroupe();
        assert_eq!((ordre(&a), a.dossiers()), ("badc".into(), vec!["Tech".to_string(), "Presse".into()]));
        a.deplace_dossier("Presse", true);
        assert_eq!(ordre(&a), "bcad");
        a.deplace_dossier("Presse", true);
        a.deplace_dossier("Tech", false);
        assert_eq!(ordre(&a), "bcad");
        assert_eq!(a.nom_dossier("  tech "), Some("Tech".into()));
        assert_eq!(a.nom_dossier(" Jeux  vidéo"), Some("Jeux vidéo".into()));
        assert_eq!(a.nom_dossier("  "), None);
        // un fichier d'avant les dossiers se lit toujours
        let v: Flux = serde_json::from_str(r#"{"url":"x","titre":"X","ajoute":1}"#).unwrap();
        assert_eq!(v.dossier, None);
    }

    fn flux() -> Flux {
        Flux { url: "https://ex.fr/f".into(), titre: "Ex".into(), ajoute: 0, dossier: None }
    }
    fn brut(id: &str, date: Option<i64>) -> Brut {
        Brut { id: id.into(), titre: format!("T{id}"), lien: None, date, html: String::new(), image: None }
    }

    #[test]
    fn fusion_sans_doublon_et_triee() {
        let mut c = vec![];
        fusionne(&mut c, &flux(), vec![brut("1", Some(10)), brut("2", Some(20)), brut("2", Some(20))], &BTreeSet::new());
        fusionne(&mut c, &flux(), vec![brut("2", Some(20)), brut("3", Some(15))], &BTreeSet::new());
        assert_eq!(c.iter().map(|a| a.titre.as_str()).collect::<Vec<_>>(), ["T2", "T3", "T1"]);
    }

    #[test]
    fn date_absente_stable() {
        let mut c = vec![];
        fusionne(&mut c, &flux(), vec![brut("1", None)], &BTreeSet::new());
        c[0].date = 42;
        c[0].complet = Some("tout".into());
        fusionne(&mut c, &flux(), vec![brut("1", None)], &BTreeSet::new());
        assert_eq!(c[0].date, 42);
        assert_eq!(c[0].complet.as_deref(), Some("tout"));
    }

    #[test]
    fn limite_mais_garde_les_sauvegardes() {
        let mut c = vec![];
        let garde: BTreeSet<String> = ["https://ex.fr/f|0".to_string()].into();
        fusionne(&mut c, &flux(), (0..300).map(|i| brut(&i.to_string(), Some(i))).collect(), &garde);
        assert_eq!(c.len(), MAX_PAR_FLUX + 1);
        assert!(c.iter().any(|a| a.id.ends_with("|0")));
    }

    #[test]
    fn une_seule_fenetre_par_dossier() {
        let d = std::env::temp_dir().join(format!("dotreader-verrou-{}", std::process::id()));
        let (mut a, mut b) = (Coffre::dans(d.clone()), Coffre::dans(d.clone()));
        assert!(a.reserve() && !b.reserve());
        a.libere();
        assert!(b.reserve());
        b.libere();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn fichier_inaccessible_jamais_ecrase() {
        let d = std::env::temp_dir().join(format!("dotreader-bloque-{}", std::process::id()));
        // un dossier à la place du fichier : présent, mais impossible à lire
        std::fs::create_dir_all(d.join("dotreader.json")).unwrap();
        let c = Coffre::dans(d.clone());
        assert!(c.abonnements().1);
        assert!(c.ecrit_abonnements(&Abonnements::depart()).is_err());
        assert!(c.ecrit_articles(&[]).is_ok());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn fichier_illisible_mis_de_cote() {
        let d = std::env::temp_dir().join(format!("dotreader-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("dotreader.json"), "{cassé").unwrap();
        let c = Coffre::dans(d.clone());
        let (a, illisible) = c.abonnements();
        assert!(illisible && a.flux.len() == 3);
        assert!(std::fs::read_dir(&d).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().contains("illisible")));
        let mut a = Abonnements::depart();
        a.lus.insert("x".into(), 1);
        c.ecrit_abonnements(&a).unwrap();
        c.ecrit_abonnements(&a).unwrap();
        assert!(c.abonnements().0.lus.contains_key("x"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
