//! Petits composants dessinés à la main, partagés par les panneaux.

use crate::son::{self, Son};
use crate::theme::{corps, rond, self, Pal, TRAIT};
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

/// Trait d'icône, aux bouts droits.
pub fn trait_net(ui: &Ui, pts: &[Pos2], c: Color32) {
    ui.painter().add(egui::Shape::line(pts.to_vec(), Stroke::new(TRAIT, c)));
}

/// Une case à cocher.
pub fn coche(ui: &Ui, p: &Pal, o: Pos2, oui: bool) {
    let c = Rect::from_center_size(o, vec2(18.0, 18.0));
    ui.painter().rect(c, rond::CASE, if oui { p.ink } else { p.body }, Stroke::new(1.0_f32, if oui { p.ink } else { p.line }));
    if oui {
        trait_net(ui, &[o + vec2(-4.0, 0.0), o + vec2(-1.2, 3.2), o + vec2(4.4, -3.4)], p.body);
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
    Cadre,
    /// Le point des articles non lus : plein, ou vide si l'article est lu.
    Point(bool),
    /// Marque-page, plein si l'article est gardé.
    Garde(bool),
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
    if actif && rep.hovered() {
        son::prepare();
    }
    if appui && ui.input(|i| i.pointer.primary_pressed()) {
        son::joue(Son::Enfonce);
    }
    if actif && rep.clicked() {
        son::joue(Son::Relache);
    }
    let (fond, encre) = match ton {
        Ton::Accent => (p.accent, p.sur_accent),
        Ton::Enfonce => (p.ink, p.body),
        Ton::Normal if actif && rep.hovered() => (p.survol, p.ink),
        Ton::Normal => (p.key, p.ink),
    };
    let peintre = ui.painter();
    if !p.sombre {
        peintre.rect_filled(r.translate(vec2(0.0, 2.0)), rond::MOYEN, p.ombre);
    }
    let r = if appui { r.translate(vec2(0.0, 1.0)) } else { r };
    let trait_ = if p.sombre && ton == Ton::Normal { Stroke::new(1.0_f32, p.line) } else { Stroke::NONE };
    peintre.rect(r, rond::MOYEN, fond, trait_);
    let c = r.center();
    match s {
        Signe::Cadre => {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let a = c + vec2(5.5 * sx, 5.5 * sy);
                trait_net(ui, &[a - vec2(3.8 * sx, 0.0), a, a - vec2(0.0, 3.8 * sy)], encre);
            }
        }
        Signe::Point(true) => {
            peintre.circle_filled(c, 4.5, p.accent);
        }
        Signe::Point(false) => {
            peintre.circle_stroke(c, 4.5, Stroke::new(TRAIT, encre));
        }
        Signe::Garde(oui) => marque(ui, c, oui, if oui { p.accent } else { encre }),
        Signe::Exporte => {
            trait_net(ui, &[c + vec2(0.0, -6.5), c + vec2(0.0, 2.4)], encre);
            trait_net(ui, &[c + vec2(-3.2, -0.8), c + vec2(0.0, 2.4), c + vec2(3.2, -0.8)], encre);
            let bac = [vec2(-6.5, 2.8), vec2(-6.5, 6.5), vec2(6.5, 6.5), vec2(6.5, 2.8)];
            trait_net(ui, &bac.map(|v| c + v), encre);
        }
        Signe::Texte(t) => {
            peintre.text(c, Align2::CENTER_CENTER, t, theme::sans(if t == "Aa" { 15.5 } else { 13.5 }), encre);
        }
        Signe::Voyant(t, on) => {
            let l = largeur(ui, t, theme::sans(corps::COURANT));
            let x = c.x - (l + 13.0) / 2.0;
            peintre.circle_filled(Pos2::new(x + 3.0, c.y), 3.0, if on { p.accent } else if p.sombre { p.dim.gamma_multiply(0.5) } else { p.line });
            peintre.text(Pos2::new(x + 13.0, c.y), Align2::LEFT_CENTER, t, theme::sans(corps::COURANT), encre);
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
    let s = if haut { 1.0 } else { -1.0 };
    let pts = |c: Pos2| [c + vec2(-4.5, 2.2 * s), c + vec2(0.0, -2.3 * s), c + vec2(4.5, 2.2 * s)];
    if !actif {
        trait_net(ui, &pts(c), p.line);
        return false;
    }
    let rep = bouton(ui, Rect::from_center_size(c, vec2(30.0, 30.0)), id, nom).on_hover_text(nom);
    if rep.hovered() {
        ui.painter().circle_filled(c, 14.0, p.survol);
    }
    trait_net(ui, &pts(c), p.ink);
    contour_focus(ui, p, &rep, 15.0);
    rep.clicked()
}

/// Le signe d'un menu.
pub fn trois_traits(ui: &Ui, c: Pos2, couleur: Color32) {
    for y in [-4.5, 0.0, 4.5] {
        trait_net(ui, &[c + vec2(-6.5, y), c + vec2(6.5, y)], couleur);
    }
}

/// Petite flèche d'un dossier : vers le bas s'il est ouvert, vers la droite sinon.
pub fn chevron(ui: &Ui, c: Pos2, ouvert: bool, couleur: Color32) {
    let v = if ouvert { [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)] } else { [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)] };
    trait_net(ui, &v.map(|v| c + v), couleur);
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

pub fn croix(ui: &Ui, c: Pos2, t: f32, couleur: Color32) {
    trait_net(ui, &[c - vec2(t, t), c + vec2(t, t)], couleur);
    trait_net(ui, &[c + vec2(-t, t), c + vec2(t, -t)], couleur);
}

/// Un geste de la molette de la souris au-dessus d'une commande, compté en crans : +1 vers le haut.
/// Un cran de souris vaut 40 points ; le reste est oublié, sinon un cran sur trois compterait double.
pub fn crans(ui: &Ui, id: Id, defile: f32) -> i32 {
    const CRAN: f32 = 30.0;
    if defile == 0.0 {
        return 0;
    }
    let v = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0) + defile;
    let n = (v / CRAN).trunc() as i32;
    ui.data_mut(|d| d.insert_temp(id, if n == 0 { v } else { 0.0 }));
    n
}

/// Le même compte pour une commande qu'on fait glisser. Ici le reste sert : la commande suit la main.
pub fn glisse(ui: &Ui, id: Id, rep: &Response, delta: f32, pas: f32) -> i32 {
    if !rep.dragged() {
        return 0;
    }
    let v = if rep.drag_started() { 0.0 } else { ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0) } + delta;
    let n = (v / pas).trunc();
    ui.data_mut(|d| d.insert_temp(id, v - n * pas));
    n as i32
}

/// Jusqu'à ce nombre de positions, une commande rotative est un sélecteur.
const SELECTEUR: usize = 5;

/// Ce que règle une molette ou un curseur : `rang` parmi `rangs` positions.
pub struct Reglage<'a> {
    pub nom: &'a str,
    /// La valeur, écrite sous la commande.
    pub valeur: &'a str,
    pub police: FontId,
    pub bulle: &'a str,
    pub rang: usize,
    pub rangs: usize,
    /// Rang d'origine, rendu par un double clic.
    pub origine: usize,
}

/// Ce que toutes ces commandes partagent : la bulle, le nom pour les lecteurs d'écran,
/// les flèches du clavier et la molette de la souris. Rend les crans à faire.
fn regle(ui: &Ui, mut rep: Response, g: &Reglage, defile: f32) -> (Response, i32) {
    let mut pas = 0;
    rep = rep.on_hover_cursor(CursorIcon::Grab);
    if !rep.dragged() {
        rep = rep.on_hover_text(g.bulle);
    }
    rep.widget_info(|| {
        let mut w = WidgetInfo::slider(true, g.rang as f64, g.nom);
        w.current_text_value = Some(g.valeur.into());
        w
    });
    if rep.has_focus() {
        let fleches = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(rep.id, fleches));
        pas += ui.input(|i| {
            let n = |k| i.num_presses(k) as i32;
            n(egui::Key::ArrowUp) + n(egui::Key::ArrowRight) - n(egui::Key::ArrowDown) - n(egui::Key::ArrowLeft)
        });
    }
    if rep.hovered() {
        pas += crans(ui, rep.id.with("defile"), defile);
    }
    (rep, pas)
}

/// Le clic d'une commande qui change de position. Plusieurs crans d'un coup n'en font qu'un.
fn clique(g: &Reglage, rang: usize, tenue: bool) {
    if tenue {
        son::prepare();
    }
    if rang != g.rang {
        son::joue(if g.rangs <= SELECTEUR { Son::Position } else { Son::Cran(rang as f32 / (g.rangs - 1) as f32) });
    }
}

/// Curseur horizontal, avec ses graduations. Un clic sur la course y amène la touche ;
/// prise par la touche, elle suit la main sans sauter.
pub fn curseur(ui: &Ui, p: &Pal, c: Pos2, largeur: f32, g: &Reglage, defile: f32) -> (Option<usize>, bool) {
    const TOUCHE: f32 = 24.0;
    let id = ui.id().with(("curseur", g.nom));
    let dernier = g.rangs - 1;
    let course = largeur - TOUCHE;
    let gauche = c.x - course / 2.0;
    let x = |rang: f32| gauche + course * rang / dernier as f32;
    let zone = Rect::from_center_size(c, vec2(largeur, TOUCHE + 8.0));
    let rep = ui.interact(zone, id, Sense::click_and_drag());
    let (rep, pas) = regle(ui, rep, g, defile);
    let mut rang = g.rang.min(dernier) as i32 + pas;
    if let Some(q) = rep.interact_pointer_pos() {
        // l'écart entre la main et le milieu de la touche, gardé le temps du geste
        if ui.input(|i| i.pointer.primary_pressed()) {
            let e = q.x - x(g.rang as f32);
            ui.data_mut(|d| d.insert_temp(id, if e.abs() <= TOUCHE / 2.0 { e } else { 0.0 }));
        }
        let e = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        rang = ((q.x - e - gauche) / course * dernier as f32).round() as i32;
    }
    if rep.double_clicked() {
        rang = g.origine as i32;
    }
    let rang = rang.clamp(0, dernier as i32) as usize;
    let tenue = rep.hovered() || rep.dragged();
    clique(g, rang, tenue);

    let peintre = ui.painter();
    let rail = Rect::from_center_size(c, vec2(largeur, 4.0));
    peintre.rect(rail, 2.0, p.survol, Stroke::new(1.0_f32, p.line));
    for i in 0..=8 {
        let q = Pos2::new(x(dernier as f32 * i as f32 / 8.0), c.y + 17.0);
        peintre.line_segment([q, q + vec2(0.0, if i % 4 == 0 { 7.0 } else { 4.0 })], Stroke::new(1.0_f32, p.dim));
    }
    let t = Rect::from_center_size(Pos2::new(x(rang as f32), c.y), egui::Vec2::splat(TOUCHE));
    if !p.sombre {
        peintre.rect_filled(t.translate(vec2(0.0, 2.0)), rond::CASE, p.ombre);
    }
    let bord = if !p.sombre { Stroke::NONE } else { Stroke::new(1.0_f32, if tenue { p.dim } else { p.line }) };
    peintre.rect(t, rond::CASE, if tenue { p.survol } else { p.key }, bord);
    peintre.line_segment([t.center() - vec2(0.0, 7.0), t.center() + vec2(0.0, 7.0)], Stroke::new(2.0_f32, p.accent));
    peintre.text(c + vec2(0.0, 32.0), Align2::CENTER_CENTER, g.valeur, g.police.clone(), p.ink);
    contour_focus(ui, p, &rep, rond::MOYEN);
    (Some(rang).filter(|r| *r != g.rang), tenue)
}

/// Commande rotative sur une couronne de points ; le point d'accent marque la position.
/// Molette sobre pour une valeur ; sélecteur à barrette quand il n'y a que quelques choix, qu'un clic parcourt.
/// Rend le nouveau rang, et vrai tant que la souris la tient.
pub fn molette(ui: &Ui, p: &Pal, c: Pos2, rayon: f32, g: &Reglage, defile: f32, actif: bool) -> (Option<usize>, bool) {
    let id = ui.id().with(("molette", g.nom));
    let couronne = rayon * 29.0 / 21.0;
    let selecteur = g.rangs <= SELECTEUR;
    let dernier = g.rangs - 1;
    let zone = Rect::from_center_size(c, egui::Vec2::splat(couronne * 2.0 + 4.0));
    let mut rep = ui.interact(zone, id, if actif { Sense::click_and_drag() } else { Sense::hover() });
    let tenue = actif && (rep.hovered() || rep.dragged());
    let mut rang = g.rang.min(dernier) as i32;
    if actif {
        let pas;
        (rep, pas) = regle(ui, rep, g, defile);
        rang += pas;
        let d = rep.drag_delta();
        rang += glisse(ui, id.with("glisse"), &rep, d.x - d.y, (160.0 / dernier as f32).clamp(6.0, 36.0));
        if selecteur && rep.clicked() {
            rang = (rang + 1) % g.rangs as i32;
        } else if !selecteur && rep.double_clicked() {
            rang = g.origine as i32;
        }
    }
    let rang = rang.clamp(0, dernier as i32) as usize;
    clique(g, rang, tenue);

    // un sélecteur n'ouvre que l'arc de ses choix, 60° entre deux
    let arc = if selecteur { 60.0 * dernier as f32 } else { 270.0 };
    let angle = |f: f32| {
        let a = (f * arc - arc / 2.0 - 90.0).to_radians();
        vec2(a.cos(), a.sin())
    };
    let peintre = ui.painter();
    // la couronne garde de l'air entre ses points, même avec beaucoup de positions
    let points = if g.rangs > 21 { dernier / 2 + 1 } else { g.rangs };
    let ici = (rang as f32 / dernier as f32 * (points - 1) as f32).round() as usize;
    let fin = rayon / 21.0;
    for i in 0..points {
        let q = c + angle(i as f32 / (points - 1) as f32) * couronne;
        let (r, encre) = match i.cmp(&ici) {
            std::cmp::Ordering::Equal => (2.4, p.accent),
            std::cmp::Ordering::Less if !selecteur => (1.7, p.ink),
            _ if selecteur => (1.7, p.dim),
            _ => (1.4, if p.sombre { p.trou } else { p.ombre }),
        };
        peintre.circle_filled(q, r * fin.max(0.8), encre);
    }
    let v = angle(ui.ctx().animate_value_with_time(id.with("angle"), rang as f32 / dernier as f32, 0.12));
    if !p.sombre {
        peintre.circle_filled(c + vec2(0.0, 2.0), rayon, p.ombre);
    }
    if selecteur {
        peintre.circle_filled(c, rayon, p.noir);
        let bord = v * (rayon - 4.0 * fin);
        peintre.line_segment([c - bord, c + bord], Stroke::new(9.0 * fin, p.trou));
        peintre.line_segment([c + v * rayon * 0.4, c + bord], Stroke::new(2.4 * fin, p.repere));
    } else {
        peintre.circle_filled(c, rayon, if tenue { p.survol } else { p.key });
        if p.sombre {
            peintre.circle_stroke(c, rayon, Stroke::new(1.0_f32, if tenue { p.dim } else { p.line }));
        }
        peintre.line_segment([c + v * rayon * 0.33, c + v * rayon * 0.8], Stroke::new(3.0 * fin, p.ink));
    }
    peintre.text(c + vec2(0.0, couronne + 3.0), Align2::CENTER_CENTER, g.valeur, g.police.clone(), p.ink);
    contour_focus(ui, p, &rep, zone.width() / 2.0);
    (Some(rang).filter(|r| *r != g.rang), tenue)
}

/// Molette crantée, sans fin : la moitié gauche recule d'un cran, la droite avance.
/// `tours` compte les crans déjà faits. Rend les crans à faire, et vrai tant que la souris la tient.
#[allow(clippy::too_many_arguments)]
pub fn molette_crantee(ui: &Ui, p: &Pal, z: Rect, rayon: f32, noms: [&str; 2], bulles: [&str; 2], tours: i32, defile: f32, actif: bool) -> (i32, bool) {
    let c = z.center();
    let (mut pas, mut tenue) = (0, false);
    let mut focus = None;
    let mut survols = [false; 2];
    for (i, demi) in [Rect::from_min_max(z.min, Pos2::new(c.x, z.bottom())), Rect::from_min_max(Pos2::new(c.x, z.top()), z.max)].into_iter().enumerate() {
        let id = ui.id().with(("crantee", i));
        let mut rep = ui.interact(demi, id, if actif { Sense::click_and_drag() } else { Sense::hover() });
        if !actif {
            continue;
        }
        rep = rep.on_hover_cursor(CursorIcon::PointingHand);
        if !rep.dragged() {
            rep = rep.on_hover_text(bulles[i]);
        }
        rep.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, noms[i]));
        survols[i] = rep.hovered();
        tenue |= rep.hovered() || rep.dragged();
        if rep.clicked() {
            pas += if i == 0 { -1 } else { 1 };
        }
        let d = rep.drag_delta();
        pas += glisse(ui, id.with("glisse"), &rep, d.x + d.y, 28.0);
        if rep.hovered() {
            // la molette vers le bas avance, comme dans la liste
            pas -= crans(ui, id.with("defile"), defile);
        }
        if rep.has_focus() {
            focus = Some(rep);
        }
    }
    let peintre = ui.painter();
    let tour = ui.ctx().animate_value_with_time(ui.id().with("crantee"), tours as f32 * 24.0, 0.12);
    if !p.sombre {
        peintre.circle_filled(c + vec2(0.0, 2.0), rayon + 1.0, p.ombre);
    }
    let dir = |deg: f32| {
        let a = deg.to_radians();
        vec2(a.cos(), a.sin())
    };
    let dents = 40;
    for i in 0..dents {
        let v = dir(tour + i as f32 * 360.0 / dents as f32);
        peintre.line_segment([c + v * (rayon - 2.0), c + v * (rayon + 1.0)], Stroke::new(1.5_f32, p.noir));
    }
    peintre.circle_filled(c, rayon - 1.0, p.noir);
    peintre.circle_filled(c, rayon * 0.74, p.trou);
    let v = dir(tour - 90.0);
    peintre.line_segment([c + v * rayon * 0.34, c + v * rayon * 0.7], Stroke::new(2.0_f32, p.repere));
    // les flèches seulement s'il y a la place de part et d'autre
    let x = (z.width() / 2.0 + rayon) / 2.0;
    if z.width() / 2.0 - rayon > 14.0 {
        for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
            triangle(ui, c + vec2(x * s, 0.0), s, if survols[i] { p.ink } else { p.dim });
        }
    }
    if let Some(rep) = focus {
        contour_focus(ui, p, &rep, rond::MOYEN);
    }
    (pas, tenue)
}
