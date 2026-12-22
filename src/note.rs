//! Export d'un article en note Markdown, prête pour Obsidian.

use crate::modele::Article;
use crate::texte::{Bloc, Frag, Genre, Image};
use chrono::{DateTime, Local};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Longueur d'un nom de fichier : Windows limite le chemin entier à 260 caractères.
const LONGUEUR: usize = 140;

/// Écrit la note dans le dossier. `None` si l'article y est déjà : une note annotée n'est jamais remplacée.
pub fn enregistre(dossier: &Path, a: &Article, blocs: &[Bloc]) -> std::io::Result<Option<PathBuf>> {
    let (nom, texte) = (nom(&a.titre), note(a, blocs));
    let marque = format!("url: {}\n", yaml(a.lien.as_deref().unwrap_or(&a.id)));
    for n in 1.. {
        let chemin = dossier.join(if n == 1 { format!("{nom}.md") } else { format!("{nom} {n}.md") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&chemin) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(texte.as_bytes()) {
                    drop(f);
                    let _ = std::fs::remove_file(&chemin);
                    return Err(e);
                }
                return Ok(Some(chemin));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                if std::fs::read_to_string(&chemin).is_ok_and(|t| t.replace("\r\n", "\n").contains(&marque)) {
                    return Ok(None);
                }
            }
            Err(e) => return Err(e),
        }
        // des centaines de notes au même titre : quelque chose ne va pas
        if n > 500 {
            break;
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Nom de fichier permis par Windows et par les liens d'Obsidian.
fn nom(titre: &str) -> String {
    let mut s = String::new();
    for c in titre.chars() {
        match c {
            ':' | '/' | '\\' | '|' => s += " - ",
            '"' => s.push('\''),
            '<' | '>' | '?' | '*' | '#' | '^' | '[' | ']' => s.push(' '),
            c if c.is_control() => s.push(' '),
            c => s.push(c),
        }
    }
    let mut nom = String::new();
    for mot in s.split_whitespace() {
        // deux séparateurs de suite n'en font qu'un
        if mot == "-" && (nom.is_empty() || nom.ends_with(" -")) {
            continue;
        }
        if nom.chars().count() + mot.chars().count() > LONGUEUR {
            if nom.is_empty() {
                nom = mot.chars().take(LONGUEUR).collect();
            }
            break;
        }
        if !nom.is_empty() {
            nom.push(' ');
        }
        nom += mot;
    }
    let nom = nom.trim_matches(|c: char| c == '.' || c == ' ').trim_end_matches(" -").to_string();
    let base = nom.split('.').next().unwrap_or("").trim().to_uppercase();
    let reserve = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    match nom.as_str() {
        "" => "Article".into(),
        _ if reserve => format!("_{nom}"),
        _ => nom,
    }
}

fn yaml(t: &str) -> String {
    let t: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
}

fn note(a: &Article, blocs: &[Bloc]) -> String {
    let date = DateTime::from_timestamp(a.date, 0).map(|d| d.with_timezone(&Local).format("%Y-%m-%d").to_string());
    let mut s = format!("---\ntitle: {}\nsource: {}\nurl: {}\n", yaml(&a.titre), yaml(&a.source), yaml(a.lien.as_deref().unwrap_or(&a.id)));
    if let Some(d) = date {
        s += &format!("date: {d}\n");
    }
    s += "---\n";
    let mut avant: Option<Genre> = None;
    for b in blocs {
        let t = bloc(b);
        if t.trim().is_empty() {
            continue;
        }
        s += match (avant, b.genre) {
            (Some(Genre::Puce(..)), Genre::Puce(..)) => "\n",
            (Some(Genre::Citation), Genre::Citation) => "\n>\n",
            (None, _) => "\n",
            _ => "\n\n",
        };
        s += &t;
        avant = Some(b.genre);
    }
    s + "\n"
}

fn bloc(b: &Bloc) -> String {
    match b.genre {
        Genre::Image => b.image.as_ref().map(image).unwrap_or_default(),
        Genre::Titre(_) => {
            // un intertitre est déjà en gras
            let f: Vec<Frag> = b.frags.iter().map(|f| Frag { gras: false, ..f.clone() }).collect();
            format!("## {}", en_ligne(&f, false).replace("  \n", " "))
        }
        Genre::Para => debuts(&en_ligne(&b.frags, false)),
        Genre::Legende => en_ligne(&b.frags, true),
        Genre::Citation => debuts(&en_ligne(&b.frags, false)).lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n"),
        Genre::Puce(n, numero) => {
            let marge = "    ".repeat(n.saturating_sub(1));
            let puce = numero.map_or("- ".to_string(), |n| format!("{n}. "));
            let suite = format!("\n{marge}{}", " ".repeat(puce.len()));
            format!("{marge}{puce}{}", debuts(&en_ligne(&b.frags, false)).replace('\n', &suite))
        }
        Genre::Code => {
            let t: String = b.frags.iter().map(|f| f.texte.as_str()).collect();
            let cloture = "`".repeat(accents(&t).max(2) + 1);
            format!("{cloture}\n{}\n{cloture}", t.trim_end())
        }
    }
}

fn image(i: &Image) -> String {
    // « | » donnerait une largeur à l'image dans Obsidian
    let alt = i.alt.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "-");
    let s = format!("![{}]({})", echappe(&alt), adresse(&i.url));
    i.lien.as_ref().map_or(s.clone(), |l| format!("[{s}]({})", adresse(l)))
}

fn adresse(u: &str) -> String {
    u.replace(' ', "%20").replace('(', "%28").replace(')', "%29").replace('<', "%3C").replace('>', "%3E")
}

/// La plus longue suite d'accents graves du texte.
fn accents(t: &str) -> usize {
    t.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

fn en_ligne(frags: &[Frag], italique: bool) -> String {
    // deux morceaux voisins au même style n'en font qu'un, sinon les étoiles se touchent
    let mut v: Vec<Frag> = vec![];
    for f in frags.iter().filter(|f| !f.texte.is_empty()) {
        let f = Frag { ital: f.ital || italique, ..f.clone() };
        match v.last_mut() {
            Some(d) if (d.gras, d.ital, d.code, &d.lien) == (f.gras, f.ital, f.code, &f.lien) => d.texte += &f.texte,
            _ => v.push(f),
        }
    }
    let mut s = String::new();
    let mut i = 0;
    for groupe in v.chunk_by(|a, b| a.lien == b.lien) {
        let t: String = (i..i + groupe.len()).map(|j| morceau(&v, j)).collect();
        i += groupe.len();
        match &groupe[0].lien {
            Some(l) if !t.trim().is_empty() => {
                let (avant, milieu, apres) = bords(&t);
                s += &format!("{avant}[{milieu}]({}){apres}", adresse(l));
            }
            _ => s += &t,
        }
    }
    // saut de ligne reconnu partout : deux espaces en fin de ligne
    s.trim().lines().map(str::trim).collect::<Vec<_>>().join("  \n")
}

/// Un morceau de texte avec ses marques, sans espace entre la marque et le mot.
fn morceau(v: &[Frag], j: usize) -> String {
    let f = &v[j];
    let (avant, milieu, apres) = bords(&f.texte);
    if milieu.is_empty() {
        return f.texte.clone();
    }
    let t = if f.code {
        let c = "`".repeat(accents(milieu) + 1);
        let e = if milieu.starts_with('`') || milieu.ends_with('`') { " " } else { "" };
        format!("{c}{e}{}{e}{c}", milieu.replace('\n', " "))
    } else {
        echappe(milieu)
    };
    let marque = match (f.gras, f.ital) {
        (true, true) => "***",
        (true, false) => "**",
        (false, true) => "*",
        _ => return format!("{avant}{t}{apres}"),
    };
    // collée à un mot, une marque suivie de ponctuation ne serait pas reconnue
    let mot = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let colle_avant = avant.is_empty() && j > 0 && mot(v[j - 1].texte.chars().last()) && !mot(milieu.chars().next());
    let colle_apres = apres.is_empty() && mot(v.get(j + 1).and_then(|f| f.texte.chars().next())) && !mot(milieu.chars().last());
    if colle_avant || colle_apres {
        return format!("{avant}{t}{apres}");
    }
    format!("{avant}{marque}{t}{marque}{apres}")
}

fn bords(t: &str) -> (&str, &str, &str) {
    let debut = t.len() - t.trim_start().len();
    let milieu = t.trim();
    (&t[..debut], milieu, &t[debut + milieu.len()..])
}

/// Neutralise ce que Markdown ou Obsidian prendrait pour une mise en forme.
fn echappe(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len());
    for (i, &x) in c.iter().enumerate() {
        let (avant, apres) = (i.checked_sub(1).map(|i| c[i]), c.get(i + 1).copied());
        let mot = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let special = match x {
            '\\' | '*' | '`' | '[' | ']' | '<' | '$' => true,
            // « nom_de_fichier » et les adresses restent lisibles
            '_' => !(mot(avant) && mot(apres)),
            // une étiquette d'Obsidian
            '#' => !mot(avant) && apres.is_some_and(|c| !c.is_whitespace()),
            '~' | '=' | '%' => avant == Some(x) || apres == Some(x),
            '&' => apres.is_some_and(|c| c.is_ascii_alphabetic() || c == '#'),
            _ => false,
        };
        if special {
            s.push('\\');
        }
        s.push(x);
    }
    s
}

/// Neutralise un début de ligne pris pour une liste, un titre ou une citation.
fn debuts(t: &str) -> String {
    let ligne = |l: &str| {
        let chiffres = l.bytes().take_while(u8::is_ascii_digit).count();
        let reste = &l[chiffres..];
        let suivi = |r: &str| r.is_empty() || r.starts_with(char::is_whitespace);
        if chiffres > 0 && chiffres < 10 && (reste.starts_with('.') || reste.starts_with(')')) && suivi(&reste[1..]) {
            return format!("{}\\{reste}", &l[..chiffres]);
        }
        let signe = l.starts_with(['-', '+']) && (suivi(&l[1..]) || l.starts_with("--"));
        let titre = l.starts_with('#') || l.starts_with('>') || l.starts_with('=');
        if signe || titre {
            format!("\\{l}")
        } else {
            l.to_string()
        }
    };
    t.split('\n').map(ligne).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texte;

    fn article(titre: &str, lien: &str) -> Article {
        Article { id: lien.into(), flux: "f".into(), source: "Le \"Site\"".into(), titre: titre.into(), lien: Some(lien.into()), date: 1_797_760_800, html: String::new(), complet: None, image: None }
    }

    fn md(html: &str) -> String {
        let n = note(&article("T", "https://ex.fr/a"), &texte::blocs(html, Some("https://ex.fr/")));
        n.split_once("\n---\n").unwrap().1.trim().to_string()
    }

    #[test]
    fn mise_en_forme() {
        assert_eq!(md("<h2><b>Un titre</b></h2><p>Du <b>gras </b>et <i>de l'ital</i>, <a href='/b(1)'>un <b>lien</b></a>.</p>"), "## Un titre\n\nDu **gras** et *de l'ital*, [un **lien**](https://ex.fr/b%281%29).");
        assert_eq!(md("<ul><li>a<ol><li>b</li><li>c</li></ol></li><li>d</li></ul><p>fin</p>"), "- a\n    1. b\n    2. c\n- d\n\nfin");
        assert_eq!(md("<blockquote><p>un</p><p>deux</p></blockquote>"), "> un\n>\n> deux");
        assert_eq!(md("<p>un<br>deux</p>"), "un  \ndeux");
        assert_eq!(md("<pre>let a = `b`;\n  c\n</pre>"), "```\nlet a = `b`;\n  c\n```");
        assert_eq!(md("<p>voir <code>a*b</code></p>"), "voir `a*b`");
        assert_eq!(md("<img src='/i.png' alt='Vue | large'>"), "![Vue - large](https://ex.fr/i.png)");
    }

    #[test]
    fn rien_n_est_pris_pour_du_markdown() {
        assert_eq!(md("<p>#rss à 5 $ ou 6 $, 2*3*4, un_nom_long et [x]</p>"), "\\#rss à 5 \\$ ou 6 \\$, 2\\*3\\*4, un_nom_long et \\[x\\]");
        assert_eq!(md("<p>2026. Une année</p><p>- tiret</p><p>-5 °C</p>"), "2026\\. Une année\n\n\\- tiret\n\n-5 °C");
        // marque collée à un mot et à une ponctuation : le gras est abandonné plutôt qu'affiché en étoiles
        assert_eq!(md("<p>mot<b>(a)</b>mot</p>"), "mot(a)mot");
    }

    #[test]
    fn entete() {
        let n = note(&article("Dire \"non\"", "https://ex.fr/a"), &[]);
        assert!(n.starts_with("---\ntitle: \"Dire \\\"non\\\"\"\nsource: \"Le \\\"Site\\\"\"\nurl: \"https://ex.fr/a\"\ndate: 2026-12-"));
    }

    #[test]
    fn noms_de_fichiers() {
        assert_eq!(nom("SVG : le logo / « quoi ? »"), "SVG - le logo - « quoi »");
        assert_eq!(nom("C# et [wiki]..."), "C et wiki");
        assert_eq!(nom("con"), "_con");
        assert_eq!(nom("???"), "Article");
        assert!(nom(&"mot ".repeat(80)).chars().count() <= LONGUEUR);
        assert_eq!(nom(&"é".repeat(300)).chars().count(), LONGUEUR);
    }

    #[test]
    fn n_ecrase_jamais() {
        let d = std::env::temp_dir().join(format!("dotreader-note-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let un = enregistre(&d, &article("Titre", "https://ex.fr/1"), &[]).unwrap().unwrap();
        assert!(un.ends_with("Titre.md"));
        std::fs::write(&un, std::fs::read_to_string(&un).unwrap() + "mes remarques").unwrap();
        assert_eq!(enregistre(&d, &article("Titre", "https://ex.fr/1"), &[]).unwrap(), None);
        assert!(std::fs::read_to_string(&un).unwrap().ends_with("mes remarques"));
        assert!(enregistre(&d, &article("Titre", "https://ex.fr/2"), &[]).unwrap().unwrap().ends_with("Titre 2.md"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
