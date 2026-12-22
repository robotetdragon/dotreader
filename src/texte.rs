//! Du HTML d'un article vers des blocs de texte simples à afficher.

use reqwest::Url;
use scraper::{ElementRef, Html};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frag {
    pub texte: String,
    pub gras: bool,
    pub ital: bool,
    pub code: bool,
    pub lien: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Genre {
    /// Niveau, de 1 à 6.
    Titre(u8),
    Para,
    Citation,
    /// Profondeur, et numéro pour une liste ordonnée.
    Puce(usize, Option<u32>),
    Code,
    Image,
    Legende,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub url: String,
    pub alt: String,
    /// Dimensions annoncées par la page, pour réserver la place.
    pub taille: Option<(f32, f32)>,
    pub lien: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bloc {
    pub genre: Genre,
    pub frags: Vec<Frag>,
    /// Seulement pour `Genre::Image`.
    pub image: Option<Image>,
}

/// Au-delà, on ne descend plus : protège la pile contre un HTML piégé.
const PROFONDEUR_MAX: usize = 150;

#[derive(Clone)]
struct Style {
    genre: Genre,
    gras: bool,
    ital: bool,
    code: bool,
    pre: bool,
    lien: Option<String>,
    listes: usize,
}

struct Lecteur {
    base: Option<Url>,
    blocs: Vec<Bloc>,
    frags: Vec<Frag>,
    genre: Genre,
    images: HashSet<String>,
    /// Retirer ce qui n'est pas l'article : voir `parasite`.
    trie: bool,
}

/// Remplace les caractères que les polices n'ont pas ou qui ne s'affichent pas.
fn nettoie(c: char) -> Option<char> {
    match c {
        '\u{202F}' => Some('\u{A0}'),
        // « nᵒ » : la lettre en exposant manque dans la plupart des polices
        '\u{1D52}' => Some('º'),
        '\u{FE00}'..='\u{FE0F}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' | '\u{AD}' => None,
        _ => Some(c),
    }
}

/// Texte seul, sur une ligne (titres).
pub fn ligne(html: &str) -> String {
    let doc = Html::parse_fragment(html);
    let brut: String = doc.root_element().text().flat_map(|t| t.chars()).filter_map(nettoie).collect();
    brut.split(|c: char| c.is_whitespace() && c != '\u{A0}').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

pub fn blocs(html: &str, base: Option<&str>) -> Vec<Bloc> {
    let doc = Html::parse_fragment(html);
    let lit = |trie| {
        let mut l = Lecteur { base: base.and_then(|b| Url::parse(b).ok()), blocs: vec![], frags: vec![], genre: Genre::Para, images: HashSet::new(), trie };
        let st = Style { genre: Genre::Para, gras: false, ital: false, code: false, pre: false, lien: None, listes: 0 };
        l.enfants(doc.root_element(), &st, 0);
        l.clot();
        l.blocs
    };
    let b = lit(true);
    // un article entièrement sponsorisé reste lisible
    if b.is_empty() { lit(false) } else { b }
}

/// Une publicité contient ce mot, seul sur sa ligne, à côté de son contenu.
const PUBS: [&str; 6] = ["sponsorisé", "contenu sponsorisé", "publicité", "sponsored", "sponsored content", "advertisement"];

/// Débuts de phrases ajoutées par les sites autour de leurs articles.
const AJOUTS: [&str; 8] = [
    "ce clic autorise une connexion à google",
    "la suite après la publicité",
    "la suite après cette publicité",
    "la suite de votre article après",
    "toute l'actu tech en un clin d'",
    "ajoutez numerama à votre écran d'accueil",
    "télécharger ce contenu au format epub",
    "commentaires : voir le flux atom",
];

/// Le texte d'un élément sur une ligne, en minuscules. `None` s'il dépasse `max` lettres.
fn court(e: ElementRef, max: usize) -> Option<String> {
    let mut s = String::new();
    let mut n = 0;
    for c in e.text().flat_map(str::chars) {
        if !c.is_whitespace() {
            s.extend(c.to_lowercase().map(|c| if c == '’' { '\'' } else { c }));
            n += 1;
        } else if !s.is_empty() && !s.ends_with(' ') {
            s.push(' ');
            n += 1;
        }
        if n > max {
            return None;
        }
    }
    s.truncate(s.trim_end().len());
    Some(s)
}

/// Encart publicitaire ou phrase ajoutée par le site, d'après le texte seul. Reste prudent :
/// un paragraphe qui parle de publicité n'en est pas une.
fn parasite(e: ElementRef) -> bool {
    let nom = e.value().name();
    let dernier = || !e.children().filter_map(ElementRef::wrap).any(|c| matches!(c.value().name(), "p" | "div" | "section" | "ul" | "ol" | "figure" | "h2" | "h3"));
    if matches!(nom, "p" | "div" | "section" | "aside" | "span") && dernier() && court(e, 160).is_some_and(|t| AJOUTS.iter().any(|a| t.starts_with(a))) {
        return true;
    }
    matches!(nom, "div" | "section" | "aside" | "figure")
        && e.children().filter_map(ElementRef::wrap).any(|c| matches!(c.value().name(), "p" | "div" | "small") && court(c, 20).is_some_and(|t| PUBS.contains(&t.as_str())))
        && e.children().all(|n| n.value().as_text().map_or(true, |t| t.trim().is_empty()))
        && court(e, 400).is_some()
}

/// Le texte des blocs, sans images ni légendes.
pub fn brut(blocs: &[Bloc]) -> String {
    let t = blocs.iter().filter(|b| !matches!(b.genre, Genre::Image | Genre::Legende));
    t.map(|b| b.frags.iter().map(|f| f.texte.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// Réécrit un bloc de texte en HTML simple.
pub fn html(b: &Bloc) -> String {
    let net = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;").replace('\n', "<br>");
    let balise = match b.genre {
        Genre::Titre(n) => ["h1", "h2", "h3", "h4", "h5", "h6"][n.clamp(1, 6) as usize - 1],
        Genre::Citation => "blockquote",
        Genre::Code => "pre",
        _ => "p",
    };
    let mut h = format!("<{balise}>");
    for f in &b.frags {
        let mut t = net(&f.texte);
        for (oui, n) in [(f.gras, "b"), (f.ital, "i"), (f.code, "code")] {
            if oui {
                t = format!("<{n}>{t}</{n}>");
            }
        }
        h += &f.lien.as_ref().map_or(t.clone(), |l| format!("<a href=\"{}\">{t}</a>", net(l)));
    }
    h + &format!("</{balise}>")
}

/// Retire la fin d'une page qui n'est plus l'article : intertitres vides, liens isolés
/// (« 54 commentaires », « À lire aussi ») et vignettes cliquables qui les suivent.
pub fn coupe_la_queue(blocs: &mut Vec<Bloc>) {
    let queue = |b: &Bloc| match b.genre {
        Genre::Titre(_) => true,
        Genre::Image => b.image.as_ref().is_some_and(|i| i.lien.is_some()),
        Genre::Para => b.frags.iter().all(|f| f.lien.is_some() || f.texte.trim().is_empty()) && brut(std::slice::from_ref(b)).chars().count() < 150,
        _ => false,
    };
    let n = blocs.iter().rposition(|b| !queue(b)).map_or(0, |i| i + 1);
    // une photo finale cliquable, seule, fait partie de l'article
    if n > 0 && blocs[n..].iter().any(|b| b.image.is_none()) {
        blocs.truncate(n);
    }
}

pub fn images(blocs: &[Bloc]) -> Vec<String> {
    blocs.iter().filter_map(|b| b.image.as_ref()).map(|i| i.url.clone()).collect()
}

/// L'image qui représente l'article dans la liste.
pub fn premiere_image(html: &str, base: Option<&str>) -> Option<String> {
    html.contains("<img").then(|| images(&blocs(html, base)).into_iter().next())?
}

pub fn balise_image(url: &str) -> String {
    format!("<img src=\"{}\">", url.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;"))
}

/// Reconnaît deux adresses de la même image : sans paramètres ni taille WordPress (« photo-1024x576.jpg »).
pub fn meme_image(url: &str) -> String {
    let u = url.split(['?', '#']).next().unwrap_or(url);
    let Some((debut, ext)) = u.rsplit_once('.') else { return u.into() };
    let dims = |s: &str| s.split_once('x').is_some_and(|(a, b)| [a, b].iter().all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())));
    match debut.rsplit_once('-') {
        Some((d, s)) if dims(s) => format!("{d}.{ext}"),
        _ => u.into(),
    }
}

/// L'adresse la plus large d'un `srcset`, sans dépasser 1600 px si possible.
fn srcset(s: &str) -> Option<&str> {
    let mut choix: Option<(&str, f32)> = None;
    for c in s.split(", ") {
        let mut m = c.split_whitespace();
        let Some(u) = m.next() else { continue };
        let l: f32 = m.next().and_then(|d| d.trim_end_matches([',', 'w', 'x']).parse().ok()).unwrap_or(1.0);
        let mieux = choix.map_or(true, |(_, a)| if a <= 1600.0 { l > a && l <= 1600.0 } else { l < a });
        if mieux {
            choix = Some((u.trim_end_matches(','), l));
        }
    }
    choix.map(|c| c.0)
}

impl Lecteur {
    fn clot(&mut self) {
        let mut frags = std::mem::take(&mut self.frags);
        if self.genre != Genre::Code {
            // espaces et retours de fin
            while let Some(f) = frags.last_mut() {
                let n = f.texte.trim_end().len();
                f.texte.truncate(n);
                if n > 0 {
                    break;
                }
                frags.pop();
            }
        } else if let Some(f) = frags.last_mut() {
            f.texte.truncate(f.texte.trim_end_matches('\n').len());
        }
        if frags.iter().any(|f| !f.texte.trim().is_empty()) {
            self.blocs.push(Bloc { genre: self.genre, frags, image: None });
        }
    }

    fn bloc(&mut self, e: ElementRef, st: &Style, prof: usize) {
        self.clot();
        self.genre = st.genre;
        self.enfants(e, st, prof);
        self.clot();
    }

    fn pousse(&mut self, t: &str, st: &Style) {
        let mut s = String::new();
        let mut blanc = self.frags.last().map_or(true, |f| f.texte.ends_with([' ', '\n']));
        for c in t.chars().filter_map(nettoie) {
            if st.pre {
                match c {
                    '\r' => {}
                    '\t' => s.push_str("    "),
                    c => s.push(c),
                }
            } else if c.is_whitespace() && c != '\u{A0}' {
                if !blanc {
                    s.push(' ');
                    blanc = true;
                }
            } else {
                s.push(c);
                blanc = false;
            }
        }
        if s.is_empty() {
            return;
        }
        let f = Frag { texte: s, gras: st.gras, ital: st.ital, code: st.code && !st.pre, lien: st.lien.clone() };
        match self.frags.last_mut() {
            Some(d) if d.gras == f.gras && d.ital == f.ital && d.code == f.code && d.lien == f.lien => d.texte.push_str(&f.texte),
            _ => self.frags.push(f),
        }
    }

    fn enfants(&mut self, e: ElementRef, st: &Style, prof: usize) {
        let mut numero = e.value().attr("start").and_then(|s| s.parse().ok()).unwrap_or(1u32);
        let ordonnee = e.value().name() == "ol";
        for n in e.children() {
            if let Some(t) = n.value().as_text() {
                self.pousse(t, st);
            } else if let Some(c) = ElementRef::wrap(n) {
                if c.value().name() == "li" {
                    let mut s = st.clone();
                    s.genre = Genre::Puce(st.listes.max(1), ordonnee.then_some(numero));
                    numero = numero.saturating_add(1);
                    self.bloc(c, &s, prof + 1);
                    self.genre = st.genre;
                } else {
                    self.element(c, st, prof + 1);
                }
            }
        }
    }

    fn element(&mut self, e: ElementRef, st: &Style, prof: usize) {
        if prof > PROFONDEUR_MAX || (self.trie && !st.pre && parasite(e)) {
            return;
        }
        let mut s = st.clone();
        match e.value().name() {
            "img" => self.image(e, st),
            "iframe" => self.video(e, st),
            "script" | "style" | "noscript" | "svg" | "video" | "audio" | "form" | "button" | "head" | "template" => {}
            "br" => {
                if st.pre {
                    self.pousse("\n", st);
                } else if let Some(f) = self.frags.last_mut() {
                    f.texte.truncate(f.texte.trim_end_matches(' ').len());
                    f.texte.push('\n');
                }
            }
            "hr" => self.clot(),
            "b" | "strong" => {
                s.gras = true;
                self.enfants(e, &s, prof);
            }
            "i" | "em" | "cite" => {
                s.ital = true;
                self.enfants(e, &s, prof);
            }
            "code" | "kbd" | "samp" | "tt" => {
                s.code = true;
                self.enfants(e, &s, prof);
            }
            "a" => {
                s.lien = e.value().attr("href").and_then(|h| self.lien(h));
                self.enfants(e, &s, prof);
            }
            n @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                s.genre = Genre::Titre(n.as_bytes()[1] - b'0');
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "blockquote" => {
                s.genre = Genre::Citation;
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "pre" => {
                s.genre = Genre::Code;
                s.pre = true;
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "ul" | "ol" => {
                s.listes += 1;
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "figure" | "table" | "tr" | "dl" | "dt" | "dd"
            | "details" | "summary" | "address" => {
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "figcaption" => {
                s.genre = Genre::Legende;
                self.bloc(e, &s, prof);
                self.genre = st.genre;
            }
            "td" | "th" => {
                self.enfants(e, &s, prof);
                self.pousse("  ", st);
            }
            _ => self.enfants(e, &s, prof),
        }
    }

    fn image(&mut self, e: ElementRef, st: &Style) {
        let a = |n: &str| e.value().attr(n).map(str::trim).filter(|s| !s.is_empty());
        let alt = a("alt").unwrap_or("").to_string();
        let classe = a("class").unwrap_or("").to_lowercase();
        if classe.contains("emoji") || classe.contains("smiley") {
            self.pousse(&alt, st);
            return;
        }
        // les pages à chargement différé mettent la vraie adresse ailleurs que dans `src`
        let directes = ["data-src", "data-lazy-src", "data-original", "src"].iter().filter_map(|n| a(n));
        let choix = directes.chain(["srcset", "data-srcset"].iter().filter_map(|n| a(n).and_then(srcset)));
        let Some(url) = choix.filter_map(|u| self.lien(u)).find(|u| u.starts_with("http")) else {
            // une formule dessinée dans la page elle-même : sa description la remplace, dans la phrase
            if classe.contains("math") || classe.contains("tex") {
                self.pousse(&alt, &Style { code: true, ..st.clone() });
            }
            return;
        };
        let dim = |n| a(n).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
        let (l, h) = (dim("width"), dim("height"));
        // un dessin du thème du site n'est pas une photo de l'article
        if self.trie && url.contains("/wp-content/themes/") {
            return;
        }
        // icônes, avatars et pixels espions
        if l.is_some_and(|l| l < 40.0) || h.is_some_and(|h| h < 40.0) || !self.images.insert(meme_image(&url)) {
            return;
        }
        self.clot();
        let image = Image { url, alt, taille: l.zip(h), lien: st.lien.clone() };
        self.blocs.push(Bloc { genre: Genre::Image, frags: vec![], image: Some(image) });
    }

    /// Une vidéo intégrée devient un lien vers elle.
    fn video(&mut self, e: ElementRef, st: &Style) {
        let src = ["src", "data-src"].iter().filter_map(|n| e.value().attr(n)).filter_map(|s| self.lien(s)).find(|s| s.starts_with("http"));
        let Some(u) = src.and_then(|s| Url::parse(&s).ok()) else { return };
        let hote = u.host_str().unwrap_or("").trim_start_matches("www.").to_string();
        let id = u.path().rsplit('/').next().unwrap_or("").to_string();
        let (nom, lien) = match hote.as_str() {
            "youtube.com" | "youtube-nocookie.com" if u.path().starts_with("/embed/") => ("YouTube", format!("https://www.youtube.com/watch?v={id}")),
            "player.vimeo.com" => ("Vimeo", format!("https://vimeo.com/{id}")),
            "dailymotion.com" | "geo.dailymotion.com" => ("Dailymotion", u.to_string()),
            _ if u.path().contains("/videos/embed/") => ("PeerTube", u.to_string()),
            _ => return,
        };
        self.clot();
        self.pousse(&format!("Voir la vidéo sur {nom}"), &Style { lien: Some(lien), ..st.clone() });
        self.clot();
    }

    /// Adresse complète, seulement si elle est sans danger à ouvrir.
    fn lien(&self, h: &str) -> Option<String> {
        let u = match &self.base {
            Some(b) => b.join(h.trim()).ok()?,
            None => Url::parse(h.trim()).ok()?,
        };
        matches!(u.scheme(), "http" | "https" | "mailto").then(|| u.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plat(b: &Bloc) -> String {
        b.frags.iter().map(|f| f.texte.as_str()).collect()
    }

    #[test]
    fn retire_les_parasites() {
        let plats = |h: &str| blocs(h, None).iter().map(plat).collect::<Vec<_>>();
        let pub_ = "<div><div><a href='https://ex.fr'><img src='https://ex.fr/p.jpg'></a><p>Antivirus</p></div><p>Sponsorisé</p></div>";
        let h = format!("<div><p>Avant.</p>{pub_}<h2>Titre</h2><p>Après.</p></div>");
        assert_eq!(plats(&h), ["Avant.", "Titre", "Après."]);
        let video = "<div><span>Ce clic autorise une connexion à Google : adresse IP transmise. <a href='/x'>En savoir plus</a></span><p>Voir la vidéo</p></div>";
        assert_eq!(plats(video), ["Voir la vidéo"]);
        assert_eq!(plats("<p>Texte.</p><p>Toute l’actu tech en un clin d’œil</p>"), ["Texte."]);
        // une image du thème du site n'illustre pas l'article
        assert_eq!(plats("<p>Texte.</p><img src='https://ex.fr/wp-content/themes/t/tel.png'>"), ["Texte."]);
    }

    #[test]
    fn garde_ce_qui_parle_de_publicite() {
        let n = |h: &str| blocs(h, None).len();
        assert_eq!(n("<div><h2>Publicité</h2><p>Le marché progresse.</p></div>"), 2);
        assert_eq!(n("<div>Le marché de la <span>publicité</span> progresse.</div>"), 1);
        assert_eq!(n("<ul><li>Publicité</li><li>Abonnements</li></ul>"), 2);
        // le mot est posé à côté d'un vrai texte : on garde le texte
        assert!(n(&format!("<div><p>{}</p><p>Publicité</p></div>", "mot ".repeat(200))) >= 1);
        // tout l'article est sponsorisé
        assert_eq!(n("<div><p>Essai du produit.</p><p>Sponsorisé</p></div>"), 2);
    }

    #[test]
    fn titres() {
        assert_eq!(ligne("  A &amp; <b>B</b>\n c\u{202F}!"), "A & B c\u{A0}!");
        assert_eq!(ligne("☕\u{FE0F} Café"), "☕ Café");
    }

    #[test]
    fn paragraphes_et_styles() {
        let b = blocs("<p>Un  <b>gros</b> <a href='/x'>lien</a>.</p><h2>T</h2>texte<br>suite<p> </p>", Some("https://ex.fr/a/b"));
        assert_eq!(b.len(), 3);
        assert_eq!(plat(&b[0]), "Un gros lien.");
        assert!(b[0].frags[1].gras);
        assert_eq!(b[0].frags[3].lien.as_deref(), Some("https://ex.fr/x"));
        assert!(matches!(b[1].genre, Genre::Titre(_)));
        assert_eq!(plat(&b[2]), "texte\nsuite");
    }

    #[test]
    fn listes_citations_code() {
        let b = blocs("<ol><li>a</li><li>b<ul><li>c</li></ul></li></ol><blockquote><p>q</p></blockquote><pre>x\n  y\n</pre>", None);
        let g: Vec<_> = b.iter().map(|x| x.genre).collect();
        assert_eq!(g, [Genre::Puce(1, Some(1)), Genre::Puce(1, Some(2)), Genre::Puce(2, None), Genre::Citation, Genre::Code]);
        assert_eq!(plat(&b[4]), "x\n  y");
    }

    #[test]
    fn rien_de_dangereux() {
        let b = blocs("<script>alert(1)</script><p><a href='javascript:alert(1)'>clic</a><a href='file:///c:/x'>f</a></p>", Some("https://ex.fr"));
        assert_eq!(b.len(), 1);
        assert!(b[0].frags.iter().all(|f| f.lien.is_none()));
    }

    #[test]
    fn images_et_legendes() {
        let h = r#"<p>avant <img src="/a-1024x576.jpg?x=1&amp;y=2" width="1024" height="576" alt="A"> après</p>
            <img src="/a.jpg"><img src="data:image/gif;base64,R0" data-src="b.png"><img src="/pixel.gif" width="1" height="1">
            <figure><a href="/grand"><img srcset="/c-400.webp 400w, /c-1200.webp 1200w, /c-3000.webp 3000w"></a><figcaption>Légende</figcaption></figure>
            <img class="wp-smiley" src="/s.png" alt="🙂"><img class="mathjax" src="data:image/svg+xml;base64,AA" alt="x^2">"#;
        let b = blocs(h, Some("https://ex.fr/p/"));
        assert_eq!(images(&b), ["https://ex.fr/a-1024x576.jpg?x=1&y=2", "https://ex.fr/p/b.png", "https://ex.fr/c-1200.webp"]);
        assert_eq!(b[1].image.as_ref().unwrap().taille, Some((1024.0, 576.0)));
        let c = b.iter().position(|x| x.genre == Genre::Legende).unwrap();
        assert_eq!(plat(&b[c]), "Légende");
        assert_eq!(b[c - 1].image.as_ref().unwrap().lien.as_deref(), Some("https://ex.fr/grand"));
        assert_eq!(brut(&b), "avant\naprès\n🙂x^2");
        let b = blocs(&balise_image("https://ex.fr/i?a=1&b=\"2"), None);
        assert_eq!(images(&b), ["https://ex.fr/i?a=1&b=%222"]);
    }

    #[test]
    fn queue_de_page() {
        let coupe = |h: &str| {
            let mut b = blocs(h, Some("https://ex.fr"));
            coupe_la_queue(&mut b);
            b.len()
        };
        let a = "<p>Texte. <a href='/s'>Source</a></p>";
        assert_eq!(coupe(&format!("{a}<p><a href='/c'>54 commentaires</a></p><h2>À lire</h2><a href='/b'><img src='/b.jpg'></a>")), 1);
        assert_eq!(coupe(&format!("{a}<a href='/b.jpg'><img src='/b.jpg'></a>")), 2);
        assert_eq!(coupe(&format!("{a}<ul><li><a href='/r'>Référence</a></li></ul>")), 2);
    }

    #[test]
    fn videos_en_liens() {
        let b = blocs("<iframe src='https://www.youtube-nocookie.com/embed/abc?rel=0'></iframe><iframe src='https://pub.fr/x'></iframe>", None);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].frags[0].lien.as_deref(), Some("https://www.youtube.com/watch?v=abc"));
    }

    #[test]
    fn html_tres_imbrique() {
        blocs(&"<div>".repeat(5000), None);
    }
}
