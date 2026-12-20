//! Cherche les flux d'un site à partir de n'importe laquelle de ses pages.

use crate::reseau::{self, Lu};
use reqwest::blocking::Client;
use reqwest::Url;
use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Flux montrés au plus.
const MAX_FLUX: usize = 40;
/// Adresses essayées à chaque étape.
const MAX_ESSAIS: usize = 40;
/// Pages « Nos flux RSS » ouvertes.
const MAX_PAGES: usize = 4;
/// Passé ce temps, on rend ce qui est déjà trouvé.
const DELAI: Duration = Duration::from_secs(25);

/// Là où les logiciels de blog et de presse rangent leur flux.
const HABITUELS: [&str; 15] = [
    "feed", "rss", "rss.xml", "feed.xml", "atom.xml", "index.xml", "feeds/posts/default", "?feed=rss2", "spip.php?page=backend", "blog/feed", "blog/rss.xml", "news.atom", "actualites/feed", "feed.json", "titres.rss",
];

struct Page {
    url: Url,
    html: String,
}

enum Reponse {
    Flux(String, Lu),
    Page(Page),
}

/// Les flux du site, le plus probable d'abord. Un seul si l'adresse est déjà celle d'un flux.
pub fn cherche(c: &Client, saisie: &str) -> Result<Vec<(String, Lu)>, String> {
    let fin = Instant::now() + DELAI;
    let u = reseau::normalise(saisie)?;
    let racine = u.join("/").map_err(|_| "Cette adresse n’est pas valide.".to_string())?;
    let (mut pages, mut erreur) = (vec![], None);
    match ouvre(c, &u) {
        Ok(Reponse::Flux(u, l)) => return Ok(vec![(u, l)]),
        Ok(Reponse::Page(p)) => pages.push(p),
        Err(e) => erreur = Some(e),
    }
    // l'accueil annonce souvent plus de flux qu'un article, et dépanne si l'adresse était fausse
    if pages.first().map_or(u != racine, |p| p.url.path() != "/") {
        if let Ok(Reponse::Page(p)) = ouvre(c, &racine) {
            pages.push(p);
        }
    }

    let mut s = Suite { c, fin, vus: HashSet::new(), contenus: HashSet::new(), flux: vec![] };
    let mut essais = vec![];
    for p in &pages {
        essais.extend(reseau::annonces(&p.html, &p.url));
    }
    for p in &pages {
        essais.extend(liens(&p.html, &p.url));
    }
    // une page « Nos flux RSS » en cite d'autres
    let mut citees = s.essaie(essais);
    citees.sort_by_key(|p| !parle_de_flux(p.url.as_str()));
    let mut essais = vec![];
    for p in citees.iter().take(MAX_PAGES) {
        essais.extend(reseau::annonces(&p.html, &p.url));
        essais.extend(liens(&p.html, &p.url));
        essais.extend(ecrites(&p.html));
    }
    // ces pages présentent aussi des logiciels de lecture, et leurs blogs
    essais.retain(|e| pages.iter().any(|p| meme_site(&p.url, e)));
    s.essaie(essais);
    if s.flux.is_empty() {
        let mut bases = vec![racine];
        bases.extend(pages.iter().map(|p| p.url.clone()));
        bases.push(u);
        let mut essais = vec![];
        for mut b in bases {
            b.set_query(None);
            b.set_fragment(None);
            if !b.path().ends_with('/') {
                b.set_path(&format!("{}/", b.path()));
            }
            essais.extend(HABITUELS.iter().filter_map(|h| b.join(h).ok()));
        }
        s.essaie(essais);
    }
    if s.flux.is_empty() {
        // le site n'a rien répondu du tout : dire pourquoi plutôt que « aucun flux »
        return Err(erreur.filter(|_| pages.is_empty()).unwrap_or_else(|| "Aucun flux trouvé sur ce site.".into()));
    }
    Ok(s.flux)
}

struct Suite<'a> {
    c: &'a Client,
    fin: Instant,
    vus: HashSet<String>,
    /// Premiers articles des flux trouvés : /feed et /rss donnent souvent la même chose.
    contenus: HashSet<Vec<String>>,
    flux: Vec<(String, Lu)>,
}

impl Suite<'_> {
    /// Essaie des adresses, plusieurs à la fois. Garde les flux, dans l'ordre, et rend les pages ordinaires.
    fn essaie(&mut self, adresses: Vec<Url>) -> Vec<Page> {
        let mut file = VecDeque::new();
        for mut u in adresses {
            u.set_fragment(None);
            if file.len() < MAX_ESSAIS && self.vus.insert(u.as_str().trim_end_matches('/').to_string()) {
                file.push_back((file.len(), u));
            }
        }
        let (n, file, recus) = (file.len().min(8), Mutex::new(file), Mutex::new(vec![]));
        std::thread::scope(|s| {
            for _ in 0..n {
                s.spawn(|| {
                    while Instant::now() < self.fin {
                        let Some((i, u)) = file.lock().ok().and_then(|mut f| f.pop_front()) else { break };
                        // un flux qui ferait paniquer l'analyse ne doit pas arrêter la recherche
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ouvre(self.c, &u)));
                        if let (Ok(Ok(r)), Ok(mut v)) = (r, recus.lock()) {
                            v.push((i, r));
                        }
                    }
                });
            }
        });
        let mut recus = recus.into_inner().unwrap_or_default();
        recus.sort_by_key(|(i, _)| *i);
        let mut pages = vec![];
        for (_, r) in recus {
            match r {
                Reponse::Page(p) => pages.push(p),
                Reponse::Flux(u, l) => {
                    self.vus.insert(u.trim_end_matches('/').to_string());
                    let debut: Vec<String> = l.articles.iter().take(5).map(|a| a.lien.clone().unwrap_or_else(|| a.id.clone())).collect();
                    let neuf = debut.is_empty() || self.contenus.insert(debut);
                    if neuf && self.flux.len() < MAX_FLUX && !self.flux.iter().any(|(x, _)| *x == u) {
                        self.flux.push((u, l));
                    }
                }
            }
        }
        pages
    }
}

fn ouvre(c: &Client, u: &Url) -> Result<Reponse, String> {
    let p = reseau::telecharge(c, u.as_str())?;
    Ok(match reseau::analyse(&p.corps, p.url.as_str()) {
        Some(l) => Reponse::Flux(p.url.to_string(), reseau::nomme(l, &p.url)),
        None => Reponse::Page(Page { html: reseau::decode(&p.corps, p.charset.as_deref()), url: p.url }),
    })
}

/// Un mot entier de l'adresse ou du texte parle de flux.
fn parle_de_flux(t: &str) -> bool {
    let t = t.to_lowercase();
    let mots: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).collect();
    mots.iter().any(|m| matches!(*m, "rss" | "rss2" | "atom" | "feed" | "feeds" | "flux" | "rdf" | "syndication" | "backend" | "xml" | "fluxrss"))
}

/// Le même site, à un sous-domaine près, ou un hébergeur de flux.
fn meme_site(a: &Url, b: &Url) -> bool {
    let court = |u: &Url| {
        let h = u.host_str().unwrap_or("").to_string();
        let mut m: Vec<&str> = h.rsplit('.').take(2).collect();
        m.reverse();
        m.join(".")
    };
    court(a) == court(b) || b.host_str().is_some_and(|h| h.contains("feed"))
}

/// Les adresses de flux écrites en toutes lettres, sans lien.
fn ecrites(html: &str) -> Vec<Url> {
    let doc = scraper::Html::parse_document(html);
    let texte = doc.root_element().text().collect::<Vec<_>>().join(" ");
    texte.split_whitespace().filter(|m| m.starts_with("http") && m.len() < 300).filter_map(|m| Url::parse(m.trim_end_matches(['.', ',', ')', ';'])).ok()).filter(|u| parle_de_flux(u.as_str())).collect()
}

/// Les liens visibles d'une page qui ressemblent à un flux, ou à une page qui les présente.
fn liens(html: &str, base: &Url) -> Vec<Url> {
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse("a[href]").expect("sélecteur constant");
    let mut v: Vec<(u8, Url)> = doc
        .select(&sel)
        .filter_map(|e| {
            let u = base.join(e.value().attr("href")?.trim()).ok()?;
            if !matches!(u.scheme(), "http" | "https") {
                return None;
            }
            let hote = u.host_str()?.to_string();
            // les boutons « Suivre avec… » mènent à d'autres lecteurs
            if ["feedly.", "inoreader.", "netvibes.", "newsblur.", "theoldreader.", "validator.w3", "wikipedia.", "facebook.", "twitter.", "x.com"].iter().any(|h| hote.contains(h)) || u.path().contains("sitemap") {
                return None;
            }
            let adresse = format!("{hote} {} {}", u.path(), u.query().unwrap_or(""));
            let texte: String = e.text().collect::<String>() + " " + e.value().attr("title").unwrap_or("") + " " + e.value().attr("aria-label").unwrap_or("");
            let fort = parle_de_flux(&adresse);
            (fort || (texte.len() < 120 && parle_de_flux(&texte))).then(|| {
                let commentaires = adresse.contains("comment");
                (if commentaires { 2 } else { u8::from(!fort) }, u)
            })
        })
        .collect();
    v.sort_by_key(|(rang, _)| *rang);
    v.into_iter().map(|(_, u)| u).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnait_les_liens() {
        let h = r#"<a href="/rss/une.xml">À la une</a><a href="/a-propos">À propos</a><a href="https://feeds.ex.org/sport">Sport</a>
            <a href="/services/abonnement">Nos flux RSS</a><a href="/comments/feed">Réagir</a><a href="/influx-de-touristes">Influx</a>
            <a href="https://feedly.com/i/subscription/feed/x">Feedly</a><a href="/sitemap.xml">Plan</a><a href="mailto:rss@ex.fr">rss</a>"#;
        let v = liens(h, &Url::parse("https://ex.fr/").unwrap());
        assert_eq!(
            v.iter().map(|u| u.as_str()).collect::<Vec<_>>(),
            ["https://ex.fr/rss/une.xml", "https://feeds.ex.org/sport", "https://ex.fr/services/abonnement", "https://ex.fr/comments/feed"]
        );
    }

    #[test]
    fn adresses_ecrites() {
        let v = ecrites("<p>Sport : https://www.ex.fr/sport/rss_full.xml, et https://www.ex.fr/aide.</p>");
        assert_eq!(v.iter().map(|u| u.as_str()).collect::<Vec<_>>(), ["https://www.ex.fr/sport/rss_full.xml"]);
        let site = Url::parse("https://www.ex.fr/").unwrap();
        assert!(meme_site(&site, &v[0]) && !meme_site(&site, &Url::parse("https://blog.autre.org/rss").unwrap()));
    }

    /// cargo test recherche::tests::sites -- --ignored --nocapture, adresses dans DOTREADER_SITES
    #[test]
    #[ignore = "demande le réseau"]
    fn sites() {
        let c = reseau::client().unwrap();
        for s in std::env::var("DOTREADER_SITES").unwrap_or_default().split_whitespace() {
            let t = Instant::now();
            println!("{s} : ");
            match cherche(&c, s) {
                Ok(v) => v.iter().for_each(|(u, l)| println!("   {} ({}) {u}", l.titre, l.articles.len())),
                Err(e) => println!("   {e}"),
            }
            println!("   {:.1} s", t.elapsed().as_secs_f32());
        }
    }
}
