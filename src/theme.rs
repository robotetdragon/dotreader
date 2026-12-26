//! Couleurs et polices. Les palettes partent de celles d'Oto Player.

use crate::modele::{Police, Theme};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};

/// Corps de texte communs à Oto Player et Oto Reader (voir Oto Design, dans docs/interface.md).
pub mod corps {
    /// Étiquettes des molettes, en capitales mono.
    pub const ETIQUETTE: f32 = 11.0;
    /// Texte secondaire et compteurs.
    pub const NOTE: f32 = 12.0;
    /// Texte courant des listes et des explications.
    pub const COURANT: f32 = 14.0;
    /// Boutons, réglages, noms des flux.
    pub const TEXTE: f32 = 15.0;
    pub const SECTION: f32 = 20.0;
    pub const PAGE: f32 = 28.0;
}

/// Arrondis communs. Une pilule prend la moitié de sa hauteur.
pub mod rond {
    /// Case à cocher.
    pub const CASE: f32 = 5.0;
    /// Vignettes, entrées de menu.
    pub const PETIT: f32 = 6.0;
    /// Lignes de liste, champs, petites touches.
    pub const MOYEN: f32 = 9.0;
    /// Écran, panneaux et fenêtres.
    pub const PANNEAU: f32 = 14.0;
}

/// Épaisseur des icônes en traits.
pub const TRAIT: f32 = 1.6;

#[derive(Clone, Copy)]
pub struct Pal {
    pub sombre: bool,
    pub body: Color32,
    pub panel: Color32,
    pub key: Color32,
    pub ombre: Color32,
    pub survol: Color32,
    pub ink: Color32,
    pub lire: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    /// Accent assez contrasté pour écrire avec.
    pub accent_texte: Color32,
    pub sur_accent: Color32,
    /// Pièces sombres (molette crantée, sélecteur), leur creux et le repère posé dessus.
    pub noir: Color32,
    pub trou: Color32,
    pub repere: Color32,
}

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const SOMBRE: Pal = Pal {
    sombre: true,
    body: hex(0x000000),
    panel: hex(0x0B0B0B),
    key: hex(0x1A1A1A),
    ombre: hex(0x000000),
    survol: hex(0x2A2A2A),
    ink: hex(0xF4F4F4),
    lire: hex(0xD6D6D3),
    dim: hex(0x8A8A8A),
    line: hex(0x262626),
    accent: hex(0xFF6B52),
    accent_texte: hex(0xFF6B52),
    sur_accent: hex(0x111111),
    noir: hex(0x2E2E2C),
    trou: hex(0x6A6A68),
    repere: hex(0xF4F4F4),
};

const CLAIR: Pal = Pal {
    sombre: false,
    body: hex(0xE9E9E6),
    panel: hex(0xF4F4F1),
    key: hex(0xFAFAF8),
    ombre: hex(0xC4C4BF),
    survol: hex(0xE2E2DE),
    ink: hex(0x141414),
    lire: hex(0x2A2A28),
    dim: hex(0x66665F),
    line: hex(0xD2D2CD),
    accent: hex(0xFF4F00),
    accent_texte: hex(0xB53800),
    sur_accent: hex(0x111111),
    noir: hex(0x242422),
    trou: hex(0x3A3A38),
    repere: hex(0xFAFAF8),
};

pub fn palette(t: Theme) -> Pal {
    match t {
        Theme::Sombre => SOMBRE,
        Theme::Clair => CLAIR,
    }
}

pub fn sans(t: f32) -> FontId {
    FontId::new(t, FontFamily::Proportional)
}
pub fn gras(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("barlow-gras".into()))
}
pub fn mono(t: f32) -> FontId {
    FontId::new(t, FontFamily::Monospace)
}

/// Police de l'article, normale ou grasse.
pub fn lecture(p: Police, g: bool, t: f32) -> FontId {
    match (p, g) {
        (Police::Technique, false) => sans(t),
        (Police::Technique, true) => gras(t),
        (Police::Livre, g) => FontId::new(t, FontFamily::Name(if g { "livre-gras" } else { "livre" }.into())),
        (Police::Lisible, g) => FontId::new(t, FontFamily::Name(if g { "lisible-gras" } else { "lisible" }.into())),
    }
}

pub fn installe_polices(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let embarquees: [(&str, &'static [u8]); 7] = [
        ("barlow", include_bytes!("../polices/Barlow-Medium.ttf")),
        ("barlow-gras", include_bytes!("../polices/Barlow-SemiBold.ttf")),
        ("livre", include_bytes!("../polices/Literata-Regular.ttf")),
        ("livre-gras", include_bytes!("../polices/Literata-SemiBold.ttf")),
        ("lisible", include_bytes!("../polices/AtkinsonHyperlegible-Regular.ttf")),
        ("lisible-gras", include_bytes!("../polices/AtkinsonHyperlegible-Bold.ttf")),
        ("plex", include_bytes!("../polices/IBMPlexMono-Regular.ttf")),
    ];
    for (n, d) in embarquees {
        f.font_data.insert(n.into(), FontData::from_static(d));
    }
    // Repli du système pour les symboles et les titres japonais, chinois ou coréens.
    let systeme = [
        r"C:\Windows\Fonts\segoeui.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        r"C:\Windows\Fonts\seguisym.ttf",
        r"C:\Windows\Fonts\msyh.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    let mut repli = f.families[&FontFamily::Proportional].clone();
    for (i, chemin) in systeme.iter().enumerate() {
        if let Ok(o) = std::fs::read(chemin) {
            let n = format!("systeme{i}");
            f.font_data.insert(n.clone(), FontData::from_owned(o));
            repli.push(n);
        }
    }
    let avec = |n: &str| std::iter::once(n.to_string()).chain(repli.iter().cloned()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, avec("barlow"));
    f.families.insert(FontFamily::Monospace, avec("plex"));
    for n in ["barlow-gras", "livre", "livre-gras", "lisible", "lisible-gras"] {
        f.families.insert(FontFamily::Name(n.into()), avec(n));
    }
    ctx.set_fonts(f);
}

pub fn applique(ctx: &egui::Context, p: &Pal) {
    let mut v = if p.sombre { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.body;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.body;
    v.override_text_color = Some(p.ink);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    v.window_stroke = egui::Stroke::new(1.0_f32, p.line);
    v.window_rounding = rond::PANNEAU.into();
    v.text_cursor.stroke = egui::Stroke::new(2.0_f32, p.accent);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.rounding = rond::MOYEN.into();
        w.fg_stroke.color = p.ink;
        w.bg_stroke = egui::Stroke::new(1.0_f32, p.line);
    }
    // barre de défilement : seulement au survol
    v.widgets.inactive.bg_fill = p.line;
    v.widgets.hovered.bg_fill = p.dim;
    v.widgets.active.bg_fill = p.dim;
    // egui garde un style par thème : on règle les deux, sinon l'espacement change avec le thème
    let t = if p.sombre { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(t);
    ctx.set_visuals_of(t, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::Vec2::ZERO;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.interaction.tooltip_delay = 0.4;
    });
}
