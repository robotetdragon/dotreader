//! Google Drive : connexion par le navigateur, et un seul fichier, le seul qu'Oto Reader peut voir.

use super::{envoie, json, Compte, Depot, FICHIER, TAILLE_MAX};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::{Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Accès aux seuls fichiers créés par Oto Reader.
const PORTEE: &str = "https://www.googleapis.com/auth/drive.file";

/// L'identité de l'application chez Google. Pour une appli de bureau, Google ne la considère pas comme secrète.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cle {
    client_id: String,
    #[serde(default)]
    client_secret: String,
}

impl Cle {
    /// Lit le fichier téléchargé depuis la console Google.
    pub fn lit(texte: &[u8]) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_slice(texte).map_err(|_| "Ce fichier n’est pas une clé Google.".to_string())?;
        if v.get("web").is_some() {
            return Err("Cette clé est pour un site web. Crée une clé « Application de bureau ».".into());
        }
        let c: Self = serde_json::from_value(v["installed"].clone()).map_err(|_| "Ce fichier n’est pas une clé Google.".to_string())?;
        if c.client_id.is_empty() { Err("Ce fichier n’est pas une clé Google.".into()) } else { Ok(c) }
    }

    /// La clé choisie par l'utilisateur, sinon celle incluse à la compilation.
    pub fn trouve(fichier: &Path) -> Option<Self> {
        let choisie = std::fs::read(fichier).ok().and_then(|t| Self::lit(&t).ok());
        choisie.or_else(|| {
            let id = option_env!("DOTREADER_GOOGLE_ID").filter(|i| !i.is_empty())?;
            Some(Self { client_id: id.into(), client_secret: option_env!("DOTREADER_GOOGLE_SECRET").unwrap_or("").into() })
        })
    }
}

/// Les adresses de Google, remplacées pendant les essais.
fn base(vraie: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(b) = std::env::var("DOTREADER_GOOGLE") {
        return b;
    }
    vraie.into()
}

fn hasard() -> Result<String, String> {
    let mut o = [0u8; 32];
    getrandom::fill(&mut o).map_err(|_| "Connexion impossible à préparer.".to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(o))
}

#[derive(Deserialize)]
struct Jetons {
    access_token: String,
    refresh_token: Option<String>,
}

fn jetons(c: &Client, cle: &Cle, champs: &[(&str, &str)]) -> Result<Jetons, String> {
    let mut f = vec![("client_id", cle.client_id.as_str()), ("client_secret", cle.client_secret.as_str())];
    f.extend(champs);
    let r = envoie(c.post(format!("{}/token", base("https://oauth2.googleapis.com"))).form(&f), "Google")?;
    if r.status().is_success() {
        return json(r, "Google");
    }
    let v: serde_json::Value = json(r, "Google")?;
    Err(match v["error"].as_str() {
        Some("invalid_grant") => "Google a retiré l’accès. Reconnecte Google Drive.".into(),
        Some("invalid_client" | "unauthorized_client" | "deleted_client") => "Google refuse cette clé.".into(),
        _ => "Google refuse la connexion.".into(),
    })
}

/// Fait autoriser Oto Reader dans le navigateur. Rend le compte et le jeton à garder.
pub fn connecte(c: &Client, cle: &Cle, ouvre: impl Fn(&str) -> bool, arret: &AtomicBool) -> Result<(Compte, String), String> {
    let prepare = |_| "Connexion impossible à préparer.".to_string();
    let ecoute = TcpListener::bind("127.0.0.1:0").map_err(prepare)?;
    ecoute.set_nonblocking(true).map_err(prepare)?;
    let retour = format!("http://127.0.0.1:{}", ecoute.local_addr().map_err(prepare)?.port());
    let (etat, preuve) = (hasard()?, hasard()?);
    let defi = URL_SAFE_NO_PAD.encode(Sha256::digest(preuve.as_bytes()));
    let mut u = Url::parse(&format!("{}/o/oauth2/v2/auth", base("https://accounts.google.com"))).map_err(|e| e.to_string())?;
    u.query_pairs_mut().extend_pairs([
        ("client_id", cle.client_id.as_str()),
        ("redirect_uri", &retour),
        ("response_type", "code"),
        ("scope", PORTEE),
        ("code_challenge", &defi),
        ("code_challenge_method", "S256"),
        ("state", &etat),
    ]);
    if !ouvre(u.as_str()) {
        return Err("Impossible d’ouvrir le navigateur.".into());
    }
    let code = attend(&ecoute, &etat, arret)?;
    let champs = [("grant_type", "authorization_code"), ("code", &code), ("code_verifier", &preuve), ("redirect_uri", &retour)];
    let j = jetons(c, cle, &champs)?;
    let garde = j.refresh_token.ok_or("Google n’a pas donné d’accès durable. Recommence.")?;
    let r = c.get(format!("{}/drive/v3/about", base("https://www.googleapis.com"))).query(&[("fields", "user(emailAddress)")]).bearer_auth(&j.access_token);
    let v: serde_json::Value = json(reussi(envoie(r, "Google Drive")?)?, "Google Drive")?;
    let nom = v["user"]["emailAddress"].as_str().unwrap_or("Ton compte").to_string();
    Ok((Compte::Drive { nom }, garde))
}

/// Attend que le navigateur revienne avec l'accord de Google.
fn attend(ecoute: &TcpListener, etat: &str, arret: &AtomicBool) -> Result<String, String> {
    let fin = Instant::now() + Duration::from_secs(20 * 60);
    while Instant::now() < fin {
        if arret.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let Ok((mut s, _)) = ecoute.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let mut demande = [0u8; 8192];
        let n = s.read(&mut demande).unwrap_or(0);
        let r = reponse(&String::from_utf8_lossy(&demande[..n]), etat);
        let (code, texte) = match &r {
            Some(Ok(_)) => ("200 OK", crate::langue::tr("Oto Reader a reçu l’accord. Tu peux fermer cette page.")),
            Some(Err(_)) => ("200 OK", crate::langue::tr("Oto Reader n’a pas reçu l’accord. Tu peux fermer cette page.")),
            None => ("404 Not Found", ""),
        };
        let page = format!("<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><title>Oto Reader</title><body style=\"font:20px sans-serif;background:#000;color:#fff;display:grid;place-items:center;height:90vh\"><p>{texte}", crate::langue::courante().code());
        let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
        if let Some(r) = r {
            return r;
        }
    }
    Err("La demande a expiré. Recommence.".into())
}

/// Le code de l'accord, ou le refus. `None` pour toute autre visite, dont une réponse qui n'est pas à notre demande.
fn reponse(demande: &str, etat: &str) -> Option<Result<String, String>> {
    let chemin = demande.strip_prefix("GET ")?.split(' ').next()?;
    let u = Url::parse("http://127.0.0.1").ok()?.join(chemin).ok()?;
    let v = |n: &str| u.query_pairs().find(|(k, _)| k == n).map(|(_, v)| v.into_owned());
    if v("state")? != etat {
        return None;
    }
    Some(v("code").ok_or_else(|| "L’accord n’a pas été donné.".to_string()))
}

pub struct Drive {
    client: Client,
    jeton: String,
    /// Les fichiers trouvés à la dernière lecture, le plus ancien d'abord.
    ids: Vec<String>,
}

impl Drive {
    pub fn ouvre(client: Client, cle: &Cle, garde: &str) -> Result<Self, String> {
        let j = jetons(&client, cle, &[("grant_type", "refresh_token"), ("refresh_token", garde)])?;
        Ok(Self { client, jeton: j.access_token, ids: vec![] })
    }

    fn demande(&self, m: Method, chemin: &str) -> RequestBuilder {
        self.client.request(m, format!("{}{chemin}", base("https://www.googleapis.com"))).bearer_auth(&self.jeton)
    }
}

impl Depot for Drive {
    fn lit(&mut self) -> Result<Vec<Vec<u8>>, String> {
        #[derive(Deserialize)]
        struct Liste {
            files: Vec<Fichier>,
        }
        #[derive(Deserialize)]
        struct Fichier {
            id: String,
        }
        let q = format!("name='{FICHIER}' and trashed=false");
        let r = self.demande(Method::GET, "/drive/v3/files").query(&[("q", q.as_str()), ("orderBy", "createdTime"), ("fields", "files(id)"), ("spaces", "drive")]);
        let l: Liste = json(reussi(envoie(r, "Google Drive")?)?, "Google Drive")?;
        self.ids = l.files.into_iter().map(|f| f.id).collect();
        // Drive accepte deux fichiers du même nom : deux machines reliées au même moment. On lit tout.
        let mut v = vec![];
        for id in &self.ids {
            let r = reussi(envoie(self.demande(Method::GET, &format!("/drive/v3/files/{id}")).query(&[("alt", "media")]), "Google Drive")?)?;
            let mut corps = vec![];
            r.take(TAILLE_MAX).read_to_end(&mut corps).map_err(|_| "Le téléchargement s’est interrompu.".to_string())?;
            v.push(corps);
        }
        Ok(v)
    }

    fn ecrit(&mut self, corps: &[u8]) -> Result<bool, String> {
        let Some(id) = self.ids.first() else {
            // une frontière absente du JSON, tiré au hasard
            let f = hasard()?;
            let mut c = format!("--{f}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{{\"name\":\"{FICHIER}\"}}\r\n--{f}\r\nContent-Type: application/json\r\n\r\n").into_bytes();
            c.extend_from_slice(corps);
            c.extend_from_slice(format!("\r\n--{f}--\r\n").as_bytes());
            let r = self.demande(Method::POST, "/upload/drive/v3/files").query(&[("uploadType", "multipart")]);
            let r = r.header("Content-Type", format!("multipart/related; boundary={f}")).body(c);
            return reussi(envoie(r, "Google Drive")?).map(|_| true);
        };
        let r = self.demande(Method::PATCH, &format!("/upload/drive/v3/files/{id}")).query(&[("uploadType", "media")]);
        let r = envoie(r.header("Content-Type", "application/json").body(corps.to_vec()), "Google Drive")?;
        if r.status() == StatusCode::NOT_FOUND {
            return Ok(false);
        }
        reussi(r)?;
        // les doublons, déjà réunis, vont à la corbeille
        for id in &self.ids[1..] {
            let r = self.demande(Method::PATCH, &format!("/drive/v3/files/{id}")).header("Content-Type", "application/json").body("{\"trashed\":true}");
            let _ = envoie(r, "Google Drive");
        }
        Ok(true)
    }
}

fn reussi(r: Response) -> Result<Response, String> {
    let s = r.status();
    if s.is_success() {
        return Ok(r);
    }
    let t = json::<serde_json::Value>(r, "Google Drive").map(|v| v.to_string()).unwrap_or_default();
    Err(match s.as_u16() {
        _ if t.contains("storageQuotaExceeded") => "Ton espace Google Drive est plein.".into(),
        _ if t.contains("accessNotConfigured") || t.contains("SERVICE_DISABLED") => "Active « Google Drive API » dans ton projet Google.".into(),
        401 => "Accès refusé. Reconnecte Google Drive.".into(),
        403 | 429 if t.contains("ateLimitExceeded") => "Trop de demandes. Nouvel essai plus tard.".into(),
        403 => "Google Drive interdit cet accès.".into(),
        n => format!("Google Drive a répondu par une erreur ({n})."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cles() {
        let c = Cle::lit(br#"{"installed":{"client_id":"a","client_secret":"b","auth_uri":"x"}}"#).unwrap();
        assert_eq!((c.client_id.as_str(), c.client_secret.as_str()), ("a", "b"));
        assert!(Cle::lit(br#"{"web":{"client_id":"a"}}"#).unwrap_err().contains("bureau"));
        assert!(Cle::lit(b"{}").is_err() && Cle::lit(b"x").is_err());
    }

    #[test]
    fn retour_du_navigateur() {
        assert_eq!(reponse("GET /?state=s&code=4%2Fab&scope=x HTTP/1.1\r\n", "s"), Some(Ok("4/ab".into())));
        assert!(reponse("GET /?state=s&error=access_denied HTTP/1.1", "s").unwrap().is_err());
        assert_eq!(reponse("GET /?state=faux&code=4 HTTP/1.1", "s"), None);
        assert_eq!(reponse("GET /favicon.ico HTTP/1.1", "s"), None);
        assert_eq!(reponse("", "s"), None);
    }
}
