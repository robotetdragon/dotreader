//! Images des articles et vignettes : téléchargement en arrière-plan, cache sur disque, textures.

use crate::formats::{self, Fond, Lue};
use crate::reseau;
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2};
use reqwest::blocking::Client;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Taille du cache sur disque, hors articles à lire plus tard.
const CACHE_MAX: u64 = 200 * 1024 * 1024;
/// Vignettes gardées en mémoire avant de libérer celles qu'on ne voit plus.
const VIGNETTES_MAX: usize = 600;

pub struct Anim {
    images: Vec<(Arc<ColorImage>, f64)>,
    total: f64,
    courante: usize,
}

pub enum Etat {
    Attente,
    Prete { texture: TextureHandle, taille: Vec2, fond: Fond, anim: Option<Anim> },
    Ratee,
}

struct Travail {
    url: String,
    /// Faux pour une image seulement mise de côté sur le disque.
    affiche: bool,
}

enum Arrivee {
    Lue(Lue),
    Ratee,
    /// Plus à l'écran quand son tour est venu.
    Sautee,
}

pub struct Images {
    etats: HashMap<String, Etat>,
    /// Images arrivées mais pas encore dessinées à leur vraie taille.
    neuves: HashSet<String>,
    /// Ce que l'article ouvert ou la liste attend encore : les autres demandes sont sautées.
    voulues: Arc<Mutex<HashSet<String>>>,
    travaux: Sender<Travail>,
    recues: Receiver<(String, Arrivee)>,
}

impl Images {
    pub fn new(client: Option<Client>, dossier: PathBuf, ctx: &Context, vignettes: bool) -> Self {
        let (travaux, rx) = channel::<Travail>();
        let (tx, recues) = channel();
        let voulues = Arc::new(Mutex::new(HashSet::<String>::new()));
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, tx, ctx, voulues) = (rx.clone(), tx.clone(), ctx.clone(), voulues.clone());
            let (client, dossier) = (client.clone(), dossier.clone());
            // pile large : un SVG très imbriqué se lit en profondeur
            let fil = std::thread::Builder::new().stack_size(16 * 1024 * 1024);
            let _ = fil.spawn(move || loop {
                let Some(t) = rx.lock().ok().and_then(|r| r.recv().ok()) else { break };
                if t.affiche && !voulues.lock().is_ok_and(|v| v.contains(&t.url)) {
                    let _ = tx.send((t.url, Arrivee::Sautee));
                    ctx.request_repaint();
                    continue;
                }
                // une image piégée ne doit pas arrêter ce thread
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let octets = fichier(client.as_ref(), &dossier, &t.url)?;
                    match (t.affiche, vignettes) {
                        (false, _) => None,
                        (_, true) => formats::vignette(&octets),
                        _ => formats::decode(&octets),
                    }
                }))
                .unwrap_or(None);
                if t.affiche {
                    if tx.send((t.url, r.map_or(Arrivee::Ratee, Arrivee::Lue))).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self { etats: HashMap::new(), neuves: HashSet::new(), voulues, travaux, recues }
    }

    /// Change d'article : libère les textures et oublie les demandes en attente.
    pub fn vide(&mut self) {
        self.etats.clear();
        self.neuves.clear();
        if let Ok(mut v) = self.voulues.lock() {
            v.clear();
        }
    }

    /// Pour les vignettes : seules celles à l'écran sont téléchargées.
    pub fn a_l_ecran(&mut self, urls: HashSet<String>) {
        if self.etats.len() > VIGNETTES_MAX {
            self.etats.retain(|u, e| urls.contains(u) || matches!(e, Etat::Ratee));
        }
        if let Ok(mut v) = self.voulues.lock() {
            v.clone_from(&urls);
        }
        for u in urls {
            self.demande(&u);
        }
    }

    /// Les images qui n'ont pas pu venir seront redemandées.
    pub fn oublie_ratees(&mut self) {
        self.etats.retain(|_, e| !matches!(e, Etat::Ratee));
    }

    pub fn demande(&mut self, url: &str) {
        if self.etats.contains_key(url) {
            return;
        }
        self.etats.insert(url.into(), Etat::Attente);
        if let Ok(mut v) = self.voulues.lock() {
            v.insert(url.into());
        }
        let _ = self.travaux.send(Travail { url: url.into(), affiche: true });
    }

    /// Garde des images sur le disque, pour la lecture hors ligne.
    pub fn met_de_cote(&self, urls: Vec<String>) {
        for url in urls {
            let _ = self.travaux.send(Travail { url, affiche: false });
        }
    }

    pub fn recoit(&mut self, ctx: &Context) {
        while let Ok((url, lue)) = self.recues.try_recv() {
            let Some(e) = self.etats.get_mut(&url) else { continue };
            *e = match lue {
                Arrivee::Lue(l) => {
                    let Some((premiere, _)) = l.images.first() else { continue };
                    let texture = ctx.load_texture(&url, premiere.clone(), options());
                    let anim = (l.images.len() > 1).then(|| Anim { total: l.images.iter().map(|i| i.1).sum(), images: l.images, courante: 0 });
                    Etat::Prete { texture, taille: l.taille, fond: l.fond, anim }
                }
                Arrivee::Ratee => Etat::Ratee,
                Arrivee::Sautee => {
                    if matches!(e, Etat::Attente) {
                        self.etats.remove(&url);
                    }
                    continue;
                }
            };
            self.neuves.insert(url);
        }
    }

    /// Avance une animation visible jusqu'à l'image du moment.
    pub fn anime(&mut self, ctx: &Context, url: &str) {
        let Some(Etat::Prete { texture, anim: Some(a), .. }) = self.etats.get_mut(url) else { return };
        let (i, reste) = moment(&a.images, ctx.input(|i| i.time) % a.total);
        if i != a.courante {
            a.courante = i;
            texture.set(a.images[i].0.clone(), options());
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(reste.max(0.01)));
    }

    pub fn etat(&self, url: &str) -> &Etat {
        self.etats.get(url).unwrap_or(&Etat::Attente)
    }

    /// Vrai une seule fois, au premier dessin d'une image qui vient d'arriver.
    pub fn neuve(&mut self, url: &str) -> bool {
        self.neuves.remove(url)
    }
}

fn options() -> TextureOptions {
    TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR }
}

/// L'image à montrer à l'instant `t`, et le temps qu'il lui reste.
fn moment(images: &[(Arc<ColorImage>, f64)], mut t: f64) -> (usize, f64) {
    for (i, (_, d)) in images.iter().enumerate() {
        if t < *d {
            return (i, d - t);
        }
        t -= d;
    }
    (images.len() - 1, 0.0)
}

/// FNV-1a : un nom de fichier stable d'une version à l'autre.
fn nom(url: &str) -> String {
    let h = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, o| (h ^ o as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}.img")
}

fn fichier(client: Option<&Client>, dossier: &Path, url: &str) -> Option<Vec<u8>> {
    let chemin = dossier.join(nom(url));
    if let Ok(o) = std::fs::read(&chemin) {
        // date de dernier usage, pour le ménage
        if let Ok(f) = std::fs::File::options().write(true).open(&chemin) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        return Some(o);
    }
    let o = reseau::image(client?, url)?;
    if !formats::reconnu(&o) {
        return None;
    }
    // nom provisoire propre au thread : deux demandes de la même image ne se gênent pas
    let tmp = dossier.join(format!("{}-{:?}.tmp", nom(url), std::thread::current().id()));
    let ecrit = std::fs::create_dir_all(dossier).and_then(|_| std::fs::write(&tmp, &o)).and_then(|_| std::fs::rename(&tmp, &chemin));
    if ecrit.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Some(o)
}

/// Efface les images les moins récentes quand le cache déborde, sauf celles à garder.
pub fn menage(dossier: &Path, gardes: &[String]) {
    reduit(dossier, gardes, CACHE_MAX);
}

fn reduit(dossier: &Path, gardes: &[String], max: u64) {
    let gardes: HashSet<String> = gardes.iter().map(|u| nom(u)).collect();
    let mut v: Vec<_> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.ends_with(".img") && !gardes.contains(n)))
        .filter_map(|e| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path()))))
        .collect();
    let mut total: u64 = v.iter().map(|x| x.1).sum();
    v.sort();
    for (_, taille, chemin) in v {
        if total <= max {
            break;
        }
        if std::fs::remove_file(chemin).is_ok() {
            total -= taille;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deroule_une_animation() {
        let i = Arc::new(ColorImage::new([1, 1], egui::Color32::RED));
        let v = [(i.clone(), 0.1), (i.clone(), 0.3)];
        assert_eq!(moment(&v, 0.05).0, 0);
        let (n, reste) = moment(&v, 0.2);
        assert!(n == 1 && (reste - 0.2).abs() < 1e-9);
        assert_eq!(moment(&v, 0.5).0, 1);
    }

    #[test]
    fn menage_garde_le_plus_recent_et_les_articles_gardes() {
        let d = std::env::temp_dir().join(format!("dotreader-images-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (i, u) in ["a", "b", "c"].iter().enumerate() {
            let p = d.join(nom(u));
            std::fs::write(&p, [0; 100]).unwrap();
            let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
        }
        std::fs::write(d.join("autre.txt"), [0; 500]).unwrap();
        reduit(&d, &["a".into()], 100);
        let reste = |u: &str| d.join(nom(u)).exists();
        assert!(reste("a") && !reste("b") && reste("c") && d.join("autre.txt").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
