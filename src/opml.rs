//! Import et export de la liste des flux au format OPML, commun à tous les lecteurs RSS.

use crate::modele::Flux;
use crate::reseau;
use std::collections::HashSet;

/// Un flux lu dans un fichier : adresse, nom et dossier.
pub type Entree = (String, String, Option<String>);

pub fn lit(octets: &[u8]) -> Result<Vec<Entree>, String> {
    let texte = reseau::decode(octets, encodage(octets).as_deref());
    let doc = roxmltree::Document::parse(texte.trim_start_matches('\u{FEFF}').trim_start()).map_err(|_| "Ce fichier n’est pas un OPML lisible.".to_string())?;
    if !doc.root_element().tag_name().name().eq_ignore_ascii_case("opml") {
        return Err("Ce fichier n’est pas un OPML lisible.".into());
    }
    let mut vus = HashSet::new();
    let mut v = vec![];
    let ligne = |n: &roxmltree::Node| n.tag_name().name().eq_ignore_ascii_case("outline");
    for n in doc.descendants().filter(ligne) {
        let a = |nom| attribut(n, nom);
        let Some(url) = a("xmlUrl").and_then(|u| reseau::normalise(u).ok()) else { continue };
        if !vus.insert(cle(url.as_str())) {
            continue;
        }
        let nom = a("title").or(a("text")).or(url.host_str()).unwrap_or("Flux");
        let nom = nom.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
        // un dossier est un `outline` sans adresse ; s'ils sont imbriqués, le plus proche compte
        let parents = n.ancestors().skip(1).filter(ligne).filter(|p| attribut(*p, "xmlUrl").is_none());
        let dossier = parents.filter_map(|p| attribut(p, "title").or(attribut(p, "text"))).next().map(Into::into);
        v.push((url.to_string(), nom, dossier));
    }
    if v.is_empty() {
        return Err("Ce fichier ne contient aucun flux.".into());
    }
    Ok(v)
}

/// L'encodage annoncé en tête du XML : <?xml version="1.0" encoding="ISO-8859-1"?>
fn encodage(octets: &[u8]) -> Option<String> {
    let debut = String::from_utf8_lossy(&octets[..octets.len().min(200)]).into_owned();
    let entete = debut.trim_start_matches('\u{FEFF}').trim_start().strip_prefix("<?xml")?.split("?>").next()?;
    let s = entete.split_once("encoding")?.1.trim_start().strip_prefix('=')?.trim_start();
    let guillemet = s.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Some(s[1..].split(guillemet).next()?.to_string())
}

/// Sans tenir compte des majuscules : certains logiciels écrivent « xmlurl ».
fn attribut<'a>(n: roxmltree::Node<'a, '_>, nom: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name().eq_ignore_ascii_case(nom)).map(|a| a.value().trim()).filter(|s| !s.is_empty())
}

/// Compare deux adresses sans tenir compte de http/https ni du « / » final.
pub fn cle(url: &str) -> String {
    let u = url.split_once("://").map_or(url, |(_, r)| r);
    u.trim_end_matches('/').to_string()
}

pub fn ecrit(flux: &[Flux]) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head>\n    <title>Flux d'Oto Reader</title>\n");
    s += &format!("    <dateCreated>{}</dateCreated>\n  </head>\n  <body>\n", chrono::Local::now().to_rfc2822());
    // les flux d'un même dossier se suivent
    for groupe in flux.chunk_by(|a, b| a.dossier == b.dossier) {
        let dossier = groupe[0].dossier.as_deref().map(net);
        let marge = if dossier.is_some() { "      " } else { "    " };
        if let Some(d) = &dossier {
            s += &format!("    <outline text=\"{d}\" title=\"{d}\">\n");
        }
        for f in groupe {
            let t = net(&f.titre);
            s += &format!("{marge}<outline type=\"rss\" text=\"{t}\" title=\"{t}\" xmlUrl=\"{}\"/>\n", net(&f.url));
        }
        if dossier.is_some() {
            s += "    </outline>\n";
        }
    }
    s + "  </body>\n</opml>\n"
}

fn net(t: &str) -> String {
    let propre: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    propre.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodage_du_fichier() {
        let xml = "<?xml version='1.0' encoding='ISO-8859-1'?><opml><body><outline text='Actualités' xmlUrl='https://ex.fr/f'/></body></opml>";
        let latin1: Vec<u8> = xml.chars().map(|c| c as u8).collect();
        assert_eq!(lit(&latin1).unwrap()[0].1, "Actualités");
        assert_eq!(lit(xml.replace("ISO-8859-1", "UTF-8").as_bytes()).unwrap()[0].1, "Actualités");
    }

    #[test]
    fn aller_retour() {
        let f = |u: &str, t: &str, d: Option<&str>| Flux { url: u.into(), titre: t.into(), ajoute: 0, dossier: d.map(Into::into) };
        let v = lit(ecrit(&[f("https://ex.fr/f?a=1&b=2", "A & B <\"c\">", None), f("https://ex.fr/é", "Été\n", Some("R&D"))]).as_bytes()).unwrap();
        assert_eq!(v[0], ("https://ex.fr/f?a=1&b=2".into(), "A & B <\"c\">".into(), None));
        assert_eq!(v[1], ("https://ex.fr/%C3%A9".into(), "Été".into(), Some("R&D".into())));
    }

    #[test]
    fn dossiers_doublons_et_variantes() {
        let x = "\u{FEFF}<?xml version='1.0'?><OPML version='1.0'><body>
            <outline text='Tech'><outline text='Un' xmlUrl='https://un.fr/feed/'/><outline><outline title='Deux' text='x' xmlurl='feed://deux.fr/rss'/></outline></outline>
            <outline text='Encore un' xmlUrl='http://un.fr/feed'/><outline xmlUrl='https://trois.fr/f'/>
            <outline text='Piège' xmlUrl='file:///c:/secret'/><outline text='Dossier vide'/></body></OPML>";
        let v = lit(x.as_bytes()).unwrap();
        let attendu = [("https://un.fr/feed/", "Un", Some("Tech")), ("https://deux.fr/rss", "Deux", Some("Tech")), ("https://trois.fr/f", "trois.fr", None)];
        assert_eq!(v, attendu.map(|(u, t, d)| (u.to_string(), t.to_string(), d.map(String::from))));
    }

    #[test]
    fn refuse_le_reste() {
        assert!(lit(b"bonjour").is_err());
        assert!(lit(b"<rss version='2.0'><channel/></rss>").is_err());
        assert!(lit(b"<opml version='2.0'><body/></opml>").unwrap_err().contains("aucun flux"));
        // bombe d'entités : refusée d'emblée
        assert!(lit(b"<!DOCTYPE o [<!ENTITY a 'aaaa'><!ENTITY b '&a;&a;'>]><opml><body><outline xmlUrl='https://x.fr' text='&b;'/></body></opml>").is_err());
    }
}
