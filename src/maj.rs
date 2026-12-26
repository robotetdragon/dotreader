//! Mise à jour en un clic : chercher la dernière version publiée, vérifier sa signature, remplacer l'appli.
//!
//! Le programme ouvert ne peut pas se remplacer lui-même. Il lance une copie de lui, qui attend sa fermeture,
//! revérifie le fichier, l'installe, puis rouvre Oto Reader.

use minisign_verify::{PublicKey, Signature};
use reqwest::blocking::Client;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const VERSIONS: &str = "https://api.github.com/repos/robotetdragon/dotreader/releases/latest";
const TAILLE_MAX: u64 = 200 * 1024 * 1024;
const COPIE: &str = "--mise-a-jour";
pub const FAITE: &str = "--a-jour";
pub const RATEE: &str = "--maj-ratee";

#[derive(Clone, Debug, PartialEq)]
pub struct Neuve {
    /// « 0.1.2 », sans le « v ».
    pub version: String,
    nom: String,
    fichier: String,
    signature: String,
}

/// Un fichier téléchargé et vérifié, avec sa signature à côté.
pub struct Pret {
    fichier: PathBuf,
    version: String,
}

/// La clé publique du dépôt, ou celle d'un essai dans les versions de développement.
fn cle() -> Option<PublicKey> {
    #[cfg(debug_assertions)]
    if let Ok(c) = std::env::var("DOTREADER_CLE") {
        return PublicKey::from_base64(&c).ok();
    }
    PublicKey::from_base64(option_env!("DOTREADER_CLE_PUBLIQUE")?).ok()
}

/// Une version de développement ne cherche rien, sauf pendant un essai.
fn adresse() -> Option<String> {
    if cfg!(debug_assertions) {
        return std::env::var("DOTREADER_VERSIONS").ok();
    }
    Some(VERSIONS.into())
}

/// Sans clé publique, aucun fichier ne peut être vérifié : l'appli ne propose rien.
pub fn possible() -> bool {
    cle().is_some() && adresse().is_some()
}

/// Le fichier publié qui convient à ce programme. Dans Program Files, seul l'installateur peut le remplacer.
#[cfg(windows)]
fn fichier_publie(exe: &Path) -> Option<&'static str> {
    let installe = ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os).any(|d| !d.is_empty() && exe.starts_with(d));
    Some(if installe { "dotreader-windows.msi" } else { "dotreader-windows.zip" })
}

/// Seulement dans le dossier personnel : ailleurs, le programme appartient au système.
#[cfg(not(windows))]
fn fichier_publie(exe: &Path) -> Option<&'static str> {
    let ici = cfg!(all(target_os = "linux", target_arch = "x86_64")) && exe.starts_with(dirs::home_dir()?);
    ici.then_some("dotreader-linux.tar.gz")
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|x| x.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

fn choisit(json: &[u8], actuelle: &str, nom: &str) -> Option<Neuve> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let version = v["tag_name"].as_str()?.strip_prefix('v')?.to_string();
    if numeros(&version)? <= numeros(actuelle)? {
        return None;
    }
    let lien = |n: &str| v["assets"].as_array()?.iter().find(|a| a["name"] == n)?["browser_download_url"].as_str().map(str::to_string);
    // une version publiée sans signature n'est pas proposée
    Some(Neuve { fichier: lien(nom)?, signature: lien(&format!("{nom}.minisig"))?, nom: nom.into(), version })
}

/// Une seule requête, sans compte. Une panne ne dérange personne : on cherchera au prochain démarrage.
pub fn cherche(c: &Client) -> Option<Neuve> {
    let nom = fichier_publie(&std::env::current_exe().ok()?)?;
    choisit(&prend(c, &adresse()?, 4 * 1024 * 1024).ok()?, env!("CARGO_PKG_VERSION"), nom)
}

fn prend(c: &Client, url: &str, max: u64) -> Result<Vec<u8>, String> {
    let rate = |_| "Le téléchargement a échoué.".to_string();
    let r = c.get(url).timeout(Duration::from_secs(900)).send().and_then(|r| r.error_for_status()).map_err(rate)?;
    let mut o = vec![];
    r.take(max + 1).read_to_end(&mut o).map_err(|_| "Le téléchargement s’est interrompu.".to_string())?;
    if o.len() as u64 > max {
        return Err("Le fichier est trop gros.".into());
    }
    Ok(o)
}

/// La signature couvre le contenu, le nom et la version : un ancien fichier ne passe pas pour un nouveau.
fn verifie(cle: &PublicKey, octets: &[u8], signature: &str, nom: &str, version: &str) -> Result<(), String> {
    let refus = || "Fichier refusé : sa signature n’est pas la bonne.".to_string();
    let s = Signature::decode(signature).map_err(|_| refus())?;
    cle.verify(octets, &s, false).map_err(|_| refus())?;
    if s.trusted_comment() != format!("{nom} v{version}") {
        return Err(refus());
    }
    Ok(())
}

/// Un dossier propre à l'utilisateur. Sous Linux, `/tmp` est partagé avec les autres comptes.
fn dossier() -> PathBuf {
    let base = if cfg!(windows) { None } else { dirs::cache_dir() };
    base.unwrap_or_else(std::env::temp_dir).join("dotreader-maj")
}

/// Retire ce qu'une mise à jour précédente a laissé.
pub fn menage() {
    // la copie vient peut-être de rouvrir Oto Reader et finit de se fermer
    for _ in 0..5 {
        if !dossier().exists() || std::fs::remove_dir_all(dossier()).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn telecharge(c: &Client, n: &Neuve) -> Result<Pret, String> {
    let cle = cle().ok_or("Cette version ne peut pas vérifier les mises à jour.")?;
    let signature = String::from_utf8(prend(c, &n.signature, 64 * 1024)?).unwrap_or_default();
    let octets = prend(c, &n.fichier, TAILLE_MAX)?;
    verifie(&cle, &octets, &signature, &n.nom, &n.version)?;
    let d = dossier();
    let fichier = d.join(&n.nom);
    std::fs::create_dir_all(&d)
        .and_then(|_| std::fs::write(&fichier, octets))
        .and_then(|_| std::fs::write(d.join(format!("{}.minisig", n.nom)), signature))
        .map_err(|_| "La mise à jour n’a pas pu être enregistrée.".to_string())?;
    Ok(Pret { fichier, version: n.version.clone() })
}

/// Lance la copie qui fera le remplacement. Elle attend que ce programme se ferme :
/// l'entrée qu'on lui donne reste ouverte jusque-là.
pub fn lance(p: &Pret) -> Result<Child, String> {
    let copie = dossier().join(if cfg!(windows) { "DotReader-maj.exe" } else { "dotreader-maj" });
    let lance = || -> std::io::Result<Child> {
        let exe = std::env::current_exe()?;
        std::fs::copy(&exe, &copie)?;
        Command::new(&copie).arg(COPIE).arg(&p.fichier).arg(&p.version).arg(exe).current_dir(dossier()).stdin(Stdio::piped()).spawn()
    };
    lance().map_err(|_| "La mise à jour n’a pas pu démarrer.".into())
}

/// Le travail de la copie. `false` si le programme n'a pas été lancé pour ça.
pub fn remplace_si_demande() -> bool {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.first().map_or(true, |x| x != COPIE) {
        return false;
    }
    let [_, fichier, version, exe] = a.as_slice() else { return true };
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    std::thread::sleep(Duration::from_millis(400));
    let exe = Path::new(exe);
    let fait = remplace(Path::new(fichier), &version.to_string_lossy(), exe).is_some();
    let rouvre = |mot| Command::new(exe).arg(mot).current_dir(exe.parent().unwrap_or(exe)).stdin(Stdio::null()).spawn().is_ok();
    let ancien = exe.with_extension("ancien");
    if rouvre(if fait { FAITE } else { RATEE }) {
        let _ = std::fs::remove_file(&ancien);
    } else if ancien.exists() && std::fs::rename(&ancien, exe).is_ok() {
        // Windows refuse d'ouvrir le nouveau programme : l'ancien revient
        rouvre(RATEE);
    }
    true
}

fn remplace(fichier: &Path, version: &str, exe: &Path) -> Option<()> {
    // le fichier reste verrouillé jusqu'au bout : personne ne peut l'échanger après la vérification
    let mut f = ouvre(fichier)?;
    let mut octets = vec![];
    f.read_to_end(&mut octets).ok()?;
    let nom = fichier.file_name()?.to_str()?;
    let signature = std::fs::read_to_string(fichier.with_file_name(format!("{nom}.minisig"))).ok()?;
    verifie(&cle()?, &octets, &signature, nom, version).ok()?;
    if nom.ends_with(".msi") {
        let outil = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("msiexec.exe");
        let fin = Command::new(outil).arg("/i").arg(fichier).args(["/passive", "/norestart"]).status().ok()?;
        // 3010 : installé, Windows aimerait redémarrer
        return matches!(fin.code(), Some(0 | 3010)).then_some(());
    }
    echange(exe, &programme(&octets)?)
}

#[cfg(windows)]
fn ouvre(f: &Path) -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const LECTURE_SEULE: u32 = 1;
    File::options().read(true).share_mode(LECTURE_SEULE).open(f).ok()
}

#[cfg(not(windows))]
fn ouvre(f: &Path) -> Option<File> {
    File::open(f).ok()
}

/// Le programme contenu dans l'archive.
#[cfg(not(windows))]
fn programme(archive: &[u8]) -> Option<Vec<u8>> {
    let mut a = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for e in a.entries().ok()? {
        let e = e.ok()?;
        if e.header().entry_type().is_file() && e.path().ok()?.file_name()? == "dotreader" {
            let mut o = vec![];
            e.take(TAILLE_MAX + 1).read_to_end(&mut o).ok()?;
            return (o.starts_with(b"\x7fELF") && o.len() as u64 <= TAILLE_MAX).then_some(o);
        }
    }
    None
}

#[cfg(windows)]
fn programme(zip: &[u8]) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).ok()?;
    let mut o = vec![];
    z.by_name("DotReader.exe").ok()?.take(TAILLE_MAX + 1).read_to_end(&mut o).ok()?;
    (o.starts_with(b"MZ") && o.len() as u64 <= TAILLE_MAX).then_some(o)
}

/// Met le nouveau programme à la place de l'ancien, gardé à côté jusqu'à ce que le nouveau s'ouvre.
fn echange(exe: &Path, neuf: &[u8]) -> Option<()> {
    let (attente, ancien) = (exe.with_extension("neuf"), exe.with_extension("ancien"));
    std::fs::write(&attente, neuf).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&attente, std::fs::Permissions::from_mode(0o755)).ok()?;
    }
    let _ = std::fs::remove_file(&ancien);
    if std::fs::rename(exe, &ancien).is_err() {
        let _ = std::fs::remove_file(&attente);
        return None;
    }
    if std::fs::rename(&attente, exe).is_err() {
        let _ = std::fs::rename(&ancien, exe);
        let _ = std::fs::remove_file(&attente);
        return None;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annonce(tag: &str, noms: &[&str]) -> Vec<u8> {
        let assets: Vec<_> = noms.iter().map(|n| serde_json::json!({"name": n, "browser_download_url": format!("https://x/{n}")})).collect();
        serde_json::to_vec(&serde_json::json!({"tag_name": tag, "assets": assets})).unwrap()
    }

    #[test]
    fn version_a_proposer() {
        let tout = ["a.msi", "a.msi.minisig", "a.zip"];
        let n = choisit(&annonce("v0.1.10", &tout), "0.1.9", "a.msi").unwrap();
        assert_eq!((n.version.as_str(), n.fichier.as_str(), n.signature.as_str()), ("0.1.10", "https://x/a.msi", "https://x/a.msi.minisig"));
        assert_eq!(choisit(&annonce("v0.1.9", &tout), "0.1.9", "a.msi"), None);
        assert_eq!(choisit(&annonce("v0.1.8", &tout), "0.1.9", "a.msi"), None);
        // sans signature, ou avec une étiquette inattendue
        assert_eq!(choisit(&annonce("v0.2.0", &tout), "0.1.9", "a.zip"), None);
        assert_eq!(choisit(&annonce("v0.2.0-essai", &tout), "0.1.9", "a.msi"), None);
        assert_eq!(choisit(b"{}", "0.1.9", "a.msi"), None);
    }

    #[test]
    fn echange_le_programme() {
        let d = std::env::temp_dir().join(format!("dotreader-echange-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("DotReader.exe");
        std::fs::write(&exe, "vieux").unwrap();
        assert!(echange(&exe, b"neuf").is_some());
        assert_eq!(std::fs::read(&exe).unwrap(), b"neuf");
        assert_eq!(std::fs::read(d.join("DotReader.ancien")).unwrap(), b"vieux");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
