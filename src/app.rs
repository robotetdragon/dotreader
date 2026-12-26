//! La fenêtre : barre de titre, flux, liste, lecture, et toute la logique de l'appli.

mod liaison;
mod trouves;

use crate::complet;
use crate::copies::{self, Info};
use crate::dessin::{self, Signe, Ton};
use crate::images::{self, Etat, Images};
use crate::maj;
use crate::masque;
use crate::modele::{self, Abonnements, Article, Coffre, Densite, Flux, Police, Reglages, Theme};
use crate::recherche;
use crate::reseau::{self, Lu};
use crate::note;
use crate::opml;
use crate::suivi::{self, Sante, Suivis};
use crate::texte::{self, Bloc};
use crate::synchro::Service;
use crate::theme::{corps, rond, self, Pal};
use crate::langue::{self, erreur, tr, Langue};
use crate::{css, f, lecture, son, systeme};
use chrono::{DateTime, Datelike, Local, Timelike};
use egui::{pos2, vec2, Align2, Color32, Context, CursorIcon, Id, Key, Pos2, Rect, ResizeDirection, ScrollArea, Sense, Stroke, Ui, UiBuilder, ViewportCommand};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Hauteur de la zone qui fait apparaître les touches.
/// Délai avant de retenter une écriture qui a échoué (fichier tenu par un antivirus…).
const REESSAI: Duration = Duration::from_secs(10);
const ZONE_TOUCHES: f32 = 76.0;
const DELAI_TOUCHES: f64 = 0.35;
const HAUT_TOUCHES: f32 = 62.0;

enum Msg {
    Flux(String, Result<Lu, String>),
    /// Les flux trouvés à une adresse.
    Ajout(u64, Result<Vec<(String, Lu)>, String>),
    /// Texte complet d'un article, ou rien de mieux que le flux.
    Complet(String, Result<Option<String>, String>),
    /// Flux lus dans un fichier OPML. `None` : fenêtre fermée sans choisir.
    Import(Option<Result<Vec<opml::Entree>, String>>),
    /// Liste des flux écrite dans un fichier.
    Export(Option<Result<(), String>>),
    /// Dossier choisi pour les copies de sécurité.
    Dossier(Option<PathBuf>),
    /// Dossier choisi pour les notes, et l'article à y exporter ensuite.
    Notes(Option<PathBuf>, Option<String>),
    Synchro(liaison::Retour),
    Connexion(Arc<AtomicBool>, Result<(crate::synchro::Compte, String), String>),
    /// Contenu du fichier choisi comme clé Google.
    CleGoogle(Option<Vec<u8>>),
    Version(maj::Neuve),
    MisAJour(Result<maj::Pret, String>),
}

/// Une nouvelle version, et où en est son installation.
struct Maj {
    neuve: maj::Neuve,
    en_cours: bool,
}

/// Où en est le texte complet d'un article, pour cette session.
enum Complet {
    EnCours,
    Rien,
    Echec(String),
}

/// Ce que demande le bouton sous l'article.
enum Pied {
    Charge,
    Complet,
    DuFlux,
}

/// Ce qu'affiche le panneau de droite.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Lecture,
    Reglages,
    Flux,
}

/// Ce que demandent les boutons des réglages.
/// Les flux montrés par « Gérer les flux ».
#[derive(Clone, Copy, PartialEq)]
enum Filtre {
    Tous,
    EnPanne,
    Morts,
}

enum Geste {
    Copier,
    Choisir,
    ParDefaut,
    Notes,
    Demander(PathBuf),
    Restaurer(PathBuf),
    Relier(Service),
    Delier,
    Synchroniser,
}

#[derive(Clone, PartialEq)]
enum Choix {
    Tous,
    Sauvegardes,
    Flux(String),
    Dossier(String),
}

#[derive(Default)]
struct Ajout {
    saisie: String,
    erreur: Option<String>,
    cherche: bool,
    numero: u64,
    debut: bool,
    /// Plusieurs flux sur ce site : à choisir.
    trouves: Option<Vec<trouves::Trouve>>,
}

/// Le champ des règles CSS, ce qui n'y est pas compris, et un aperçu.
fn champ_css(ui: &mut Ui, p: &Pal, reg: &mut Reglages, feuille: &mut css::Feuille, images: &mut Images, x: f32, l: f32) {
    let dispo = ui.available_width();
    // une ligne longue en prend plusieurs
    let lignes = reg.css.lines().map(|l| l.chars().count() / 70 + 1).sum::<usize>().clamp(7, 18) as f32;
    let (z, _) = ui.allocate_exact_size(vec2(dispo, lignes * 19.0 + 26.0), Sense::hover());
    let c = Rect::from_min_size(z.min + vec2(x, 0.0), vec2(l, z.height()));
    ui.painter().rect(c, rond::MOYEN, p.key, Stroke::new(1.0_f32, p.line));
    let dedans = c.shrink2(vec2(14.0, 12.0));
    let mut u = ui.new_child(UiBuilder::new().id_salt("css").max_rect(dedans));
    ScrollArea::vertical().id_salt("css").auto_shrink(false).show(&mut u, |ui| {
        let champ = egui::TextEdit::multiline(&mut reg.css)
            .id(Id::new("css"))
            .hint_text(egui::RichText::new("h2 { color: #ff6b52; }\na { text-decoration: none; }").color(p.dim))
            .font(theme::mono(corps::COURANT))
            .text_color(p.ink)
            .char_limit(20_000)
            .desired_width(f32::INFINITY)
            .min_size(dedans.size())
            .margin(egui::Margin::ZERO)
            .frame(false);
        ui.add(champ);
    });
    feuille.suit(&reg.css, p.sombre);
    ui.add_space(8.0);
    let mut note = |t: &str, c: Color32| {
        let g = dessin::texte(ui, t, theme::sans(corps::COURANT), c, l, 3);
        let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 6.0), Sense::hover());
        ui.painter().galley(z.min + vec2(x, 0.0), g, c);
    };
    note(tr("Éléments : article, h1 à h6, p, a, strong, em, code, pre, blockquote, li, img, figcaption. Couleurs, tailles, marges, bords et alignement."), p.dim);
    if !feuille.ignores.is_empty() {
        note(&f!("Sans effet ici : {}", feuille.ignores.join(" · ")), p.accent_texte);
    }
    if reg.css.trim().is_empty() {
        ui.add_space(8.0);
        return;
    }
    // aperçu : les mêmes fonctions que l'article, sur un texte court
    ui.add_space(8.0);
    let frag = |t: &str| texte::Frag { texte: t.into(), ..Default::default() };
    let bloc = |genre, frags| Bloc { genre, frags, image: None };
    let blocs = [
        bloc(texte::Genre::Titre(2), vec![frag(tr("Un intertitre"))]),
        bloc(
            texte::Genre::Para,
            vec![
                frag(tr("Un paragraphe avec")),
                frag(" "),
                texte::Frag { lien: Some(String::new()), ..frag(tr("un lien")) },
                frag(", "),
                texte::Frag { gras: true, ..frag(tr("du gras")) },
                frag(", "),
                texte::Frag { ital: true, ..frag(tr("de l’italique")) },
                frag(", "),
                texte::Frag { code: true, ..frag("code") },
                frag("."),
            ],
        ),
        bloc(texte::Genre::Citation, vec![frag(tr("Une citation, pour voir."))]),
        bloc(texte::Genre::Puce(1, None), vec![frag(tr("Un élément de liste"))]),
    ];
    let fond = ui.painter().add(egui::Shape::Noop);
    let haut = ui.cursor().top();
    ui.add_space(20.0);
    let li = feuille.largeur(reg.taille, l - 40.0, l - 40.0).min(l - 40.0);
    lecture::titre(ui, p, reg, feuille, tr("Aperçu"), x + 20.0, li);
    ui.add_space(8.0);
    lecture::article(ui, p, reg, feuille, &blocs, images, false, x + 20.0, li);
    ui.add_space(20.0);
    let r = Rect::from_min_max(pos2(z.left() + x, haut), pos2(z.left() + x + l, ui.cursor().top()));
    ui.painter().set(fond, egui::Shape::rect_stroke(r, 8.0, Stroke::new(1.0_f32, p.line)));
    ui.add_space(20.0);
}

/// Fenêtre « Ranger » : le flux, et le nom du dossier à créer.
struct Rangement {
    url: String,
    saisie: String,
    debut: bool,
}

/// Ce que le bouton « Annuler » d'un message peut défaire.
enum Annulation {
    Flux(Retire),
    /// Article retiré de « À lire plus tard ».
    PlusTard(String),
    /// Articles passés en lu d'un coup, par un long défilement ou « Tout marquer lu ».
    Lus(Vec<String>),
    /// Adresses ajoutées par un import.
    Import(Vec<String>),
    /// Rangement d'avant la suppression d'un dossier : adresse et dossier de chaque flux.
    Dossier(Vec<(String, Option<String>)>),
}

/// De quoi annuler la suppression d'un flux.
struct Retire {
    place: usize,
    flux: Flux,
    articles: Vec<Article>,
}

struct Message {
    texte: String,
    fin: f64,
    annule: Option<Annulation>,
}

pub struct App {
    coffre: Coffre,
    abos: Abonnements,
    articles: Vec<Article>,
    reg: Reglages,
    client: Result<reqwest::blocking::Client, String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    en_cours: HashSet<String>,
    erreurs: HashMap<String, String>,
    derniere: Option<DateTime<Local>>,
    prochaine: Instant,

    choix: Choix,
    sel: Option<String>,
    blocs: Vec<Bloc>,
    /// Le flux ne donne qu'un extrait de l'article ouvert.
    extrait: bool,
    complets: HashMap<String, Complet>,
    /// L'utilisateur préfère le texte du flux pour l'article ouvert.
    du_flux: bool,
    ouvert: Instant,
    images: Images,
    /// Règles CSS des réglages, prêtes à servir.
    feuille: css::Feuille,
    vignettes: Images,
    suivis: Suivis,
    montre_sel: bool,
    /// Articles déjà lus quand la liste a été ouverte. Ceux lus depuis restent en place, grisés :
    /// la liste ne bouge pas sous la souris.
    caches: HashSet<String>,
    /// Articles remis en non lu pendant cette séance : le défilement ne les reprend pas.
    tenus: HashSet<String>,
    /// Articles marqués par le défilement en cours, et l'heure du dernier.
    defiles: (Vec<String>, f64),
    liste_en_haut: bool,

    page: Page,
    filtre: Filtre,
    /// Articles dont le titre contient un mot masqué. `None` : à recalculer.
    masques: Option<HashSet<String>>,
    mot_saisi: String,
    /// Flux ou dossier en cours de renommage : adresse ou `cle_dossier`, nom saisi, focus à donner.
    renomme: Option<(String, String, bool)>,
    tiroir: bool,
    /// Menu de la colonne des flux ouvert.
    menu: bool,
    seul: bool,
    touches_vues: f64,
    /// La souris tient une molette : la molette de la souris la tourne au lieu de faire défiler.
    sur_molette: bool,
    /// Crans faits par la molette des articles, et l'heure du dernier.
    tours: (i32, f64),
    touches: bool,
    offset: f32,
    course: f32,
    hauteur: f32,
    pousse: Pousse,
    cible: Option<f32>,
    /// Correction du défilement quand une image arrive au-dessus du texte lu.
    saut: Option<f32>,

    /// Copies affichées dans les réglages, relues à l'ouverture de la page.
    copies: Option<Vec<Info>>,
    /// Copie dont la restauration attend une confirmation.
    a_confirmer: Option<PathBuf>,
    /// Une fenêtre de fichiers du système est ouverte.
    dialogue: bool,

    ajout: Option<Ajout>,
    rangement: Option<Rangement>,
    /// Article à exporter dès que son texte complet est là.
    a_exporter: Option<String>,
    numero_ajout: u64,
    message: Option<Message>,
    lien: liaison::Lien,

    maj: Option<Maj>,
    sale_abos: bool,
    sale_articles: bool,
    sale_reg: bool,
    sale_suivis: bool,
    ecriture: Option<Instant>,
    #[cfg(debug_assertions)]
    essai: Option<crate::essai::Essai>,
}

/// Hauteur d'une rangée de commandes du tiroir de confort.
const RANGEE: f32 = 116.0;

fn par_rang(largeur: f32) -> usize {
    if largeur < 560.0 { 2 } else { 4 }
}

fn haut_confort(largeur: f32) -> f32 {
    (4 / par_rang(largeur)) as f32 * RANGEE + 42.0
}

/// Position d'une valeur sur une molette qui va de `min` en `min` + `pas`.
fn rang(v: f32, min: f32, pas: f32) -> usize {
    ((v - min) / pas).round().max(0.0) as usize
}

/// Un nombre à deux décimales au plus, avec la virgule sauf en anglais.
fn nombre(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.strip_suffix('0').unwrap_or(&s);
    if langue::courante() == Langue::En { s.into() } else { s.replace('.', ",") }
}

fn heure(d: DateTime<Local>) -> String {
    format!("{:02}:{:02}", d.hour(), d.minute())
}

fn date_longue(t: i64) -> String {
    const MOIS: [&str; 12] =
        ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let Some(d) = DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&Local)) else { return String::new() };
    let jour = if d.day() == 1 { tr("1er").into() } else { d.day().to_string() };
    let mois = tr(MOIS[d.month0() as usize]);
    if d.year() == Local::now().year() {
        f!("{} {} à {}", jour, mois, heure(d))
    } else {
        f!("{} {} {} à {}", jour, mois, d.year(), heure(d))
    }
}

fn age(t: i64, maintenant: i64) -> String {
    let s = (maintenant - t).max(0);
    match s {
        0..=59 => "1 min".into(),
        60..=3599 => f!("{} min", s / 60),
        3600..=86_399 => f!("{} h", s / 3600),
        _ => f!("{} j", s / 86_400),
    }
}

/// Pause qui sépare deux gestes de molette, en secondes.
const PAUSE_MOLETTE: f32 = 0.2;

/// Continuer de défiler au bout d'un article mène au suivant. Le geste doit commencer au bout :
/// l'élan qui y arrive s'y arrête, pour ne pas sauter la fin du texte.
struct Pousse {
    /// Temps sans molette.
    calme: f32,
    au_bout: bool,
    total: f32,
    /// Temps pendant lequel l'élan du geste est encore ignoré dans l'article qu'il a ouvert.
    gel: f32,
}

impl Default for Pousse {
    fn default() -> Self {
        Self { calme: PAUSE_MOLETTE, au_bout: false, total: 0.0, gel: 0.0 }
    }
}

impl Pousse {
    /// `dt` : durée de l'image. Une image lente ne doit pas passer pour une pause.
    fn avance(&mut self, dt: f32) {
        let dt = dt.min(0.04);
        self.calme = (self.calme + dt).min(PAUSE_MOLETTE);
        self.gel = if self.en_pause() { 0.0 } else { (self.gel - dt).max(0.0) };
    }

    fn en_pause(&self) -> bool {
        self.calme >= PAUSE_MOLETTE
    }

    /// `bas` : défilement vers le bas pendant cette image. Vrai quand il faut passer au suivant.
    fn suit(&mut self, bas: f32, au_bout: bool) -> bool {
        if bas == 0.0 {
            return false;
        }
        if self.en_pause() {
            (self.au_bout, self.total) = (au_bout, 0.0);
        }
        self.calme = 0.0;
        self.total = (self.total + bas).max(0.0);
        let passe = self.au_bout && self.total > 30.0;
        if passe {
            (self.au_bout, self.gel) = (false, 0.6);
        }
        passe
    }
}

/// Les articles qu'un défilement vient de faire sortir par le haut de la liste, d'après leur bord bas.
/// Arrivé au bout, les derniers comptent aussi.
fn depasses(bas: &[(usize, f32)], avant: f32, apres: f32, fin: f32) -> Vec<usize> {
    if apres <= avant {
        return vec![];
    }
    let limite = if apres >= fin - 1.0 { f32::INFINITY } else { apres };
    bas.iter().filter(|(_, b)| *b > avant && *b <= limite).map(|(i, _)| *i).collect()
}

/// Distingue un dossier d'une adresse de flux.
fn cle_dossier(nom: &str) -> String {
    format!("dossier:{nom}")
}

/// Champ de renommage d'une ligne. `Some(true)` : enregistrer, `Some(false)` : abandonner.
fn champ_nom(ui: &mut Ui, p: &Pal, z: Rect, id: Id, nom: &mut String, debut: &mut bool) -> Option<bool> {
    let (mut d, y, mut r) = (z.right(), z.center().y, None);
    for (t, oui) in [(tr("Enregistrer"), true), (tr("Annuler"), false)] {
        let l = dessin::largeur(ui, t, theme::sans(corps::COURANT)) + 26.0;
        let b = Rect::from_min_size(pos2(d - l, y - 15.0), vec2(l, 30.0));
        d -= l + 6.0;
        if dessin::pilule_dans(ui, p, b, id.with(t), t, theme::sans(corps::COURANT), oui, true).clicked() {
            r = Some(oui);
        }
    }
    let c = Rect::from_min_max(pos2(z.left(), y - 18.0), pos2(d - 8.0, y + 18.0));
    ui.painter().rect(c, rond::MOYEN, p.key, Stroke::new(1.0_f32, p.accent));
    let champ = egui::TextEdit::singleline(nom).id(id.with("nom")).font(theme::sans(corps::TEXTE)).text_color(p.ink).frame(false).char_limit(80);
    // un `ui` à part : `put` avancerait la liste
    let z = c.shrink2(vec2(12.0, 7.0));
    let rep = ui.new_child(UiBuilder::new().max_rect(z)).put(z, champ);
    if std::mem::take(debut) {
        rep.request_focus();
    }
    if rep.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        r = Some(true);
    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
        r = Some(false);
    }
    r
}

fn enfant(ui: &mut Ui, r: Rect, sel: &str) -> Ui {
    let mut u = ui.new_child(UiBuilder::new().id_salt(sel).max_rect(r));
    u.set_clip_rect(r.intersect(ui.clip_rect()));
    u
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, coffre: Coffre, reg: Reglages) -> Self {
        theme::installe_polices(&cc.egui_ctx);
        theme::applique(&cc.egui_ctx, &theme::palette(reg.theme));
        systeme::arrondit(cc);
        let (tx, rx) = channel();
        let (abos, illisible) = coffre.abonnements();
        let client = reseau::client();
        let articles = coffre.articles();
        let mut a = Self {
            abos,
            articles,
            images: Images::new(client.clone().ok(), coffre.images(), &cc.egui_ctx, false),
            vignettes: Images::new(client.clone().ok(), coffre.images(), &cc.egui_ctx, true),
            suivis: coffre.suivis(),
            coffre,
            reg,
            client,
            tx,
            rx,
            en_cours: HashSet::new(),
            erreurs: HashMap::new(),
            derniere: None,
            prochaine: Instant::now(),
            choix: Choix::Tous,
            sel: None,
            blocs: vec![],
            extrait: false,
            complets: HashMap::new(),
            du_flux: false,
            ouvert: Instant::now(),
            montre_sel: false,
            caches: HashSet::new(),
            tenus: HashSet::new(),
            defiles: (vec![], 0.0),
            liste_en_haut: false,
            page: Page::Lecture,
            filtre: Filtre::Tous,
            masques: None,
            mot_saisi: String::new(),
            renomme: None,
            tiroir: false,
            menu: false,
            seul: false,
            touches_vues: -10.0, sur_molette: false, tours: (0, 0.0),
            touches: false,
            offset: 0.0,
            course: 0.0,
            pousse: Pousse::default(),
            hauteur: 0.0,
            cible: None,
            saut: None,
            copies: None,
            a_confirmer: None,
            dialogue: false,
            ajout: None,
            rangement: None,
            a_exporter: None,
            numero_ajout: 0,
            message: None,
            lien: Default::default(),
            maj: None,
            sale_abos: false,
            sale_articles: false,
            feuille: Default::default(),
            sale_reg: false,
            sale_suivis: false,
            ecriture: None,
            #[cfg(debug_assertions)]
            essai: crate::essai::Essai::depuis_env(),
        };
        if illisible {
            a.repare(&cc.egui_ctx);
        } else if a.coffre.existe() {
            // sans nos abonnements, l'état commun ferait croire que tout a été retiré ici
            a.lien.commun = a.coffre.commun();
        }
        a.range_lus();
        a.actualise(&cc.egui_ctx);
        a.cherche_version(&cc.egui_ctx);
        a
    }

    // ---- nouvelle version ----

    /// Au démarrage seulement : le résultat de la mise à jour qui vient d'avoir lieu, puis la recherche d'une autre.
    fn cherche_version(&mut self, ctx: &Context) {
        let texte = match std::env::args().nth(1).as_deref() {
            Some(maj::FAITE) => Some(f!("Oto Reader {} est installé", env!("CARGO_PKG_VERSION"))),
            Some(maj::RATEE) => Some(tr("La mise à jour n’a pas été installée").into()),
            _ => None,
        };
        if let Some(texte) = texte {
            self.message = Some(Message { texte, fin: 10.0, annule: None });
        }
        if !maj::possible() {
            return;
        }
        let Some(c) = self.client.clone().ok().filter(|_| self.reg.cherche_versions) else { return };
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            maj::menage();
            if let Some(n) = maj::cherche(&c) {
                let _ = tx.send(Msg::Version(n));
                ctx.request_repaint();
            }
        });
    }

    fn met_a_jour(&mut self, ctx: &Context) {
        let (Some(m), Ok(c)) = (&mut self.maj, self.client.clone()) else { return };
        if std::mem::replace(&mut m.en_cours, true) {
            return;
        }
        let (n, tx, ctx) = (m.neuve.clone(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::MisAJour(maj::telecharge(&c, &n)));
            ctx.request_repaint();
        });
    }

    // ---- logique ----

    /// Retire de la liste les articles lus, sauf celui qui est ouvert, et revient en haut.
    fn range_lus(&mut self) {
        if !self.reg.montre_lus {
            self.caches = self.abos.lus.keys().filter(|id| self.sel.as_ref() != Some(*id)).cloned().collect();
            self.liste_en_haut = true;
        }
    }

    fn actualise(&mut self, ctx: &Context) {
        self.copie_du_jour(ctx);
        self.menage();
        self.vignettes.oublie_ratees();
        self.prochaine = Instant::now() + Duration::from_secs(self.reg.minutes as u64 * 60);
        let urls: VecDeque<String> = self.abos.flux.iter().map(|f| f.url.clone()).filter(|u| !self.en_cours.contains(u)).collect();
        self.telecharge(ctx, urls);
        let presents = self.articles.iter().map(|a| a.id.clone()).collect();
        self.sale_abos |= liaison::oublie(&mut self.abos, &presents);
        self.synchronise(ctx);
    }

    /// Garde le cache d'images à une taille raisonnable, sans toucher aux articles à lire plus tard.
    fn menage(&self) {
        let gardes: Vec<Article> = self.articles.iter().filter(|a| self.abos.sauvegardes.contains(&a.id)).cloned().collect();
        let dossier = self.coffre.images();
        std::thread::spawn(move || {
            let images = gardes.iter().flat_map(|a| texte::images(&Self::blocs_de(a, false)));
            let urls: Vec<String> = images.chain(gardes.iter().filter_map(|a| a.image.clone())).collect();
            images::menage(&dossier, &urls);
        });
    }

    fn dossier_copies(&self) -> PathBuf {
        self.reg.copies.clone().unwrap_or_else(|| self.coffre.copies())
    }

    /// Une copie par jour, dès qu'il y a quelque chose à protéger.
    fn copie_du_jour(&mut self, ctx: &Context) {
        if self.coffre.existe() && copies::a_faire(&self.dossier_copies(), &copies::machine()) {
            if let Err(e) = self.copie() {
                self.dit_longtemps(ctx, erreur(&e));
            }
        }
    }

    fn copie(&mut self) -> Result<(), String> {
        let d = self.dossier_copies();
        // un dossier choisi qui a disparu (clé USB, partage) ne doit pas être recréé ailleurs
        if self.reg.copies.is_some() && !d.is_dir() {
            return Err(tr("Copie impossible : le dossier choisi est introuvable").into());
        }
        self.copies = None;
        copies::cree(&d, &copies::machine(), &self.abos, &self.articles, &self.reg).map_err(|_| tr("Copie de sécurité impossible").into())
    }

    /// Le fichier des abonnements était abîmé : on reprend la dernière copie lisible.
    fn repare(&mut self, ctx: &Context) {
        let copie = copies::liste(&self.dossier_copies()).into_iter().find_map(|i| copies::lit(&i.chemin));
        let t = match copie {
            Some(c) => {
                let t = f!("Données reprises du {}", date_longue(c.date));
                copies::restaure(&mut self.abos, &mut self.articles, c);
        self.masques = None;
                self.sale_abos = true;
                self.sale_articles = true;
                t
            }
            None => tr("Fichier abîmé, retour aux flux de départ").into(),
        };
        self.dit_longtemps(ctx, t);
    }

    fn geste(&mut self, ctx: &Context, g: Geste) {
        if !matches!(g, Geste::Demander(_)) {
            self.a_confirmer = None;
        }
        match g {
            Geste::Copier => match self.copie() {
                Ok(()) => self.dit(ctx, tr("Copie de sécurité créée")),
                Err(e) => self.dit_longtemps(ctx, erreur(&e)),
            },
            Geste::Choisir => {
                if std::mem::replace(&mut self.dialogue, true) {
                    return;
                }
                let (tx, ctx) = (self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let d = rfd::FileDialog::new().set_title(tr("Dossier des copies de sécurité")).pick_folder();
                    let _ = tx.send(Msg::Dossier(d));
                    ctx.request_repaint();
                });
            }
            Geste::Notes => self.choisit_notes(ctx, None),
            Geste::ParDefaut => self.change_dossier(ctx, None),
            Geste::Demander(c) => self.a_confirmer = Some(c),
            Geste::Restaurer(c) => self.restaure(ctx, c),
            Geste::Relier(s) => self.relie(s),
            Geste::Delier => self.delie(ctx),
            Geste::Synchroniser => self.synchronise(ctx),
        }
    }

    fn change_dossier(&mut self, ctx: &Context, d: Option<PathBuf>) {
        self.reg.copies = d;
        self.sale_reg = true;
        self.copies = None;
        self.copie_du_jour(ctx);
    }

    fn restaure(&mut self, ctx: &Context, chemin: PathBuf) {
        let Some(c) = copies::lit(&chemin) else {
            self.dit_longtemps(ctx, tr("Cette copie est illisible").into());
            return;
        };
        // l'état actuel est copié d'abord : une restauration se défait
        if let Err(e) = self.copie() {
            self.dit_longtemps(ctx, erreur(&e));
            return;
        }
        let t = f!("Copie du {} restaurée", date_longue(c.date));
        self.reg = Reglages { fenetre: self.reg.fenetre, copies: self.reg.copies.clone(), notes: self.reg.notes.clone(), synchro: self.reg.synchro.clone(), ..c.reglages.clone().borne() };
        langue::choisit(self.reg.langue);
        copies::restaure(&mut self.abos, &mut self.articles, c);
        self.masques = None;
        theme::applique(ctx, &theme::palette(self.reg.theme));
        self.erreurs.clear();
        self.choix = Choix::Tous;
        self.sel = None;
        self.range_lus();
        self.sale_abos = true;
        self.sale_articles = true;
        self.sale_reg = true;
        self.dit_longtemps(ctx, t);
        self.actualise(ctx);
    }

    fn telecharge(&mut self, ctx: &Context, urls: VecDeque<String>) {
        let client = match &self.client {
            Ok(c) => c.clone(),
            Err(e) => {
                for u in urls {
                    self.erreurs.insert(u, e.clone());
                }
                return;
            }
        };
        self.en_cours.extend(urls.iter().cloned());
        let n = urls.len().min(6);
        let file = Arc::new(Mutex::new(urls));
        for _ in 0..n {
            let (file, client, tx, ctx) = (file.clone(), client.clone(), self.tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let Some(u) = file.lock().ok().and_then(|mut f| f.pop_front()) else { break };
                // un flux qui ferait paniquer l'analyse ne doit pas bloquer les autres
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reseau::lit_flux(&client, &u)))
                    .unwrap_or_else(|_| Err(tr("Ce flux n’a pas pu être lu.").into()));
                if tx.send(Msg::Flux(u, r)).is_err() {
                    break;
                }
                ctx.request_repaint();
            });
        }
    }

    fn recoit(&mut self, ctx: &Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Version(neuve) => self.maj = Some(Maj { neuve, en_cours: false }),
                Msg::MisAJour(r) => match r.and_then(|p| maj::lance(&p)) {
                    Ok(copie) => {
                        // la copie attend la fermeture de cette entrée, donc la fin du programme
                        std::mem::forget(copie);
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    Err(texte) => {
                        if let Some(m) = &mut self.maj {
                            m.en_cours = false;
                        }
                        self.message = Some(Message { texte, fin: ctx.input(|i| i.time) + 8.0, annule: None });
                    }
                },
                Msg::Flux(u, r) => {
                    self.en_cours.remove(&u);
                    // le flux a pu être supprimé entre-temps ; la fin de l'actualisation compte quand même
                    let f = self.abos.flux.iter().find(|f| f.url == u).cloned();
                    match (f, r) {
                        (None, _) => {}
                        (Some(f), Ok(l)) => {
                            self.erreurs.remove(&u);
                            suivi::reussite(&mut self.suivis, &u, modele::maintenant());
                            self.integre(&f, l);
                        }
                        (Some(_), Err(e)) => {
                            self.erreurs.insert(u, e);
                        }
                    }
                    if self.en_cours.is_empty() {
                        let tout = self.erreurs.len() >= self.abos.flux.len();
                        if !tout {
                            self.derniere = Some(Local::now());
                        }
                        suivi::echecs(&mut self.suivis, self.erreurs.iter(), tout, modele::maintenant());
                        self.suivis.retain(|u, _| self.abos.contient(u));
                        self.sale_suivis = true;
                    }
                }
                Msg::Complet(id, r) => {
                    match r {
                        Ok(Some(h)) => {
                            self.complets.remove(&id);
                            if let Some(a) = self.articles.iter_mut().find(|a| a.id == id) {
                                if a.image.is_none() {
                                    a.image = texte::premiere_image(&h, a.lien.as_deref());
                                }
                                a.complet = Some(h);
                                self.sale_articles = true;
                            }
                            // le début est le même que celui du flux : on garde la position de lecture
                            if self.sel.as_ref() == Some(&id) {
                                self.du_flux = false;
                                self.blocs = self.courant().map(|a| Self::blocs_de(a, false)).unwrap_or_default();
                            }
                        }
                        Ok(None) => {
                            self.complets.insert(id.clone(), Complet::Rien);
                        }
                        Err(e) => {
                            self.complets.insert(id.clone(), Complet::Echec(e));
                        }
                    }
                    if self.abos.sauvegardes.contains(&id) {
                        self.met_de_cote(ctx, &id);
                    }
                }
                Msg::Import(r) => {
                    self.dialogue = false;
                    match r {
                        Some(Ok(v)) => self.importe(ctx, v),
                        Some(Err(e)) => self.dit_longtemps(ctx, erreur(&e)),
                        None => {}
                    }
                }
                Msg::Export(r) => {
                    self.dialogue = false;
                    match r {
                        Some(Ok(())) => self.dit(ctx, tr("Liste des flux exportée")),
                        Some(Err(e)) => self.dit_longtemps(ctx, erreur(&e)),
                        None => {}
                    }
                }
                Msg::Notes(d, id) => {
                    self.dialogue = false;
                    if d.is_some() {
                        self.reg.notes = d;
                        self.sale_reg = true;
                        self.a_exporter = id;
                    }
                }
                Msg::Synchro(r) => self.recoit_synchro(ctx, r),
                Msg::Connexion(a, r) => self.recoit_connexion(ctx, a, r),
                Msg::CleGoogle(c) => self.recoit_cle(ctx, c),
                Msg::Dossier(d) => {
                    self.dialogue = false;
                    if d.is_some() {
                        self.change_dossier(ctx, d);
                    }
                }
                Msg::Ajout(n, r) => self.recoit_ajout(ctx, n, r),
            }
        }
    }

    fn integre(&mut self, f: &Flux, l: Lu) {
        modele::fusionne(&mut self.articles, f, l.articles, &self.abos.sauvegardes);
        self.masques = None;
        self.sale_articles = true;
    }

    /// Cherche les mots masqués dans les titres, quand les uns ou les autres ont changé.
    fn trie_masques(&mut self) {
        if self.masques.is_none() {
            let m: Vec<_> = self.reg.mots.iter().map(|m| masque::mots(m)).collect();
            self.masques = Some(self.articles.iter().filter(|a| masque::contient(&a.titre, &m)).map(|a| a.id.clone()).collect());
        }
    }

    fn masque(&self, a: &Article) -> bool {
        self.masques.as_ref().is_some_and(|m| m.contains(&a.id))
    }

    fn visibles(&self) -> Vec<usize> {
        // les flux dont on montre les articles
        let flux: HashSet<&str> = match &self.choix {
            Choix::Tous => self.abos.flux.iter().map(|f| f.url.as_str()).collect(),
            Choix::Dossier(d) => self.abos.flux.iter().filter(|f| f.dossier.as_ref() == Some(d)).map(|f| f.url.as_str()).collect(),
            _ => HashSet::new(),
        };
        (0..self.articles.len())
            .filter(|&i| {
                let a = &self.articles[i];
                if !self.reg.montre_lus && self.choix != Choix::Sauvegardes && self.caches.contains(&a.id) {
                    return false;
                }
                if self.choix != Choix::Sauvegardes && self.masque(a) {
                    return false;
                }
                match &self.choix {
                    Choix::Sauvegardes => self.abos.sauvegardes.contains(&a.id),
                    Choix::Flux(u) => a.flux == *u,
                    Choix::Tous | Choix::Dossier(_) => flux.contains(a.flux.as_str()),
                }
            })
            .collect()
    }

    fn ouvre(&mut self, i: usize) {
        let a = &self.articles[i];
        self.sale_abos |= self.abos.marque_lu(&a.id);
        self.tenus.remove(&a.id);
        self.blocs = Self::blocs_de(a, false);
        self.extrait = a.complet.is_none() && complet::est_extrait(&self.blocs);
        self.sel = Some(a.id.clone());
        self.du_flux = false;
        self.ouvert = Instant::now();
        self.images.vide();
        self.saut = None;
        self.page = Page::Lecture;
        self.montre_sel = true;
        self.offset = 0.0;
        self.cible = Some(0.0);
    }

    // ---- texte complet ----

    /// Les blocs à lire : le texte complet s'il est là, sinon celui du flux.
    fn blocs_de(a: &Article, du_flux: bool) -> Vec<Bloc> {
        let html = a.complet.as_ref().filter(|_| !du_flux).unwrap_or(&a.html);
        let mut b = texte::blocs(html, a.lien.as_deref());
        // beaucoup de pages répètent le titre en tête de l'article
        let premier = b.iter().position(|b| b.image.is_none());
        if let Some(i) = premier.filter(|&i| matches!(b[i].genre, texte::Genre::Titre(_)) && texte::brut(&b[i..=i]).trim() == a.titre) {
            b.remove(i);
        }
        if a.complet.is_some() && !du_flux {
            texte::coupe_la_queue(&mut b);
        }
        b
    }

    /// Va chercher le texte complet d'un extrait, après un court délai pour ne rien
    /// demander quand on ne fait que passer d'un article à l'autre.
    fn complete_si_besoin(&mut self, ctx: &Context) {
        if !self.extrait || self.page != Page::Lecture {
            return;
        }
        let Some(a) = self.courant().filter(|a| a.complet.is_none() && a.lien.is_some() && !self.complets.contains_key(&a.id)) else { return };
        let id = a.id.clone();
        let reste = Duration::from_millis(400).saturating_sub(self.ouvert.elapsed());
        if reste.is_zero() {
            self.charge_complet(ctx, &id);
        } else {
            ctx.request_repaint_after(reste);
        }
    }

    fn charge_complet(&mut self, ctx: &Context, id: &str) {
        let Some(a) = self.articles.iter().find(|a| a.id == id) else { return };
        let (Some(lien), html) = (a.lien.clone(), a.html.clone()) else { return };
        let client = match &self.client {
            Ok(c) => c.clone(),
            Err(e) => {
                self.complets.insert(id.into(), Complet::Echec(e.clone()));
                return;
            }
        };
        self.complets.insert(id.into(), Complet::EnCours);
        let (tx, ctx, cle) = (self.tx.clone(), ctx.clone(), id.to_string());
        let t = std::thread::Builder::new().stack_size(complet::PILE).spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| complet::charge(&client, &lien, &html)))
                .unwrap_or_else(|_| Err(tr("Cette page n’a pas pu être lue.").into()));
            let _ = tx.send(Msg::Complet(cle, r));
            ctx.request_repaint();
        });
        if t.is_err() {
            self.complets.insert(id.into(), Complet::Echec(tr("Mémoire insuffisante.").into()));
        }
    }

    /// Rend un article à lire plus tard disponible hors ligne : texte complet, puis images.
    fn met_de_cote(&mut self, ctx: &Context, id: &str) {
        let Some(a) = self.articles.iter().find(|a| a.id == id) else { return };
        let b = Self::blocs_de(a, false);
        if a.complet.is_none() && a.lien.is_some() && !self.complets.contains_key(id) && complet::est_extrait(&b) {
            self.charge_complet(ctx, id);
        } else if self.reg.images {
            self.images.met_de_cote(texte::images(&b));
        }
    }

    /// Sous l'article : où en est le texte complet, et de quoi en changer.
    fn pied(&self, ui: &mut Ui, p: &Pal, a: &Article, x: f32, l: f32) -> Option<Pied> {
        if a.lien.is_none() {
            return None;
        }
        let (note, bouton) = match self.complets.get(&a.id) {
            _ if a.complet.is_some() && self.du_flux => (None, Some((tr("Afficher le texte complet"), Pied::Complet))),
            _ if a.complet.is_some() => (None, Some((tr("Revenir au texte du flux"), Pied::DuFlux))),
            Some(Complet::EnCours) => (Some(tr("Chargement du texte complet…").to_string()), None),
            Some(Complet::Rien) if self.extrait => return None,
            Some(Complet::Rien) => (Some(tr("Le site ne donne pas plus de texte.").to_string()), None),
            Some(Complet::Echec(e)) => (Some(f!("Texte complet indisponible. {}", erreur(e))), Some((tr("Réessayer"), Pied::Charge))),
            None if self.extrait => return None,
            None => (None, Some((tr("Charger le texte complet"), Pied::Charge))),
        };
        ui.add_space(36.0);
        if let Some(n) = note {
            let g = dessin::texte(ui, &n, theme::sans(corps::TEXTE), p.dim, l, 3);
            let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 12.0), Sense::hover());
            ui.painter().galley(z.min + vec2(x, 0.0), g, p.dim);
        }
        let (nom, geste) = bouton?;
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let lb = dessin::largeur(ui, nom, theme::sans(corps::TEXTE)) + 28.0;
        let z = Rect::from_min_size(z.min + vec2(x, 0.0), vec2(lb, 34.0));
        dessin::pilule_dans(ui, p, z, Id::new("pied"), nom, theme::sans(corps::TEXTE), false, true).clicked().then_some(geste)
    }

    fn courant(&self) -> Option<&Article> {
        let s = self.sel.as_ref()?;
        self.articles.iter().find(|a| a.id == *s)
    }

    fn avance(&mut self, pas: isize) {
        let v = self.visibles();
        let ici = self.sel.as_ref().and_then(|s| v.iter().position(|&i| self.articles[i].id == *s));
        let n = match ici {
            Some(p) => p.checked_add_signed(pas),
            None => Some(0),
        };
        if let Some(&i) = n.and_then(|n| v.get(n)) {
            self.ouvre(i);
        }
    }

    /// Remet l'article ouvert en non lu, ou de nouveau en lu.
    fn bascule_lu(&mut self, ctx: &Context) {
        let Some(id) = self.courant().map(|a| a.id.clone()) else { return };
        if self.abos.marque_non_lu(&id) {
            self.caches.remove(&id);
            self.tenus.insert(id);
            self.dit(ctx, tr("Remis en non lu"));
        } else {
            self.abos.marque_lu(&id);
            self.tenus.remove(&id);
            self.dit(ctx, tr("Marqué comme lu"));
        }
        self.sale_abos = true;
    }

    /// Les articles non lus de la liste affichée. Aucun pour « À lire plus tard », qui se vide à la main.
    fn a_marquer(&self) -> Vec<String> {
        if self.choix == Choix::Sauvegardes || self.page == Page::Flux {
            return vec![];
        }
        self.visibles().into_iter().filter(|&i| self.non_lu(i)).map(|i| self.articles[i].id.clone()).collect()
    }

    fn non_lu(&self, i: usize) -> bool {
        !self.abos.lus.contains_key(&self.articles[i].id)
    }

    fn marque_tout(&mut self, ctx: &Context) {
        let ids = self.a_marquer();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            self.abos.marque_lu(id);
            self.tenus.remove(id);
        }
        self.sale_abos = true;
        self.defiles.0.clear();
        self.range_lus();
        let texte = if ids.len() == 1 { tr("1 article marqué lu").into() } else { f!("{} articles marqués lus", ids.len()) };
        self.message = Some(Message { texte, fin: ctx.input(|i| i.time) + 7.0, annule: Some(Annulation::Lus(ids)) });
    }

    /// Le défilement a dépassé ces articles. S'il en emporte beaucoup, on propose de revenir en arrière.
    fn depasse(&mut self, ctx: &Context, ids: Vec<String>) {
        const BEAUCOUP: usize = 10;
        let t = ctx.input(|i| i.time);
        if t - self.defiles.1 > 2.0 {
            self.defiles.0.clear();
        }
        for id in ids {
            if !self.tenus.contains(&id) && self.abos.marque_lu(&id) {
                self.defiles.0.push(id);
                self.defiles.1 = t;
                self.sale_abos = true;
            }
        }
        // ne pas effacer un « Annuler » plus important, comme celui d'un flux supprimé
        let libre = self.message.as_ref().map_or(true, |m| matches!(m.annule, None | Some(Annulation::Lus(_))));
        if self.defiles.1 == t && self.defiles.0.len() >= BEAUCOUP && libre {
            let ids = self.defiles.0.clone();
            self.message = Some(Message { texte: f!("{} articles marqués lus", ids.len()), fin: t + 7.0, annule: Some(Annulation::Lus(ids)) });
        }
    }

    fn sauvegarde(&mut self, ctx: &Context) {
        if let Some(id) = self.courant().map(|a| a.id.clone()) {
            self.bascule(ctx, id);
        }
    }

    /// Garde un article pour plus tard, ou le retire.
    fn bascule(&mut self, ctx: &Context, id: String) {
        if self.abos.retire(&id) {
            let fin = ctx.input(|i| i.time) + 5.0;
            self.message = Some(Message { texte: tr("Retiré de « À lire plus tard »").into(), fin, annule: Some(Annulation::PlusTard(id)) });
        } else {
            self.abos.garde(id.clone());
            self.met_de_cote(ctx, &id);
            self.dit(ctx, tr("Gardé pour plus tard"));
        }
        self.sale_abos = true;
    }

    fn navigateur(&mut self, ctx: &Context, url: Option<String>) {
        let Some(u) = url.or_else(|| self.courant().and_then(|a| a.lien.clone())) else {
            self.dit(ctx, tr("Cet article n’a pas de lien"));
            return;
        };
        if open::that_detached(u).is_err() {
            self.dit(ctx, tr("Impossible d’ouvrir le navigateur"));
        }
    }

    fn supprime(&mut self, ctx: &Context, url: &str) {
        let Some(place) = self.abos.flux.iter().position(|f| f.url == url) else { return };
        let flux = self.abos.flux.remove(place);
        self.abos.note_suppression(url, flux.ajoute);
        self.erreurs.remove(url);
        let garde = &self.abos.sauvegardes;
        let (articles, reste) = std::mem::take(&mut self.articles).into_iter().partition(|a| a.flux == url && !garde.contains(&a.id));
        self.articles = reste;
        if self.choix == Choix::Flux(url.into()) {
            self.choix = Choix::Tous;
        }
        if self.courant().is_none() {
            self.sel = None;
        }
        self.sale_abos = true;
        self.sale_articles = true;
        let t = f!("{} supprimé", flux.titre);
        self.message = Some(Message { texte: t, fin: ctx.input(|i| i.time) + 7.0, annule: Some(Annulation::Flux(Retire { place, flux, articles })) });
    }

    fn annule(&mut self, a: Annulation) {
        let mut r = match a {
            Annulation::Flux(r) => r,
            Annulation::Import(urls) => {
                let partis: HashSet<String> = urls.into_iter().collect();
                for f in self.abos.flux.clone().iter().filter(|f| partis.contains(&f.url)) {
                    self.abos.note_suppression(&f.url, f.ajoute);
                }
                self.abos.flux.retain(|f| !partis.contains(&f.url));
                let garde = &self.abos.sauvegardes;
                self.articles.retain(|a| !partis.contains(&a.flux) || garde.contains(&a.id));
                self.erreurs.retain(|u, _| !partis.contains(u));
                self.choix = Choix::Tous;
                if self.courant().is_none() {
                    self.sel = None;
                }
                self.sale_abos = true;
                self.sale_articles = true;
                return;
            }
            Annulation::Dossier(avant) => {
                for f in &mut self.abos.flux {
                    if let Some((_, d)) = avant.iter().find(|(u, _)| *u == f.url) {
                        f.dossier = d.clone();
                    }
                }
                self.abos.flux.sort_by_key(|f| avant.iter().position(|(u, _)| *u == f.url).unwrap_or(usize::MAX));
                self.sale_abos = true;
                return;
            }
            Annulation::Lus(ids) => {
                for id in ids {
                    self.sale_abos |= self.abos.marque_non_lu(&id);
                    self.caches.remove(&id);
                }
                return;
            }
            Annulation::PlusTard(id) => {
                self.abos.garde(id);
                self.sale_abos = true;
                return;
            }
        };
        if self.abos.contient(&r.flux.url) {
            return;
        }
        r.flux.ajoute = self.abos.date_ajout(&r.flux.url);
        self.abos.flux.insert(r.place.min(self.abos.flux.len()), r.flux);
        self.articles.extend(r.articles);
        self.masques = None;
        self.articles.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
        self.sale_abos = true;
        self.sale_articles = true;
    }

    // ---- export en Markdown ----

    fn choisit_notes(&mut self, ctx: &Context, id: Option<String>) {
        if std::mem::replace(&mut self.dialogue, true) {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let d = rfd::FileDialog::new().set_title(tr("Dossier des articles exportés")).pick_folder();
            let _ = tx.send(Msg::Notes(d, id));
            ctx.request_repaint();
        });
    }

    /// Exporte l'article demandé, une fois son texte complet arrivé.
    fn exporte(&mut self, ctx: &Context) {
        let Some(id) = self.a_exporter.clone() else { return };
        let ouvert = self.sel.as_ref() == Some(&id);
        let Some(a) = self.articles.iter().find(|a| a.id == id) else {
            self.a_exporter = None;
            return;
        };
        let a_venir = ouvert && self.extrait && a.lien.is_some() && !self.complets.contains_key(&id);
        if a.complet.is_none() && (a_venir || matches!(self.complets.get(&id), Some(Complet::EnCours))) {
            if self.message.is_none() {
                self.dit(ctx, tr("Export dès que le texte complet arrive"));
            }
            return;
        }
        self.a_exporter = None;
        // un dossier déplacé ou débranché est redemandé, jamais recréé ailleurs
        let Some(d) = self.reg.notes.clone().filter(|d| d.is_dir()) else {
            return self.choisit_notes(ctx, Some(id));
        };
        let r = note::enregistre(&d, a, &Self::blocs_de(a, ouvert && self.du_flux));
        let nom = d.file_name().map_or(d.display().to_string(), |n| n.to_string_lossy().into_owned());
        match r {
            Ok(Some(_)) => self.dit_longtemps(ctx, f!("Article exporté dans {}", nom)),
            Ok(None) => self.dit_longtemps(ctx, f!("Article déjà exporté dans {}", nom)),
            Err(_) => self.dit_longtemps(ctx, f!("Impossible d’écrire dans {}", nom)),
        }
    }

    // ---- dossiers ----

    fn met_en_dossier(&mut self, url: &str, dossier: Option<String>) {
        if let Some(d) = &dossier {
            // qu'on voie où il est parti
            self.sale_reg |= self.reg.replies.remove(d);
        }
        if let Some(f) = self.abos.flux.iter_mut().find(|f| f.url == url) {
            f.dossier = dossier;
            self.sale_abos = true;
        }
    }

    fn renomme_dossier(&mut self, avant: &str, saisi: &str) {
        // changer seulement les majuscules est permis
        let memes = saisi.trim().to_lowercase() == avant.to_lowercase();
        let Some(nom) = (if memes { Some(saisi.trim().to_string()) } else { self.abos.nom_dossier(saisi) }) else { return };
        for f in self.abos.flux.iter_mut().filter(|f| f.dossier.as_deref() == Some(avant)) {
            f.dossier = Some(nom.clone());
        }
        if self.reg.replies.remove(avant) {
            self.reg.replies.insert(nom.clone());
            self.sale_reg = true;
        }
        if self.choix == Choix::Dossier(avant.into()) {
            self.choix = Choix::Dossier(nom);
        }
        self.sale_abos = true;
    }

    /// Retire le dossier ; ses flux restent dans la liste.
    fn defait_dossier(&mut self, ctx: &Context, nom: &str) {
        let avant = self.abos.flux.iter().map(|f| (f.url.clone(), f.dossier.clone())).collect();
        for f in self.abos.flux.iter_mut().filter(|f| f.dossier.as_deref() == Some(nom)) {
            f.dossier = None;
        }
        self.sale_abos = true;
        let texte = tr("Dossier supprimé, ses flux sont gardés").into();
        self.message = Some(Message { texte, fin: ctx.input(|i| i.time) + 7.0, annule: Some(Annulation::Dossier(avant)) });
    }

    /// Remet les flux d'un même dossier côte à côte après un changement.
    fn regroupe(&mut self) {
        if self.sale_abos {
            self.abos.regroupe();
        }
        if matches!(&self.choix, Choix::Dossier(d) if !self.abos.flux.iter().any(|f| f.dossier.as_ref() == Some(d))) {
            self.choix = Choix::Tous;
        }
    }

    fn dit(&mut self, ctx: &Context, t: &str) {
        self.message = Some(Message { texte: t.into(), fin: ctx.input(|i| i.time) + 2.2, annule: None });
    }

    fn dit_longtemps(&mut self, ctx: &Context, t: String) {
        self.message = Some(Message { texte: t, fin: ctx.input(|i| i.time) + 7.0, annule: None });
    }

    fn choisit_import(&mut self, ctx: &Context) {
        if std::mem::replace(&mut self.dialogue, true) {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let f = rfd::FileDialog::new().set_title(tr("Importer des flux")).add_filter(tr("Liste de flux (OPML)"), &["opml", "xml"]).pick_file();
            let r = f.map(|f| match std::fs::metadata(&f) {
                Ok(m) if m.len() > 10 * 1024 * 1024 => Err(tr("Ce fichier est trop gros pour une liste de flux.").into()),
                _ => std::fs::read(&f).map_err(|_| tr("Ce fichier n’a pas pu être lu.").to_string()).and_then(|o| opml::lit(&o)),
            });
            let _ = tx.send(Msg::Import(r));
            ctx.request_repaint();
        });
    }

    fn choisit_export(&mut self, ctx: &Context) {
        if std::mem::replace(&mut self.dialogue, true) {
            return;
        }
        let (tx, ctx, texte) = (self.tx.clone(), ctx.clone(), opml::ecrit(&self.abos.flux));
        std::thread::spawn(move || {
            let d = rfd::FileDialog::new().set_title(tr("Exporter les flux")).add_filter(tr("Liste de flux (OPML)"), &["opml"]);
            let f = d.set_file_name("flux-dotreader.opml").save_file();
            let r = f.map(|f| std::fs::write(f, texte).map_err(|_| tr("Le fichier n’a pas pu être écrit.").to_string()));
            let _ = tx.send(Msg::Export(r));
            ctx.request_repaint();
        });
    }

    fn importe(&mut self, ctx: &Context, v: Vec<opml::Entree>) {
        let connus: HashSet<String> = self.abos.flux.iter().map(|f| opml::cle(&f.url)).collect();
        let total = v.len();
        let neufs: Vec<opml::Entree> = v.into_iter().filter(|(u, ..)| !connus.contains(&opml::cle(u))).collect();
        let deja = total - neufs.len();
        if neufs.is_empty() {
            self.dit_longtemps(ctx, tr("Tous ces flux sont déjà dans ta liste").into());
            return;
        }
        let urls: Vec<String> = neufs.iter().map(|(u, ..)| u.clone()).collect();
        for (url, titre, dossier) in neufs {
            let dossier = dossier.and_then(|d| self.abos.nom_dossier(&d));
            let ajoute = self.abos.date_ajout(&url);
            self.abos.flux.push(Flux { url, titre, ajoute, dossier });
        }
        self.sale_abos = true;
        let mut t = if urls.len() == 1 { tr("1 flux importé").to_string() } else { f!("{} flux importés", urls.len()) };
        if deja > 0 {
            t += &f!(", {} déjà là", deja);
        }
        self.telecharge(ctx, urls.iter().cloned().collect());
        self.message = Some(Message { texte: t, fin: ctx.input(|i| i.time) + 7.0, annule: Some(Annulation::Import(urls)) });
    }

    fn cherche(&mut self, ctx: &Context) {
        self.numero_ajout += 1;
        let n = self.numero_ajout;
        let Some(a) = &mut self.ajout else { return };
        if a.cherche {
            return;
        }
        a.erreur = reseau::normalise(&a.saisie).err();
        if a.erreur.is_some() {
            return;
        }
        let client = match &self.client {
            Ok(c) => c.clone(),
            Err(e) => {
                a.erreur = Some(e.clone());
                return;
            }
        };
        a.cherche = true;
        a.numero = n;
        let (tx, ctx, saisie) = (self.tx.clone(), ctx.clone(), a.saisie.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| recherche::cherche(&client, &saisie)))
                .unwrap_or_else(|_| Err(tr("Ce site n’a pas pu être lu.").into()));
            let _ = tx.send(Msg::Ajout(n, r));
            ctx.request_repaint();
        });
    }

    /// Écrit ce qui a changé, au plus une fois par seconde.
    fn enregistre(&mut self, ctx: &Context, tout_de_suite: bool) {
        // pendant une actualisation les articles arrivent flux par flux : plusieurs Mo à n'écrire qu'une fois
        let articles = self.sale_articles && (tout_de_suite || self.en_cours.is_empty());
        if !(self.sale_abos || articles || self.sale_reg || self.sale_suivis) {
            return;
        }
        let quand = *self.ecriture.get_or_insert_with(|| Instant::now() + Duration::from_secs(1));
        let reste = quand.saturating_duration_since(Instant::now());
        if !tout_de_suite && !reste.is_zero() {
            ctx.request_repaint_after(reste);
            return;
        }
        self.ecriture = None;
        // ce qui n'a pas pu être écrit reste à écrire
        if self.sale_abos {
            self.sale_abos = self.coffre.ecrit_abonnements(&self.abos).is_err();
            self.prevoit_synchro(ctx);
        }
        if articles {
            self.sale_articles = self.coffre.ecrit_articles(&self.articles).is_err();
        }
        if self.sale_reg {
            self.sale_reg = self.coffre.ecrit_reglages(&self.reg).is_err();
        }
        if self.sale_suivis {
            self.sale_suivis = self.coffre.ecrit_suivis(&self.suivis).is_err();
        }
        if self.sale_abos || (articles && self.sale_articles) || self.sale_reg || self.sale_suivis {
            self.ecriture = Some(Instant::now() + REESSAI);
            ctx.request_repaint_after(REESSAI);
            self.dit(ctx, tr("Enregistrement impossible sur le disque"));
        }
    }

    fn clavier(&mut self, ctx: &Context) {
        if self.ajout.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.ajout = None;
            }
            return;
        }
        if self.lien.connexion.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.annule_connexion();
            }
            return;
        }
        if self.rangement.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.rangement = None;
            }
            return;
        }
        if self.menu && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.menu = false;
            return;
        }
        // Échap a déjà retiré le focus du champ : il ne doit pas aussi fermer la page
        if self.page == Page::Flux && self.renomme.is_some() {
            return;
        }
        if ctx.wants_keyboard_input() || ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command) {
            return;
        }
        let p = |k| ctx.input(|i| i.key_pressed(k));
        if p(Key::Escape) {
            if self.tiroir {
                self.tiroir = false;
            } else if self.page != Page::Lecture {
                self.page = Page::Lecture;
            } else {
                self.seul = false;
            }
        }
        if p(Key::J) {
            self.avance(1);
        }
        if p(Key::K) {
            self.avance(-1);
        }
        if p(Key::R) {
            self.range_lus();
            self.actualise(ctx);
        }
        let maj = ctx.input(|i| i.modifiers.shift);
        if maj && p(Key::A) {
            self.marque_tout(ctx);
        }
        let zoom: f32 = ctx.input(|i| {
            let mut z = 0.0;
            for e in &i.events {
                if let egui::Event::Text(t) = e {
                    z += if t == "+" || t == "=" { 1.0 } else if t == "-" || t == "−" { -1.0 } else { 0.0 };
                }
            }
            z
        });
        if zoom != 0.0 {
            self.reg.zoom(zoom);
            self.sale_reg = true;
        }
        if self.page != Page::Lecture || self.courant().is_none() {
            return;
        }
        if p(Key::S) {
            self.sauvegarde(ctx);
        }
        if p(Key::U) {
            self.bascule_lu(ctx);
        }
        if p(Key::E) {
            self.a_exporter = self.sel.clone();
        }
        if p(Key::F) {
            self.seul = !self.seul;
        }
        if !maj && p(Key::A) {
            self.tiroir = !self.tiroir;
        }
        // Entrée et Espace actionnent le bouton qui a le focus, s'il y en a un
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        if p(Key::Enter) {
            self.navigateur(ctx, None);
        }
        if p(Key::Space) {
            if ctx.input(|i| i.modifiers.shift) {
                self.cible = Some((self.cible.unwrap_or(self.offset) - self.hauteur * 0.85).max(0.0));
            } else if self.offset >= self.course - 4.0 {
                self.avance(1);
            } else {
                self.cible = Some((self.cible.unwrap_or(self.offset) + self.hauteur * 0.85).min(self.course));
            }
        }
    }

    // ---- interface ----

    /// Redimensionnement par les bords, la fenêtre n'ayant pas de cadre système.
    /// Poignée à droite de la colonne `i`, qui commence en `gauche` : la glisser change sa largeur,
    /// la tirer bien en deçà de sa largeur minimale la replie, un clic la rouvre
    /// et un double clic lui rend sa largeur automatique.
    fn poignee(&mut self, ui: &mut Ui, p: &Pal, z: Rect, i: usize, gauche: f32, largeur: f32) {
        let repliee = self.reg.colonnes_repliees[i];
        let x = gauche + largeur + 7.0;
        let zone = Rect::from_min_max(pos2(x - 6.0, z.top()), pos2(x + 6.0, z.bottom()));
        let mut rep = ui.interact(zone, Id::new("poignee").with(i), Sense::click_and_drag());
        if repliee {
            rep = rep.on_hover_text(tr(if i == 0 { "Afficher les flux" } else { "Afficher la liste des articles" }));
        }
        let (min, max) = modele::COLONNES[i];
        if rep.double_clicked() {
            self.reg.colonnes[i] = 0.0;
            self.reg.colonnes_repliees[i] = false;
            self.sale_reg = true;
        } else if rep.clicked() && repliee {
            self.reg.colonnes_repliees[i] = false;
            self.sale_reg = true;
        } else if let Some(q) = rep.interact_pointer_pos().filter(|_| rep.dragged()) {
            let voulue = q.x - gauche - 7.0;
            let replie = voulue < min * 0.5;
            let part = voulue.clamp(min, max) / z.width();
            if replie != repliee || (!replie && part != self.reg.colonnes[i]) {
                self.reg.colonnes_repliees[i] = replie;
                if !replie {
                    self.reg.colonnes[i] = part;
                }
                self.sale_reg = true;
            }
        }
        let survol = rep.hovered() || rep.dragged();
        if survol {
            ui.ctx().set_cursor_icon(if repliee && !rep.dragged() { CursorIcon::PointingHand } else { CursorIcon::ResizeHorizontal });
        }
        // une colonne repliée garde un trait visible pour qu'on la retrouve
        if survol || repliee {
            let c = if rep.dragged() { p.accent } else if survol { p.ink } else { p.line };
            let h = if repliee && !survol { 48.0 } else { z.height() * 0.25 };
            ui.painter().line_segment([pos2(x, z.center().y - h), pos2(x, z.center().y + h)], Stroke::new(2.0_f32, c));
        }
    }

    fn bords(&self, ctx: &Context, r: Rect) -> bool {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return false;
        }
        let Some(q) = ctx.input(|i| i.pointer.hover_pos()) else { return false };
        let b = 5.0;
        let (o, e, n, s) = (q.x < r.left() + b, q.x > r.right() - b, q.y < r.top() + b, q.y > r.bottom() - b);
        use ResizeDirection as D;
        let (d, c) = match (o, e, n, s) {
            (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (D::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (D::SouthWest, CursorIcon::ResizeNeSw),
            (true, ..) => (D::West, CursorIcon::ResizeHorizontal),
            (_, true, ..) => (D::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (D::North, CursorIcon::ResizeVertical),
            (_, _, _, true) => (D::South, CursorIcon::ResizeVertical),
            _ => return false,
        };
        ctx.set_cursor_icon(c);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
        true
    }

    fn barre(&mut self, ui: &mut Ui, p: &Pal, r: Rect, au_bord: bool) {
        let ctx = ui.ctx().clone();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let rep = ui.interact(r, Id::new("barre"), Sense::click_and_drag());
        if rep.drag_started() && !au_bord {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if rep.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        let y = r.center().y;
        ui.painter().circle_filled(pos2(r.left() + 25.0, y), 5.0, p.accent);
        let nom = ui.painter().text(pos2(r.left() + 40.0, y), Align2::LEFT_CENTER, "OTO READER", theme::mono(corps::NOTE), p.ink);

        let etat = if !self.en_cours.is_empty() {
            tr("Actualisation…").to_string()
        } else {
            match (self.erreurs.len(), self.derniere) {
                (0, _) if self.lien.erreur.is_some() => tr("Synchro impossible").into(),
                (0, Some(d)) => f!("Actualisé à {}", heure(d)),
                (0, None) => tr("Actualiser").into(),
                (1, _) => tr("1 flux injoignable").into(),
                (n, _) => f!("{} flux injoignables", n),
            }
        };
        let l = dessin::largeur(ui, &etat, theme::mono(corps::NOTE));
        let re = Rect::from_min_size(pos2(nom.right() + 14.0, y - 13.0), vec2(l + 12.0, 26.0));
        let panne = self.en_cours.is_empty() && !self.erreurs.is_empty();
        let b = dessin::bouton(ui, re, Id::new("actualise"), if panne { tr("Voir les flux injoignables") } else { tr("Actualiser les flux") });
        let b = b.on_hover_text(if panne { tr("Voir lesquels").into() } else { self.lien.erreur.as_deref().map_or(tr("Actualiser (R)").into(), erreur) });
        let c = if b.hovered() || !self.erreurs.is_empty() || self.lien.erreur.is_some() { p.ink } else { p.dim };
        ui.painter().text(re.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, etat, theme::mono(corps::NOTE), c);
        dessin::contour_focus(ui, p, &b, 6.0);
        if b.clicked() && panne {
            self.filtre = Filtre::EnPanne;
            self.page = Page::Flux;
        } else if b.clicked() {
            self.range_lus();
            self.actualise(&ctx);
        }
        if self.choix != Choix::Sauvegardes && self.page != Page::Flux && self.visibles().into_iter().any(|i| self.non_lu(i)) {
            let t = tr("Tout marquer lu");
            let l = dessin::largeur(ui, t, theme::mono(corps::NOTE));
            let z = Rect::from_min_size(pos2(re.right() + 10.0, y - 13.0), vec2(l + 12.0, 26.0));
            let b = dessin::bouton(ui, z, Id::new("tout-lu"), tr("Tout marquer comme lu")).on_hover_text(tr("Marque lus tous les articles de la liste (Maj + A)"));
            ui.painter().text(z.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, t, theme::mono(corps::NOTE), if b.hovered() { p.ink } else { p.dim });
            dessin::contour_focus(ui, p, &b, 6.0);
            if b.clicked() {
                self.marque_tout(&ctx);
            }
        }

        for (i, nom) in [tr("Fermer"), tr("Agrandir"), tr("Réduire")].into_iter().enumerate() {
            let c = pos2(r.right() - 26.0 - i as f32 * 34.0, y);
            let b = dessin::bouton(ui, Rect::from_center_size(c, vec2(28.0, 28.0)), Id::new(nom), nom);
            ui.painter().circle_filled(c, 13.0, if b.hovered() { p.survol } else { p.key });
            match i {
                0 => dessin::croix(ui, c, 4.0, p.ink),
                1 => {
                    ui.painter().rect_stroke(Rect::from_center_size(c, vec2(8.0, 8.0)), 1.5, Stroke::new(theme::TRAIT, p.ink));
                }
                _ => {
                    dessin::trait_net(ui, &[c - vec2(4.5, 0.0), c + vec2(4.5, 0.0)], p.ink);
                }
            }
            dessin::contour_focus(ui, p, &b, 15.0);
            if b.clicked() {
                ctx.send_viewport_cmd(match i {
                    0 => ViewportCommand::Close,
                    1 => ViewportCommand::Maximized(!max),
                    _ => ViewportCommand::Minimized(true),
                });
            }
        }
        if let Some(m) = self.maj.as_ref().filter(|_| self.message.is_none()) {
            let police = theme::sans(corps::COURANT);
            let mot = if m.en_cours { tr("Téléchargement…") } else { tr("Mettre à jour") };
            let l = dessin::largeur(ui, mot, police.clone()) + 26.0;
            let z = Rect::from_min_size(pos2(r.right() - 120.0 - l, y - 14.0), vec2(l, 28.0));
            let texte = f!("Version {} disponible", m.neuve.version);
            ui.painter().text(pos2(z.left() - 12.0, y), Align2::RIGHT_CENTER, texte, police.clone(), p.dim);
            let b = dessin::pilule_dans(ui, p, z, Id::new("maj"), mot, police, !m.en_cours, true);
            if b.on_hover_text(tr("Télécharge la nouvelle version, l’installe et rouvre Oto Reader")).clicked() {
                self.met_a_jour(&ctx);
            }
        }
        self.annonce(ui, p, r);
    }

    /// Message temporaire, avec « Annuler » après une suppression.
    fn annonce(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let t = ui.input(|i| i.time);
        let Some(m) = &self.message else { return };
        if t > m.fin {
            self.message = None;
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f64((m.fin - t).max(0.02)));
        // « annuler » un geste déjà fait : un autre mot que « Cancel » en anglais
        let defaire = if langue::courante() == Langue::Fr { "Annuler" } else { tr("Défaire") };
        let g = dessin::texte(ui, &m.texte, theme::sans(corps::TEXTE), p.body, 320.0, 1);
        let plus = if m.annule.is_some() { dessin::largeur(ui, defaire, theme::gras(corps::TEXTE)) + 18.0 } else { 0.0 };
        let b = Rect::from_center_size(pos2(r.center().x, r.center().y + 1.0), vec2(g.size().x + 36.0 + plus, 34.0));
        ui.painter().rect_filled(b, 17.0, p.ink);
        ui.painter().galley(pos2(b.left() + 18.0, b.center().y - g.size().y / 2.0), g, p.body);
        if plus > 0.0 {
            let z = Rect::from_min_max(pos2(b.right() - plus - 10.0, b.top()), b.max);
            let rep = dessin::bouton(ui, z, Id::new("annule"), defaire);
            let d = pos2(b.right() - 18.0, b.center().y);
            let mot = ui.painter().text(d, Align2::RIGHT_CENTER, defaire, theme::gras(corps::TEXTE), p.body);
            ui.painter().line_segment([mot.left_bottom(), mot.right_bottom()], Stroke::new(2.0_f32, p.accent));
            if rep.clicked() {
                if let Some(x) = self.message.take().and_then(|m| m.annule) {
                    self.annule(x);
                }
            }
        }
    }

    fn colonne_flux(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let h = match self.reg.densite {
            Densite::Compacte => 31.0,
            Densite::Normale => 38.0,
            Densite::Aeree => 45.0,
        };
        let mut non_lus: HashMap<&str, usize> = HashMap::new();
        for a in self.articles.iter().filter(|a| !self.abos.lus.contains_key(&a.id) && !self.masque(a)) {
            *non_lus.entry(a.flux.as_str()).or_default() += 1;
        }
        let total = self.abos.flux.iter().filter_map(|f| non_lus.get(f.url.as_str())).sum();
        let sauves = self.articles.iter().filter(|a| self.abos.sauvegardes.contains(&a.id)).count();
        let mut lignes = vec![
            (Choix::Tous, tr("Tous les flux").to_string(), total, None, None),
            (Choix::Sauvegardes, tr("À lire plus tard").to_string(), sauves, None, None),
        ];
        let non_lus = |f: &Flux| non_lus.get(f.url.as_str()).copied().unwrap_or(0);
        // un flux sans rien à montrer est caché, sauf celui qui est choisi ; « Gérer les flux » les montre tous
        let pleins: HashSet<&str> = self.articles.iter().filter(|a| (self.reg.montre_lus || !self.abos.lus.contains_key(&a.id)) && !self.masque(a)).map(|a| a.flux.as_str()).collect();
        let a_montrer = |f: &&Flux| pleins.contains(f.url.as_str()) || self.choix == Choix::Flux(f.url.clone());
        for g in self.abos.flux.chunk_by(|a, b| a.dossier == b.dossier) {
            let ouvert = g[0].dossier.as_ref().map(|d| !self.reg.replies.contains(d));
            let choisi = g[0].dossier.as_ref().is_some_and(|d| self.choix == Choix::Dossier(d.clone()));
            if !choisi && !g.iter().any(|f| a_montrer(&f)) {
                continue;
            }
            if let Some(d) = &g[0].dossier {
                lignes.push((Choix::Dossier(d.clone()), d.clone(), g.iter().map(non_lus).sum(), None, ouvert));
            }
            if ouvert != Some(false) {
                lignes.extend(g.iter().filter(a_montrer).map(|f| (Choix::Flux(f.url.clone()), f.titre.clone(), non_lus(f), self.erreurs.get(&f.url).cloned(), ouvert)));
            }
        }

        let vide = self.abos.flux.is_empty();
        let haut = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - if vide { 94.0 } else { 50.0 }));
        let mut u = enfant(ui, haut, "flux");
        let (mut choisi, mut plie) = (None, None);
        ScrollArea::vertical().id_salt("flux").auto_shrink(false).show(&mut u, |ui| {
            for (n, (c, nom, compte, erreur, ouvert)) in lignes.into_iter().enumerate() {
                if n == 2 {
                    let (s, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
                    ui.painter().hline(s.left() + 12.0..=s.right() - 12.0, s.center().y, Stroke::new(1.0_f32, p.line));
                }
                let (l, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                let id = match &c {
                    Choix::Flux(u) => Id::new(("flux", u)),
                    Choix::Dossier(d) => Id::new(("dossier", d)),
                    _ => Id::new(("flux", n)),
                };
                let mut rep = dessin::bouton(ui, l, id, &nom);
                let on = self.choix == c;
                let dessus = ui.rect_contains_pointer(l);
                if on || dessus {
                    ui.painter().rect_filled(l, h / 2.0, if on { p.ink } else { p.survol });
                }
                let encre = if on { p.body } else { p.ink };
                // dans un dossier, les noms sont décalés sous le sien
                let marge = if ouvert.is_some() { 30.0 } else { 12.0 };
                if let (Choix::Dossier(d), Some(o)) = (&c, ouvert) {
                    let z = Rect::from_min_size(l.min, vec2(28.0, l.height()));
                    let t = if o { tr("Replier") } else { tr("Déplier") };
                    let f = dessin::bouton(ui, z, id.with("plie"), &format!("{t} {nom}")).on_hover_text(t);
                    dessin::chevron(ui, pos2(l.left() + 17.0, l.center().y), o, if on || f.hovered() { encre } else { p.dim });
                    dessin::contour_focus(ui, p, &f, rond::MOYEN);
                    if f.clicked() {
                        plie = Some(d.clone());
                    }
                }
                let g = dessin::texte(ui, &nom, theme::sans(corps::TEXTE), encre, l.width() - 44.0 - marge, 1);
                ui.painter().galley(pos2(l.left() + marge, l.center().y - g.size().y / 2.0), g, encre);
                let d = l.right_center() - vec2(14.0, 0.0);
                if erreur.is_some() {
                    ui.painter().text(d, Align2::RIGHT_CENTER, "!", theme::mono(corps::COURANT), if on { p.body } else { p.accent_texte });
                } else if compte > 0 {
                    ui.painter().text(d, Align2::RIGHT_CENTER, compte.to_string(), theme::mono(corps::NOTE), if on { p.body } else { p.dim });
                }
                if let Some(e) = erreur {
                    rep = rep.on_hover_text(langue::erreur(&e));
                }
                dessin::contour_focus(ui, p, &rep, h / 2.0);
                if rep.clicked() {
                    choisi = Some(c);
                }
            }
        });
        if let Some(c) = choisi {
            self.choix = c;
            self.range_lus();
        }
        if let Some(d) = plie {
            if !self.reg.replies.remove(&d) {
                // le flux affiché disparaît de la colonne : on montre son dossier
                if matches!(&self.choix, Choix::Flux(u) if self.abos.flux.iter().any(|f| f.url == *u && f.dossier.as_ref() == Some(&d))) {
                    self.choix = Choix::Dossier(d.clone());
                    self.range_lus();
                }
                self.reg.replies.insert(d);
            }
            self.sale_reg = true;
        }
        let b = |n: f32| Rect::from_min_size(pos2(r.left(), r.bottom() - n), vec2(r.width(), 36.0));
        // sans flux, la première chose à faire reste sous les yeux
        if vide && dessin::pilule_dans(ui, p, b(80.0), Id::new("ajouter"), tr("Ajouter un flux"), theme::sans(corps::TEXTE), false, false).clicked() {
            self.menu = false;
            self.ajout = Some(Ajout { debut: true, ..Default::default() });
        }
        let place = b(36.0);
        let rep = dessin::pilule_dans(ui, p, place, Id::new("menu"), tr("Menu"), theme::sans(corps::TEXTE), self.menu, false);
        dessin::trois_traits(ui, place.right_center() - vec2(22.0, 0.0), if self.menu { p.body } else { p.dim });
        if rep.clicked() {
            self.menu = !self.menu;
        }
        if self.menu {
            self.menu_colonne(ui.ctx(), p, place);
        }
    }

    /// Le menu de la colonne des flux, ouvert au-dessus de son bouton.
    fn menu_colonne(&mut self, ctx: &Context, p: &Pal, bouton: Rect) {
        #[derive(Clone, Copy, PartialEq)]
        enum Vers {
            Articles,
            Ajout,
            Flux,
            Reglages,
        }
        let mut lignes = vec![(Vers::Ajout, tr("Ajouter un flux"), false), (Vers::Flux, tr("Gérer les flux"), self.page == Page::Flux), (Vers::Reglages, tr("Réglages"), self.page == Page::Reglages)];
        if self.page != Page::Lecture {
            lignes.insert(0, (Vers::Articles, tr("Revenir aux articles"), false));
        }
        let morts = self.santes().iter().filter(|s| s.mort()).count();
        let (h, marge) = (38.0, 6.0);
        let taille = vec2(bouton.width().max(220.0), lignes.len() as f32 * h + 2.0 * marge);
        let r = Rect::from_min_size(pos2(bouton.left(), bouton.top() - 8.0 - taille.y), taille);
        let mut vers = None;
        egui::Area::new(Id::new("menu-flux")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            ui.allocate_rect(r, Sense::click());
            ui.painter().rect(r, rond::PANNEAU, p.panel, Stroke::new(1.0_f32, p.line));
            for (i, (v, nom, ici)) in lignes.iter().enumerate() {
                let z = Rect::from_min_size(r.min + vec2(marge, marge + i as f32 * h), vec2(r.width() - 2.0 * marge, h));
                let rep = dessin::bouton(ui, z, Id::new(("menu-flux", i)), nom);
                if *ici || rep.hovered() {
                    ui.painter().rect_filled(z, rond::MOYEN, if *ici { p.key } else { p.survol });
                }
                let g = dessin::texte(ui, nom, theme::sans(corps::TEXTE), p.ink, z.width() - 28.0, 1);
                ui.painter().galley(pos2(z.left() + 12.0, z.center().y - g.size().y / 2.0), g, p.ink);
                if *v == Vers::Flux && morts > 0 {
                    let t = if morts == 1 { tr("1 mort").to_string() } else { f!("{} morts", morts) };
                    ui.painter().text(z.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, t, theme::mono(corps::NOTE), p.accent_texte);
                }
                dessin::contour_focus(ui, p, &rep, rond::MOYEN);
                if rep.clicked() {
                    vers = Some(*v);
                }
            }
        });
        // un appui ailleurs referme ; sur le bouton, c'est lui qui s'en charge
        let ailleurs = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !bouton.contains(q)));
        self.menu = vers.is_none() && !ailleurs;
        match vers {
            Some(Vers::Ajout) => self.ajout = Some(Ajout { debut: true, ..Default::default() }),
            Some(v) => {
                self.page = match v {
                    Vers::Flux => Page::Flux,
                    Vers::Reglages => Page::Reglages,
                    _ => Page::Lecture,
                };
                self.renomme = None;
                self.copies = None;
                self.a_confirmer = None;
                self.tiroir = false;
            }
            None => {}
        }
    }

    fn colonne_articles(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let (marge, t1, rangs, t2, entre, cote) = match self.reg.densite {
            Densite::Compacte => (4.0, 14.5, 1, 12.0, 0.0, 34.0),
            Densite::Normale => (10.0, 15.5, 2, 13.0, 3.0, 56.0),
            Densite::Aeree => (16.0, 17.0, 3, 13.5, 6.0, 72.0),
        };
        let v = self.visibles();
        let maintenant = modele::maintenant();
        let (mut ouvre, mut garde) = (None, None);
        let mut a_l_ecran = HashSet::new();
        let mut u = enfant(ui, r, "articles");
        if v.is_empty() {
            let t = match self.choix {
                Choix::Sauvegardes => tr("Rien à lire plus tard. Survole un article et clique sur le marque-page, ou appuie sur S pendant la lecture."),
                _ if self.abos.flux.is_empty() => tr("Aucun flux. Colle l’adresse d’un site avec « Ajouter un flux »."),
                _ if !self.en_cours.is_empty() => tr("Chargement des articles…"),
                _ if self.articles.iter().any(|a| self.caches.contains(&a.id)) => tr("Tout est lu."),
                _ => tr("Aucun article pour l’instant."),
            };
            let g = dessin::texte(ui, t, theme::sans(corps::TEXTE), p.dim, r.width() - 40.0, 6);
            ui.painter().galley(r.min + vec2(22.0, 14.0), g, p.dim);
            return;
        }
        let sel = self.sel.clone();
        let montre = std::mem::take(&mut self.montre_sel);
        let cle = match &self.choix {
            Choix::Tous => "*",
            Choix::Sauvegardes => "s",
            Choix::Flux(u) | Choix::Dossier(u) => u.as_str(),
        };
        // un défilement voulu : la molette ou la barre, pas la liste qui suit l'article ouvert au clavier
        let dessus = ui.rect_contains_pointer(r);
        let a_la_main = ui.input(|i| (dessus && i.smooth_scroll_delta.y < 0.0) || (i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|q| r.contains(q))));
        let mut bas = vec![];
        let mut aire = ScrollArea::vertical().id_salt(("articles", cle)).auto_shrink(false);
        if std::mem::take(&mut self.liste_en_haut) {
            aire = aire.vertical_scroll_offset(0.0);
        }
        let vue = aire.show(&mut u, |ui| {
            let l = ui.available_width() - 8.0;
            let haut = ui.min_rect().top();
            for i in v {
                let a = &self.articles[i];
                let lu = self.abos.lus.contains_key(&a.id);
                let on = sel.as_deref() == Some(a.id.as_str());
                let encre = if on { p.accent_texte } else if lu { p.dim } else { p.ink };
                let image = a.image.as_deref().filter(|u| self.reg.vignettes && !matches!(self.vignettes.etat(u), Etat::Ratee));
                let pris = if image.is_some() { cote + 12.0 } else { 0.0 };
                let h2 = t2 * 1.3;
                // même hauteur lu ou non lu, pour que la liste ne saute pas quand le titre perd son gras
                let [maigre, gras] = [theme::sans(t1), theme::gras(t1)].map(|f| dessin::texte(ui, &a.titre, f, encre, l - 34.0 - pris, rangs));
                let h1 = maigre.size().y.max(gras.size().y);
                let g = if lu || on { maigre } else { gras };
                let (z, _) = ui.allocate_exact_size(vec2(l, marge * 2.0 + (h1 + entre + h2).max(if image.is_some() { cote } else { 0.0 })), Sense::hover());
                if !lu {
                    bas.push((i, z.bottom() - haut));
                }
                if on && montre {
                    ui.scroll_to_rect(z.expand(4.0), None);
                }
                if !ui.is_rect_visible(z) {
                    continue;
                }
                let rep = dessin::bouton(ui, z, Id::new(("article", &a.id)), &a.titre);
                let dessus = ui.rect_contains_pointer(z);
                if on || dessus {
                    ui.painter().rect_filled(z, rond::MOYEN, if on { p.key } else { p.survol });
                }
                if let Some(u) = image {
                    a_l_ecran.insert(u.to_string());
                    let c = Rect::from_min_size(pos2(z.right() - 12.0 - cote, z.top() + marge), vec2(cote, cote));
                    if let Etat::Prete { texture, fond, .. } = self.vignettes.etat(u) {
                        if let Some(f) = fond.couleur(p.sombre) {
                            ui.painter().rect_filled(c, rond::PETIT, f);
                        }
                        // un article lu s'efface un peu, comme son titre
                        let teinte = if lu && !on { Color32::WHITE.gamma_multiply(0.5) } else { Color32::WHITE };
                        egui::Image::new((texture.id(), c.size())).rounding(rond::PETIT).tint(teinte).paint_at(ui, c);
                    } else {
                        ui.painter().rect_filled(c, rond::PETIT, p.key);
                    }
                }
                let droite = z.right() - pris;
                let ligne1 = g.rows.first().map_or(t1, |r| r.rect.height());
                if !lu {
                    ui.painter().circle_filled(pos2(z.left() + 10.0, z.top() + marge + ligne1 / 2.0), 3.5, p.accent);
                }
                let y2 = z.top() + marge + g.size().y + entre + h2 / 2.0;
                ui.painter().galley(z.min + vec2(22.0, marge), g, encre);
                let s = dessin::texte(ui, &a.source, theme::sans(t2), p.dim, l - 100.0 - pris, 1);
                ui.painter().galley(pos2(z.left() + 22.0, y2 - s.size().y / 2.0), s, p.dim);
                // au survol, le marque-page remplace l'âge de l'article
                let plus_tard = self.abos.sauvegardes.contains(&a.id);
                if dessus {
                    let c = pos2(droite - 20.0, y2);
                    let nom = if plus_tard { tr("Retirer de « À lire plus tard »") } else { tr("Lire plus tard") };
                    let m = dessin::bouton(ui, Rect::from_center_size(c, vec2(34.0, 26.0)), Id::new(("plus-tard", &a.id)), nom).on_hover_text(nom);
                    dessin::marque(ui, c, plus_tard, if plus_tard || m.hovered() { p.accent } else { p.dim });
                    if m.clicked() {
                        garde = Some(a.id.clone());
                    }
                } else {
                    let d = ui.painter().text(pos2(droite - 12.0, y2), Align2::RIGHT_CENTER, age(a.date, maintenant), theme::mono(t2 - 0.5), p.dim);
                    if plus_tard {
                        dessin::marque(ui, pos2(d.left() - 14.0, y2), true, p.accent);
                    }
                }
                dessin::contour_focus(ui, p, &rep, rond::MOYEN);
                if rep.clicked() {
                    ouvre = Some(i);
                }
            }
            ui.clip_rect().top() - haut
        });
        // « À lire plus tard » garde ses articles non lus tant qu'on ne les ouvre pas
        if a_la_main && self.choix != Choix::Sauvegardes {
            let fin = vue.content_size.y - vue.inner_rect.height();
            let ids: Vec<String> = depasses(&bas, vue.inner, vue.state.offset.y, fin).into_iter().map(|i| self.articles[i].id.clone()).collect();
            if !ids.is_empty() {
                self.depasse(&ui.ctx().clone(), ids);
            }
        }
        self.vignettes.a_l_ecran(a_l_ecran);
        if let Some(id) = garde {
            self.bascule(&ui.ctx().clone(), id);
        }
        if let Some(i) = ouvre {
            self.ouvre(i);
            self.montre_sel = false;
        }
    }

    fn panneau_lecture(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let ctx = ui.ctx().clone();
        let p = &if self.seul { Pal { panel: p.body, ..*p } } else { *p };
        if !self.seul {
            ui.painter().rect(r.shrink(0.5), rond::PANNEAU, p.panel, Stroke::new(1.0_f32, p.line));
        }
        let r = r.shrink(1.0);
        match self.page {
            Page::Reglages => return self.page_reglages(ui, p, r),
            Page::Flux => return self.page_flux(ui, p, r),
            Page::Lecture => {}
        }
        let Some(a) = self.courant().cloned() else {
            let t = tr("Choisis un article, ou appuie sur J pour lire le premier.");
            ui.painter().text(r.center(), Align2::CENTER_CENTER, t, theme::sans(corps::TEXTE), p.dim);
            return;
        };

        // Les touches : fixes quand le tiroir est ouvert, sinon au survol du haut.
        let maintenant = ctx.input(|i| i.time);
        let souris = ctx.input(|i| i.pointer.hover_pos()).filter(|_| self.ajout.is_none());
        // une molette qu'on fait glisser garde les touches, même si la souris sort de la zone
        if self.sur_molette || souris.is_some_and(|q| r.contains(q) && q.y < r.top() + ZONE_TOUCHES) {
            self.touches_vues = maintenant;
            self.touches = true;
        } else if self.touches {
            let reste = self.touches_vues + DELAI_TOUCHES - maintenant;
            if reste <= 0.0 {
                self.touches = false;
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(reste + 0.01));
            }
        }
        let visible = self.tiroir || self.touches;
        let alpha = ctx.animate_bool_with_time(Id::new("touches"), visible, 0.16);
        let haut_tiroir = if self.tiroir { HAUT_TOUCHES + haut_confort(r.width()) } else { 0.0 };
        let zone = Rect::from_min_max(pos2(r.left(), r.top() + haut_tiroir), r.max);

        // défilement animé de la barre d'espace, interrompu par la molette
        let mut molette = ctx.input(|i| i.raw_scroll_delta.y);
        let mut defile = 0.0;
        if std::mem::take(&mut self.sur_molette) {
            defile = std::mem::take(&mut molette);
            ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
        // l'élan du geste qui a ouvert cet article ne doit pas le faire défiler
        self.pousse.avance(ctx.input(|i| i.unstable_dt));
        if !self.pousse.en_pause() {
            ctx.request_repaint();
        }
        if self.pousse.gel > 0.0 {
            ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        } else if molette != 0.0 {
            self.cible = None;
        }
        let au_bout = self.offset >= self.course - 2.0;
        let dessus = ui.rect_contains_pointer(zone);
        let mut aire = ScrollArea::vertical().id_salt("lecture").auto_shrink(false);
        if let Some(c) = self.cible {
            let dt = ctx.input(|i| i.stable_dt).min(0.05);
            self.offset += (c - self.offset) * (dt * 14.0).min(1.0);
            if (c - self.offset).abs() < 0.7 {
                self.offset = c;
                self.cible = None;
            }
            aire = aire.vertical_scroll_offset(self.offset);
            ctx.request_repaint();
        } else if let Some(s) = self.saut.take() {
            aire = aire.vertical_scroll_offset(s);
        }
        // même délai que le texte complet : passer vite ne télécharge rien
        let reste = Duration::from_millis(250).saturating_sub(self.ouvert.elapsed());
        if !reste.is_zero() {
            ctx.request_repaint_after(reste);
        }
        self.feuille.suit(&self.reg.css, p.sombre);
        let mut u = enfant(ui, zone, "lecture");
        let sortie = aire.show(&mut u, |ui| {
            let dispo = ui.available_width();
            let bord = (dispo * 0.08).clamp(24.0, 64.0);
            let l = self.feuille.largeur(self.reg.taille, self.reg.largeur, dispo - 2.0 * bord).min(dispo - 2.0 * bord);
            let x = (dispo - l) / 2.0;
            ui.add_space(if self.tiroir { 28.0 } else { 70.0 });
            lecture::titre(ui, p, &self.reg, &self.feuille, &a.titre, x, l);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, 20.0), Sense::hover());
            let par = format!("{}, {}", a.source, date_longue(a.date));
            ui.painter().text(z.left_center() + vec2(x, 0.0), Align2::LEFT_CENTER, par, theme::sans(corps::TEXTE), p.dim);
            ui.add_space(28.0);
            let attend = matches!(self.complets.get(&a.id), Some(Complet::EnCours)) || (self.extrait && a.lien.is_some() && !self.complets.contains_key(&a.id));
            let s = if self.blocs.is_empty() && attend {
                lecture::Sortie::default()
            } else if self.blocs.is_empty() {
                let g = dessin::texte(ui, tr("Le site ne donne que le titre. Ouvre l’original pour lire l’article."), theme::sans(corps::TEXTE), p.dim, l, 4);
                let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y), Sense::hover());
                ui.painter().galley(z.min + vec2(x, 0.0), g, p.dim);
                lecture::Sortie::default()
            } else {
                lecture::article(ui, p, &self.reg, &self.feuille, &self.blocs, &mut self.images, reste.is_zero(), x, l)
            };
            let pied = self.pied(ui, p, &a, x, l);
            ui.add_space(120.0);
            (s, pied, attend)
        });
        self.hauteur = sortie.inner_rect.height();
        self.course = (sortie.content_size.y - self.hauteur).max(0.0);
        if self.cible.is_none() {
            self.offset = sortie.state.offset.y;
        } else {
            self.cible = self.cible.map(|c| c.min(self.course));
        }
        let (s, pied, attend) = sortie.inner;
        if s.decalage != 0.0 {
            match &mut self.cible {
                Some(c) => {
                    *c += s.decalage;
                    self.offset += s.decalage;
                }
                None => self.saut = Some((self.offset + s.decalage).max(0.0)),
            }
            ctx.request_repaint();
        }
        if s.clic.is_some() {
            self.navigateur(&ctx, s.clic);
        }
        match pied {
            Some(Pied::Charge) => self.charge_complet(&ctx, &a.id),
            Some(g) => {
                self.du_flux = matches!(g, Pied::DuFlux);
                self.blocs = Self::blocs_de(&a, self.du_flux);
                self.cible = Some(0.0);
            }
            None => {}
        }

        // repère des touches cachées
        if alpha < 1.0 {
            let c = p.dim.gamma_multiply(0.45 * (1.0 - alpha));
            ui.painter().rect_filled(Rect::from_center_size(pos2(r.center().x, r.top() + 10.0), vec2(32.0, 4.0)), 2.0, c);
        }
        if alpha > 0.0 {
            let y = r.top() - if self.tiroir { 0.0 } else { 8.0 * (1.0 - alpha) };
            let mut u = enfant(ui, r, "touches");
            u.set_opacity(if self.tiroir { 1.0 } else { alpha });
            self.barre_touches(&mut u, p, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), HAUT_TOUCHES)), &a, defile, visible);
            if self.tiroir {
                let z = Rect::from_min_max(pos2(r.left(), r.top() + HAUT_TOUCHES), pos2(r.right(), zone.top()));
                self.tiroir_confort(&mut u, p, z, defile);
            }
        }
        if self.course > 0.0 {
            let f = (self.offset / self.course).clamp(0.0, 1.0);
            let b = if self.seul { 0.0 } else { 13.0 };
            let x = r.left() + b;
            ui.painter().hline(x..=x + (r.width() - 2.0 * b) * f, r.top() + 0.5, Stroke::new(2.0_f32, p.accent));
        }
        // pas tant que le texte complet arrive : le bout n'est pas encore le vrai
        if dessus && self.pousse.suit(-molette, au_bout && !attend) {
            self.avance(1);
            ctx.request_repaint();
        }
    }

    /// Trois groupes : l'article (molette crantée), ce qu'on en fait, et la façon de le lire (molette de taille).
    fn barre_touches(&mut self, ui: &mut Ui, p: &Pal, r: Rect, a: &Article, defile: f32, actif: bool) {
        let ctx = ui.ctx().clone();
        let rond = egui::Rounding { nw: 13.0, ne: 13.0, sw: 0.0, se: 0.0 };
        ui.painter().rect_filled(r, rond, p.panel);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, p.line));
        let garde = self.abos.sauvegardes.contains(&a.id);
        let mot = dessin::largeur(ui, tr("Plus tard"), theme::sans(corps::COURANT)) + 33.0;
        // à l'étroit : touches plus fines, marque-page au lieu de « Plus tard », flèches retirées
        let etroit = r.width() < 420.0 + mot;
        let (cote, ecart, groupe, lm) = if etroit { (32.0, 4.0, 4.0, 44.0) } else { (36.0, 6.0, 18.0, 88.0) };
        let lp = if etroit { cote } else { mot };
        let lt = 48.0;
        let fixe = lm + lp + 4.0 * cote + lt + 5.0 * ecart + 2.0 * groupe;
        let lo = (r.width() - 24.0 - fixe).clamp(54.0, 170.0);
        let ouvrir = if lo < 125.0 { tr("Ouvrir") } else { tr("Ouvrir l’original") };
        // au centre quand la fenêtre est plus large que les touches
        let mut x = r.center().x - (fixe + lo) / 2.0;
        let y = r.center().y - 1.0;
        let mut place = |l: f32, apres: f32| {
            let z = Rect::from_center_size(pos2(x + l / 2.0, y), vec2(l, 36.0));
            x += l + apres;
            z
        };
        let ui = &*ui;

        let noms = [tr("Article précédent"), tr("Article suivant")];
        let bulles = [tr("Article précédent (K)"), tr("Article suivant (J)")];
        let z = place(lm, groupe).expand2(vec2(0.0, 5.0));
        let (pas, tenue) = dessin::molette_crantee(ui, p, z, 20.0, noms, bulles, self.tours.0, defile, actif);
        self.sur_molette |= tenue;
        if tenue {
            son::prepare();
        }
        // un cran à la fois, et une pause entre deux : l'élan d'un pavé tactile marquerait lus trop d'articles
        let t = ctx.input(|i| i.time);
        if pas != 0 && t - self.tours.1 > 0.15 {
            let avant = self.sel.clone();
            self.avance(pas.signum() as isize);
            if self.sel != avant {
                self.tours = (self.tours.0 + pas.signum(), t);
                son::joue(son::Son::Article);
            }
        }

        if dessin::touche(ui, p, place(lo, ecart), tr("Ouvrir l’original"), tr("Ouvrir dans le navigateur (Entrée)"), Signe::Texte(ouvrir), Ton::Accent, actif) {
            self.navigateur(&ctx, a.lien.clone());
        }
        let signe = if etroit { Signe::Garde(garde) } else { Signe::Voyant(tr("Plus tard"), garde) };
        if dessin::touche(ui, p, place(lp, ecart), tr("Lire plus tard"), tr("Lire plus tard, ou retirer (S)"), signe, Ton::Normal, actif) {
            self.sauvegarde(&ctx);
        }
        let non_lu = !self.abos.lus.contains_key(&a.id);
        let bulle = if non_lu { tr("Marquer comme lu (U)") } else { tr("Remettre en non lu (U)") };
        if dessin::touche(ui, p, place(cote, ecart), tr("Non lu"), bulle, Signe::Point(non_lu), Ton::Normal, actif) {
            self.bascule_lu(&ctx);
        }
        if dessin::touche(ui, p, place(cote, groupe), tr("Exporter"), tr("Exporter en Markdown (E)"), Signe::Exporte, Ton::Normal, actif) {
            self.a_exporter = Some(a.id.clone());
        }

        let c = place(lt, ecart).center() - vec2(0.0, 3.0);
        let (min, max) = modele::TAILLES;
        let taille = dessin::Reglage {
            nom: tr("Taille du texte"),
            valeur: &self.reg.taille.to_string(),
            police: theme::mono(corps::ETIQUETTE),
            bulle: tr("Taille du texte (+ et −). Double clic : taille d’origine"),
            rang: rang(self.reg.taille, min, 1.0),
            rangs: rang(max, min, 1.0) + 1,
            origine: rang(Reglages::default().taille, min, 1.0),
        };
        let (neuf, tenue) = dessin::molette(ui, p, c, 15.0, &taille, defile, actif);
        self.sur_molette |= tenue;
        if let Some(n) = neuf {
            self.reg.taille = min + n as f32;
            self.sale_reg = true;
        }
        let ton = if self.tiroir { Ton::Enfonce } else { Ton::Normal };
        if dessin::touche(ui, p, place(cote, ecart), tr("Confort de lecture"), tr("Confort de lecture (A)"), Signe::Texte("Aa"), ton, actif) {
            self.tiroir = !self.tiroir;
        }
        let ton = if self.seul { Ton::Enfonce } else { Ton::Normal };
        if dessin::touche(ui, p, place(cote, ecart), tr("Lecture seule"), tr("Lecture seule (F)"), Signe::Cadre, ton, actif) {
            self.seul = !self.seul;
        }
    }

    /// Une rangée de commandes : des molettes, et un curseur pour la largeur du texte. La taille du texte est dans la barre, juste au-dessus.
    fn tiroir_confort(&mut self, ui: &mut Ui, p: &Pal, r: Rect, defile: f32) {
        ui.painter().rect_filled(r, 0.0, if self.seul { p.key } else { p.body });
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, p.line));
        let avant = self.reg.clone();
        let d = Reglages::default();
        let ui = &*ui;
        let par_rang = par_rang(r.width());
        let large = r.width().min(640.0);
        const CURSEUR: usize = 2;
        let mut tenues = false;
        let mut commande = |i: usize, nom: &str, valeur: &str, police: egui::FontId, bulle: &str, (rang, rangs, origine): (usize, usize, usize)| {
            // la colonne du curseur est plus large : il lui faut de la course
            let bords: &[f32] = if par_rang == 4 { &[0.0, 0.19, 0.39, 0.77, 1.0] } else { &[0.0, 0.5, 1.0] };
            let (g, d) = (bords[i % par_rang] * large, bords[i % par_rang + 1] * large);
            let col = d - g;
            let c = pos2(r.center().x - large / 2.0 + (g + d) / 2.0, r.top() + (i / par_rang) as f32 * RANGEE + 69.0);
            let g = dessin::texte(ui, &nom.to_uppercase(), theme::mono(corps::ETIQUETTE), p.dim, col - 8.0, 1);
            ui.painter().galley(pos2(c.x - g.size().x / 2.0, r.top() + (i / par_rang) as f32 * RANGEE + 14.0), g, p.dim);
            let reglage = dessin::Reglage { nom, valeur, police, bulle, rang, rangs, origine };
            let (neuf, tenue) = if i == CURSEUR {
                dessin::curseur(ui, p, c, col - 32.0, &reglage, defile)
            } else {
                dessin::molette(ui, p, c, 21.0, &reglage, defile, true)
            };
            tenues |= tenue;
            neuf
        };
        let choix = tr("Un clic passe au choix suivant");
        let valeur = tr("Glisser ou tourner la molette. Double clic : réglage d’origine");

        let polices = [(Police::Technique, tr("Technique")), (Police::Livre, tr("Livre")), (Police::Lisible, tr("Lisible"))];
        let i = polices.iter().position(|v| v.0 == self.reg.police).unwrap_or(0);
        if let Some(n) = commande(0, tr("Police"), polices[i].1, theme::lecture(polices[i].0, false, corps::COURANT), choix, (i, 3, 0)) {
            self.reg.police = polices[n].0;
        }
        let ((min, max), pas) = (modele::INTERLIGNES, 0.05);
        let v = (rang(self.reg.interligne, min, pas), rang(max, min, pas) + 1, rang(d.interligne, min, pas));
        if let Some(n) = commande(1, tr("Interligne"), &nombre(self.reg.interligne), theme::mono(corps::NOTE), valeur, v) {
            self.reg.interligne = ((min + n as f32 * pas) * 100.0).round() / 100.0;
        }
        let ((min, max), pas) = (modele::LARGEURS, 20.0);
        let v = (rang(self.reg.largeur, min, pas), rang(max, min, pas) + 1, rang(d.largeur, min, pas));
        if let Some(n) = commande(CURSEUR, tr("Largeur du texte"), &format!("{} px", self.reg.largeur), theme::mono(corps::NOTE), valeur, v) {
            self.reg.largeur = min + n as f32 * pas;
        }
        let densites = [(Densite::Compacte, tr("Compacte")), (Densite::Normale, tr("Normale")), (Densite::Aeree, tr("Aérée"))];
        let i = densites.iter().position(|v| v.0 == self.reg.densite).unwrap_or(1);
        if let Some(n) = commande(3, tr("Densité des listes"), densites[i].1, theme::sans(corps::COURANT), choix, (i, 3, 1)) {
            self.reg.densite = densites[n].0;
        }
        self.sur_molette |= tenues;

        let t = tr("Rétablir les réglages d’origine");
        let z = Rect::from_center_size(pos2(r.center().x, r.bottom() - 21.0), vec2(dessin::largeur(ui, t, theme::sans(corps::COURANT)), 24.0));
        let rep = dessin::bouton(ui, z, Id::new("retablir"), t);
        let c = if rep.hovered() { p.ink } else { p.dim };
        let m = ui.painter().text(z.left_center(), Align2::LEFT_CENTER, t, theme::sans(corps::COURANT), c);
        ui.painter().hline(m.x_range(), m.bottom() + 1.0, Stroke::new(1.0_f32, c));
        dessin::contour_focus(ui, p, &rep, 4.0);
        if rep.clicked() {
            self.reg.retablit_lecture();
        }
        self.sale_reg |= self.reg != avant;
    }

    /// État d'un flux, d'après les lectures passées et son dernier article.
    fn santes(&self) -> Vec<Sante> {
        let t = modele::maintenant();
        // les articles sont triés du plus récent au plus ancien
        let mut derniers: HashMap<&str, i64> = HashMap::new();
        for a in &self.articles {
            derniers.entry(a.flux.as_str()).or_insert(a.date);
        }
        self.abos.flux.iter().map(|f| suivi::sante(self.suivis.get(&f.url), derniers.get(f.url.as_str()).copied(), t)).collect()
    }

    fn page_flux(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let ctx = ui.ctx().clone();
        let t = modele::maintenant();
        let santes = self.santes();
        let morts = santes.iter().filter(|s| s.mort()).count();
        let mut comptes: HashMap<&str, (usize, i64)> = HashMap::new();
        for a in &self.articles {
            let c = comptes.entry(a.flux.as_str()).or_insert((0, a.date));
            c.0 += (!self.abos.lus.contains_key(&a.id) && !self.masque(a)) as usize;
        }
        enum Faire {
            Monte(usize),
            Descend(usize),
            Supprime(String),
            Reessaie(String),
            ReessaieTout,
            Commence(String, String),
            Range(String),
            Dossier(String, bool),
            Defait(String),
            Renomme,
            Abandonne,
            Importe,
            Exporte,
        }
        let mut faire = None;
        let mut u = enfant(ui, r, "page-flux");
        ScrollArea::vertical().id_salt("page-flux").auto_shrink(false).show(&mut u, |ui| {
            let dispo = ui.available_width();
            let l = (dispo - 64.0).min(860.0);
            let x = (dispo - l) / 2.0;
            ui.add_space(34.0);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, 36.0), Sense::hover());
            ui.painter().text(z.left_center() + vec2(x, 0.0), Align2::LEFT_CENTER, tr("Gérer les flux"), theme::gras(corps::PAGE), p.ink);
            let mut d = z.left() + x + l;
            let mut action = |ui: &Ui, nom: &str, bulle: &str| {
                let l = dessin::largeur(ui, nom, theme::sans(corps::TEXTE)) + 28.0;
                let b = Rect::from_min_size(pos2(d - l, z.center().y - 17.0), vec2(l, 34.0));
                d -= l + 6.0;
                dessin::pilule_dans(ui, p, b, Id::new(nom), nom, theme::sans(corps::TEXTE), false, true).on_hover_text(bulle).clicked()
            };
            if !self.abos.flux.is_empty() && action(ui, tr("Exporter"), tr("Enregistrer la liste dans un fichier OPML")) {
                faire = Some(Faire::Exporte);
            }
            if action(ui, tr("Importer"), tr("Ajouter les flux d’un fichier OPML")) {
                faire = Some(Faire::Importe);
            }
            ui.add_space(18.0);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, 34.0), Sense::hover());
            let z = Rect::from_min_size(z.min + vec2(x, 0.0), vec2(l, 34.0));
            let mut u = ui.new_child(UiBuilder::new().id_salt("filtres").max_rect(z).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let pannes = self.abos.flux.iter().filter(|f| self.erreurs.contains_key(&f.url)).count();
            for (v, nom, n) in [(Filtre::Tous, tr("Tous"), santes.len()), (Filtre::EnPanne, tr("En panne"), pannes), (Filtre::Morts, tr("Morts"), morts)] {
                if v == Filtre::EnPanne && n == 0 && self.filtre != v {
                    continue;
                }
                if dessin::pilule(&mut u, p, &format!("{nom} ({n})"), theme::sans(corps::TEXTE), self.filtre == v).clicked() {
                    self.filtre = v;
                }
            }
            if self.filtre == Filtre::EnPanne && pannes > 1 && self.en_cours.is_empty() && dessin::pilule(&mut u, p, tr("Tout réessayer"), theme::sans(corps::TEXTE), false).clicked() {
                faire = Some(Faire::ReessaieTout);
            }
            ui.add_space(14.0);
            let note = |ui: &mut Ui, t: &str| {
                let g = dessin::texte(ui, t, theme::sans(corps::TEXTE), p.dim, l, 4);
                let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 14.0), Sense::hover());
                ui.painter().galley(z.min + vec2(x, 0.0), g, p.dim);
            };
            if self.abos.flux.is_empty() {
                note(ui, tr("Aucun flux. Colle l’adresse d’un site avec « Ajouter un flux », ou importe une liste existante."));
            } else if self.filtre == Filtre::EnPanne {
                note(ui, if pannes == 0 { tr("Aucun flux en panne : tous ont répondu.") } else { tr("Ces flux n’ont pas répondu à la dernière actualisation. C’est souvent passager.") });
            } else if self.filtre == Filtre::Morts {
                note(ui, if morts == 0 { tr("Aucun flux mort : tous répondent et publient encore.") } else { tr("Ces flux ne répondent plus depuis 3 jours, n’existent plus, ou n’ont rien publié depuis 6 mois.") });
            }
            let dossiers = self.abos.dossiers();
            let meme = |i: usize, j: usize| self.abos.flux.get(j).is_some_and(|f| f.dossier == self.abos.flux[i].dossier);
            for (i, (f, s)) in self.abos.flux.iter().zip(&santes).enumerate() {
                let erreur = self.erreurs.get(&f.url);
                let garde = match self.filtre {
                    Filtre::Tous => true,
                    Filtre::EnPanne => erreur.is_some(),
                    Filtre::Morts => s.mort(),
                };
                if !garde {
                    continue;
                }
                let dossier = f.dossier.as_ref().filter(|_| self.filtre == Filtre::Tous);
                if let Some(nom) = dossier.filter(|_| i == 0 || !meme(i, i - 1)) {
                    let (z, _) = ui.allocate_exact_size(vec2(dispo, 60.0), Sense::hover());
                    let z = Rect::from_min_size(z.min + vec2(x, 0.0), vec2(l, 60.0));
                    ui.painter().hline(z.x_range(), z.top(), Stroke::new(1.0_f32, p.line));
                    let y = z.center().y;
                    let id = Id::new(("gestion-dossier", nom));
                    if let Some((_, saisi, debut)) = self.renomme.as_mut().filter(|r| r.0 == cle_dossier(nom)) {
                        match champ_nom(ui, p, z, id, saisi, debut) {
                            Some(true) => faire = Some(Faire::Renomme),
                            Some(false) => faire = Some(Faire::Abandonne),
                            None => {}
                        }
                    } else {
                        let mut d = z.right();
                        let mut pil = |nom: &str| {
                            let l = dessin::largeur(ui, nom, theme::sans(corps::COURANT)) + 26.0;
                            let b = Rect::from_min_size(pos2(d - l, y - 15.0), vec2(l, 30.0));
                            d -= l + 6.0;
                            dessin::pilule_dans(ui, p, b, id.with(nom), nom, theme::sans(corps::COURANT), false, true)
                        };
                        if pil(tr("Supprimer")).on_hover_text(tr("Ses flux restent dans la liste")).clicked() {
                            faire = Some(Faire::Defait(nom.clone()));
                        }
                        if pil(tr("Renommer")).clicked() {
                            faire = Some(Faire::Commence(cle_dossier(nom), nom.clone()));
                        }
                        let n = dossiers.iter().position(|d| d == nom).unwrap_or(0);
                        if dessin::fleche(ui, p, pos2(d - 15.0, y), id.with("bas"), tr("Descendre le dossier"), false, n + 1 < dossiers.len()) {
                            faire = Some(Faire::Dossier(nom.clone(), false));
                        }
                        if dessin::fleche(ui, p, pos2(d - 47.0, y), id.with("haut"), tr("Monter le dossier"), true, n > 0) {
                            faire = Some(Faire::Dossier(nom.clone(), true));
                        }
                        let g = dessin::texte(ui, nom, theme::gras(corps::SECTION), p.ink, d - 80.0 - z.left(), 1);
                        ui.painter().galley(pos2(z.left(), y - g.size().y / 2.0), g, p.ink);
                    }
                }
                let retrait = if dossier.is_some() { 22.0 } else { 0.0 };
                let (z, _) = ui.allocate_exact_size(vec2(dispo, 64.0), Sense::hover());
                let z = Rect::from_min_size(z.min + vec2(x + retrait, 0.0), vec2(l - retrait, 64.0));
                ui.painter().hline(z.x_range(), z.top(), Stroke::new(1.0_f32, p.line));
                let y = z.center().y;
                let id = Id::new(("gestion", &f.url));
                let attend = self.en_cours.contains(&f.url);
                let (non_lus, dernier) = comptes.get(f.url.as_str()).map_or((0, None), |c| (c.0, Some(c.1)));
                let etat = match s {
                    _ if attend => tr("Actualisation…").to_string(),
                    // toutes les erreurs du moment, même quand la connexion seule est en cause
                    Sante::Inconnue | Sante::Actif if erreur.is_some() => f!("Ne répond pas. {}", erreur.map_or(String::new(), |e| langue::erreur(e))),
                    Sante::Inconnue => tr("Pas encore lu").into(),
                    Sante::Actif => {
                        let n = match non_lus {
                            0 => tr("tout est lu").into(),
                            1 => tr("1 non lu").into(),
                            n => f!("{} non lus", n),
                        };
                        f!("Dernier article il y a {}, {}", suivi::duree(t - dernier.unwrap_or(t)), n)
                    }
                    Sante::Panne(e) => f!("Ne répond pas. {}", langue::erreur(&e)),
                    Sante::NeRepondPlus(d, e) if t - d >= 86_400 => f!("Ne répond plus depuis {}. {}", suivi::duree(t - d), langue::erreur(&e)),
                    Sante::NeRepondPlus(_, e) => f!("N’existe plus à cette adresse. {}", langue::erreur(&e)),
                    Sante::Silencieux(Some(d)) => f!("Rien publié depuis {}", suivi::duree(t - d)),
                    Sante::Silencieux(None) => tr("Ce flux est vide").into(),
                };
                let souci = !attend && (s.mort() || erreur.is_some() || matches!(s, Sante::Panne(_)));

                let edite = self.renomme.as_mut().filter(|r| r.0 == f.url);
                if let Some((_, nom, debut)) = edite {
                    match champ_nom(ui, p, z, id, nom, debut) {
                        Some(true) => faire = Some(Faire::Renomme),
                        Some(false) => faire = Some(Faire::Abandonne),
                        None => {}
                    }
                    continue;
                }

                // à droite, de la fin vers le début
                let mut d = z.right();
                let mut pil = |ui: &Ui, nom: &str, plein: bool| {
                    let l = dessin::largeur(ui, nom, theme::sans(corps::COURANT)) + 26.0;
                    let b = Rect::from_min_size(pos2(d - l, y - 15.0), vec2(l, 30.0));
                    d -= l + 6.0;
                    dessin::pilule_dans(ui, p, b, id.with(nom), nom, theme::sans(corps::COURANT), plein, true).clicked()
                };
                if pil(ui, tr("Supprimer"), false) {
                    faire = Some(Faire::Supprime(f.url.clone()));
                }
                if self.filtre == Filtre::Tous && pil(ui, tr("Ranger"), false) {
                    faire = Some(Faire::Range(f.url.clone()));
                }
                if pil(ui, tr("Renommer"), false) {
                    faire = Some(Faire::Commence(f.url.clone(), f.titre.clone()));
                }
                if souci && !matches!(s, Sante::Silencieux(_)) && pil(ui, tr("Réessayer"), false) {
                    faire = Some(Faire::Reessaie(f.url.clone()));
                }
                if self.filtre == Filtre::Tous {
                    if dessin::fleche(ui, p, pos2(d - 15.0, y), id.with("bas"), tr("Descendre"), false, meme(i, i + 1)) {
                        faire = Some(Faire::Descend(i));
                    }
                    if dessin::fleche(ui, p, pos2(d - 47.0, y), id.with("haut"), tr("Monter"), true, i > 0 && meme(i, i - 1)) {
                        faire = Some(Faire::Monte(i));
                    }
                    d -= 70.0;
                }
                let lt = d - z.left() - 10.0;
                let c = if souci { p.accent_texte } else { p.dim };
                let g1 = dessin::texte(ui, &f.titre, theme::gras(corps::TEXTE), p.ink, lt, 1);
                let g2 = dessin::texte(ui, &etat, theme::sans(corps::COURANT), c, lt, 1);
                ui.painter().galley(pos2(z.left(), y - 21.0), g1, p.ink);
                ui.painter().galley(pos2(z.left(), y + 2.0), g2, c);
                let zt = Rect::from_min_max(pos2(z.left(), z.top() + 4.0), pos2(d - 10.0, z.bottom() - 4.0));
                ui.interact(zt, id.with("texte"), Sense::hover()).on_hover_text(if souci { format!("{etat}\n{}", f.url) } else { f.url.clone() });
            }
            ui.add_space(40.0);
        });
        match faire {
            Some(Faire::Monte(i)) => self.abos.flux.swap(i, i - 1),
            Some(Faire::Descend(i)) => self.abos.flux.swap(i, i + 1),
            Some(Faire::Supprime(u)) => self.supprime(&ctx, &u),
            Some(Faire::Reessaie(u)) => self.telecharge(&ctx, [u].into()),
            Some(Faire::ReessaieTout) => {
                let urls = self.abos.flux.iter().map(|f| f.url.clone()).filter(|u| self.erreurs.contains_key(u)).collect();
                self.telecharge(&ctx, urls);
            }
            Some(Faire::Range(url)) => {
                self.rangement = Some(Rangement { url, saisie: String::new(), debut: true });
                return;
            }
            Some(Faire::Dossier(d, haut)) => self.abos.deplace_dossier(&d, haut),
            Some(Faire::Defait(d)) => self.defait_dossier(&ctx, &d),
            Some(Faire::Commence(u, n)) => self.renomme = Some((u, n, true)),
            Some(Faire::Abandonne) => self.renomme = None,
            Some(Faire::Importe) => return self.choisit_import(&ctx),
            Some(Faire::Exporte) => return self.choisit_export(&ctx),
            Some(Faire::Renomme) => {
                let Some((u, n, _)) = self.renomme.take() else { return };
                let n = n.trim();
                if n.is_empty() {
                    return;
                }
                if let Some(d) = u.strip_prefix("dossier:") {
                    return self.renomme_dossier(d, n);
                }
                if let Some(f) = self.abos.flux.iter_mut().find(|f| f.url == u) {
                    f.titre = n.into();
                }
                self.articles.iter_mut().filter(|a| a.flux == u).for_each(|a| a.source = n.into());
                self.sale_articles = true;
            }
            None => return,
        }
        self.sale_abos = true;
    }

    fn page_reglages(&mut self, ui: &mut Ui, p: &Pal, r: Rect) {
        let avant = self.reg.clone();
        let dossier = self.dossier_copies();
        let liste = self.copies.get_or_insert_with(|| copies::liste(&dossier)).clone();
        let mut geste = None;
        let etat = self.etat_synchro();
        let (en_cours, rate) = (self.lien.en_cours, self.lien.erreur.is_some());
        let mut u = enfant(ui, r, "page-reglages");
        ScrollArea::vertical().id_salt("page-reglages").auto_shrink(false).show(&mut u, |ui| {
            let dispo = ui.available_width();
            let l = (dispo - 64.0).min(640.0);
            let x = (dispo - l) / 2.0;
            ui.add_space(34.0);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, 36.0), Sense::hover());
            ui.painter().text(z.left_center() + vec2(x, 0.0), Align2::LEFT_CENTER, tr("Réglages"), theme::gras(corps::PAGE), p.ink);
            let version = concat!("Oto Reader ", env!("CARGO_PKG_VERSION"));
            ui.painter().text(z.left_center() + vec2(x + l, 2.0), Align2::RIGHT_CENTER, version, theme::sans(corps::COURANT), p.dim);
            ui.add_space(22.0);
            let rangee = |ui: &mut Ui, nom: &str, f: &mut dyn FnMut(&mut Ui)| {
                let (z, _) = ui.allocate_exact_size(vec2(dispo, 64.0), Sense::hover());
                let z = Rect::from_min_size(z.min + vec2(x, 0.0), vec2(l, 64.0));
                ui.painter().hline(z.x_range(), z.top(), Stroke::new(1.0_f32, p.line));
                ui.painter().text(z.left_center(), Align2::LEFT_CENTER, nom, theme::sans(corps::TEXTE), p.ink);
                let d = Rect::from_min_max(pos2(z.left() + 170.0, z.top()), z.max);
                let mut u = ui.new_child(UiBuilder::new().id_salt(nom).max_rect(d).layout(egui::Layout::left_to_right(egui::Align::Center)));
                f(&mut u);
            };
            let reg = &mut self.reg;
            rangee(ui, tr("Thème"), &mut |ui| {
                for (v, n) in [(Theme::Sombre, tr("Sombre corail")), (Theme::Clair, tr("Clair orange"))] {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.theme == v).clicked() {
                        reg.theme = v;
                    }
                }
            });
            rangee(ui, tr("Langue"), &mut |ui| {
                for (v, n) in Langue::TOUTES {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), langue::courante() == v).clicked() {
                        reg.langue = Some(v);
                        langue::choisit(reg.langue);
                    }
                }
            });
            rangee(ui, tr("Actualiser toutes les"), &mut |ui| {
                for (v, n) in [(15, tr("15 min")), (30, tr("30 min")), (60, tr("1 h"))] {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.minutes == v).clicked() {
                        reg.minutes = v;
                    }
                }
            });
            if maj::possible() {
                rangee(ui, tr("Nouvelles versions"), &mut |ui| {
                    for (v, n) in [(true, tr("Signalées")), (false, tr("Ignorées"))] {
                        if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.cherche_versions == v).clicked() {
                            reg.cherche_versions = v;
                        }
                    }
                });
            }
            let relie = reg.synchro.as_ref().map(|c| c.service());
            rangee(ui, tr("Synchronisation"), &mut |ui| {
                let Some(service) = relie else {
                    for s in Service::TOUS {
                        if dessin::pilule(ui, p, s.nom(), theme::sans(corps::TEXTE), false).clicked() {
                            geste = Some(Geste::Relier(s));
                        }
                    }
                    return;
                };
                if dessin::pilule(ui, p, tr("Synchroniser"), theme::sans(corps::TEXTE), false).clicked() && !en_cours {
                    geste = Some(Geste::Synchroniser);
                }
                if rate && dessin::pilule(ui, p, tr("Reconnecter"), theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::Relier(service));
                }
                if dessin::pilule(ui, p, tr("Déconnecter"), theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::Delier);
                }
            });
            let g = dessin::texte(ui, &etat, theme::sans(corps::COURANT), p.dim, l - 170.0, 3);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 14.0), Sense::hover());
            ui.painter().galley(z.min + vec2(x + 170.0, 0.0), g, p.dim);
            rangee(ui, tr("Images des articles"), &mut |ui| {
                for (v, n) in [(true, tr("Affichées")), (false, tr("Masquées"))] {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.images == v).clicked() {
                        reg.images = v;
                    }
                }
            });
            rangee(ui, tr("Vignettes des listes"), &mut |ui| {
                for (v, n) in [(true, tr("Affichées")), (false, tr("Masquées"))] {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.vignettes == v).clicked() {
                        reg.vignettes = v;
                    }
                }
            });
            if son::possible() {
                rangee(ui, tr("Sons des commandes"), &mut |ui| {
                    for (v, n) in [(true, tr("Activés")), (false, tr("Coupés"))] {
                        if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.sons == v).clicked() {
                            reg.sons = v;
                        }
                    }
                });
            }
            rangee(ui, tr("Articles lus"), &mut |ui| {
                for (v, n) in [(false, tr("Masqués")), (true, tr("Affichés"))] {
                    if dessin::pilule(ui, p, n, theme::sans(corps::TEXTE), reg.montre_lus == v).clicked() {
                        reg.montre_lus = v;
                    }
                }
            });
            rangee(ui, tr("Mots masqués"), &mut |ui| {
                let (c, _) = ui.allocate_exact_size(vec2(260.0, 36.0), Sense::hover());
                ui.painter().rect(c, rond::MOYEN, p.key, Stroke::new(1.0_f32, p.line));
                let champ = egui::TextEdit::singleline(&mut self.mot_saisi)
                    .id(Id::new("mot-masque"))
                    .hint_text(egui::RichText::new(tr("bon plan, horoscope")).color(p.dim))
                    .font(theme::sans(corps::TEXTE))
                    .text_color(p.ink)
                    .char_limit(200)
                    .frame(false);
                let rep = ui.new_child(UiBuilder::new().max_rect(c)).put(c.shrink2(vec2(12.0, 8.0)), champ);
                let entree = rep.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(6.0);
                if dessin::pilule(ui, p, tr("Ajouter"), theme::sans(corps::TEXTE), false).clicked() || entree {
                    masque::ajoute(&mut reg.mots, &std::mem::take(&mut self.mot_saisi));
                    if entree {
                        rep.request_focus();
                    }
                }
            });
            // une pilule par mot, à la ligne quand il n'y a plus de place
            let (mut retire, mut ligne, mut dx) = (None, None, 0.0);
            for (i, m) in reg.mots.iter().enumerate() {
                let g = dessin::texte(ui, m, theme::sans(corps::COURANT), p.ink, 320.0, 1);
                let lm = g.size().x + 46.0;
                if ligne.is_none() || dx + lm > l - 170.0 {
                    ligne = Some(ui.allocate_exact_size(vec2(dispo, 36.0), Sense::hover()).0);
                    dx = 0.0;
                }
                let b = Rect::from_min_size(ligne.unwrap_or(Rect::NOTHING).min + vec2(x + 170.0 + dx, 0.0), vec2(lm, 30.0));
                dx += lm + 6.0;
                let rep = dessin::pilule_dans(ui, p, b, Id::new(("mot", m)), "", theme::sans(corps::COURANT), false, true).on_hover_text(tr("Ne plus masquer"));
                ui.painter().galley(pos2(b.left() + 14.0, b.center().y - g.size().y / 2.0), g, p.ink);
                dessin::croix(ui, pos2(b.right() - 17.0, b.center().y), 3.5, p.dim);
                if rep.clicked() {
                    retire = Some(i);
                }
            }
            if let Some(i) = retire {
                reg.mots.remove(i);
            }
            let t = match self.masques.as_ref().map_or(0, |m| m.len()) {
                _ if reg.mots.is_empty() => tr("Les articles dont le titre contient ces mots n’apparaissent plus, sauf dans « À lire plus tard ».").into(),
                0 => tr("Aucun article masqué en ce moment.").to_string(),
                1 => tr("1 article masqué en ce moment.").into(),
                n => f!("{} articles masqués en ce moment.", n),
            };
            let g = dessin::texte(ui, &t, theme::sans(corps::COURANT), p.dim, l - 170.0, 3);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 14.0), Sense::hover());
            ui.painter().galley(z.min + vec2(x + 170.0, 0.0), g, p.dim);
            let notes = reg.notes.clone();
            rangee(ui, tr("CSS des articles"), &mut |ui| {
                if dessin::pilule(ui, p, tr("Insérer un exemple"), theme::sans(corps::TEXTE), false).clicked() {
                    if !reg.css.trim().is_empty() {
                        reg.css = format!("{}\n\n", reg.css.trim_end());
                    }
                    reg.css.push_str(css::EXEMPLE);
                }
            });
            champ_css(ui, p, reg, &mut self.feuille, &mut self.images, x, l);
            rangee(ui, tr("Articles exportés"), &mut |ui| {
                let mot = if notes.is_some() { tr("Changer de dossier") } else { tr("Choisir un dossier") };
                if dessin::pilule(ui, p, mot, theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::Notes);
                }
            });
            let t = notes.map_or(tr("Le dossier sera demandé au premier export. Par exemple, un dossier de ton coffre Obsidian.").into(), |d| f!("Notes Markdown rangées dans {}", d.display()));
            let g = dessin::texte(ui, &t, theme::sans(corps::COURANT), p.dim, l - 170.0, 3);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 14.0), Sense::hover());
            ui.painter().galley(z.min + vec2(x + 170.0, 0.0), g, p.dim);
            let choisi = reg.copies.is_some();
            rangee(ui, tr("Copies de sécurité"), &mut |ui| {
                if dessin::pilule(ui, p, tr("Copier maintenant"), theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::Copier);
                }
                if dessin::pilule(ui, p, tr("Changer de dossier"), theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::Choisir);
                }
                if choisi && dessin::pilule(ui, p, tr("Par défaut"), theme::sans(corps::TEXTE), false).clicked() {
                    geste = Some(Geste::ParDefaut);
                }
            });
            let t = f!("Une copie par jour, les 10 dernières sont gardées dans {}", dossier.display());
            let g = dessin::texte(ui, &t, theme::sans(corps::COURANT), p.dim, l - 170.0, 3);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, g.size().y + 8.0), Sense::hover());
            ui.painter().galley(z.min + vec2(x + 170.0, 0.0), g, p.dim);
            let ici = copies::machine();
            for c in liste.iter().take(5) {
                let (z, _) = ui.allocate_exact_size(vec2(dispo, 42.0), Sense::hover());
                let z = Rect::from_min_size(z.min + vec2(x + 170.0, 0.0), vec2(l - 170.0, 42.0));
                let confirme = self.a_confirmer.as_ref() == Some(&c.chemin);
                let mot = if confirme { tr("Confirmer") } else { tr("Restaurer") };
                let lb = dessin::largeur(ui, mot, theme::sans(corps::COURANT)) + 26.0;
                let b = Rect::from_min_size(pos2(z.right() - lb, z.center().y - 15.0), vec2(lb, 30.0));
                let mut d = f!("{} flux, {} à lire plus tard", c.flux, c.sauvegardes);
                if c.machine != ici {
                    d = format!("{}, {d}", c.machine);
                }
                let lt = z.width() - lb - 10.0;
                let g1 = dessin::texte(ui, &date_longue(c.date), theme::sans(corps::TEXTE), p.ink, lt, 1);
                let g2 = dessin::texte(ui, &d, theme::sans(corps::COURANT), p.dim, lt, 1);
                ui.painter().galley(pos2(z.left(), z.top() + 3.0), g1, p.ink);
                ui.painter().galley(pos2(z.left(), z.top() + 22.0), g2, p.dim);
                if dessin::pilule_dans(ui, p, b, Id::new(("copie", &c.chemin)), mot, theme::sans(corps::COURANT), confirme, true).clicked() {
                    geste = Some(if confirme { Geste::Restaurer(c.chemin.clone()) } else { Geste::Demander(c.chemin.clone()) });
                }
            }
            ui.add_space(34.0);
            let (z, _) = ui.allocate_exact_size(vec2(dispo, 26.0), Sense::hover());
            ui.painter().text(z.left_center() + vec2(x, 0.0), Align2::LEFT_CENTER, tr("Raccourcis"), theme::gras(corps::SECTION), p.ink);
            ui.add_space(10.0);
            for (t, n) in [
                ("J  K", tr("Article suivant, précédent")),
                (tr("Espace"), tr("Descendre, puis article suivant")),
                (tr("Maj + Espace"), tr("Remonter")),
                (tr("Entrée"), tr("Ouvrir dans le navigateur")),
                ("S", tr("Lire plus tard, ou retirer")),
                ("U", tr("Remettre en non lu, ou en lu")),
                (tr("Maj + A"), tr("Tout marquer comme lu")),
                ("E", tr("Exporter en Markdown")),
                ("F", tr("Lecture seule")),
                ("A", tr("Confort de lecture")),
                ("+  −", tr("Agrandir, réduire le texte")),
                ("R", tr("Actualiser les flux")),
                (tr("Échap"), tr("Fermer, revenir")),
            ] {
                let (z, _) = ui.allocate_exact_size(vec2(dispo, 30.0), Sense::hover());
                let g = z.left_center() + vec2(x, 0.0);
                ui.painter().text(g, Align2::LEFT_CENTER, t, theme::mono(corps::COURANT), p.accent_texte);
                ui.painter().text(g + vec2(170.0, 0.0), Align2::LEFT_CENTER, n, theme::sans(corps::TEXTE), p.ink);
            }
            ui.add_space(40.0);
        });
        if self.reg != avant {
            self.sale_reg = true;
            if self.reg.minutes != avant.minutes {
                self.prochaine = Instant::now() + Duration::from_secs(self.reg.minutes as u64 * 60);
            }
            if self.reg.mots != avant.mots {
                self.masques = None;
            }
            if self.reg.montre_lus != avant.montre_lus {
                self.range_lus();
            }
            theme::applique(ui.ctx(), &theme::palette(self.reg.theme));
        }
        if let Some(g) = geste {
            self.geste(&ui.ctx().clone(), g);
        }
    }

    fn fenetre_rangement(&mut self, ctx: &Context, p: &Pal, ecran: Rect) {
        let Some(a) = &mut self.rangement else { return };
        let Some(f) = self.abos.flux.iter().find(|f| f.url == a.url) else {
            self.rangement = None;
            return;
        };
        let mut choix = vec![(None, tr("Sans dossier").to_string())];
        choix.extend(self.abos.dossiers().into_iter().map(|d| (Some(d.clone()), d)));
        let (mut vers, mut ferme) = (None, false);
        egui::Area::new(Id::new("voile")).order(egui::Order::Middle).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let rep = ui.allocate_rect(ecran, Sense::click());
            ui.painter().rect_filled(ecran, 0.0, Color32::from_black_alpha(160));
            ferme |= rep.clicked();
        });
        // place des pilules, rangées à la ligne
        let larg = 392.0;
        let mut places = vec![];
        let (mut x, mut y) = (0.0, 0.0);
        for (_, nom) in &choix {
            let l = (ctx.fonts(|t| t.layout_no_wrap(nom.clone(), theme::sans(corps::TEXTE), p.ink)).size().x + 28.0).min(larg);
            if x > 0.0 && x + l > larg {
                (x, y) = (0.0, y + 40.0);
            }
            places.push(Rect::from_min_size(pos2(x, y), vec2(l, 34.0)));
            x += l + 6.0;
        }
        let total = y + 34.0;
        let vu = total.min(234.0);
        let r = Rect::from_center_size(ecran.center(), vec2(440.0, 200.0 + vu));
        egui::Area::new(Id::new("rangement")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            ui.allocate_rect(r, Sense::click());
            ui.painter().rect(r, rond::PANNEAU, p.panel, Stroke::new(1.0_f32, p.line));
            let g = dessin::texte(ui, &f!("Ranger {}", f.titre), theme::gras(corps::SECTION), p.ink, larg, 1);
            ui.painter().galley(pos2(r.left() + 24.0, r.top() + 36.0 - g.size().y / 2.0), g, p.ink);
            let z = Rect::from_min_size(r.min + vec2(24.0, 62.0), vec2(larg + 10.0, vu));
            let mut u = ui.new_child(UiBuilder::new().id_salt("dossiers").max_rect(z));
            ScrollArea::vertical().id_salt("dossiers").auto_shrink(false).show(&mut u, |ui| {
                let (zone, _) = ui.allocate_exact_size(vec2(larg, total), Sense::hover());
                for ((d, nom), b) in choix.iter().zip(&places) {
                    let b = b.translate(zone.min.to_vec2());
                    if dessin::pilule_dans(ui, p, b, Id::new(("vers", d)), nom, theme::sans(corps::TEXTE), f.dossier == *d, true).clicked() {
                        vers = Some(d.clone());
                    }
                }
            });
            let y = z.bottom() + 16.0;
            let c = Rect::from_min_size(pos2(r.left() + 24.0, y), vec2(larg - 88.0, 40.0));
            ui.painter().rect(c, rond::MOYEN, p.body, Stroke::new(1.0_f32, p.line));
            let champ = egui::TextEdit::singleline(&mut a.saisie)
                .id(Id::new("nouveau-dossier"))
                .hint_text(egui::RichText::new(tr("Nouveau dossier")).color(p.dim))
                .font(theme::sans(corps::TEXTE))
                .text_color(p.ink)
                .char_limit(40)
                .frame(false);
            let rep = ui.put(c.shrink2(vec2(12.0, 9.0)), champ);
            if std::mem::take(&mut a.debut) {
                rep.request_focus();
            }
            let mut cree = rep.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let z = Rect::from_min_size(pos2(c.right() + 8.0, y + 2.0), vec2(80.0, 36.0));
            let nom = self.abos.nom_dossier(&a.saisie);
            let b = dessin::bouton(ui, z, Id::new("cree-dossier"), tr("Créer"));
            ui.painter().rect_filled(z, 18.0, if nom.is_some() { p.accent } else { p.accent.gamma_multiply(0.5) });
            ui.painter().text(z.center(), Align2::CENTER_CENTER, tr("Créer"), theme::sans(corps::TEXTE), p.sur_accent);
            dessin::contour_focus(ui, p, &b, 19.0);
            cree |= b.clicked();
            if cree && nom.is_some() {
                vers = Some(nom);
            }
            let z = Rect::from_min_size(pos2(r.right() - 24.0 - 92.0, r.bottom() - 58.0), vec2(92.0, 36.0));
            ferme |= dessin::pilule_dans(ui, p, z, Id::new("rangement-non"), tr("Annuler"), theme::sans(corps::TEXTE), false, true).clicked();
        });
        if let Some(d) = vers {
            let url = a.url.clone();
            self.rangement = None;
            self.met_en_dossier(&url, d);
        } else if ferme {
            self.rangement = None;
        }
    }

    fn fenetre_ajout(&mut self, ctx: &Context, p: &Pal, ecran: Rect) {
        let Some(a) = self.ajout.as_mut().filter(|a| a.trouves.is_none()) else { return };
        let (note, couleur) = match (&a.erreur, a.cherche) {
            (Some(e), _) => (erreur(e), p.accent_texte),
            (_, true) => (tr("Recherche des flux du site…").into(), p.ink),
            _ => (tr("Pas besoin de l’adresse du flux : Oto Reader le cherche sur le site.").into(), p.dim),
        };
        let champs = vec![(tr("Adresse du site, par exemple linuxfr.org"), &mut a.saisie, false)];
        let f = Fenetre { cle: "ajout", titre: tr("Ajouter un flux"), champs, case: None, bouton: tr("Ajouter"), note: &note, couleur, actif: !a.cherche };
        let r = demande(ctx, p, ecran, f, &mut a.debut);
        if r.change {
            a.erreur = None;
        }
        if r.annule || r.dehors {
            self.ajout = None;
        } else if r.valide {
            self.cherche(ctx);
            // garder la main dans le champ si l'adresse est refusée
            if let Some(a) = &mut self.ajout {
                a.debut = !a.cherche;
            }
        }
    }
}

/// Une petite fenêtre de saisie.
struct Fenetre<'a> {
    cle: &'a str,
    titre: &'a str,
    /// Indice, texte saisi, et vrai s'il doit rester masqué.
    champs: Vec<(&'a str, &'a mut String, bool)>,
    case: Option<(&'a str, &'a mut bool)>,
    bouton: &'a str,
    note: &'a str,
    couleur: Color32,
    /// Faux pendant un travail : les champs et le bouton sont en attente.
    actif: bool,
}

#[derive(Default)]
struct Reponse {
    change: bool,
    valide: bool,
    annule: bool,
    /// Clic à côté de la fenêtre.
    dehors: bool,
}

/// `debut` : donne la main au premier champ vide.
fn demande(ctx: &Context, p: &Pal, ecran: Rect, f: Fenetre, debut: &mut bool) -> Reponse {
    let mut s = Reponse::default();
    egui::Area::new(Id::new((f.cle, "voile"))).order(egui::Order::Middle).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
        let rep = ui.allocate_rect(ecran, Sense::click());
        ui.painter().rect_filled(ecran, 0.0, Color32::from_black_alpha(160));
        s.dehors = rep.clicked();
    });
    let h = 168.0 + f.champs.len() as f32 * 50.0 + if f.case.is_some() { 36.0 } else { 0.0 };
    let r = Rect::from_center_size(ecran.center(), vec2(440.0, h));
    egui::Area::new(Id::new(f.cle)).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        ui.allocate_rect(r, Sense::click());
        ui.painter().rect(r, rond::PANNEAU, p.panel, Stroke::new(1.0_f32, p.line));
        ui.painter().text(r.min + vec2(24.0, 36.0), Align2::LEFT_CENTER, f.titre, theme::gras(corps::SECTION), p.ink);
        let mut y = r.top() + 62.0;
        let dernier = f.champs.len().saturating_sub(1);
        for (i, (indice, saisie, masque)) in f.champs.into_iter().enumerate() {
            let z = Rect::from_min_size(pos2(r.left() + 24.0, y), vec2(392.0, 40.0));
            ui.painter().rect(z, 8.0, p.body, Stroke::new(1.0_f32, p.line));
            let main = *debut && (saisie.is_empty() || i == dernier);
            let champ = egui::TextEdit::singleline(saisie)
                .id(Id::new((f.cle, "champ", i)))
                .hint_text(egui::RichText::new(indice).color(p.dim))
                .font(theme::sans(corps::TEXTE))
                .password(masque)
                .frame(false)
                .interactive(f.actif);
            let rep = ui.put(z.shrink2(vec2(12.0, 9.0)), champ);
            if main {
                rep.request_focus();
                *debut = false;
            }
            s.change |= rep.changed();
            s.valide |= rep.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            y += 50.0;
        }
        if let Some((nom, coche)) = f.case {
            let z = Rect::from_min_size(pos2(r.left() + 24.0, y), vec2(392.0, 28.0));
            let rep = dessin::bouton(ui, z, Id::new((f.cle, "case")), nom);
            dessin::coche(ui, p, pos2(z.left() + 9.0, z.center().y), *coche);
            ui.painter().text(pos2(z.left() + 28.0, z.center().y), Align2::LEFT_CENTER, nom, theme::sans(corps::TEXTE), p.ink);
            dessin::contour_focus(ui, p, &rep, 6.0);
            if rep.clicked() && f.actif {
                *coche = !*coche;
                s.change = true;
            }
            y += 36.0;
        }
        let g = dessin::texte(ui, f.note, theme::sans(corps::TEXTE), f.couleur, 392.0, 2);
        ui.painter().galley(pos2(r.left() + 24.0, y), g, f.couleur);
        let l = dessin::largeur(ui, f.bouton, theme::sans(corps::TEXTE)) + 36.0;
        let z = Rect::from_min_size(pos2(r.right() - 24.0 - l, r.bottom() - 58.0), vec2(l, 36.0));
        let non = Rect::from_min_size(pos2(z.left() - 100.0, z.top()), vec2(92.0, 36.0));
        s.annule = dessin::pilule_dans(ui, p, non, Id::new((f.cle, "non")), tr("Annuler"), theme::sans(corps::TEXTE), false, true).clicked();
        let rep = dessin::bouton(ui, z, Id::new((f.cle, "oui")), f.bouton);
        ui.painter().rect_filled(z, 18.0, if f.actif { p.accent } else { p.accent.gamma_multiply(0.5) });
        ui.painter().text(z.center(), Align2::CENTER_CENTER, f.bouton, theme::sans(corps::TEXTE), p.sur_accent);
        dessin::contour_focus(ui, p, &rep, 19.0);
        s.valide |= rep.clicked();
    });
    s.valide &= f.actif;
    s
}

impl eframe::App for App {
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if let Some(e) = &mut self.essai {
            e.joue(ctx, raw);
        }
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        son::active(self.reg.sons);
        self.recoit(ctx);
        self.trie_masques();
        self.images.recoit(ctx);
        self.vignettes.recoit(ctx);
        if Instant::now() >= self.prochaine {
            self.actualise(ctx);
        }
        // les âges affichés et l'actualisation automatique avancent même sans geste
        ctx.request_repaint_after(Duration::from_secs(30));
        self.clavier(ctx);
        self.suit_synchro(ctx);
        self.regroupe();
        self.exporte(ctx);
        self.complete_si_besoin(ctx);

        let p = theme::palette(self.reg.theme);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.body)).show(ctx, |ui| {
            let r = ui.max_rect();
            let au_bord = self.bords(ctx, r);
            self.barre(ui, &p, Rect::from_min_size(r.min, vec2(r.width(), 46.0)), au_bord);
            let z = Rect::from_min_max(r.min + vec2(20.0, 50.0), r.max - vec2(20.0, 20.0));
            if self.seul && self.page == Page::Lecture && self.courant().is_some() {
                self.panneau_lecture(ui, &p, z);
            } else {
                // ces pages prennent aussi la place de la liste, les réglages seulement s'ils sont à l'étroit
                let liste = !(self.page == Page::Flux || (self.page == Page::Reglages && r.width() < 1240.0));
                let [l1, l2] = largeurs(r.width(), z.width(), liste, self.reg.colonnes, self.reg.colonnes_repliees);
                let col = |x: f32, l: f32| Rect::from_min_size(pos2(x, z.top()), vec2(l, z.height()));
                if l1 > 0.0 {
                    self.colonne_flux(ui, &p, col(z.left(), l1));
                }
                let x2 = z.left() + l1 + 14.0;
                let x = if liste {
                    if l2 > 0.0 {
                        self.colonne_articles(ui, &p, col(x2, l2));
                    }
                    x2 + l2 + 14.0
                } else {
                    x2
                };
                let seul = std::mem::take(&mut self.seul);
                self.panneau_lecture(ui, &p, col(x, z.right() - x));
                self.seul |= seul;
                self.poignee(ui, &p, z, 0, z.left(), l1);
                if liste {
                    self.poignee(ui, &p, z, 1, x2, l2);
                }
            }
        });
        self.fenetre_ajout(ctx, &p, ctx.screen_rect());
        self.fenetre_trouves(ctx, &p, ctx.screen_rect());
        self.fenetre_connexion(ctx, &p, ctx.screen_rect());
        self.fenetre_rangement(ctx, &p, ctx.screen_rect());
        self.regroupe();

        let (taille, normale) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect.map(|r| r.size()), !v.maximized.unwrap_or(false) && !v.minimized.unwrap_or(false))
        });
        if let Some(t) = taille.filter(|t| normale && t.x >= 1000.0 && t.y >= 600.0) {
            if (t - egui::Vec2::from(self.reg.fenetre)).length() > 1.0 {
                self.reg.fenetre = t.into();
                self.sale_reg = true;
            }
        }
        self.enregistre(ctx, false);
        // le dernier envoi ne doit pas laisser une fenêtre figée à l'écran
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.enregistre(&Context::default(), true);
        // la synchro n'écrit rien ici : l'appli peut déjà être relancée
        self.coffre.libere();
        self.synchro_de_fin();
    }
}

/// Largeurs des colonnes des flux et des articles : celles choisies à la souris (en part de la zone),
/// sinon automatiques, 0 pour une colonne repliée ; la lecture garde toujours de la place.
fn largeurs(fenetre: f32, zone: f32, liste: bool, choisies: [f32; 2], repliees: [bool; 2]) -> [f32; 2] {
    const LECTURE: f32 = 360.0;
    let [(min1, max1), (min2, max2)] = modele::COLONNES;
    let choisie = |i: usize, auto: f32| if choisies[i] > 0.0 { choisies[i] * zone } else { auto };
    let mut l1 = if repliees[0] { 0.0 } else { choisie(0, (fenetre * 0.17).clamp(190.0, 232.0)).clamp(min1, max1) };
    let mut l2 = if !liste || repliees[1] { 0.0 } else { choisie(1, (fenetre * 0.30).clamp(280.0, 440.0)).clamp(min2, max2) };
    let gouttieres = if liste { 28.0 } else { 14.0 };
    // si la fenêtre est trop étroite, la liste cède d'abord, puis les flux
    let mut trop = l1 + l2 + gouttieres + LECTURE - zone;
    if trop > 0.0 && l2 > 0.0 {
        let cede = trop.min(l2 - min2);
        l2 -= cede;
        trop -= cede;
    }
    if trop > 0.0 && l1 > 0.0 {
        l1 = (l1 - trop).max(min1);
    }
    [l1, l2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn articles_depasses() {
        let bas = [(0, 50.0), (1, 100.0), (2, 150.0), (3, 900.0)];
        assert_eq!(depasses(&bas, 60.0, 120.0, 500.0), [1]);
        // en remontant ou sans bouger, rien ne change
        assert!(depasses(&bas, 120.0, 60.0, 500.0).is_empty());
        assert!(depasses(&bas, 500.0, 500.0, 500.0).is_empty());
        // au bout de la liste, les derniers ne peuvent pas sortir de l'écran
        assert_eq!(depasses(&bas, 120.0, 500.0, 500.0), [2, 3]);
    }

    #[test]
    fn pousse_au_bout() {
        let mut p = Pousse::default();
        let mut geste = |pause: usize, bas: f32, au_bout: bool| {
            (0..pause).for_each(|_| p.avance(0.016));
            p.suit(bas, au_bout)
        };
        // un geste qui arrive au bout en cours de route s'y arrête, même s'il continue
        assert!(!geste(20, 50.0, false));
        assert!(!geste(5, 50.0, true));
        assert!(!geste(5, 50.0, true));
        // rien tant qu'on ne bouge pas, puis le geste suivant passe, une seule fois
        assert!(!geste(40, 0.0, true));
        assert!(geste(0, 50.0, true));
        assert!(!geste(5, 50.0, true));
        // remonter, ou frôler la molette, ne fait rien
        assert!(!geste(40, -50.0, true));
        assert!(!geste(40, 10.0, true));
        // une seule image très lente n'est pas une pause
        assert!(!geste(40, 50.0, false));
        p.avance(3.0);
        assert!(!p.suit(50.0, true));
    }

    #[test]
    fn largeurs_des_colonnes() {
        let proche = |a: [f32; 2], b: [f32; 2]| assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01), "{a:?} au lieu de {b:?}");
        // automatiques
        proche(largeurs(1280.0, 1240.0, true, [0.0; 2], [false; 2]), [217.6, 384.0]);
        // en part de la zone : elles suivent la fenêtre
        proche(largeurs(1280.0, 1000.0, true, [0.2, 0.3], [false; 2]), [200.0, 300.0]);
        proche(largeurs(2000.0, 2000.0, true, [0.2, 0.3], [false; 2]), [400.0, 600.0]);
        // bornées en pixels
        proche(largeurs(2000.0, 2000.0, true, [0.7, 0.05], [false; 2]), [480.0, 220.0]);
        // trop étroit : la liste cède d'abord, jusqu'à son minimum, puis les flux
        proche(largeurs(1000.0, 960.0, true, [0.3, 0.5], [false; 2]), [288.0, 284.0]);
        proche(largeurs(1000.0, 800.0, true, [0.3, 0.5], [false; 2]), [192.0, 220.0]);
        // repliées : 0, et la place revient aux autres
        proche(largeurs(1280.0, 1240.0, true, [0.0; 2], [true, false]), [0.0, 384.0]);
        proche(largeurs(1280.0, 1240.0, true, [0.0; 2], [true, true]), [0.0, 0.0]);
        // sans liste, la deuxième colonne n'existe pas
        proche(largeurs(1280.0, 1240.0, false, [0.0, 0.5], [false; 2]), [217.6, 0.0]);
    }

    /// Chaque valeur proposée retrouve sa position, sinon la molette resterait bloquée entre deux.
    #[test]
    fn positions_des_molettes() {
        for ((min, max), pas) in [(modele::TAILLES, 1.0), (modele::INTERLIGNES, 0.05), (modele::LARGEURS, 20.0)] {
            for n in 0..=rang(max, min, pas) {
                let v = ((min + n as f32 * pas) * 100.0).round() / 100.0;
                assert_eq!(rang(v, min, pas), n);
                assert!(v >= min && v <= max, "{v}");
            }
        }
        // les anciens choix restent sur une position
        for v in [1.4, 1.6, 1.85] {
            let n = rang(v, 1.2, 0.05);
            assert!((1.2 + n as f32 * 0.05 - v).abs() < 0.001);
        }
    }

    #[test]
    fn ages() {
        assert_eq!(age(100, 90), "1 min");
        assert_eq!(age(0, 59 * 60), "59 min");
        assert_eq!(age(0, 23 * 3600), "23 h");
        assert_eq!(age(0, 3 * 86_400 + 5), "3 j");
    }
}
