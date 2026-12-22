//! Feuille de style écrite par l'utilisateur pour les articles.
//! Les articles sont dessinés sans moteur web : seules les règles qui ont un sens ici sont comprises,
//! les autres sont listées dans `ignores` pour être montrées dans les réglages.

use crate::modele::Police;
use egui::Color32;

/// Ce qu'insère le bouton des réglages : une règle de chaque sorte, à modifier.
pub const EXEMPLE: &str = "article { line-height: 1.7; }
h2 { color: #ff6b52; border-bottom: 1px solid #888; padding-bottom: 6px; }
a { color: #3d8bfd; }
blockquote { background: rgba(128, 128, 128, 0.15); padding: 12px 18px; }
code { background: rgba(255, 200, 0, 0.2); }
img { border-radius: 0; }

@media (prefers-color-scheme: dark) {
  article { color: #e6e1d6; }
}
";

/// Ce qu'une règle peut viser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cible {
    Article,
    /// 1 pour le titre de l'article, 2 à 6 pour les intertitres.
    Titre(u8),
    Para,
    Citation,
    Puce,
    Pre,
    Legende,
    Image,
    Lien,
    Gras,
    Ital,
    Code,
}

impl Cible {
    const NOMBRE: usize = 17;

    fn rang(self) -> usize {
        match self {
            Cible::Titre(n) => n.clamp(1, 6) as usize - 1,
            Cible::Article => 6,
            Cible::Para => 7,
            Cible::Citation => 8,
            Cible::Puce => 9,
            Cible::Pre => 10,
            Cible::Legende => 11,
            Cible::Image => 12,
            Cible::Lien => 13,
            Cible::Gras => 14,
            Cible::Ital => 15,
            Cible::Code => 16,
        }
    }

    fn depuis(balise: &str) -> Option<Self> {
        Some(match balise {
            "article" | "body" | "html" | "main" | "*" | ":root" => Cible::Article,
            "h1" => Cible::Titre(1),
            "h2" => Cible::Titre(2),
            "h3" => Cible::Titre(3),
            "h4" => Cible::Titre(4),
            "h5" => Cible::Titre(5),
            "h6" => Cible::Titre(6),
            "p" => Cible::Para,
            "blockquote" => Cible::Citation,
            "li" => Cible::Puce,
            "pre" => Cible::Pre,
            "figcaption" => Cible::Legende,
            "img" => Cible::Image,
            "a" | "a:link" => Cible::Lien,
            "strong" | "b" => Cible::Gras,
            "em" | "i" | "cite" => Cible::Ital,
            "code" | "kbd" | "samp" => Cible::Code,
            _ => return None,
        })
    }

    /// Une propriété comprise mais sans effet à cet endroit est signalée, pas avalée.
    fn accepte(self, prop: &str) -> bool {
        let texte = matches!(prop, "color" | "font-size" | "font-family" | "letter-spacing");
        let boite = prop.starts_with("margin") || matches!(prop, "border-radius" | "max-width" | "width" | "display");
        match self {
            Cible::Article => texte || matches!(prop, "line-height" | "text-align" | "max-width" | "width"),
            Cible::Lien | Cible::Gras | Cible::Ital | Cible::Code => {
                texte || prop.starts_with("background") || prop.starts_with("text-decoration") || matches!(prop, "font-weight" | "font-style" | "text-transform")
            }
            Cible::Image => boite,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Long {
    Px(f32),
    Em(f32),
    Rem(f32),
    /// Part de la largeur du texte, ou de la taille du parent pour `font-size`.
    Part(f32),
    Auto,
}

impl Long {
    fn lit(s: &str) -> Option<Self> {
        if s == "auto" {
            return Some(Long::Auto);
        }
        let n = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(s.len());
        let v: f32 = s[..n].parse().ok().filter(|v: &f32| v.is_finite())?;
        Some(match &s[n..] {
            "px" => Long::Px(v),
            "pt" => Long::Px(v * 4.0 / 3.0),
            "em" => Long::Em(v),
            "rem" => Long::Rem(v),
            "%" => Long::Part(v / 100.0),
            "" if v == 0.0 => Long::Px(0.0),
            _ => return None,
        })
    }

    fn positive(s: &str) -> Option<Self> {
        Self::lit(s).filter(|l| match l {
            Long::Px(v) | Long::Em(v) | Long::Rem(v) | Long::Part(v) => *v >= 0.0,
            Long::Auto => false,
        })
    }

    /// En pixels. `em` : la taille du texte ; `rem` : celle des réglages ; `tout` : ce que vaut 100 %.
    pub fn px(self, em: f32, rem: f32, tout: f32) -> f32 {
        match self {
            Long::Px(v) => v,
            Long::Em(v) => v * em,
            Long::Rem(v) => v * rem,
            Long::Part(v) => v * tout,
            Long::Auto => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Famille {
    Lecture(Police),
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trait {
    Aucun,
    Dessous,
    Barre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aligne {
    Gauche,
    Centre,
    Droite,
    Justifie,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bord {
    pub epais: Option<Long>,
    pub couleur: Option<Color32>,
}

/// Les valeurs demandées pour une cible. Les tableaux vont dans l'ordre du CSS : haut, droite, bas, gauche.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Regles {
    pub couleur: Option<Color32>,
    pub fond: Option<Color32>,
    pub taille: Option<Long>,
    /// `Em` pour un interligne sans unité.
    pub interligne: Option<Long>,
    pub famille: Option<Famille>,
    pub gras: Option<bool>,
    pub ital: Option<bool>,
    pub trait_: Option<Trait>,
    pub couleur_trait: Option<Color32>,
    pub capitales: Option<bool>,
    pub minuscules: Option<bool>,
    pub lettres: Option<Long>,
    pub alinea: Option<Long>,
    pub aligne: Option<Aligne>,
    pub marges: [Option<Long>; 4],
    pub dedans: [Option<Long>; 4],
    pub bords: [Bord; 4],
    pub rond: Option<Long>,
    pub largeur: Option<Long>,
    pub cache: Option<bool>,
}

const COTES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Coupe aux espaces, sauf entre parenthèses : « 1px solid rgb(0, 0, 0) » fait trois morceaux.
fn morceaux(s: &str) -> Vec<&str> {
    let (mut v, mut debut, mut prof) = (vec![], None, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '(' => prof += 1,
            ')' => prof = prof.saturating_sub(1),
            _ => {}
        }
        if c.is_whitespace() && prof == 0 {
            if let Some(d) = debut.take() {
                v.push(&s[d..i]);
            }
        } else if debut.is_none() {
            debut = Some(i);
        }
    }
    v.extend(debut.map(|d| &s[d..]));
    v
}

fn couleur(s: &str) -> Option<Color32> {
    if s == "transparent" {
        return Some(Color32::TRANSPARENT);
    }
    let c: svgtypes::Color = s.parse().ok()?;
    // mélange direct, comme dans un navigateur : `from_rgba_unmultiplied` passe par le linéaire et éclaircit
    let m = |v: u8| (v as u16 * c.alpha as u16 / 255) as u8;
    Some(Color32::from_rgba_premultiplied(m(c.red), m(c.green), m(c.blue), c.alpha))
}

fn famille(s: &str) -> Option<Famille> {
    s.split(',').find_map(|n| {
        Some(match n.trim().trim_matches(['"', '\'']) {
            "serif" | "ui-serif" | "georgia" | "times" | "times new roman" | "literata" => Famille::Lecture(Police::Livre),
            "sans-serif" | "ui-sans-serif" | "system-ui" | "arial" | "helvetica" | "verdana" | "barlow" => Famille::Lecture(Police::Technique),
            "atkinson hyperlegible" => Famille::Lecture(Police::Lisible),
            "monospace" | "ui-monospace" | "courier" | "courier new" | "consolas" | "ibm plex mono" => Famille::Mono,
            _ => return None,
        })
    })
}

fn bord(s: &str) -> Option<Bord> {
    let mut b = Bord::default();
    for m in morceaux(s) {
        match m {
            "none" | "hidden" => b.epais = Some(Long::Px(0.0)),
            "solid" | "dashed" | "dotted" | "double" => b.epais = b.epais.or(Some(Long::Px(3.0))),
            "thin" => b.epais = Some(Long::Px(1.0)),
            "medium" => b.epais = Some(Long::Px(3.0)),
            "thick" => b.epais = Some(Long::Px(5.0)),
            m => match Long::positive(m) {
                Some(l) => b.epais = Some(l),
                None => b.couleur = Some(couleur(m)?),
            },
        }
    }
    Some(b)
}

/// Un à quatre morceaux, répartis comme en CSS.
fn quatre(s: &str, lit: impl Fn(&str) -> Option<Long>) -> Option<[Option<Long>; 4]> {
    let v = morceaux(s).into_iter().map(lit).collect::<Option<Vec<_>>>()?;
    Some(match v[..] {
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    }
    .map(Some))
}

impl Regles {
    /// `None` si la propriété ou sa valeur n'est pas comprise.
    fn pose(&mut self, prop: &str, v: &str) -> Option<()> {
        // marges négatives : le texte sortirait de sa colonne
        let marge = |s: &str| if s == "auto" { Some(Long::Auto) } else { Long::positive(s) };
        match prop {
            "color" => self.couleur = Some(couleur(v)?),
            "background" | "background-color" => self.fond = Some(if v == "none" { Color32::TRANSPARENT } else { couleur(v)? }),
            "font-size" => self.taille = Some(Long::positive(v)?),
            "line-height" => {
                self.interligne = Some(match v.parse::<f32>() {
                    Ok(n) if n.is_finite() && n > 0.0 => Long::Em(n),
                    Ok(_) => return None,
                    Err(_) => Long::positive(v)?,
                })
            }
            "font-family" => self.famille = Some(famille(v)?),
            "font-weight" => {
                self.gras = Some(match v {
                    "bold" | "bolder" => true,
                    "normal" | "lighter" => false,
                    n => n.parse::<u32>().ok()? >= 600,
                })
            }
            "font-style" => {
                self.ital = Some(match v {
                    "italic" | "oblique" => true,
                    "normal" => false,
                    _ => return None,
                })
            }
            "text-decoration" | "text-decoration-line" => {
                for m in morceaux(v) {
                    match m {
                        "none" => self.trait_ = Some(Trait::Aucun),
                        "underline" => self.trait_ = Some(Trait::Dessous),
                        "line-through" => self.trait_ = Some(Trait::Barre),
                        "solid" => {}
                        c => self.couleur_trait = Some(couleur(c)?),
                    }
                }
            }
            "text-decoration-color" => self.couleur_trait = Some(couleur(v)?),
            "text-transform" => {
                let (c, m) = match v {
                    "uppercase" => (true, false),
                    "lowercase" => (false, true),
                    "none" => (false, false),
                    _ => return None,
                };
                (self.capitales, self.minuscules) = (Some(c), Some(m));
            }
            "letter-spacing" => self.lettres = Some(if v == "normal" { Long::Px(0.0) } else { Long::lit(v).filter(|l| *l != Long::Auto)? }),
            "text-indent" => self.alinea = Some(Long::positive(v)?),
            "text-align" => {
                self.aligne = Some(match v {
                    "left" | "start" => Aligne::Gauche,
                    "center" => Aligne::Centre,
                    "right" | "end" => Aligne::Droite,
                    "justify" => Aligne::Justifie,
                    _ => return None,
                })
            }
            "margin" => self.marges = quatre(v, marge)?,
            "padding" => self.dedans = quatre(v, Long::positive)?,
            "border" => self.bords = [bord(v)?; 4],
            "border-color" => {
                let c = couleur(v)?;
                self.bords.iter_mut().for_each(|b| b.couleur = Some(c));
            }
            "border-width" => {
                let l = Long::positive(v)?;
                self.bords.iter_mut().for_each(|b| b.epais = Some(l));
            }
            "border-radius" => self.rond = Some(Long::positive(v)?),
            "max-width" | "width" => self.largeur = if matches!(v, "none" | "auto") { None } else { Some(Long::positive(v)?) },
            "display" => {
                self.cache = Some(match v {
                    "none" => true,
                    "block" | "inline" | "inline-block" => false,
                    _ => return None,
                })
            }
            _ => {
                let cote = |s: &str| COTES.iter().position(|c| *c == s);
                if let Some(c) = prop.strip_prefix("margin-") {
                    self.marges[cote(c)?] = Some(marge(v)?);
                } else if let Some(c) = prop.strip_prefix("padding-") {
                    self.dedans[cote(c)?] = Some(Long::positive(v)?);
                } else {
                    let c = prop.strip_prefix("border-")?;
                    match c.split_once('-') {
                        None => self.bords[cote(c)?] = bord(v)?,
                        Some((c, "color")) => self.bords[cote(c)?].couleur = Some(couleur(v)?),
                        Some((c, "width")) => self.bords[cote(c)?].epais = Some(Long::positive(v)?),
                        _ => return None,
                    }
                }
            }
        }
        Some(())
    }
}

pub struct Feuille {
    source: String,
    sombre: bool,
    cibles: Vec<Regles>,
    /// Déclarations appliquées.
    pub comprises: usize,
    /// Sélecteurs et déclarations sans effet, tels qu'ils sont écrits.
    pub ignores: Vec<String>,
}

impl Default for Feuille {
    fn default() -> Self {
        Self::lit("", false)
    }
}

impl std::ops::Index<Cible> for Feuille {
    type Output = Regles;
    fn index(&self, c: Cible) -> &Regles {
        &self.cibles[c.rang()]
    }
}

impl Feuille {
    pub fn lit(css: &str, sombre: bool) -> Self {
        let mut f = Self { source: css.into(), sombre, cibles: vec![Regles::default(); Cible::NOMBRE], comprises: 0, ignores: vec![] };
        // commentaires
        let (mut net, mut reste) = (String::new(), css);
        while let Some((avant, apres)) = reste.split_once("/*") {
            net.push_str(avant);
            net.push(' ');
            reste = apres.split_once("*/").map_or("", |(_, r)| r);
        }
        net.push_str(reste);
        f.blocs(&net.to_lowercase(), true, 0);
        f
    }

    /// Relit la feuille si le texte ou le thème a changé.
    pub fn suit(&mut self, css: &str, sombre: bool) {
        if self.source != css || self.sombre != sombre {
            *self = Self::lit(css, sombre);
        }
    }

    fn ignore(&mut self, s: &str) {
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if !s.is_empty() && !self.ignores.contains(&s) {
            self.ignores.push(s);
        }
    }

    fn blocs(&mut self, mut s: &str, actif: bool, prof: usize) {
        while let Some((tete, apres)) = s.split_once('{') {
            // « @import …; » et autres instructions sans bloc
            let tete = match tete.rsplit_once(';') {
                Some((perdu, t)) => {
                    self.ignore(perdu);
                    t
                }
                None => tete,
            }
            .trim();
            let mut n = 1;
            let fin = apres.char_indices().find(|(_, c)| {
                match c {
                    '{' => n += 1,
                    '}' => n -= 1,
                    _ => {}
                }
                n == 0
            });
            // accolade pas encore fermée : on est en train d'écrire
            let (corps, suite) = fin.map_or((apres, ""), |(i, _)| (&apres[..i], &apres[i + 1..]));
            s = suite;
            if tete.starts_with('@') {
                let sans: String = tete.split_whitespace().collect();
                match sans.as_str() {
                    "@media(prefers-color-scheme:dark)" if prof < 4 => self.blocs(corps, actif && self.sombre, prof + 1),
                    "@media(prefers-color-scheme:light)" if prof < 4 => self.blocs(corps, actif && !self.sombre, prof + 1),
                    _ => self.ignore(tete),
                }
                continue;
            }
            let mut cibles = vec![];
            for sel in tete.split(',') {
                // « article h2 » vise la même chose que « h2 »
                let mut m = sel.split_whitespace().peekable();
                let mut c = None;
                while let Some(Cible::Article) = m.peek().and_then(|t| Cible::depuis(t)) {
                    c = Some(Cible::Article);
                    m.next();
                }
                if let Some(t) = m.next() {
                    c = Cible::depuis(t).filter(|_| m.next().is_none());
                }
                match c {
                    Some(c) => cibles.push(c),
                    None => self.ignore(sel),
                }
            }
            if !cibles.is_empty() {
                self.declarations(corps, &cibles, actif);
            }
        }
        self.ignore(s);
    }

    fn declarations(&mut self, corps: &str, cibles: &[Cible], actif: bool) {
        for d in corps.split(';').map(str::trim).filter(|d| !d.is_empty()) {
            let Some((prop, v)) = d.split_once(':') else {
                self.ignore(d);
                continue;
            };
            let (prop, v) = (prop.trim(), v.trim().trim_end_matches("!important").trim());
            for c in cibles {
                let mut r = self[*c].clone();
                if !c.accepte(prop) || v.is_empty() || r.pose(prop, v).is_none() {
                    self.ignore(d);
                } else if actif {
                    self.cibles[c.rang()] = r;
                    self.comprises += 1;
                }
            }
        }
    }

    /// La taille du texte courant.
    pub fn em(&self, taille: f32) -> f32 {
        self[Cible::Article].taille.map_or(taille, |l| l.px(taille, taille, taille)).clamp(8.0, 60.0)
    }

    /// La largeur du texte : celle des réglages, sauf si la feuille en demande une autre.
    pub fn largeur(&self, taille: f32, largeur: f32, dispo: f32) -> f32 {
        self[Cible::Article].largeur.map_or(largeur, |l| l.px(self.em(taille), taille, dispo)).max(160.0).min(dispo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regles_courantes() {
        let f = Feuille::lit("/* titre */ h2, article h3 { color: #F00; margin: 1em 0 2px } a{text-decoration:none !important} p{line-height:1.8}", false);
        assert_eq!(f.ignores, [""; 0]);
        for n in [2, 3] {
            let r = &f[Cible::Titre(n)];
            assert_eq!(r.couleur, Some(Color32::RED));
            assert_eq!(r.marges, [Some(Long::Em(1.0)), Some(Long::Px(0.0)), Some(Long::Px(2.0)), Some(Long::Px(0.0))]);
        }
        assert_eq!(f[Cible::Titre(4)], Regles::default());
        assert_eq!(f[Cible::Lien].trait_, Some(Trait::Aucun));
        assert_eq!(f[Cible::Para].interligne, Some(Long::Em(1.8)));
        assert_eq!(f.comprises, 6);
    }

    #[test]
    fn exemple_sans_reproche() {
        let f = Feuille::lit(EXEMPLE, true);
        assert_eq!(f.ignores, [""; 0]);
        assert_eq!(f.comprises, 10);
    }

    #[test]
    fn la_derniere_regle_gagne() {
        let f = Feuille::lit("p{color:red;font-size:20px} p{color:blue}", false);
        assert_eq!(f[Cible::Para].couleur, Some(Color32::BLUE));
        assert_eq!(f[Cible::Para].taille, Some(Long::Px(20.0)));
    }

    #[test]
    fn suit_le_theme() {
        let css = "p{color:red} @media (prefers-color-scheme: dark) { p { color: blue } } a{color:lime}";
        let mut f = Feuille::lit(css, false);
        assert_eq!((f[Cible::Para].couleur, f[Cible::Lien].couleur), (Some(Color32::RED), Some(Color32::GREEN)));
        f.suit(css, true);
        assert_eq!(f[Cible::Para].couleur, Some(Color32::BLUE));
        assert!(f.ignores.is_empty());
    }

    #[test]
    fn bords_et_couleurs() {
        let f = Feuille::lit("blockquote{border-left:4px solid rgba(0, 0, 255, 1);border-top:none} pre{border:1px solid #ccc}", true);
        let b = f[Cible::Citation].bords;
        assert_eq!(b[3], Bord { epais: Some(Long::Px(4.0)), couleur: Some(Color32::BLUE) });
        assert_eq!(b[0].epais, Some(Long::Px(0.0)));
        assert!(f[Cible::Pre].bords.iter().all(|b| b.epais == Some(Long::Px(1.0))));
    }

    #[test]
    fn transparence_comme_dans_un_navigateur() {
        assert_eq!(couleur("rgba(200, 100, 0, 0.2)"), Some(Color32::from_rgba_premultiplied(40, 20, 0, 51)));
    }

    #[test]
    fn signale_ce_qui_est_sans_effet() {
        let f = Feuille::lit("@import url(x.css); a:hover{color:red} p{float:left;color:bidule;margin:-3px} img{color:red} ul li{color:red}", false);
        assert_eq!(f.comprises, 0);
        assert_eq!(f.ignores, ["@import url(x.css)", "a:hover", "float:left", "color:bidule", "margin:-3px", "color:red", "ul li"]);
    }

    /// Le champ est relu à chaque lettre : un texte inachevé ne doit jamais faire planter.
    #[test]
    fn texte_inacheve() {
        let css = "/* é */ @media (prefers-color-scheme: dark) { h2 { color: rgb(1, 2, 3); border: 1px solid #é; margin: 1em 2em; font-size: 1e9px } } p { width: 50% } }}{{";
        for (i, _) in css.char_indices() {
            for t in [&css[..i], &css[i..]] {
                let f = Feuille::lit(t, true);
                assert!(f.em(17.0).is_finite());
            }
        }
        assert_eq!(Feuille::lit("p { color: red", false)[Cible::Para].couleur, Some(Color32::RED));
    }

    #[test]
    fn mesures_bornees() {
        let f = Feuille::lit("article{font-size:900px;max-width:9999px}", false);
        assert_eq!(f.em(17.0), 60.0);
        assert_eq!(f.largeur(17.0, 560.0, 700.0), 700.0);
        assert_eq!(Feuille::default().largeur(17.0, 560.0, 700.0), 560.0);
    }
}
