//! Les flux trouvés sur un site : lequel ajouter, quand il y en a plusieurs.

use super::{Annulation, App, Choix, Message};
use crate::dessin;
use crate::f;
use crate::langue::tr;
use crate::modele::Flux;
use crate::reseau::Lu;
use crate::theme::{corps, rond, self, Pal};
use egui::{pos2, vec2, Align2, Color32, Context, Id, Pos2, Rect, ScrollArea, Sense, Stroke, UiBuilder};

pub struct Trouve {
    pub url: String,
    lu: Lu,
    coche: bool,
    /// Déjà dans la liste.
    present: bool,
}

impl App {
    pub(super) fn recoit_ajout(&mut self, ctx: &Context, numero: u64, r: Result<Vec<(String, Lu)>, String>) {
        let Some(a) = self.ajout.as_mut().filter(|a| a.numero == numero && a.cherche) else { return };
        a.cherche = false;
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                a.erreur = Some(e);
                return;
            }
        };
        let mut v: Vec<Trouve> = v.into_iter().map(|(url, lu)| Trouve { present: self.abos.contient(&url), url, lu, coche: false }).collect();
        if v.iter().all(|t| t.present) {
            a.erreur = Some(if v.len() == 1 { tr("Ce flux est déjà dans ta liste.") } else { tr("Tous les flux de ce site sont déjà dans ta liste.") }.into());
        } else if v.len() == 1 {
            self.ajoute(ctx, v);
        } else {
            if let Some(t) = v.iter_mut().find(|t| !t.present) {
                t.coche = true;
            }
            a.trouves = Some(v);
        }
    }

    fn ajoute(&mut self, ctx: &Context, v: Vec<Trouve>) {
        // ajouté depuis un dossier, il y reste
        let dossier = if let Choix::Dossier(d) = &self.choix { Some(d.clone()) } else { None };
        if let Some(d) = &dossier {
            self.reg.replies.remove(d);
        }
        let urls: Vec<String> = v.iter().map(|t| t.url.clone()).collect();
        for t in v {
            let f = Flux { ajoute: self.abos.date_ajout(&t.url), url: t.url, titre: t.lu.titre.clone(), dossier: dossier.clone() };
            self.abos.flux.push(f.clone());
            self.integre(&f, t.lu);
        }
        self.sale_abos = true;
        self.ajout = None;
        if let [u] = &urls[..] {
            self.choix = Choix::Flux(u.clone());
            self.dit(ctx, tr("Flux ajouté"));
        } else {
            let texte = f!("{} flux ajoutés", urls.len());
            self.message = Some(Message { texte, fin: ctx.input(|i| i.time) + 7.0, annule: Some(Annulation::Import(urls)) });
        }
    }

    pub(super) fn fenetre_trouves(&mut self, ctx: &Context, p: &Pal, ecran: Rect) {
        let Some(v) = self.ajout.as_mut().and_then(|a| a.trouves.as_mut()) else { return };
        let (mut ferme, mut valide) = (false, ctx.input(|i| i.key_pressed(egui::Key::Enter)) && ctx.memory(|m| m.focused()).is_none());
        egui::Area::new(Id::new("trouves-voile")).order(egui::Order::Middle).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let rep = ui.allocate_rect(ecran, Sense::click());
            ui.painter().rect_filled(ecran, 0.0, Color32::from_black_alpha(160));
            ferme = rep.clicked();
        });
        const H: f32 = 52.0;
        let vu = (v.len() as f32 * H).min(H * 6.5).min(ecran.height() - 220.0);
        let r = Rect::from_center_size(ecran.center(), vec2(520.0, 154.0 + vu));
        egui::Area::new(Id::new("trouves")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            ui.allocate_rect(r, Sense::click());
            ui.painter().rect(r, rond::PANNEAU, p.panel, Stroke::new(1.0_f32, p.line));
            ui.painter().text(r.min + vec2(24.0, 36.0), Align2::LEFT_CENTER, f!("{} flux trouvés", v.len()), theme::gras(corps::SECTION), p.ink);
            let z = Rect::from_min_size(r.min + vec2(14.0, 64.0), vec2(r.width() - 22.0, vu));
            let mut u = ui.new_child(UiBuilder::new().id_salt("trouves").max_rect(z));
            ScrollArea::vertical().id_salt("trouves").auto_shrink(false).show(&mut u, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for t in v.iter_mut() {
                    let (z, _) = ui.allocate_exact_size(vec2(r.width() - 34.0, H), Sense::hover());
                    let rep = dessin::bouton(ui, z, Id::new(("trouve", &t.url)), &t.lu.titre);
                    if rep.hovered() && !t.present {
                        ui.painter().rect_filled(z, 10.0, p.survol);
                    }
                    dessin::coche(ui, p, pos2(z.left() + 20.0, z.center().y), t.coche || t.present);
                    let encre = if t.present { p.dim } else { p.ink };
                    let n = t.lu.articles.len();
                    let compte = if t.present { tr("déjà ajouté").into() } else if n == 1 { tr("1 article").to_string() } else { f!("{} articles", n) };
                    let lc = dessin::largeur(ui, &compte, theme::sans(corps::COURANT));
                    ui.painter().text(pos2(z.right() - 12.0, z.top() + 17.0), Align2::RIGHT_CENTER, compte, theme::sans(corps::COURANT), p.dim);
                    let g = dessin::texte(ui, &t.lu.titre, theme::sans(corps::TEXTE), encre, z.width() - 68.0 - lc, 1);
                    ui.painter().galley(pos2(z.left() + 42.0, z.top() + 7.0), g, encre);
                    let adresse = t.url.split_once("://").map_or(t.url.as_str(), |(_, a)| a);
                    let g = dessin::texte(ui, adresse, theme::sans(corps::COURANT), p.dim, z.width() - 56.0, 1);
                    ui.painter().galley(pos2(z.left() + 42.0, z.top() + 28.0), g, p.dim);
                    dessin::contour_focus(ui, p, &rep, 10.0);
                    if rep.clicked() && !t.present {
                        t.coche = !t.coche;
                    }
                }
            });
            let n = v.iter().filter(|t| t.coche).count();
            let mot = if n > 1 { f!("Ajouter les {}", n) } else { tr("Ajouter").into() };
            let l = dessin::largeur(ui, &mot, theme::sans(corps::TEXTE)) + 36.0;
            let z = Rect::from_min_size(pos2(r.right() - 24.0 - l, r.bottom() - 56.0), vec2(l, 36.0));
            let non = Rect::from_min_size(pos2(z.left() - 100.0, z.top()), vec2(92.0, 36.0));
            ferme |= dessin::pilule_dans(ui, p, non, Id::new("trouves-non"), tr("Annuler"), theme::sans(corps::TEXTE), false, true).clicked();
            let rep = dessin::bouton(ui, z, Id::new("trouves-oui"), &mot);
            ui.painter().rect_filled(z, 18.0, if n > 0 { p.accent } else { p.accent.gamma_multiply(0.5) });
            ui.painter().text(z.center(), Align2::CENTER_CENTER, &mot, theme::sans(corps::TEXTE), p.sur_accent);
            dessin::contour_focus(ui, p, &rep, 19.0);
            valide = (valide || rep.clicked()) && n > 0;
        });
        if ferme {
            self.ajout = None;
        } else if valide {
            let choisis = self.ajout.take().and_then(|a| a.trouves).unwrap_or_default().into_iter().filter(|t| t.coche).collect();
            self.ajoute(ctx, choisis);
        }
    }
}
