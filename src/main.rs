#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod complet;
mod copies;
mod css;
mod dessin;
#[cfg(debug_assertions)]
mod essai;
mod formats;
mod fusion;
mod icone;
mod images;
mod langue;
mod lecture;
mod maj;
mod masque;
mod modele;
mod note;
mod opml;
mod recherche;
mod reseau;
mod son;
mod suivi;
mod synchro;
mod systeme;
mod texte;
mod textes;
mod theme;

fn main() -> eframe::Result<()> {
    if maj::remplace_si_demande() {
        return Ok(());
    }
    let mut coffre = modele::Coffre::ouvre();
    let reg = coffre.reglages();
    langue::choisit(reg.langue);
    if !coffre.reserve() {
        rfd::MessageDialog::new().set_title("Oto Reader").set_description(langue::tr("Oto Reader est déjà ouvert.")).show();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oto Reader")
            .with_app_id("dotreader")
            .with_icon(systeme::icone())
            .with_inner_size(reg.fenetre)
            .with_min_inner_size([1000.0, 600.0])
            .with_decorations(false)
            .with_resizable(true),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Oto Reader", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, coffre, reg)))))
}
