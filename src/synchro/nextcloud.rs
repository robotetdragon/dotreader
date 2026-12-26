//! Nextcloud : connexion par le navigateur, échanges WebDAV.

use super::{envoie, est_local, json, Compte, Depot, DOSSIER, FICHIER, TAILLE_MAX};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{ACCEPT_ENCODING, ETAG, IF_MATCH, IF_NONE_MATCH, LOCATION};
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Adresse de base du serveur. HTTPS obligatoire, sauf sur cette machine (essais).
pub fn serveur(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    let complet = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let u = Url::parse(&complet).map_err(|_| "Cette adresse n’est pas valide.".to_string())?;
    let hote = u.host_str().unwrap_or("");
    if hote.is_empty() || !(hote.contains('.') || hote.contains(':') || hote == "localhost") {
        return Err("Colle l’adresse complète, par exemple nuage.exemple.fr.".into());
    }
    if u.scheme() != "https" && !est_local(&u) {
        return Err("L’adresse doit commencer par https://, pour protéger ton accès.".into());
    }
    // on accepte une adresse copiée depuis la barre du navigateur ou les réglages WebDAV
    let chemin = u.path();
    let fin = ["/index.php", "/remote.php", "/apps/", "/login", "/settings/", "/s/", "/f/"].iter().filter_map(|m| chemin.find(m)).min();
    let chemin = chemin[..fin.unwrap_or(chemin.len())].trim_end_matches('/');
    let port = u.port().map_or(String::new(), |p| format!(":{p}"));
    Ok(format!("{}://{hote}{port}{chemin}", u.scheme()))
}

/// Une adresse donnée par le serveur. Derrière un proxy, il se croit parfois en http.
fn sure(adresse: &str, serveur: &str) -> Result<Url, String> {
    let faux = || "Ce serveur a donné une adresse de connexion inattendue.".to_string();
    let mut u = Url::parse(adresse).map_err(|_| faux())?;
    if u.scheme() == "http" && !est_local(&u) && serveur.starts_with("https://") {
        u.set_scheme("https").map_err(|_| faux())?;
    }
    (u.scheme() == "https" || (est_local(&u) && serveur.starts_with("http://"))).then_some(u).ok_or_else(faux)
}

#[derive(Deserialize)]
struct Debut {
    poll: Attente,
    login: String,
}
#[derive(Deserialize)]
struct Attente {
    token: String,
    endpoint: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accord {
    login_name: String,
    app_password: String,
}

/// Fait autoriser Oto Reader dans le navigateur. Rend le compte et son mot de passe d'application.
pub fn connecte(c: &Client, serveur: &str, ouvre: impl Fn(&str) -> bool, arret: &AtomicBool) -> Result<(Compte, String), String> {
    let r = envoie(c.post(format!("{serveur}/index.php/login/v2")), "Nextcloud")?;
    if r.status() == StatusCode::NOT_FOUND || r.status() == StatusCode::METHOD_NOT_ALLOWED {
        return Err("Aucun Nextcloud à cette adresse.".into());
    }
    let d: Debut = json(reussi(r)?, "Nextcloud").map_err(|_| "Aucun Nextcloud à cette adresse.".to_string())?;
    let (page, retour) = (sure(&d.login, serveur)?, sure(&d.poll.endpoint, serveur)?);
    if !ouvre(page.as_str()) {
        return Err("Impossible d’ouvrir le navigateur.".into());
    }
    // Nextcloud annule la demande au bout de 20 minutes
    let fin = Instant::now() + Duration::from_secs(20 * 60);
    while Instant::now() < fin {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(200));
            if arret.load(Ordering::Relaxed) {
                return Err(String::new());
            }
        }
        // une coupure passagère ne fait pas échouer la connexion
        let Ok(r) = envoie(c.post(retour.clone()).form(&[("token", &d.poll.token)]), "Nextcloud") else { continue };
        if r.status() != StatusCode::OK {
            continue;
        }
        let a: Accord = json(r, "Nextcloud")?;
        let id = identifiant(c, serveur, &a.login_name, &a.app_password)?;
        return Ok((Compte::Nextcloud { serveur: serveur.into(), nom: a.login_name, id }, a.app_password));
    }
    Err("La demande a expiré. Recommence.".into())
}

/// Le nom de connexion peut être une adresse mail : les fichiers, eux, sont rangés sous un identifiant.
fn identifiant(c: &Client, serveur: &str, nom: &str, mdp: &str) -> Result<String, String> {
    let r = c.get(format!("{serveur}/ocs/v2.php/cloud/user?format=json")).header("OCS-APIRequest", "true").basic_auth(nom, Some(mdp));
    let v: serde_json::Value = json(reussi(envoie(r, "Nextcloud")?)?, "Nextcloud")?;
    v["ocs"]["data"]["id"].as_str().filter(|s| !s.is_empty()).map(Into::into).ok_or_else(|| "Réponse inattendue de Nextcloud.".into())
}

/// Retire l'accès côté serveur. Sans réseau, l'appareil reste listé dans Nextcloud.
pub fn retire_acces(client: &Client, serveur: &str, nom: &str, mdp: &str) {
    let r = client.delete(format!("{serveur}/ocs/v2.php/core/apppassword"));
    let _ = r.header("OCS-APIRequest", "true").basic_auth(nom, Some(mdp)).send();
}

pub struct Nuage {
    pub client: Client,
    pub serveur: String,
    pub nom: String,
    pub id: String,
    pub mdp: String,
    /// Ce que la dernière lecture a trouvé : rien, ou une version et son étiquette.
    pub lu: Option<Option<String>>,
}

impl Nuage {
    fn adresse(&self, morceaux: &[&str]) -> Result<Url, String> {
        let mut u = Url::parse(&self.serveur).map_err(|_| "Cette adresse n’est pas valide.".to_string())?;
        let mut p = u.path_segments_mut().map_err(|_| "Cette adresse n’est pas valide.".to_string())?;
        p.pop_if_empty().extend(["remote.php", "dav", "files", &self.id]).extend(morceaux);
        drop(p);
        Ok(u)
    }

    fn demande(&self, m: Method, morceaux: &[&str]) -> Result<RequestBuilder, String> {
        Ok(self.client.request(m, self.adresse(morceaux)?).basic_auth(&self.nom, Some(&self.mdp)))
    }

    fn envoie_fichier(&self, corps: &[u8]) -> Result<Response, String> {
        let mut r = self.demande(Method::PUT, &[DOSSIER, FICHIER])?.header("Content-Type", "application/json").body(corps.to_vec());
        // le serveur refuse l'écriture si le fichier a changé entre-temps
        match &self.lu {
            None => r = r.header(IF_NONE_MATCH, "*"),
            Some(Some(e)) => r = r.header(IF_MATCH, e),
            Some(None) => {}
        }
        envoie(r, "Nextcloud")
    }
}

impl Depot for Nuage {
    fn lit(&mut self) -> Result<Vec<Vec<u8>>, String> {
        self.lu = None;
        // compressée, la réponse porterait une étiquette modifiée
        let r = envoie(self.demande(Method::GET, &[DOSSIER, FICHIER])?.header(ACCEPT_ENCODING, "identity"), "Nextcloud")?;
        if r.status() == StatusCode::NOT_FOUND {
            return Ok(vec![]);
        }
        let r = reussi(r)?;
        self.lu = Some(r.headers().get(ETAG).and_then(|e| e.to_str().ok()).map(|e| e.trim_start_matches("W/").replace("-gzip", "")));
        let mut corps = vec![];
        r.take(TAILLE_MAX).read_to_end(&mut corps).map_err(|_| "Le téléchargement s’est interrompu.".to_string())?;
        Ok(vec![corps])
    }

    fn ecrit(&mut self, corps: &[u8]) -> Result<bool, String> {
        let mut r = self.envoie_fichier(corps)?;
        if matches!(r.status(), StatusCode::NOT_FOUND | StatusCode::CONFLICT) {
            let m = Method::from_bytes(b"MKCOL").map_err(|e| e.to_string())?;
            let d = envoie(self.demande(m, &[DOSSIER])?, "Nextcloud")?;
            // 405 : une autre machine vient de le créer
            if d.status() != StatusCode::METHOD_NOT_ALLOWED {
                reussi(d)?;
            }
            r = self.envoie_fichier(corps)?;
        }
        if matches!(r.status(), StatusCode::PRECONDITION_FAILED | StatusCode::LOCKED) {
            return Ok(false);
        }
        reussi(r).map(|_| true)
    }
}

fn reussi(r: Response) -> Result<Response, String> {
    let s = r.status();
    if s.is_success() {
        return Ok(r);
    }
    Err(match s.as_u16() {
        300..=399 => {
            let vers = r.headers().get(LOCATION).and_then(|l| l.to_str().ok()).and_then(|l| r.url().join(l).ok());
            match vers.as_ref().and_then(|u| u.host_str()) {
                Some(h) => format!("Ce serveur renvoie vers {h}. Essaie cette adresse."),
                None => "Ce serveur renvoie vers une autre adresse.".into(),
            }
        }
        401 => "Accès refusé. Reconnecte Nextcloud.".into(),
        403 => "Nextcloud interdit cet accès.".into(),
        429 => "Trop de demandes. Nouvel essai plus tard.".into(),
        503 => "Nextcloud est en maintenance.".into(),
        507 => "Ton espace Nextcloud est plein.".into(),
        n => format!("Nextcloud a répondu par une erreur ({n})."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses() {
        for s in ["nuage.fr", " https://nuage.fr/ ", "https://nuage.fr/index.php/apps/files/", "nuage.fr/remote.php/dav/files/jean/", "https://nuage.fr/apps/dashboard/"] {
            assert_eq!(serveur(s).unwrap(), "https://nuage.fr", "{s}");
        }
        assert_eq!(serveur("ex.fr:8443/nextcloud/").unwrap(), "https://ex.fr:8443/nextcloud");
        assert_eq!(serveur("http://127.0.0.1:80/").unwrap(), "http://127.0.0.1");
        assert!(serveur("http://nuage.fr").unwrap_err().contains("https"));
        assert!(serveur("nuage").is_err() && serveur("").is_err());
    }

    #[test]
    fn adresses_du_serveur() {
        assert_eq!(sure("http://nuage.fr/login", "https://nuage.fr").unwrap().as_str(), "https://nuage.fr/login");
        assert!(sure("file:///c:/x", "https://nuage.fr").is_err());
        assert!(sure("http://127.0.0.1/x", "https://nuage.fr").is_err());
    }

    #[test]
    fn chemin_du_fichier() {
        let n = Nuage { client: Client::new(), serveur: "https://ex.fr/nc".into(), nom: "a@b.fr".into(), id: "Jean Dupont".into(), mdp: "x".into(), lu: None };
        assert_eq!(n.adresse(&[DOSSIER, FICHIER]).unwrap().as_str(), "https://ex.fr/nc/remote.php/dav/files/Jean%20Dupont/DotReader/dotreader.json");
    }
}
