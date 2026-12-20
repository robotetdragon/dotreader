//! Affichage du texte d'un article : blocs, liens cliquables, sélection.

use crate::f;
use crate::images::{Etat, Images};
use crate::modele::Reglages;
use crate::texte::{Bloc, Genre, Image};
use crate::theme::{self, Pal};
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{vec2, Color32, CursorIcon, Galley, Rect, Sense, Stroke, Ui};
use std::sync::Arc;

/// Pose un texte sélectionnable décalé de `x`. Renvoie le rectangle et la lettre survolée ou cliquée.
fn pose(ui: &mut Ui, g: Arc<Galley>, x: f32, c: Color32) -> (Rect, Option<usize>, bool) {
    let (r, rep) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::click_and_drag());
    let pos = r.min + vec2(x, 0.0);
    let zone = Rect::from_min_size(pos, g.size());
    if !ui.is_rect_visible(zone) {
        return (zone, None, false);
    }
    let lettre = rep.hover_pos().filter(|q| zone.contains(*q)).map(|q| g.cursor_from_pos(q - pos).ccursor.index);
    if lettre.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    LabelSelectionState::label_text_selection(ui, &rep, pos, g, c, Stroke::NONE);
    (zone, lettre, rep.clicked())
}

/// Distance entre le haut de la ligne et la ligne de base d'une police.
fn base(ui: &Ui, police: egui::FontId) -> f32 {
    let g = ui.fonts(|f| f.layout_no_wrap("x".into(), police, Color32::WHITE));
    g.rows.first().and_then(|r| r.glyphs.first()).map_or(0.0, |c| c.pos.y)
}

/// Souligne les liens juste sous la ligne de base : le soulignement d'egui se cale sur le bas de l'interligne.
fn souligne(ui: &Ui, p: &Pal, g: &Galley, origine: egui::Pos2, taille: f32, lien: impl Fn(usize) -> bool) {
    let trait_ = Stroke::new(1.5_f32, p.accent);
    let mut n = 0;
    for ligne in &g.rows {
        let mut portion: Option<(f32, f32, f32)> = None;
        for c in &ligne.glyphs {
            if lien(n) {
                let (debut, _, y) = portion.unwrap_or((c.pos.x, 0.0, c.pos.y));
                portion = Some((debut, c.pos.x + c.size().x, y));
            } else if let Some((a, b, y)) = portion.take() {
                ui.painter().hline(origine.x + a..=origine.x + b, origine.y + y + taille * 0.2, trait_);
            }
            n += 1;
        }
        if let Some((a, b, y)) = portion {
            ui.painter().hline(origine.x + a..=origine.x + b, origine.y + y + taille * 0.2, trait_);
        }
        n += ligne.ends_with_newline as usize;
    }
}

pub fn titre(ui: &mut Ui, p: &Pal, reg: &Reglages, t: &str, x: f32, l: f32) {
    let taille = reg.taille * 1.75;
    let f = TextFormat { font_id: theme::lecture(reg.police, true, taille), color: p.ink, line_height: Some((taille * 1.18).round()), ..Default::default() };
    let mut j = LayoutJob::single_section(t.to_owned(), f);
    j.wrap.max_width = l;
    let g = ui.fonts(|f| f.layout_job(j));
    pose(ui, g, x, p.ink);
}

#[derive(Default)]
pub struct Sortie {
    /// Lien cliqué.
    pub clic: Option<String>,
    /// Place prise au-dessus de ce qu'on lit par des images arrivées à l'instant.
    pub decalage: f32,
}

/// Ce qu'une image occupe avant d'arriver.
fn reserve(i: &Image, l: f32) -> f32 {
    i.taille.map_or(l * 0.5625, |(w, h)| (h * l.min(w) / w).min(l * 4.0))
}

fn image(ui: &mut Ui, p: &Pal, imgs: &mut Images, i: &Image, x: f32, l: f32, s: &mut Sortie) {
    let prevue = reserve(i, l);
    let haut = ui.cursor().top();
    let taille = match imgs.etat(&i.url) {
        Etat::Prete { taille, .. } => {
            let w = i.taille.map_or(taille.x, |t| t.0.min(taille.x)).min(l);
            vec2(w, taille.y * w / taille.x)
        }
        Etat::Attente => vec2(i.taille.map_or(l, |t| t.0.min(l)), prevue),
        // seulement avec une description : les autres sont sautées
        Etat::Ratee => vec2(l, 0.0),
    };
    let (r, rep) = if let Etat::Ratee = imgs.etat(&i.url) {
        let g = crate::dessin::texte(ui, &f!("Image : {}", i.alt), theme::sans(14.5), p.dim, l, 3);
        let (r, rep) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
        ui.painter().galley(r.min + vec2(x, 0.0), g, p.dim);
        (r, rep)
    } else {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), taille.y), Sense::hover());
        let r = Rect::from_min_size(r.min + vec2(x, 0.0), taille);
        (r, ui.interact(r, egui::Id::new(("image", &i.url)), Sense::click()))
    };
    if imgs.neuve(&i.url) && haut < ui.clip_rect().top() {
        s.decalage += r.height() - prevue;
    }
    if !ui.is_rect_visible(r) {
        return;
    }
    imgs.anime(ui.ctx(), &i.url);
    match imgs.etat(&i.url) {
        Etat::Attente => {
            ui.painter().rect_filled(r, 8.0, p.key);
        }
        Etat::Prete { texture, fond, .. } => {
            if let Some(c) = fond.couleur(p.sombre) {
                ui.painter().rect_filled(r, 8.0, c);
            }
            egui::Image::new((texture.id(), r.size())).rounding(8.0).paint_at(ui, r);
            rep.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ImageButton, true, &i.alt));
            if rep.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if rep.clicked() {
                s.clic = Some(i.lien.clone().unwrap_or_else(|| i.url.clone()));
            }
        }
        Etat::Ratee => {}
    }
}

/// Dessine les blocs. `pret` : les images peuvent être demandées.
#[allow(clippy::too_many_arguments)]
pub fn article(ui: &mut Ui, p: &Pal, reg: &Reglages, blocs: &[Bloc], imgs: &mut Images, pret: bool, x: f32, l: f32) -> Sortie {
    let mut s = Sortie::default();
    let em = reg.taille;
    let mut precedent: Option<Genre> = None;
    for b in blocs {
        if let Some(i) = &b.image {
            // on demande les images un peu avant qu'elles soient visibles
            if reg.images && pret && ui.cursor().top() < ui.clip_rect().bottom() + 1200.0 {
                imgs.demande(&i.url);
            }
            if !reg.images {
                continue;
            }
            if i.alt.is_empty() && matches!(imgs.etat(&i.url), Etat::Ratee) {
                if imgs.neuve(&i.url) && ui.cursor().top() < ui.clip_rect().top() {
                    s.decalage -= reserve(i, l) + em * 1.15;
                }
                continue;
            }
        }
        // une légende sans son image ne dit rien
        if b.genre == Genre::Legende && precedent != Some(Genre::Image) {
            continue;
        }
        let (taille, gras, couleur, interligne) = match b.genre {
            Genre::Titre => (em * 1.25, true, p.ink, 1.3),
            Genre::Code => (em * 0.85, false, p.lire, 1.45),
            Genre::Legende => ((em * 0.84).max(13.0), false, p.dim, 1.4),
            _ => (em, false, p.lire, reg.interligne),
        };
        let retrait = match b.genre {
            Genre::Citation => em * 1.2,
            Genre::Puce(n, _) => em * 1.5 * n as f32,
            Genre::Code => 14.0,
            _ => 0.0,
        };
        if let Some(avant) = precedent.replace(b.genre) {
            ui.add_space(match (avant, b.genre) {
                (_, Genre::Titre) => em * 1.7,
                (Genre::Titre, _) => em * 0.6,
                (Genre::Puce(..), Genre::Puce(..)) => em * 0.4,
                (_, Genre::Legende) => em * 0.5,
                _ => em * 1.15,
            });
        }
        if let Some(i) = &b.image {
            image(ui, p, imgs, i, x, l, &mut s);
            continue;
        }
        let mut j = LayoutJob::default();
        j.wrap.max_width = (l - retrait - if b.genre == Genre::Code { 14.0 } else { 0.0 }).max(80.0);
        let mut fins = Vec::with_capacity(b.frags.len());
        let mut lettres = 0;
        for f in &b.frags {
            let police = if f.code || b.genre == Genre::Code {
                theme::mono(if f.code { taille * 0.88 } else { taille })
            } else {
                theme::lecture(reg.police, gras || f.gras, taille)
            };
            // egui aligne le bas des lettres sur l'interligne, pas sur la ligne de base :
            // on compense l'écart entre la police du code et celle du texte
            let remonte = if f.code { (base(ui, theme::lecture(reg.police, gras, taille)) - base(ui, police.clone())).max(0.0) } else { 0.0 };
            let format = TextFormat {
                font_id: police,
                color: if f.gras || f.code { p.ink } else { couleur },
                italics: f.ital,
                line_height: Some((taille * interligne).round() - remonte),
                ..Default::default()
            };
            j.append(&f.texte, 0.0, format);
            lettres += f.texte.chars().count();
            fins.push(lettres);
        }
        let g = ui.fonts(|f| f.layout_job(j));
        let premiere = g.rows.first().map_or(0.0, |r| r.rect.height());
        let fond = (b.genre == Genre::Code).then(|| {
            ui.add_space(12.0);
            ui.painter().add(egui::Shape::Noop)
        });
        let trace = g.clone();
        let (zone, lettre, clique) = pose(ui, g, x + retrait, couleur);
        if let Some(f) = fond {
            let r = Rect::from_min_max(zone.min - vec2(14.0, 12.0), egui::pos2(zone.min.x - 14.0 + l, zone.max.y + 12.0));
            ui.painter().set(f, egui::Shape::rect_filled(r, 8.0, p.key));
            ui.add_space(12.0);
        }
        souligne(ui, p, &trace, zone.min, taille, |n| fins.iter().position(|f| n < *f).is_some_and(|k| b.frags[k].lien.is_some()));
        match b.genre {
            Genre::Citation => {
                let r = Rect::from_min_size(egui::pos2(zone.min.x - retrait, zone.min.y), vec2(3.0, zone.height()));
                ui.painter().rect_filled(r, 1.5, p.accent);
            }
            Genre::Puce(_, numero) => {
                let c = egui::pos2(zone.min.x - em * 0.75, zone.min.y + premiere / 2.0);
                match numero {
                    None => {
                        ui.painter().circle_filled(c, em * 0.16, p.accent);
                    }
                    Some(n) => {
                        let d = egui::pos2(zone.min.x - em * 0.4, c.y);
                        ui.painter().text(d, egui::Align2::RIGHT_CENTER, n.to_string(), theme::mono(em * 0.8), p.accent_texte);
                    }
                }
            }
            _ => {}
        }
        if let Some(f) = lettre.and_then(|n| b.frags.get(fins.iter().position(|f| n < *f)?)) {
            if let Some(u) = &f.lien {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if clique {
                    s.clic = Some(u.clone());
                }
            }
        }
    }
    s
}
