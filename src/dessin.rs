//! Petits composants dessinés à la main, partagés par les panneaux.

use crate::theme::{self, Pal};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{vec2, Align2, Color32, CursorIcon, FontId, Galley, Id, Pos2, Rect, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType};
use std::sync::Arc;

/// Texte sur `lignes` lignes au plus, terminé par « … » s'il dépasse.
pub fn texte(ui: &Ui, t: &str, police: FontId, c: Color32, largeur: f32, lignes: usize) -> Arc<Galley> {
    let mut j = LayoutJob::single_section(t.to_owned(), TextFormat { font_id: police, color: c, ..Default::default() });
    j.wrap = TextWrapping { max_width: largeur.max(1.0), max_rows: lignes, break_anywhere: false, overflow_character: Some('…') };
    ui.fonts(|f| f.layout_job(j))
}

pub fn largeur(ui: &Ui, t: &str, police: FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(t.to_owned(), police, Color32::WHITE)).size().x
}

pub fn bouton(ui: &Ui, r: Rect, id: Id, nom: &str) -> Response {
    let rep = ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    rep.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, nom));
    rep
}

pub fn contour_focus(ui: &Ui, p: &Pal, rep: &Response, rayon: f32) {
    if rep.has_focus() {
        ui.painter().rect_stroke(rep.rect.expand(2.0), rayon, Stroke::new(2.0_f32, p.accent));
    }
}

/// Bouton en pilule. Avance de gauche à droite dans un `ui` horizontal.
pub fn pilule(ui: &mut Ui, p: &Pal, t: &str, police: FontId, choisi: bool) -> Response {
    let l = largeur(ui, t, police.clone()) + 28.0;
    let (r, _) = ui.allocate_exact_size(vec2(l, 34.0), Sense::hover());
    ui.add_space(6.0);
    let id = ui.id().with(("pilule", t));
    pilule_dans(ui, p, r, id, t, police, choisi, true)
}

/// Une case à cocher.
pub fn coche(ui: &Ui, p: &Pal, o: Pos2, oui: bool) {
    let c = Rect::from_center_size(o, vec2(18.0, 18.0));
    ui.painter().rect(c, 5.0, if oui { p.ink } else { p.body }, Stroke::new(1.0_f32, if oui { p.ink } else { p.line }));
    if oui {
        let t = Stroke::new(1.8_f32, p.body);
        ui.painter().line_segment([o + vec2(-4.0, 0.0), o + vec2(-1.2, 3.2)], t);
        ui.painter().line_segment([o + vec2(-1.2, 3.2), o + vec2(4.4, -3.4)], t);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn pilule_dans(ui: &Ui, p: &Pal, r: Rect, id: Id, t: &str, police: FontId, choisi: bool, centre: bool) -> Response {
    let rep = bouton(ui, r, id, t);
    let (fond, encre) = if choisi {
        (p.ink, p.body)
    } else if rep.hovered() {
        (p.survol, p.ink)
    } else {
        (Color32::TRANSPARENT, p.ink)
    };
    let rayon = r.height() / 2.0;
    ui.painter().rect(r.shrink(0.5), rayon, fond, Stroke::new(1.0_f32, if choisi { p.ink } else { p.line }));
    if centre {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, t, police, encre);
    } else {
        ui.painter().text(r.left_center() + vec2(15.0, 0.0), Align2::LEFT_CENTER, t, police, encre);
    }
    contour_focus(ui, p, &rep, rayon);
    rep
}

#[derive(Clone, Copy, PartialEq)]
pub enum Signe<'a> {
    Haut,
    Bas,
    Cadre,
    /// Le point des articles non lus : plein, ou vide si l'article est lu.
    Point(bool),
    /// Flèche qui descend dans un bac.
    Exporte,
    Texte(&'a str),
    /// Texte avec un voyant.
    Voyant(&'a str, bool),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ton {
    Normal,
    Accent,
    Enfonce,
}

/// Touche d'appareil : ombre portée en clair, cerclée en sombre.
pub fn touche(ui: &Ui, p: &Pal, r: Rect, nom: &str, bulle: &str, s: Signe, ton: Ton, actif: bool) -> bool {
    let id = ui.id().with(("touche", nom));
    let rep = if actif { bouton(ui, r, id, nom).on_hover_text(bulle) } else { ui.interact(r, id, Sense::hover()) };
    let appui = actif && rep.is_pointer_button_down_on();
    let (fond, encre) = match ton {
        Ton::Accent => (p.accent, p.sur_accent),
        Ton::Enfonce => (p.ink, p.body),
        Ton::Normal if actif && rep.hovered() => (p.survol, p.ink),
        Ton::Normal => (p.key, p.ink),
    };
    let peintre = ui.painter();
    if !p.sombre {
        peintre.rect_filled(r.translate(vec2(0.0, 2.0)), 9.0, p.ombre);
    }
    let r = if appui { r.translate(vec2(0.0, 1.0)) } else { r };
    let trait_ = if p.sombre && ton == Ton::Normal { Stroke::new(1.0_f32, p.line) } else { Stroke::NONE };
    peintre.rect(r, 9.0, fond, trait_);
    let c = r.center();
    match s {
        Signe::Haut => triangle(ui, c, -1.0, encre),
        Signe::Bas => triangle(ui, c, 1.0, encre),
        Signe::Cadre => {
            let t = Stroke::new(1.6_f32, encre);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let a = c + vec2(5.5 * sx, 5.5 * sy);
                peintre.line_segment([a + vec2(sx, 0.0), a - vec2(3.5 * sx, 0.0)], t);
                peintre.line_segment([a, a - vec2(0.0, 3.5 * sy)], t);
            }
        }
        Signe::Point(true) => {
            peintre.circle_filled(c, 4.5, p.accent);
        }
        Signe::Point(false) => {
            peintre.circle_stroke(c, 4.5, Stroke::new(1.6_f32, encre));
        }
        Signe::Exporte => {
            let t = Stroke::new(1.6_f32, encre);
            peintre.line_segment([c + vec2(0.0, -6.5), c + vec2(0.0, 2.0)], t);
            peintre.line_segment([c + vec2(-3.2, -0.8), c + vec2(0.0, 2.4)], t);
            peintre.line_segment([c + vec2(3.2, -0.8), c + vec2(0.0, 2.4)], t);
            let bac = [vec2(-6.5, 2.8), vec2(-6.5, 6.5), vec2(6.5, 6.5), vec2(6.5, 2.8)];
            peintre.add(egui::Shape::line(bac.map(|v| c + v).to_vec(), t));
        }
        Signe::Texte(t) => {
            peintre.text(c, Align2::CENTER_CENTER, t, theme::sans(if t == "Aa" { 15.5 } else { 13.5 }), encre);
        }
        Signe::Voyant(t, on) => {
            let l = largeur(ui, t, theme::sans(13.5));
            let x = c.x - (l + 13.0) / 2.0;
            peintre.circle_filled(Pos2::new(x + 3.0, c.y), 3.0, if on { p.accent } else if p.sombre { p.dim.gamma_multiply(0.5) } else { p.line });
            peintre.text(Pos2::new(x + 13.0, c.y), Align2::LEFT_CENTER, t, theme::sans(13.5), encre);
        }
    }
    contour_focus(ui, p, &rep, 10.0);
    actif && rep.clicked()
}

fn triangle(ui: &Ui, c: Pos2, sens: f32, encre: Color32) {
    let pts = vec![c + vec2(-4.8, -2.6 * sens), c + vec2(4.8, -2.6 * sens), c + vec2(0.0, 3.0 * sens)];
    ui.painter().add(egui::Shape::convex_polygon(pts, encre, Stroke::NONE));
}

/// Petit bouton rond avec une flèche vers le haut ou le bas.
pub fn fleche(ui: &Ui, p: &Pal, c: Pos2, id: Id, nom: &str, haut: bool, actif: bool) -> bool {
    let trait_ = |c| Stroke::new(1.6_f32, c);
    let s = if haut { 1.0 } else { -1.0 };
    let pts = |c: Pos2| [c + vec2(-4.5, 2.2 * s), c + vec2(0.0, -2.3 * s), c + vec2(4.5, 2.2 * s)];
    if !actif {
        let [a, b, d] = pts(c);
        ui.painter().line_segment([a, b], trait_(p.line));
        ui.painter().line_segment([b, d], trait_(p.line));
        return false;
    }
    let rep = bouton(ui, Rect::from_center_size(c, vec2(30.0, 30.0)), id, nom).on_hover_text(nom);
    if rep.hovered() {
        ui.painter().circle_filled(c, 14.0, p.survol);
    }
    let [a, b, d] = pts(c);
    ui.painter().line_segment([a, b], trait_(p.ink));
    ui.painter().line_segment([b, d], trait_(p.ink));
    contour_focus(ui, p, &rep, 15.0);
    rep.clicked()
}

/// Petite flèche d'un dossier : vers le bas s'il est ouvert, vers la droite sinon.
pub fn chevron(ui: &Ui, c: Pos2, ouvert: bool, couleur: Color32) {
    let v = if ouvert { [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)] } else { [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)] };
    let t = Stroke::new(1.6_f32, couleur);
    ui.painter().line_segment([c + v[0], c + v[1]], t);
    ui.painter().line_segment([c + v[1], c + v[2]], t);
}

/// Marque-page, plein quand l'article est gardé.
pub fn marque(ui: &Ui, c: Pos2, plein: bool, couleur: Color32) {
    let (l, h) = (4.5, 6.5);
    let creux = c + vec2(0.0, h - 4.0);
    let (hg, hd, bg, bd) = (c + vec2(-l, -h), c + vec2(l, -h), c + vec2(-l, h), c + vec2(l, h));
    if plein {
        // deux moitiés convexes
        ui.painter().add(egui::Shape::convex_polygon(vec![hg, pos_haut(c, h), creux, bg], couleur, Stroke::NONE));
        ui.painter().add(egui::Shape::convex_polygon(vec![pos_haut(c, h), hd, bd, creux], couleur, Stroke::NONE));
    } else {
        ui.painter().add(egui::Shape::closed_line(vec![hg, hd, bd, creux, bg], Stroke::new(1.5_f32, couleur)));
    }
}

fn pos_haut(c: Pos2, h: f32) -> Pos2 {
    c - vec2(0.0, h)
}

pub fn croix(ui: &Ui, c: Pos2, t: f32, s: Stroke) {
    ui.painter().line_segment([c - vec2(t, t), c + vec2(t, t)], s);
    ui.painter().line_segment([c + vec2(-t, t), c + vec2(t, -t)], s);
}
