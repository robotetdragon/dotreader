//! Affichage du texte d'un article : blocs, liens cliquables, sélection.

use crate::css::{Aligne, Cible, Famille, Feuille, Long, Trait};
use crate::f;
use crate::images::{Etat, Images};
use crate::modele::Reglages;
use crate::texte::{Bloc, Frag, Genre, Image};
use crate::theme::{corps, self, Pal};
use egui::epaint::Shape;
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::LabelSelectionState;
use egui::{pos2, vec2, Align, Color32, CursorIcon, FontId, Galley, Pos2, Rect, Sense, Stroke, Ui};
use std::sync::Arc;

/// Pose un texte sélectionnable à `x` : son bord gauche, son milieu ou son bord droit selon l'alignement.
/// Renvoie l'origine du texte, son rectangle et la lettre survolée ou cliquée.
fn pose(ui: &mut Ui, g: Arc<Galley>, x: f32, c: Color32) -> (Pos2, Rect, Option<usize>, bool) {
    let (r, rep) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::click_and_drag());
    let pos = pos2(r.min.x + x, r.min.y);
    let zone = g.rect.translate(pos.to_vec2());
    if !ui.is_rect_visible(zone) {
        return (pos, zone, None, false);
    }
    let lettre = rep.hover_pos().filter(|q| zone.contains(*q)).map(|q| g.cursor_from_pos(q - pos).ccursor.index);
    if lettre.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    LabelSelectionState::label_text_selection(ui, &rep, pos, g, c, Stroke::NONE);
    (pos, zone, lettre, rep.clicked())
}

/// Distance entre le haut de la ligne et la ligne de base d'une police.
fn base(ui: &Ui, police: egui::FontId) -> f32 {
    let g = ui.fonts(|f| f.layout_no_wrap("x".into(), police, Color32::WHITE));
    g.rows.first().and_then(|r| r.glyphs.first()).map_or(0.0, |c| c.pos.y)
}

/// Les morceaux de ligne qui portent une même valeur : début, fin, ligne de base et valeur.
fn portions<T: Copy + PartialEq>(g: &Galley, valeur: impl Fn(usize) -> Option<T>) -> Vec<(f32, f32, f32, T)> {
    let (mut v, mut n) = (Vec::<(f32, f32, f32, T)>::new(), 0);
    for ligne in &g.rows {
        let mut suite = false;
        for l in &ligne.glyphs {
            let t = valeur(n);
            n += 1;
            let fin = l.pos.x + l.size().x;
            match (t, v.last_mut()) {
                (Some(t), Some(p)) if suite && p.3 == t => p.1 = fin,
                (Some(t), _) => v.push((l.pos.x, fin, l.pos.y, t)),
                _ => {}
            }
            suite = t.is_some();
        }
        n += ligne.ends_with_newline as usize;
    }
    v
}

/// L'apparence d'un bloc avant les règles de l'utilisateur.
struct Defaut {
    taille: f32,
    gras: bool,
    couleur: Color32,
    interligne: f32,
    marge_gauche: f32,
    /// Haut, droite, bas, gauche, comme dans `css`.
    dedans: [f32; 4],
    fond: Option<Color32>,
    rond: f32,
    /// Trait à gauche des citations.
    barre: f32,
}

impl Defaut {
    fn new(taille: f32, gras: bool, couleur: Color32, interligne: f32) -> Self {
        Self { taille, gras, couleur, interligne, marge_gauche: 0.0, dedans: [0.0; 4], fond: None, rond: 0.0, barre: 0.0 }
    }
}

/// Place d'un bloc dans la colonne : marges, largeur demandée, centrage par marges automatiques.
fn cadre(r: &crate::css::Regles, gauche: f32, em: f32, rem: f32, x: f32, l: f32) -> (f32, f32) {
    let px = |m: Option<Long>, d: f32| m.map_or(d, |m| m.px(em, rem, l)).min(l * 0.45);
    let (g, d) = (px(r.marges[3], gauche), px(r.marges[1], 0.0));
    let dispo = (l - g - d).max(40.0);
    let largeur = r.largeur.map_or(dispo, |w| w.px(em, rem, l).clamp(40.0, dispo));
    let auto = |i: usize| r.marges[i] == Some(Long::Auto);
    let decale = match (auto(3), auto(1)) {
        (true, true) => (dispo - largeur) / 2.0,
        (true, false) => dispo - largeur,
        _ => 0.0,
    };
    (x + g + decale, largeur)
}

/// Un bloc dessiné : son rectangle, le milieu de sa première ligne, le lien survolé et s'il est cliqué.
struct Dessine<'a> {
    boite: Rect,
    premiere: f32,
    lien: Option<&'a str>,
    clique: bool,
}

#[allow(clippy::too_many_arguments)]
fn texte<'a>(ui: &mut Ui, p: &Pal, reg: &Reglages, fe: &Feuille, cible: Cible, d: Defaut, frags: &'a [Frag], x: f32, l: f32) -> Dessine<'a> {
    let (r, art) = (&fe[cible], &fe[Cible::Article]);
    let (rem, em) = (reg.taille, fe.em(reg.taille));
    let taille = r.taille.map_or(d.taille, |t| t.px(em, rem, em)).clamp(8.0, 90.0);
    let px = |v: Long| v.px(taille, rem, l).clamp(0.0, 400.0);
    let (x, l) = cadre(r, d.marge_gauche, taille, rem, x, l);

    // le code et les légendes ont leur propre style : ils n'héritent pas de tout, comme sur une page web
    let code = cible == Cible::Pre;
    let discret = matches!(cible, Cible::Pre | Cible::Legende);
    let couleur = r.couleur.or(art.couleur.filter(|_| !discret));
    let famille = r.famille.or(if code { Some(Famille::Mono) } else { art.famille }).unwrap_or(Famille::Lecture(reg.police));
    let gras = r.gras.unwrap_or(d.gras);
    let hauteur = match r.interligne.or(art.interligne.filter(|_| matches!(cible, Cible::Para | Cible::Citation | Cible::Puce))) {
        Some(i) => i.px(taille, rem, taille).clamp(taille * 0.8, taille * 5.0),
        None => taille * d.interligne,
    };
    let police = |f: Famille, g: bool, t: f32| -> FontId {
        match f {
            Famille::Mono => theme::mono(t),
            Famille::Lecture(q) => theme::lecture(q, g, t),
        }
    };

    let dedans: [f32; 4] = std::array::from_fn(|i| r.dedans[i].map_or(d.dedans[i], px));
    let interieur = (l - dedans[1] - dedans[3]).max(40.0);
    let mut j = LayoutJob::default();
    j.wrap.max_width = interieur;
    let ancre = match r.aligne.or(art.aligne.filter(|_| !code)) {
        Some(Aligne::Centre) => {
            j.halign = Align::Center;
            interieur / 2.0
        }
        Some(Aligne::Droite) => {
            j.halign = Align::RIGHT;
            interieur
        }
        a => {
            j.justify = a == Some(Aligne::Justifie);
            0.0
        }
    };

    let base_bloc = base(ui, police(famille, gras, taille));
    let mut fins = Vec::with_capacity(frags.len());
    let mut traits = Vec::with_capacity(frags.len());
    let mut fonds = Vec::with_capacity(frags.len());
    let mut lettres = 0;
    for f in frags {
        // de la règle la plus générale à la plus précise
        let dans = [(f.code, Cible::Code), (f.gras, Cible::Gras), (f.ital, Cible::Ital), (f.lien.is_some(), Cible::Lien)];
        let siennes = || dans.iter().filter(|(oui, _)| *oui).map(|(_, c)| &fe[*c]);
        let c = siennes().filter_map(|r| r.couleur).last().or(couleur).unwrap_or(if f.gras || f.code { p.ink } else { d.couleur });
        let corps = siennes().filter_map(|r| r.taille).last().map_or(if f.code { taille * 0.88 } else { taille }, |t| t.px(taille, rem, taille)).clamp(8.0, 90.0);
        let fam = siennes().filter_map(|r| r.famille).last().unwrap_or(if f.code { Famille::Mono } else { famille });
        let g = siennes().filter_map(|r| r.gras).last().unwrap_or(gras || f.gras);
        let espace = siennes().filter_map(|r| r.lettres).last().or(r.lettres).or(art.lettres);
        let capitales = siennes().filter_map(|r| r.capitales).last().or(r.capitales).unwrap_or(false);
        let minuscules = siennes().filter_map(|r| r.minuscules).last().or(r.minuscules).unwrap_or(false);
        let trait_ = siennes().filter_map(|r| r.trait_).last().or(r.trait_).unwrap_or(if f.lien.is_some() { Trait::Dessous } else { Trait::Aucun });
        // le trait d'un lien garde l'accent tant qu'aucune couleur n'est demandée pour lui
        let c_trait = siennes().filter_map(|r| r.couleur_trait.or(r.couleur)).last().or(r.couleur_trait).unwrap_or(if f.lien.is_some() { p.accent } else { c });
        let id = police(fam, g, corps);
        // egui aligne le bas des lettres sur l'interligne, pas sur la ligne de base :
        // on compense l'écart entre la police du bloc et une autre dans la phrase
        let remonte = if fam != famille || corps != taille { (base_bloc - base(ui, id.clone())).max(0.0) } else { 0.0 };
        let format = TextFormat {
            font_id: id,
            color: c,
            italics: siennes().filter_map(|r| r.ital).last().or(r.ital).unwrap_or(f.ital),
            line_height: Some(hauteur.round() - remonte),
            extra_letter_spacing: espace.map_or(0.0, |e| e.px(corps, rem, 0.0).clamp(-3.0, 40.0)),
            strikethrough: if trait_ == Trait::Barre { Stroke::new(1.5_f32, c_trait) } else { Stroke::NONE },
            ..Default::default()
        };
        let change = match (capitales, minuscules) {
            (true, _) => Some(f.texte.to_uppercase()),
            (_, true) => Some(f.texte.to_lowercase()),
            _ => None,
        };
        let t = change.as_deref().unwrap_or(&f.texte);
        let alinea = if lettres == 0 { r.alinea.map_or(0.0, px).min(interieur * 0.8) } else { 0.0 };
        j.append(t, alinea, format);
        lettres += t.chars().count();
        fins.push(lettres);
        traits.push((trait_ == Trait::Dessous).then_some(c_trait));
        fonds.push(siennes().filter_map(|r| r.fond).last().map(|c| (c, corps)));
    }
    let g = ui.fonts(|f| f.layout_job(j));
    let premiere = g.rows.first().map_or(0.0, |r| r.rect.height());

    // le fond et les bords passent sous le texte, mais leur taille n'est connue qu'après
    let haut = ui.cursor().top();
    let dessous = ui.painter().add(Shape::Noop);
    ui.add_space(dedans[0]);
    let trace = g.clone();
    let (origine, zone, lettre, clique) = pose(ui, g, x + dedans[3] + ancre, d.couleur);
    ui.add_space(dedans[2]);
    let boite = Rect::from_min_size(pos2(origine.x - ancre - dedans[3], haut), vec2(l, zone.height() + dedans[0] + dedans[2]));
    if ui.is_rect_visible(boite) {
        let mut formes = vec![];
        let rond = r.rond.map_or(d.rond, px);
        if let Some(c) = r.fond.or(d.fond) {
            formes.push(Shape::rect_filled(boite, rond, c));
        }
        let bords: [(f32, Color32); 4] = std::array::from_fn(|i| {
            let (b, defaut) = (r.bords[i], if i == 3 { d.barre } else { 0.0 });
            (b.epais.map_or(defaut, px).min(40.0), b.couleur.unwrap_or(if i == 3 && d.barre > 0.0 { p.accent } else { couleur.unwrap_or(d.couleur) }))
        });
        if bords.iter().all(|b| *b == bords[0]) {
            if bords[0].0 > 0.0 {
                formes.push(Shape::rect_stroke(boite.shrink(bords[0].0 / 2.0), rond, bords[0]));
            }
        } else {
            for (i, (e, c)) in bords.into_iter().enumerate().filter(|(_, b)| b.0 > 0.0) {
                let mut b = boite;
                match i {
                    0 => b.max.y = b.min.y + e,
                    1 => b.min.x = b.max.x - e,
                    2 => b.min.y = b.max.y - e,
                    _ => b.max.x = b.min.x + e,
                }
                formes.push(Shape::rect_filled(b, if i == 3 { e / 2.0 } else { 0.0 }, c));
            }
        }
        let frag = |n: usize| fins.iter().position(|f| n < *f);
        // les fonds de la phrase suivent la hauteur des lettres : ceux d'egui prennent tout l'interligne
        if fonds.iter().any(Option::is_some) {
            for (a, b, y, (c, corps)) in portions(&trace, |n| fonds[frag(n)?]) {
                let z = Rect::from_min_max(pos2(a - 2.0, y - corps * 0.98), pos2(b + 2.0, y + corps * 0.32));
                formes.push(Shape::rect_filled(z.translate(origine.to_vec2()), 3.0, c));
            }
        }
        if !formes.is_empty() {
            ui.painter().set(dessous, Shape::Vec(formes));
        }
        // le soulignement d'egui se cale sur le bas de l'interligne : on le trace sous la ligne de base
        if traits.iter().any(Option::is_some) {
            for (a, b, y, c) in portions(&trace, |n| traits[frag(n)?]) {
                ui.painter().hline(origine.x + a..=origine.x + b, origine.y + y + taille * 0.2, Stroke::new(1.5_f32, c));
            }
        }
    }
    let lien = lettre.and_then(|n| frags.get(fins.iter().position(|f| n < *f)?)).and_then(|f| f.lien.as_deref());
    if lien.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    Dessine { boite, premiere: zone.min.y + premiere / 2.0, lien, clique }
}

/// Le titre de l'article et l'espace qui le suit.
pub fn titre(ui: &mut Ui, p: &Pal, reg: &Reglages, fe: &Feuille, t: &str, x: f32, l: f32) {
    let cible = Cible::Titre(1);
    let (r, em) = (&fe[cible], fe.em(reg.taille));
    let taille = r.taille.map_or(em * 1.75, |t| t.px(em, reg.taille, em));
    let marge = |m: Option<Long>, d: f32| m.map_or(d, |m| m.px(taille, reg.taille, l)).min(400.0);
    if r.cache != Some(true) {
        ui.add_space(marge(r.marges[0], 0.0));
        let frags = [Frag { texte: t.to_owned(), ..Default::default() }];
        texte(ui, p, reg, fe, cible, Defaut::new(em * 1.75, true, p.ink, 1.18), &frags, x, l);
        ui.add_space(marge(r.marges[2], 12.0));
    }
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

#[allow(clippy::too_many_arguments)]
fn image(ui: &mut Ui, p: &Pal, imgs: &mut Images, i: &Image, x: f32, l: f32, rond: f32, s: &mut Sortie) {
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
        let g = crate::dessin::texte(ui, &f!("Image : {}", i.alt), theme::sans(corps::COURANT), p.dim, l, 3);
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
            ui.painter().rect_filled(r, rond, p.key);
        }
        Etat::Prete { texture, fond, .. } => {
            if let Some(c) = fond.couleur(p.sombre) {
                ui.painter().rect_filled(r, rond, c);
            }
            egui::Image::new((texture.id(), r.size())).rounding(rond).paint_at(ui, r);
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
pub fn article(ui: &mut Ui, p: &Pal, reg: &Reglages, fe: &Feuille, blocs: &[Bloc], imgs: &mut Images, pret: bool, x: f32, l: f32) -> Sortie {
    let mut s = Sortie::default();
    let (em, rem) = (fe.em(reg.taille), reg.taille);
    let mut precedent: Option<(Genre, Option<f32>)> = None;
    for b in blocs {
        let cible = match b.genre {
            Genre::Titre(n) => Cible::Titre(n),
            Genre::Para => Cible::Para,
            Genre::Citation => Cible::Citation,
            Genre::Puce(..) => Cible::Puce,
            Genre::Code => Cible::Pre,
            Genre::Image => Cible::Image,
            Genre::Legende => Cible::Legende,
        };
        let r = &fe[cible];
        if r.cache == Some(true) {
            continue;
        }
        let place = cadre(r, 0.0, em, rem, x, l);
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
                    s.decalage -= reserve(i, place.1) + em * 1.15;
                }
                continue;
            }
        }
        // une légende sans son image ne dit rien
        if b.genre == Genre::Legende && !matches!(precedent, Some((Genre::Image, _))) {
            continue;
        }
        let mut d = match b.genre {
            Genre::Titre(_) => Defaut::new(em * 1.25, true, p.ink, 1.3),
            Genre::Code => Defaut::new(em * 0.85, false, p.lire, 1.45),
            Genre::Legende => Defaut::new((em * 0.84).max(13.0), false, p.dim, 1.4),
            _ => Defaut::new(em, false, p.lire, reg.interligne),
        };
        match b.genre {
            Genre::Citation => (d.dedans[3], d.barre) = (em * 1.2, 3.0),
            Genre::Puce(n, _) => d.marge_gauche = em * 1.5 * n as f32,
            Genre::Code => (d.dedans, d.fond, d.rond) = ([12.0, 14.0, 12.0, 14.0], Some(p.key), 8.0),
            _ => {}
        }
        // les marges en em suivent la taille du texte du bloc
        let taille = r.taille.map_or(d.taille, |t| t.px(em, rem, em));
        let marge = |m: Option<Long>| m.map(|m| m.px(taille, rem, l).clamp(0.0, 400.0));
        if let Some((avant, bas)) = precedent.replace((b.genre, marge(r.marges[2]))) {
            // entre deux blocs, la plus grande des marges demandées, sinon l'espace habituel
            ui.add_space(match (bas, marge(r.marges[0])) {
                (Some(a), Some(b)) => a.max(b),
                (Some(m), None) | (None, Some(m)) => m,
                (None, None) => match (avant, b.genre) {
                    (_, Genre::Titre(_)) => em * 1.7,
                    (Genre::Titre(_), _) => em * 0.6,
                    (Genre::Puce(..), Genre::Puce(..)) => em * 0.4,
                    (_, Genre::Legende) => em * 0.5,
                    _ => em * 1.15,
                },
            });
        }
        if let Some(i) = &b.image {
            let rond = r.rond.map_or(8.0, |v| v.px(em, rem, place.1).clamp(0.0, 400.0));
            // une image plus étroite que sa place se centre aussi avec « margin: auto »
            let etroite = i.taille.map_or(place.1, |t| t.0.min(place.1));
            let dx = match (r.marges[3], r.marges[1]) {
                (Some(Long::Auto), Some(Long::Auto)) => (place.1 - etroite) / 2.0,
                (Some(Long::Auto), _) => place.1 - etroite,
                _ => 0.0,
            };
            image(ui, p, imgs, i, place.0 + dx, place.1, rond, &mut s);
            continue;
        }
        let t = texte(ui, p, reg, fe, cible, d, &b.frags, x, l);
        if let Genre::Puce(_, numero) = b.genre {
            let gauche = t.boite.min.x;
            match numero {
                None => {
                    ui.painter().circle_filled(pos2(gauche - em * 0.75, t.premiere), em * 0.16, p.accent);
                }
                Some(n) => {
                    ui.painter().text(pos2(gauche - em * 0.4, t.premiere), egui::Align2::RIGHT_CENTER, n.to_string(), theme::mono(em * 0.8), p.accent_texte);
                }
            }
        }
        if let Some(u) = t.lien.filter(|_| t.clique) {
            s.clic = Some(u.to_owned());
        }
    }
    s
}
