//! Synchronisation par un fichier partagé, sur Nextcloud, un serveur FTP ou Google Drive.

pub mod drive;
pub mod ftp;
pub mod nextcloud;

use crate::langue::tr;
use crate::{f, fusion};
use crate::modele::{self, Abonnements, Article};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::Url;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::time::Duration;

const FORMAT: u32 = 1;
const DOSSIER: &str = "DotReader";
const FICHIER: &str = "dotreader.json";
const TAILLE_MAX: u64 = 30 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Service {
    Nextcloud,
    Ftp,
    Drive,
}

impl Service {
    pub const TOUS: [Self; 3] = [Self::Nextcloud, Self::Ftp, Self::Drive];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Nextcloud => "Nextcloud",
            Self::Ftp => "FTP",
            Self::Drive => "Google Drive",
        }
    }

    pub fn nom_long(self) -> &'static str {
        if self == Self::Ftp { tr("Serveur FTP") } else { self.nom() }
    }
}

/// Le compte relié. Son mot de passe ou jeton est dans le trousseau du système, jamais ici.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "service", rename_all = "lowercase")]
pub enum Compte {
    Nextcloud {
        serveur: String,
        /// Nom donné à la connexion.
        nom: String,
        /// Identifiant interne, qui sert d'adresse aux fichiers.
        id: String,
    },
    Ftp {
        hote: String,
        port: u16,
        dossier: String,
        nom: String,
        chiffre: bool,
    },
    Drive {
        nom: String,
    },
}

impl Compte {
    pub fn service(&self) -> Service {
        match self {
            Self::Nextcloud { .. } => Service::Nextcloud,
            Self::Ftp { .. } => Service::Ftp,
            Self::Drive { .. } => Service::Drive,
        }
    }

    /// Désigne le compte dans le trousseau. Deux comptes de même clé partagent le même fichier.
    pub fn cle(&self) -> String {
        match self {
            Self::Nextcloud { serveur, id, .. } => format!("{id} {serveur}"),
            Self::Ftp { hote, port, dossier, nom, .. } => format!("{nom} ftp://{hote}:{port}/{dossier}"),
            Self::Drive { nom } => format!("{nom} Google Drive"),
        }
    }

    pub fn affiche(&self) -> String {
        match self {
            Self::Nextcloud { serveur, nom, .. } => {
                let h = Url::parse(serveur).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
                f!("{} sur {}", nom, h)
            }
            Self::Ftp { hote, nom, chiffre, .. } => f!("{} sur {}", nom, hote) + if *chiffre { "" } else { tr(", sans chiffrement") },
            Self::Drive { nom } => f!("{} sur Google Drive", nom),
        }
    }
}

/// De quoi montrer un article à lire plus tard sur une machine qui ne l'a jamais reçu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fiche {
    pub flux: String,
    pub source: String,
    pub titre: String,
    pub lien: Option<String>,
    pub date: i64,
    #[serde(default)]
    pub image: Option<String>,
}

pub type Fiches = BTreeMap<String, Fiche>;

impl Fiche {
    pub fn de(a: &Article) -> Self {
        Self { flux: a.flux.clone(), source: a.source.clone(), titre: a.titre.clone(), lien: a.lien.clone(), date: a.date, image: a.image.clone() }
    }

    pub fn article(&self, id: &str) -> Article {
        let f = self.clone();
        let web = |u: &String| u.starts_with("https://") || u.starts_with("http://");
        Article { id: id.into(), flux: f.flux, source: f.source, titre: f.titre, lien: f.lien.filter(web), date: f.date, html: String::new(), complet: None, image: f.image.filter(web) }
    }
}

/// Le fichier partagé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partage {
    pub format: u32,
    pub abonnements: Abonnements,
    #[serde(default)]
    pub fiches: Fiches,
}

/// Là où est rangé le fichier partagé.
pub trait Depot {
    /// Le contenu du fichier, ou rien s'il n'existe pas. Plusieurs s'il y a des doublons.
    fn lit(&mut self) -> Result<Vec<Vec<u8>>, String>;
    /// Faux si une autre machine vient d'écrire : il faut relire.
    fn ecrit(&mut self, corps: &[u8]) -> Result<bool, String>;
}

/// `presse` : à la fermeture, ne pas faire attendre.
pub fn ouvre(c: &Compte, secret: &str, google: Option<&drive::Cle>, machine: &str, presse: bool) -> Result<Box<dyn Depot>, String> {
    Ok(match c {
        Compte::Nextcloud { serveur, nom, id } => {
            Box::new(nextcloud::Nuage { client: client(machine, presse)?, serveur: serveur.clone(), nom: nom.clone(), id: id.clone(), mdp: secret.into(), lu: None })
        }
        Compte::Ftp { hote, port, dossier, nom, chiffre } => Box::new(ftp::Serveur::ouvre(&ftp::Ou { hote, port: *port, dossier, nom, chiffre: *chiffre }, secret, machine, presse)?),
        Compte::Drive { .. } => {
            let cle = google.ok_or("La clé Google est introuvable. Reconnecte Google Drive.")?;
            Box::new(drive::Drive::ouvre(client(machine, presse)?, cle, secret)?)
        }
    })
}

fn dechiffre(corps: &[u8]) -> Result<Partage, String> {
    // un fichier abîmé n'est jamais remplacé : il contient peut-être encore la liste
    let illisible = |_| "Le fichier de synchro est illisible. Il n’a pas été touché.".to_string();
    let v: serde_json::Value = serde_json::from_slice(corps).map_err(illisible)?;
    if v["format"].as_u64().is_some_and(|f| f > FORMAT as u64) {
        return Err("Une autre machine a une version plus récente. Mets Oto Reader à jour ici.".into());
    }
    serde_json::from_value(v).map_err(illisible)
}

/// Lit, réunit, écrit. Rend l'état commun obtenu.
pub fn synchronise(depot: &mut dyn Depot, local: &Abonnements, fiches: &Fiches, base: Option<&Abonnements>, presents: &HashSet<String>) -> Result<Partage, String> {
    for essai in 0..5 {
        let lus = depot.lit()?.iter().map(|c| dechiffre(c)).collect::<Result<Vec<_>, _>>()?;
        let seul = lus.len() == 1;
        let distant = lus.into_iter().reduce(|mut a, b| {
            a.abonnements = fusion::fusionne(&a.abonnements, &b.abonnements, None);
            a.fiches.extend(b.fiches);
            a
        });
        let mut abonnements = distant.as_ref().map_or_else(|| local.clone(), |d| fusion::fusionne(local, &d.abonnements, base));
        fusion::oublie(&mut abonnements, presents, modele::maintenant());
        let mut toutes = distant.as_ref().map(|d| d.fiches.clone()).unwrap_or_default();
        for (id, f) in fiches {
            toutes.entry(id.clone()).or_insert_with(|| f.clone());
        }
        toutes.retain(|id, _| abonnements.sauvegardes.contains(id));
        let commun = Partage { format: FORMAT, abonnements, fiches: toutes };
        if seul && distant.as_ref() == Some(&commun) {
            return Ok(commun);
        }
        if depot.ecrit(&serde_json::to_vec(&commun).map_err(|e| e.to_string())?)? {
            return Ok(commun);
        }
        std::thread::sleep(Duration::from_millis(200 * (essai + 1)));
    }
    Err("Le fichier de synchro est occupé. Nouvel essai plus tard.".into())
}

// ---- trousseau ----

const FERME: &str = "Le trousseau du système est indisponible.";

fn entree(c: &Compte) -> Result<keyring::Entry, String> {
    keyring::Entry::new("DotReader", &c.cle()).map_err(|_| FERME.to_string())
}

pub fn garde(c: &Compte, secret: &str) -> Result<(), String> {
    entree(c)?.set_password(secret).map_err(|_| FERME.into())
}

pub fn secret(c: &Compte) -> Result<String, String> {
    entree(c)?.get_password().map_err(|_| "Le mot de passe n’est plus dans le trousseau du système. Reconnecte-toi.".into())
}

/// Oublie l'accès. Chez Google, le retirer couperait aussi les autres machines : le jeton est seulement effacé d'ici.
pub fn deconnecte(compte: &Compte, connu: Option<String>, machine: &str) {
    if let Compte::Nextcloud { serveur, nom, .. } = compte {
        if let (Some(m), Ok(c)) = (connu.or_else(|| secret(compte).ok()), client(machine, false)) {
            nextcloud::retire_acces(&c, serveur, nom, &m);
        }
    }
    if let Ok(e) = entree(compte) {
        let _ = e.delete_credential();
    }
}

// ---- HTTP ----

pub fn client(machine: &str, presse: bool) -> Result<Client, String> {
    let (c, t) = if presse { (2, 5) } else { (10, 30) };
    Client::builder()
        // c'est aussi le nom de l'appareil dans les réglages de sécurité de Nextcloud
        .user_agent(format!("Oto Reader ({machine})"))
        .connect_timeout(Duration::from_secs(c))
        .timeout(Duration::from_secs(t))
        // suivre une redirection pourrait envoyer le mot de passe ailleurs
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("Connexion impossible à préparer : {e}"))
}

fn est_local(u: &Url) -> bool {
    u.scheme() == "http" && matches!(u.host_str(), Some("localhost" | "127.0.0.1"))
}

fn envoie(r: RequestBuilder, qui: &str) -> Result<Response, String> {
    r.send().map_err(|e| if e.is_timeout() { format!("{qui} ne répond pas.") } else { format!("{qui} est injoignable. Vérifie ta connexion.") })
}

fn json<T: DeserializeOwned>(r: Response, qui: &str) -> Result<T, String> {
    let mut corps = vec![];
    r.take(TAILLE_MAX).read_to_end(&mut corps).map_err(|_| "Le téléchargement s’est interrompu.".to_string())?;
    serde_json::from_slice(&corps).map_err(|_| format!("Réponse inattendue de {qui}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un dépôt où une autre machine peut écrire par-dessus.
    struct Faux {
        docs: Vec<Vec<u8>>,
        refus: usize,
        ecrits: usize,
    }
    impl Depot for Faux {
        fn lit(&mut self) -> Result<Vec<Vec<u8>>, String> {
            Ok(self.docs.clone())
        }
        fn ecrit(&mut self, c: &[u8]) -> Result<bool, String> {
            if self.refus > 0 {
                self.refus -= 1;
                return Ok(false);
            }
            self.ecrits += 1;
            self.docs = vec![c.to_vec()];
            Ok(true)
        }
    }

    #[test]
    fn echanges() {
        let mut f = Faux { docs: vec![], refus: 1, ecrits: 0 };
        let mut a = Abonnements::depart();
        a.garde("x".into());
        let va = |f: &mut Faux, a: &Abonnements, b| synchronise(f, a, &Fiches::new(), b, &HashSet::new());
        let p = va(&mut f, &a, None).unwrap();
        assert_eq!((p.abonnements == a, f.ecrits), (true, 1));
        // rien de neuf : rien n'est écrit
        va(&mut f, &a, Some(&a)).unwrap();
        assert_eq!(f.ecrits, 1);
        // des doublons sont réunis
        let mut b = Partage { format: 1, abonnements: Abonnements::depart(), fiches: Fiches::new() };
        b.abonnements.garde("y".into());
        f.docs.push(serde_json::to_vec(&b).unwrap());
        assert_eq!(va(&mut f, &a, Some(&a)).unwrap().abonnements.sauvegardes.len(), 2);
        assert_eq!((f.docs.len(), f.ecrits), (1, 2));
        // abîmé ou trop récent : jamais remplacé
        for d in ["{", "{\"format\":2}", "{}"] {
            f.docs = vec![d.into()];
            assert!(va(&mut f, &a, Some(&a)).is_err());
            assert_eq!(f.ecrits, 2);
        }
    }

    #[test]
    fn comptes() {
        let c = Compte::Ftp { hote: "h.fr".into(), port: 21, dossier: "".into(), nom: "n".into(), chiffre: true };
        let t = serde_json::to_string(&c).unwrap();
        assert!(t.contains("\"service\":\"ftp\""));
        assert_eq!(serde_json::from_str::<Compte>(&t).unwrap(), c);
    }
}
