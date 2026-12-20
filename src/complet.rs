//! Texte complet d'un article, extrait de sa page quand le flux ne donne qu'un extrait.

use crate::reseau;
use crate::texte::{self, Bloc};
use reqwest::blocking::Client;
use std::collections::HashSet;

/// Pile des threads d'extraction : large, car l'analyse descend dans l'arbre de la page.
pub const PILE: usize = 64 * 1024 * 1024;

/// En dessous, un texte de flux est peut-être un extrait.
const COURT: usize = 2000;

/// Le flux semble-t-il ne donner que le début de l'article ?
pub fn est_extrait(blocs: &[Bloc]) -> bool {
    let t = texte::brut(blocs);
    let n = t.chars().count();
    if n < COURT {
        return true;
    }
    let fin = t.chars().skip(n - 120).collect::<String>().to_lowercase();
    let coupe = fin.trim_end().trim_end_matches([']', ')']);
    coupe.ends_with('…')
        || coupe.ends_with("...")
        || SUITES.iter().any(|m| fin.contains(m))
}

/// Télécharge la page et en tire l'article. `None` si elle ne donne rien de plus que le flux.
pub fn charge(c: &Client, lien: &str, du_flux: &str) -> Result<Option<String>, String> {
    let (url, page) = reseau::page(c, lien)?;
    Ok(extrait(&page, &url, du_flux))
}

fn extrait(page: &str, url: &str, du_flux: &str) -> Option<String> {
    let a = dom_smoothie::Readability::new(page, Some(url), None).ok()?.parse().ok()?;
    let mut html = a.content.to_string();
    let flux = texte::blocs(du_flux, Some(url));
    let blocs = texte::blocs(&html, Some(url));
    let texte = texte::brut(&blocs);
    if !convient(&texte::brut(&flux), &texte, page) || deja_entier(&flux, &texte) {
        return None;
    }
    html.insert_str(0, &debut_manquant(&flux, &texte));
    // la photo d'ouverture est souvent hors du texte : on reprend celle de la page, ou du flux
    if blocs.iter().take(3).all(|b| b.image.is_none()) {
        let deja: Vec<String> = texte::images(&blocs).iter().map(|i| texte::meme_image(i)).collect();
        let photo = a.image.or_else(|| texte::images(&flux).into_iter().next());
        if let Some(i) = photo.filter(|i| !deja.contains(&texte::meme_image(i))) {
            html.insert_str(0, &texte::balise_image(&i));
        }
    }
    Some(html)
}

/// Les lettres et chiffres seuls, pour comparer deux textes mis en forme autrement.
fn nu(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Le flux va jusqu'à la fin de l'article : la page n'ajoute que des liens de navigation.
fn deja_entier(flux: &[Bloc], texte: &str) -> bool {
    let (tout, texte) = (nu(&texte::brut(flux)), nu(texte));
    let dernier = flux.iter().rev().map(|b| nu(&texte::brut(std::slice::from_ref(b)))).find(|t| t.len() >= 40);
    dernier.and_then(|d| texte.find(&d).map(|i| texte.len() - i - d.len())).is_some_and(|reste| reste * 20 < tout.len() * 7)
}

/// Certains sites mettent le chapeau hors de l'article : on reprend alors celui du flux.
fn debut_manquant(flux: &[Bloc], page: &str) -> String {
    let page = nu(page);
    flux.iter()
        .filter(|b| b.image.is_none())
        .map(|b| (b, nu(&texte::brut(std::slice::from_ref(b)))))
        // le début suffit : un extrait est souvent coupé en plein paragraphe
        .take_while(|(b, t)| !est_suite(b) && !page.contains(&t.chars().take(40).collect::<String>()))
        .map(|(b, _)| texte::html(b))
        .collect()
}

const SUITES: [&str; 7] =
    ["lire la suite", "lire l’article complet", "lire l'article complet", "read more", "continue reading", "read the full story", "read full article"];

/// Un paragraphe court qui ne fait qu'inviter à lire la suite.
fn est_suite(b: &Bloc) -> bool {
    let t = texte::brut(std::slice::from_ref(b)).to_lowercase();
    t.chars().count() < 80 && SUITES.iter().any(|m| t.contains(m))
}

/// La page doit donner nettement plus de texte, et parler du même sujet :
/// écarte les murs de cookies, les pages « êtes-vous un robot ? » et les abonnements.
fn convient(flux: &str, texte: &str, page: &str) -> bool {
    let (nf, np) = (flux.chars().count(), texte.chars().count());
    if np < 200 || np * 5 < nf * 6 {
        return false;
    }
    let mots = |t: &str| -> HashSet<String> {
        t.split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().count() >= 5).map(str::to_lowercase).collect()
    };
    let f = mots(flux);
    let part = |t: &str| f.intersection(&mots(t)).count() as f32 / f.len() as f32;
    // l'extrait est dans le texte, ou ailleurs dans la page qui en reparle
    f.len() < 6 || part(texte) >= 0.4 || (part(texte) >= 0.15 && part(page) >= 0.8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHRASE: &str = "Le laboratoire présente une batterie étonnante, capable de tenir plusieurs semaines sans recharge, selon les chercheurs. ";

    fn page(corps: &str) -> String {
        format!(
            "<html><head><title>Batterie</title><meta property='og:image' content='https://ex.fr/une.jpg'></head><body>\
             <nav><a href='/'>Accueil</a><a href='/b'>Abonnement</a></nav><article>{corps}</article><footer>Mentions légales</footer></body></html>"
        )
    }

    #[test]
    fn reconnait_un_extrait() {
        let b = |h: &str| texte::blocs(h, None);
        assert!(est_extrait(&b("<p>Deux lignes.</p>")));
        assert!(est_extrait(&b(&format!("<p>{} [&#8230;]</p>", "mot ".repeat(900)))));
        assert!(!est_extrait(&b(&format!("<p>{}fin.</p>", "mot ".repeat(900)))));
    }

    #[test]
    fn garde_l_article_sans_les_menus() {
        let p = page(&format!("<p>{}</p>", PHRASE.repeat(3)).repeat(6));
        let h = extrait(&p, "https://ex.fr/a", &format!("<p>{PHRASE}</p>")).unwrap();
        assert!(h.contains("batterie étonnante") && !h.contains("Abonnement") && !h.contains("Mentions"));
        assert!(h.starts_with("<img src=\"https://ex.fr/une.jpg\""));
    }

    #[test]
    fn remet_le_chapeau_sorti_de_l_article() {
        let chapeau = "Une batterie qui dure des semaines : la promesse paraît folle, pourtant des prototypes fonctionnent déjà.";
        let corps = format!("<p>{}</p>", PHRASE.repeat(3)).repeat(6);
        let p = page(&corps).replace("<nav>", &format!("<nav>{chapeau}"));
        let flux = format!("<p>{chapeau} <a href='/x'>Voir</a></p><p>Read full article</p>");
        let b = texte::blocs(&extrait(&p, "https://ex.fr/a", &flux).unwrap(), None);
        assert!(texte::brut(&b[1..2]).starts_with("Une batterie qui dure"));
        assert_eq!(b[1].frags[1].lien.as_deref(), Some("https://ex.fr/x"));
        assert!(!texte::brut(&b).contains("Read full"));
    }

    #[test]
    fn garde_un_flux_deja_entier() {
        let fin = "<p>Les premiers exemplaires partiront au printemps, pour un prix encore tenu secret par le fabricant.</p>";
        let flux = format!("<p>{}</p>", PHRASE.repeat(3)).repeat(3) + fin;
        let liens = "<p>Article précédent : le recyclage des panneaux solaires. Article suivant : la voiture à hydrogène, promesse ou mirage ?</p>".repeat(2);
        assert!(extrait(&page(&(flux.clone() + &liens)), "https://ex.fr/a", &flux).is_none());
    }

    #[test]
    fn refuse_une_page_sans_rapport_ou_pas_plus_longue() {
        let flux = format!("<p>{PHRASE}</p>");
        let cookies = "<p>Nous utilisons des cookies, acceptez pour continuer votre navigation personnalisée sur notre plateforme partenaire.</p>";
        assert!(extrait(&page(&cookies.repeat(9)), "https://ex.fr/a", &flux).is_none());
        let pareil = format!("<p>{}</p>", PHRASE.repeat(3)).repeat(6);
        assert!(extrait(&page(&pareil), "https://ex.fr/a", &pareil).is_none());
    }

    #[test]
    fn page_tres_imbriquee() {
        // même pile que les threads de l'appli
        let t = std::thread::Builder::new().stack_size(PILE);
        t.spawn(|| extrait(&page(&"<div>".repeat(5_000)), "https://ex.fr/a", "<p>x</p>").is_none()).unwrap().join().unwrap();
    }
}

#[cfg(test)]
mod sonde {
    /// `DOTREADER_PAGE=adresse cargo test sonde -- --ignored --nocapture` : ce que l'appli tire d'une vraie page.
    #[test]
    #[ignore = "demande le réseau"]
    fn sonde() {
        let c = super::reseau::client().unwrap();
        for u in std::env::var("DOTREADER_PAGE").unwrap_or_default().split_whitespace() {
            let (url, page) = match super::reseau::page(&c, u) {
                Ok(p) => p,
                Err(e) => {
                    println!("== {u} : {e}");
                    continue;
                }
            };
            match dom_smoothie::Readability::new(page.as_str(), Some(&url), None).and_then(|mut r| r.parse()) {
                Ok(a) => {
                    let t = super::texte::brut(&super::texte::blocs(&a.content, Some(&url)));
                    let n = t.chars().count();
                    println!("== {u}\n{} octets, {n} lettres, image {:?}\nDÉBUT {}\nFIN {}", page.len(), a.image, t.chars().take(300).collect::<String>(), t.chars().skip(n.saturating_sub(300)).collect::<String>());
                }
                Err(e) => println!("== {u} : {} octets, {e}", page.len()),
            }
        }
    }
}
