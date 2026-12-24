//! Les clics des molettes, du curseur et des touches, fabriqués par calcul.
//! Sous Windows seulement : ailleurs, il faudrait une bibliothèque du système, et l'appli ne s'ouvrirait plus sans elle.
#![cfg_attr(not(windows), allow(dead_code))]

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Son {
    /// Cran léger d'une molette ou du curseur, un peu plus aigu vers le haut (0 à 1).
    Cran(f32),
    /// Molette crantée : un article de plus ou de moins.
    Article,
    /// Un sélecteur tombe dans sa position.
    Position,
    Enfonce,
    Relache,
}

static ACTIF: AtomicBool = AtomicBool::new(false);

pub fn possible() -> bool {
    cfg!(windows)
}

pub fn active(oui: bool) {
    ACTIF.store(oui, Ordering::Relaxed);
}

pub fn joue(s: Son) {
    if ACTIF.load(Ordering::Relaxed) {
        envoie(Some(s));
    }
}

/// Ouvre la sortie audio dès que la souris arrive sur une commande : le premier clic n'a pas de retard.
pub fn prepare() {
    if ACTIF.load(Ordering::Relaxed) {
        envoie(None);
    }
}

#[cfg(not(windows))]
fn envoie(_: Option<Son>) {}

#[cfg(windows)]
fn envoie(s: Option<Son>) {
    use std::sync::{mpsc::Sender, OnceLock};
    // les essais notent les sons au lieu de les jouer
    #[cfg(debug_assertions)]
    if std::env::var_os("DOTREADER_ESSAI").is_some() {
        if let Some(s) = s {
            eprintln!("son {s:?}");
        }
        return;
    }
    static FIL: OnceLock<Sender<Option<Son>>> = OnceLock::new();
    let fil = FIL.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || sortie::tient(&rx));
        tx
    });
    let _ = fil.send(s);
}

/// Un son : du bruit très bref pour l'attaque, puis quelques résonances vite éteintes,
/// comme une bille qui tombe dans un cran.
fn onde(s: Son, cadence: f32, graine: u32) -> Vec<f32> {
    // (hertz, force, extinction en millisecondes)
    let (bruit, modes, ton): (f32, [(f32, f32, f32); 3], f32) = match s {
        Son::Cran(h) => (0.10, [(3400.0, 0.07, 2.2), (1750.0, 0.08, 3.5), (420.0, 0.05, 5.0)], 0.92 + 0.16 * h.clamp(0.0, 1.0)),
        Son::Article => (0.13, [(2600.0, 0.09, 3.0), (1200.0, 0.12, 5.0), (260.0, 0.11, 9.0)], 1.0),
        Son::Position => (0.15, [(2100.0, 0.10, 3.5), (880.0, 0.15, 7.0), (190.0, 0.16, 14.0)], 1.0),
        Son::Enfonce => (0.09, [(1500.0, 0.07, 3.0), (620.0, 0.13, 6.0), (160.0, 0.16, 13.0)], 1.0),
        Son::Relache => (0.09, [(2900.0, 0.07, 2.4), (1450.0, 0.08, 4.0), (340.0, 0.05, 6.0)], 1.0),
    };
    let mut x = graine | 1;
    let mut hasard = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    // deux clics ne sont jamais tout à fait pareils : à la suite, ils sonneraient comme une machine
    hasard();
    let ton = ton * (1.0 + 0.025 * hasard());
    let force = 1.0 + 0.10 * hasard();
    let duree = modes.iter().fold(0.0_f32, |m, v| m.max(v.2)) * 7.0;
    let mut avant = 0.0;
    (0..(duree / 1000.0 * cadence) as usize)
        .map(|i| {
            let ms = i as f32 / cadence * 1000.0;
            // la différence entre deux tirages ne garde que l'aigu
            let b = hasard();
            let aigu = (b - avant) * 0.5;
            avant = b;
            let corps: f32 = modes.iter().map(|&(hz, f, fin)| f * (-ms / fin).exp() * (TAU * hz * ton * ms / 1000.0).sin()).sum();
            // une fin douce : une coupure nette s'entendrait
            let fin = ((duree - ms) / 2.0).clamp(0.0, 1.0);
            (bruit * (-ms / 0.5).exp() * aigu + corps) * force * fin
        })
        .collect()
}

#[cfg(windows)]
mod sortie {
    use super::{onde, Son};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Une sortie ouverte empêche la mise en veille de l'ordinateur : on la referme vite.
    const REPOS: Duration = Duration::from_secs(4);

    /// Les sons en cours : leurs échantillons, et où on en est.
    type Voix = Arc<Mutex<Vec<(Vec<f32>, usize)>>>;

    pub struct Sortie {
        _flux: Stream,
        pub voix: Voix,
        pub cadence: f32,
        perdue: Arc<AtomicBool>,
    }

    impl Sortie {
        pub fn ouvre() -> Option<Self> {
            let appareil = cpal::default_host().default_output_device()?;
            let c = appareil.default_output_config().ok()?;
            let (format, config) = (c.sample_format(), c.config());
            let (voix, perdue) = (Voix::default(), Arc::new(AtomicBool::new(false)));
            let flux = match format {
                SampleFormat::F32 => flux::<f32>(&appareil, &config, voix.clone(), perdue.clone()),
                SampleFormat::I16 => flux::<i16>(&appareil, &config, voix.clone(), perdue.clone()),
                SampleFormat::I32 => flux::<i32>(&appareil, &config, voix.clone(), perdue.clone()),
                _ => None,
            }?;
            flux.play().ok()?;
            Some(Self { _flux: flux, voix, cadence: config.sample_rate.0 as f32, perdue })
        }
    }

    fn flux<T: SizedSample + FromSample<f32>>(appareil: &cpal::Device, config: &StreamConfig, voix: Voix, perdue: Arc<AtomicBool>) -> Option<Stream> {
        let canaux = config.channels.max(1) as usize;
        let remplit = move |sortie: &mut [T], _: &cpal::OutputCallbackInfo| {
            let mut v = voix.lock().unwrap_or_else(|e| e.into_inner());
            for trame in sortie.chunks_mut(canaux) {
                let mut s = 0.0;
                for (o, i) in v.iter_mut() {
                    s += o.get(*i).copied().unwrap_or(0.0);
                    *i += 1;
                }
                trame.fill(T::from_sample(s.clamp(-1.0, 1.0)));
            }
            v.retain(|(o, i)| *i < o.len());
        };
        // casque débranché, sortie changée : on rouvrira au prochain clic
        appareil.build_output_stream(config, remplit, move |_| perdue.store(true, Ordering::Relaxed), None).ok()
    }

    pub fn tient(rx: &Receiver<Option<Son>>) {
        let mut sortie: Option<Sortie> = None;
        let mut graine = 0x9E37_79B9_u32;
        loop {
            let s = if sortie.is_some() {
                match rx.recv_timeout(REPOS) {
                    Ok(s) => s,
                    Err(RecvTimeoutError::Timeout) => {
                        sortie = None;
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match rx.recv() {
                    Ok(s) => s,
                    Err(_) => return,
                }
            };
            if sortie.as_ref().is_some_and(|o| o.perdue.load(Ordering::Relaxed)) {
                sortie = None;
            }
            if sortie.is_none() {
                sortie = Sortie::ouvre();
            }
            if let (Some(o), Some(s)) = (&sortie, s) {
                graine = graine.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = onde(s, o.cadence, graine);
                let mut voix = o.voix.lock().unwrap_or_else(|e| e.into_inner());
                // un geste très rapide n'empile pas les clics
                if voix.len() < 6 {
                    voix.push((v, 0));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOUS: [Son; 6] = [Son::Cran(0.0), Son::Cran(1.0), Son::Article, Son::Position, Son::Enfonce, Son::Relache];

    /// Brefs, discrets, sans saturation même à six ensemble, et sans coupure à la fin.
    #[test]
    fn clics_brefs_et_doux() {
        for s in TOUS {
            for graine in [1, 77, 123_456_789] {
                let o = onde(s, 48_000.0, graine);
                let haut = o.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
                assert!((0.05..0.45).contains(&haut), "{s:?} {haut}");
                assert!(o.len() < 48 * 110, "{s:?} {}", o.len());
                assert!(o[o.len() - 1].abs() < 0.001, "{s:?}");
            }
        }
        assert_ne!(onde(Son::Article, 48_000.0, 1), onde(Son::Article, 48_000.0, 2));
    }

    /// Écrit les sons dans un fichier, pour les écouter : DOTREADER_WAV=clics.wav
    #[test]
    #[ignore]
    fn ecrit_wav() {
        let Ok(chemin) = std::env::var("DOTREADER_WAV") else { return };
        let mut o = vec![0.0_f32; 48 * 200];
        let mut graine = 1;
        let mut pose = |s, ms: usize| {
            graine += 7919;
            let v = onde(s, 48_000.0, graine);
            let n = v.len();
            o.extend(v);
            o.resize(o.len() - n + (48 * ms).max(n), 0.0);
        };
        (0..14).for_each(|i| pose(Son::Cran(i as f32 / 13.0), 70));
        pose(Son::Cran(1.0), 600);
        (0..4).for_each(|_| pose(Son::Article, 260));
        pose(Son::Article, 600);
        (0..3).for_each(|_| pose(Son::Position, 400));
        (0..3).for_each(|_| {
            pose(Son::Enfonce, 110);
            pose(Son::Relache, 450);
        });
        let mut f = b"RIFF".to_vec();
        let octets = o.len() as u32 * 2;
        f.extend((36 + octets).to_le_bytes());
        f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        f.extend(48_000_u32.to_le_bytes());
        f.extend(96_000_u32.to_le_bytes());
        f.extend(b"\x02\0\x10\0data");
        f.extend(octets.to_le_bytes());
        o.iter().for_each(|v| f.extend(((v * 32_767.0) as i16).to_le_bytes()));
        std::fs::write(chemin, f).unwrap();
    }

    /// La vraie sortie s'ouvre et avance dans un son. Muet : l'échantillon est à zéro.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn sortie_reelle() {
        let t = std::time::Instant::now();
        let s = sortie::Sortie::ouvre().expect("aucune sortie audio");
        println!("ouverte en {:?}, {} Hz", t.elapsed(), s.cadence);
        s.voix.lock().unwrap().push((vec![0.0; (s.cadence * 0.05) as usize], 0));
        let t = std::time::Instant::now();
        while !s.voix.lock().unwrap().is_empty() {
            assert!(t.elapsed().as_secs() < 3, "la sortie n'avance pas");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        println!("50 ms de son finies en {:?}", t.elapsed());
    }
}
