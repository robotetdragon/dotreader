//! Décodage des images : formats courants, AVIF, SVG et animations.

use egui::{Color32, ColorImage, Vec2};
use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::{AnimationDecoder, DynamicImage, Frames, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};
use std::io::Cursor;
use std::sync::{Arc, OnceLock};

/// Au-delà, l'image est réduite avant d'aller à la carte graphique.
const LARGEUR_MAX: u32 = 1600;
const HAUTEUR_MAX: u32 = 8192;
/// Mémoire accordée à une animation, qui garde toutes ses images prêtes.
const ANIMATION_MAX: usize = 96 * 1024 * 1024;
/// Côté d'une vignette, en pixels : deux fois sa plus grande taille à l'écran.
const VIGNETTE: u32 = 144;

/// Fond à poser derrière une image transparente pour qu'elle reste lisible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fond {
    Aucun,
    Clair,
    Sombre,
}

impl Fond {
    /// La couleur à peindre, si le thème ne suffit pas.
    pub fn couleur(self, sombre: bool) -> Option<Color32> {
        match (self, sombre) {
            (Fond::Clair, true) => Some(Color32::from_gray(240)),
            (Fond::Sombre, false) => Some(Color32::from_gray(30)),
            _ => None,
        }
    }
}

pub struct Lue {
    /// Une seule image, ou toutes celles d'une animation avec leur durée en secondes.
    pub images: Vec<(Arc<ColorImage>, f64)>,
    /// Taille d'origine.
    pub taille: Vec2,
    pub fond: Fond,
}

/// Vrai si l'appli sait lire ces octets : évite de garder une page d'erreur à la place d'une image.
pub fn reconnu(o: &[u8]) -> bool {
    image::guess_format(o).is_ok() || est_svg(o)
}

fn est_svg(o: &[u8]) -> bool {
    let t = String::from_utf8_lossy(&o[..o.len().min(4096)]).to_lowercase();
    t.trim_start_matches(['\u{FEFF}', ' ', '\n', '\r', '\t']).starts_with('<') && t.contains("<svg") && !t.contains("<html")
}

pub fn decode(o: &[u8]) -> Option<Lue> {
    if let Some(l) = animation(o) {
        return Some(l);
    }
    let (i, taille) = fixe(o)?;
    let i = if i.width() > LARGEUR_MAX || i.height() > HAUTEUR_MAX {
        i.resize(LARGEUR_MAX, HAUTEUR_MAX, image::imageops::FilterType::Triangle)
    } else {
        i
    };
    let i = i.to_rgba8();
    Some(Lue { fond: fond(&i), images: vec![(couleurs(&i), 0.0)], taille })
}

/// Petit carré pris au centre de l'image, toujours fixe.
pub fn vignette(o: &[u8]) -> Option<Lue> {
    let (i, taille) = fixe(o)?;
    let i = i.resize_to_fill(VIGNETTE, VIGNETTE, image::imageops::FilterType::Triangle).to_rgba8();
    Some(Lue { fond: fond(&i), images: vec![(couleurs(&i), 0.0)], taille })
}

fn couleurs(i: &RgbaImage) -> Arc<ColorImage> {
    Arc::new(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()))
}

fn limites() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(20_000);
    l.max_image_height = Some(20_000);
    l.max_alloc = Some(256 * 1024 * 1024);
    l
}

/// L'image fixe et sa taille d'origine.
fn fixe(o: &[u8]) -> Option<(DynamicImage, Vec2)> {
    let (i, taille) = match image::guess_format(o) {
        Ok(ImageFormat::Avif) => (avif(o)?, None),
        Ok(_) => (courante(o)?, None),
        Err(_) if est_svg(o) => svg(o).map(|(i, t)| (i, Some(t)))?,
        Err(_) => return None,
    };
    let taille = taille.unwrap_or(Vec2::new(i.width() as f32, i.height() as f32));
    // pixels espions et filets
    (taille.x >= 8.0 && taille.y >= 8.0).then_some((i, taille))
}

fn courante(o: &[u8]) -> Option<DynamicImage> {
    let mut l = ImageReader::new(Cursor::new(o)).with_guessed_format().ok()?;
    l.limits(limites());
    let mut d = l.into_decoder().ok()?;
    let sens = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).ok()?;
    if let Some(s) = sens {
        i.apply_orientation(s);
    }
    Some(i)
}

/// Les dimensions annoncées par un AVIF, lues avant de le décoder.
fn taille_avif(o: &[u8]) -> Option<(u32, u32)> {
    let i = o.windows(4).position(|f| f == b"ispe")? + 8;
    let n = |i: usize| Some(u32::from_be_bytes(o.get(i..i + 4)?.try_into().ok()?));
    Some((n(i)?, n(i + 4)?))
}

fn avif(o: &[u8]) -> Option<DynamicImage> {
    let (l, h) = taille_avif(o)?;
    if l as u64 * h as u64 > 64_000_000 {
        return None;
    }
    use avif_decode::Image as I;
    let huit = |v: u16| (v >> 8) as u8;
    let (l, h, octets): (usize, usize, Vec<u8>) = match avif_decode::Decoder::from_avif(o).ok()?.to_image().ok()? {
        I::Rgb8(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [p.r, p.g, p.b, 255]).collect()),
        I::Rgba8(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]).collect()),
        I::Rgb16(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [huit(p.r), huit(p.g), huit(p.b), 255]).collect()),
        I::Rgba16(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [huit(p.r), huit(p.g), huit(p.b), huit(p.a)]).collect()),
        I::Gray8(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [p.value(); 3].into_iter().chain([255])).collect()),
        I::Gray16(i) => (i.width(), i.height(), i.pixels().flat_map(|p| [huit(p.value()); 3].into_iter().chain([255])).collect()),
    };
    RgbaImage::from_raw(l as u32, h as u32, octets).map(DynamicImage::ImageRgba8)
}

fn svg(o: &[u8]) -> Option<(DynamicImage, Vec2)> {
    use resvg::{tiny_skia, usvg};
    static POLICES: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    let polices = POLICES.get_or_init(usvg::FontdbResolver::system);
    // une image venue du web ne doit pas pouvoir lire les fichiers du disque
    let image_href = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() };
    let sources = usvg::Resolvers { image_href, font: polices };
    let arbre = usvg::Tree::from_data(o, &usvg::Options::default(), &sources).ok()?;
    let (l, h) = (arbre.size().width(), arbre.size().height());
    // deux fois plus fin que sa taille, pour rester net sur un écran dense
    let e = (2.0_f32).min(LARGEUR_MAX as f32 / l).min(HAUTEUR_MAX as f32 / h);
    let mut p = tiny_skia::Pixmap::new((l * e).ceil() as u32, (h * e).ceil() as u32)?;
    resvg::render(&arbre, tiny_skia::Transform::from_scale(e, e), &mut p.as_mut());
    let octets = p.pixels().iter().map(|c| c.demultiply()).flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
    let i = RgbaImage::from_raw(p.width(), p.height(), octets)?;
    Some((DynamicImage::ImageRgba8(i), Vec2::new(l, h)))
}

/// Les images d'un GIF, WebP ou PNG animé. `None` s'il est fixe.
fn animation(o: &[u8]) -> Option<Lue> {
    let c = || Cursor::new(o);
    let images = |max: usize| -> Option<(Frames, (u32, u32))> {
        match image::guess_format(o).ok()? {
            ImageFormat::Gif => {
                let mut d = GifDecoder::new(c()).ok()?;
                d.set_limits(limites()).ok()?;
                let t = d.dimensions();
                Some((d.into_frames(), t))
            }
            ImageFormat::WebP => {
                let d = WebPDecoder::new(c()).ok()?;
                let t = d.dimensions();
                d.has_animation().then(|| (d.into_frames(), t))
            }
            ImageFormat::Png => {
                let d = PngDecoder::with_limits(c(), limites()).ok()?;
                let t = d.dimensions();
                d.is_apng().ok()?.then_some(())?;
                Some((d.apng().ok()?.into_frames(), t))
            }
            _ => None,
        }
        .filter(|(_, t)| t.0 as usize * t.1 as usize * 4 <= max)
    };
    // trop lourde, l'animation est réduite, puis écourtée
    for (essai, largeur) in [800, 480, 320].into_iter().enumerate() {
        let (frames, (l, h)) = images(ANIMATION_MAX)?;
        if l < 8 || h < 8 {
            return None;
        }
        let e = (largeur as f32 / l as f32).min(1.0);
        let (pl, ph) = (((l as f32 * e) as u32).max(1), ((h as f32 * e) as u32).max(1));
        let place = ANIMATION_MAX / (pl as usize * ph as usize * 4).max(1);
        let mut v: Vec<(Arc<ColorImage>, f64)> = vec![];
        let mut f = Fond::Aucun;
        let mut trop = false;
        for i in frames {
            // une fin abîmée n'empêche pas de montrer le début
            let Ok(i) = i else { break };
            if v.len() >= place.max(1) {
                trop = true;
                break;
            }
            let (n, d) = i.delay().numer_denom_ms();
            let ms = n as f64 / d.max(1) as f64;
            let mut i = i.into_buffer();
            if e < 1.0 {
                i = image::imageops::resize(&i, pl, ph, image::imageops::FilterType::Triangle);
            }
            if v.is_empty() {
                f = fond(&i);
            }
            // comme les navigateurs : une durée nulle vaut un dixième de seconde
            v.push((couleurs(&i), if ms <= 10.0 { 0.1 } else { ms / 1000.0 }));
        }
        if trop && essai < 2 {
            continue;
        }
        return (v.len() > 1).then_some(Lue { images: v, taille: Vec2::new(l as f32, h as f32), fond: f });
    }
    None
}

/// Une image transparente sombre a besoin d'un fond clair, et l'inverse.
fn fond(i: &RgbaImage) -> Fond {
    let (mut vides, mut pleins, mut lum) = (0u64, 0u64, 0u64);
    for p in i.pixels() {
        let [r, g, b, a] = p.0;
        if a < 32 {
            vides += 1;
        } else {
            pleins += 1;
            lum += (r as u64 * 3 + g as u64 * 6 + b as u64) / 10;
        }
    }
    if vides * 20 < vides + pleins || pleins == 0 {
        Fond::Aucun
    } else if lum / pleins < 140 {
        Fond::Clair
    } else {
        Fond::Sombre
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba};

    fn png(l: u32, h: u32, c: [u8; 4], vide: bool) -> Vec<u8> {
        let i = RgbaImage::from_fn(l, h, |x, _| Rgba(if vide && x < l / 2 { [0; 4] } else { c }));
        let mut o = Cursor::new(vec![]);
        i.write_to(&mut o, ImageFormat::Png).unwrap();
        o.into_inner()
    }

    fn gif(l: u32, h: u32, n: u8) -> Vec<u8> {
        let mut o = vec![];
        let mut e = GifEncoder::new(&mut o);
        for i in 0..n {
            e.encode_frame(Frame::from_parts(RgbaImage::from_pixel(l, h, Rgba([i * 20, 0, 0, 255])), 0, 0, Delay::from_numer_denom_ms(50, 1))).unwrap();
        }
        drop(e);
        o
    }

    #[test]
    fn decode_reduit_et_choisit_le_fond() {
        let i = decode(&png(3200, 1000, [200, 10, 10, 255], false)).unwrap();
        assert_eq!((i.images[0].0.size, i.taille, i.fond), ([1600, 500], Vec2::new(3200.0, 1000.0), Fond::Aucun));
        assert_eq!(decode(&png(40, 40, [0, 0, 0, 255], true)).unwrap().fond, Fond::Clair);
        assert_eq!(decode(&png(40, 40, [255, 255, 255, 255], true)).unwrap().fond, Fond::Sombre);
        assert!(decode(&png(1, 1, [0; 4], false)).is_none());
        assert!(decode(b"<html>non</html>").is_none());
        assert_eq!(vignette(&png(300, 100, [9, 9, 9, 255], false)).unwrap().images[0].0.size, [144, 144]);
    }

    #[test]
    fn gif_anime() {
        let l = decode(&gif(1000, 100, 4)).unwrap();
        assert_eq!((l.images.len(), l.images[0].0.size, l.taille), (4, [800, 80], Vec2::new(1000.0, 100.0)));
        assert!((l.images[1].1 - 0.05).abs() < 1e-6);
        assert_eq!(decode(&gif(50, 50, 1)).unwrap().images.len(), 1);
        assert_eq!(vignette(&gif(50, 50, 4)).unwrap().images.len(), 1);
    }

    #[test]
    fn svg_sans_acces_au_disque() {
        let s = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="50" height="50" fill="#fff"/><image href="C:/secret.png" x="50" width="50" height="50"/></svg>"##;
        assert!(reconnu(s));
        let l = decode(s).unwrap();
        assert_eq!((l.images[0].0.size, l.taille, l.fond), ([200, 100], Vec2::new(100.0, 50.0), Fond::Sombre));
        assert!(!reconnu(b"<!DOCTYPE html><html><body><svg></svg></body></html>"));
    }

    #[test]
    fn avif_trop_grand_ou_abime() {
        let mut o = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec();
        assert!(decode(&o).is_none());
        o.extend(b"ispe\0\0\0\0");
        o.extend(60_000u32.to_be_bytes());
        o.extend(60_000u32.to_be_bytes());
        assert_eq!(taille_avif(&o), Some((60_000, 60_000)));
        assert!(decode(&o).is_none());
    }
}
