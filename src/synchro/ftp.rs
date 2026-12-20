//! FTP, chiffré sauf demande contraire. Le fichier est écrit à côté puis renommé.

use super::{Depot, DOSSIER, FICHIER, TAILLE_MAX};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;
use suppaftp::types::{FileType, Mode};
use suppaftp::{FtpError, RustlsConnector, RustlsFtpStream, Status};

/// Serveur, port et dossier d'une adresse collée.
pub fn adresse(saisie: &str) -> Result<(String, u16, String), String> {
    let s = saisie.trim();
    if s.to_lowercase().starts_with("sftp://") {
        return Err("SFTP est un autre protocole. Colle une adresse FTP.".into());
    }
    let s = s.split_once("://").map_or(s, |(_, r)| r);
    let (hote, dossier) = s.split_once('/').unwrap_or((s, ""));
    // un identifiant collé dans l'adresse a son propre champ
    let hote = hote.rsplit_once('@').map_or(hote, |(_, h)| h);
    let (hote, port) = match hote.split_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "Le port n’est pas valide.".to_string())?),
        None => (hote, 21),
    };
    if port == 990 {
        return Err("Le port 990 n’est pas pris en charge. Essaie le port 21, aussi chiffré.".into());
    }
    let bon = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    if !hote.chars().all(bon) || !(hote.contains('.') || hote == "localhost") {
        return Err("Colle l’adresse du serveur, par exemple ftp.exemple.fr.".into());
    }
    let dossier: Vec<&str> = dossier.split('/').filter(|d| !d.is_empty() && *d != "." && *d != "..").collect();
    Ok((hote.to_lowercase(), port, dossier.join("/")))
}

pub struct Serveur {
    flux: RustlsFtpStream,
    dossier: String,
    /// Nom du fichier provisoire, propre à la machine.
    provisoire: String,
}

pub struct Ou<'a> {
    pub hote: &'a str,
    pub port: u16,
    pub dossier: &'a str,
    pub nom: &'a str,
    pub chiffre: bool,
}

fn relie(a: &SocketAddr, attente: Duration) -> std::io::Result<TcpStream> {
    let t = TcpStream::connect_timeout(a, attente)?;
    t.set_read_timeout(Some(attente * 2))?;
    t.set_write_timeout(Some(attente * 2))?;
    Ok(t)
}

fn certificats() -> rustls::ClientConfig {
    #[allow(unused_mut)]
    let mut racines: rustls::RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    // essais : le certificat du faux serveur
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("DOTREADER_CERTIFICAT").and_then(|f| std::fs::read(f).ok()) {
        let _ = racines.add(d.into());
    }
    #[allow(deprecated)]
    let p = Arc::new(rustls::crypto::ring::default_provider());
    let c = rustls::ClientConfig::builder_with_provider(p).with_safe_default_protocol_versions().expect("versions de TLS connues");
    c.with_root_certificates(racines).with_no_client_auth()
}

impl Serveur {
    pub fn ouvre(o: &Ou, mdp: &str, machine: &str, presse: bool) -> Result<Self, String> {
        let attente = Duration::from_secs(if presse { 2 } else { 10 });
        let injoignable = || "Le serveur FTP est injoignable. Vérifie l’adresse et ta connexion.".to_string();
        let mut tcp = None;
        for a in (o.hote, o.port).to_socket_addrs().map_err(|_| injoignable())? {
            if let Ok(t) = relie(&a, attente) {
                tcp = Some((t, a));
                break;
            }
        }
        let (tcp, a) = tcp.ok_or_else(injoignable)?;
        let mut f = RustlsFtpStream::connect_with_stream(tcp).map_err(|e| traduit(&e))?;
        if o.chiffre {
            // jamais de retour au FTP simple sans que ce soit demandé
            f = f.into_secure(RustlsConnector::from(Arc::new(certificats())), o.hote).map_err(|e| match e {
                FtpError::UnexpectedResponse(_) => "Ce serveur ne sait pas chiffrer la connexion.".to_string(),
                e => traduit(&e),
            })?;
        }
        f = f.passive_stream_builder(move |a| relie(&a, attente).map_err(FtpError::ConnectionError));
        f.set_mode(if a.is_ipv6() { Mode::ExtendedPassive } else { Mode::Passive });
        // beaucoup de serveurs derrière une box annoncent leur adresse interne
        f.set_passive_nat_workaround(true);
        f.login(o.nom, mdp).map_err(|e| match &e {
            FtpError::UnexpectedResponse(r) if r.status == Status::NotLoggedIn => "Identifiant ou mot de passe refusé.".to_string(),
            e => traduit(e),
        })?;
        f.transfer_type(FileType::Binary).map_err(|e| traduit(&e))?;
        let dossier = if o.dossier.is_empty() { DOSSIER.to_string() } else { format!("{}/{DOSSIER}", o.dossier) };
        Ok(Self { flux: f, dossier, provisoire: format!("{FICHIER}.{machine}.tmp") })
    }

    fn chemin(&self, nom: &str) -> String {
        format!("{}/{nom}", self.dossier)
    }
}

impl Drop for Serveur {
    fn drop(&mut self) {
        let _ = self.flux.quit();
    }
}

impl Depot for Serveur {
    fn lit(&mut self) -> Result<Vec<Vec<u8>>, String> {
        let r = self.flux.retr(&self.chemin(FICHIER), |r| {
            let (mut corps, mut bloc) = (vec![], [0u8; 16 * 1024]);
            loop {
                match r.read(&mut bloc) {
                    Ok(0) => break,
                    Ok(n) => corps.extend_from_slice(&bloc[..n]),
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    // fin de connexion peu polie : un fichier coupé se verra à la lecture
                    Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
                    Err(e) => return Err(FtpError::ConnectionError(e)),
                }
                if corps.len() as u64 > TAILLE_MAX {
                    break;
                }
            }
            Ok(corps)
        });
        match r {
            Ok(c) => Ok(vec![c]),
            Err(FtpError::UnexpectedResponse(r)) if matches!(r.status, Status::FileUnavailable | Status::BadFilename) => {
                // absent, ou interdit ? Dans le doute, ne pas le remplacer
                let noms = self.flux.nlst(Some(&self.dossier)).unwrap_or_default();
                if noms.iter().any(|n| n.rsplit(['/', '\\']).next() == Some(FICHIER)) {
                    return Err("Le serveur FTP refuse la lecture du fichier de synchro.".into());
                }
                Ok(vec![])
            }
            Err(e) => Err(traduit(&e)),
        }
    }

    fn ecrit(&mut self, corps: &[u8]) -> Result<bool, String> {
        let (tmp, vrai) = (self.chemin(&self.provisoire), self.chemin(FICHIER));
        if self.flux.put_file(&tmp, &mut &corps[..]).is_err() {
            let mut d = String::new();
            for m in self.dossier.clone().split('/') {
                d = if d.is_empty() { m.into() } else { format!("{d}/{m}") };
                let _ = self.flux.mkdir(&d);
            }
            self.flux.put_file(&tmp, &mut &corps[..]).map_err(|e| traduit(&e))?;
        }
        if self.flux.rename(&tmp, &vrai).is_err() {
            // certains serveurs ne renomment pas par-dessus un fichier
            let _ = self.flux.rm(&vrai);
            self.flux.rename(&tmp, &vrai).map_err(|e| traduit(&e))?;
        }
        Ok(true)
    }
}

fn traduit(e: &FtpError) -> String {
    let t = e.to_string().to_lowercase();
    match e {
        _ if t.contains("certificate") => "Le certificat de ce serveur n’est pas reconnu.".into(),
        FtpError::SecureError(_) => "La connexion chiffrée a échoué.".into(),
        FtpError::ConnectionError(_) => "La connexion avec le serveur FTP a été coupée.".into(),
        FtpError::UnexpectedResponse(r) => match r.status.code() {
            530 => "Accès refusé. Reconnecte le serveur FTP.".into(),
            452 | 552 => "L’espace du serveur FTP est plein.".into(),
            550 | 553 => "Le serveur FTP refuse d’écrire dans ce dossier.".into(),
            n => format!("Le serveur FTP a répondu par une erreur ({n})."),
        },
        _ => "Réponse inattendue du serveur FTP.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses() {
        let ok = |s: &str| adresse(s).unwrap();
        assert_eq!(ok("ftp.ex.fr"), ("ftp.ex.fr".into(), 21, String::new()));
        assert_eq!(ok(" ftp://moi@FTP.ex.fr:2121/mes docs//notes/ "), ("ftp.ex.fr".into(), 2121, "mes docs/notes".into()));
        assert_eq!(ok("192.168.1.9/../x").2, "x");
        assert!(adresse("sftp://ex.fr").unwrap_err().contains("SFTP"));
        for s in ["", "ex", "ex.fr:abc", "ex.fr:990", "e x.fr"] {
            assert!(adresse(s).is_err(), "{s}");
        }
    }
}
