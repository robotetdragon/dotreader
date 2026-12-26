//! Le lien avec les autres machines, côté fenêtre : quand synchroniser, et quoi faire du résultat.

use super::{App, Choix, Complet, Msg};
use crate::modele::{self, Abonnements};
use crate::synchro::{self, drive, ftp, nextcloud, Compte, Fiche, Fiches, Partage, Service};
use crate::langue::{erreur, tr};
use crate::{copies, f, fusion, theme};
use chrono::{DateTime, Local};
use egui::{Context, Rect};
use std::collections::{HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Attente après un changement, pour envoyer plusieurs gestes d'un coup.
const REPOS: Duration = Duration::from_secs(20);
/// Écart minimal entre deux synchros lancées par un retour dans l'appli, pour qu'aller et venir
/// entre les fenêtres ne relance pas sans cesse.
const RETOUR: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Lien {
    /// Dernier état commun avec les autres machines.
    pub commun: Option<Abonnements>,
    /// Mot de passe ou jeton, lu une fois dans le trousseau.
    secret: Option<String>,
    pub en_cours: bool,
    pub erreur: Option<String>,
    pub derniere: Option<DateTime<Local>>,
    prochaine: Option<Instant>,
    /// Début de la dernière synchro.
    depart: Option<Instant>,
    /// La fenêtre avait le focus à l'image précédente.
    focus: bool,
    /// Change quand le compte change : les réponses d'avant sont ignorées.
    numero: u64,
    /// Articles gardés ailleurs, dont le texte reste à télécharger.
    a_completer: VecDeque<String>,
    pub connexion: Option<Connexion>,
}

/// La fenêtre « Relier ».
pub struct Connexion {
    service: Service,
    adresse: String,
    nom: String,
    mdp: String,
    /// Accepter un serveur FTP sans chiffrement.
    en_clair: bool,
    /// Google : la clé de l'application est là.
    cle: bool,
    erreur: Option<String>,
    debut: bool,
    /// Présent pendant la connexion ; le passer à vrai l'annule.
    attente: Option<Arc<AtomicBool>>,
}

pub struct Retour {
    numero: u64,
    /// L'état local au départ de l'échange.
    parti: Abonnements,
    secret: Option<String>,
    resultat: Result<Partage, String>,
}

fn navigateur(url: &str) -> bool {
    // les essais n'ouvrent pas de vraie page : l'adresse va dans un fichier
    #[cfg(debug_assertions)]
    if std::env::var_os("DOTREADER_ESSAI").is_some() {
        return std::env::var_os("DOTREADER_NAVIGATEUR").map_or(true, |f| std::fs::write(f, url).is_ok());
    }
    open::that_detached(url).is_ok()
}

impl App {
    fn fiches(&self) -> Fiches {
        self.articles.iter().filter(|a| self.abos.sauvegardes.contains(&a.id)).map(|a| (a.id.clone(), Fiche::de(a))).collect()
    }

    fn presents(&self) -> HashSet<String> {
        self.articles.iter().map(|a| a.id.clone()).collect()
    }

    pub(super) fn synchronise(&mut self, ctx: &Context) {
        let Some(compte) = self.reg.synchro.clone().filter(|_| !self.lien.en_cours) else { return };
        self.lien.en_cours = true;
        self.lien.prochaine = None;
        self.lien.depart = Some(Instant::now());
        let (tx, ctx, numero, connu) = (self.tx.clone(), ctx.clone(), self.lien.numero, self.lien.secret.clone());
        let (parti, commun, fiches, presents) = (self.abos.clone(), self.lien.commun.clone(), self.fiches(), self.presents());
        let google = self.coffre.cle_google();
        std::thread::spawn(move || {
            let mut secret = connu;
            let resultat = catch_unwind(AssertUnwindSafe(|| {
                let m = match &secret {
                    Some(m) => m.clone(),
                    None => synchro::secret(&compte)?,
                };
                secret = Some(m.clone());
                let mut d = synchro::ouvre(&compte, &m, drive::Cle::trouve(&google).as_ref(), &copies::machine(), false)?;
                synchro::synchronise(&mut *d, &parti, &fiches, commun.as_ref(), &presents)
            }))
            .unwrap_or_else(|_| Err(tr("La synchro s’est arrêtée.").into()));
            let _ = tx.send(Msg::Synchro(Retour { numero, parti, secret, resultat }));
            ctx.request_repaint();
        });
    }

    pub(super) fn recoit_synchro(&mut self, ctx: &Context, r: Retour) {
        if r.numero != self.lien.numero {
            return;
        }
        self.lien.en_cours = false;
        self.lien.secret = r.secret;
        let p = match r.resultat {
            Ok(p) => p,
            Err(e) => {
                self.lien.erreur = Some(e);
                return;
            }
        };
        self.lien.erreur = None;
        self.lien.derniere = Some(Local::now());
        // ce qui a changé ici pendant l'échange n'est pas perdu
        let neuf = if self.abos == r.parti { p.abonnements.clone() } else { fusion::fusionne(&self.abos, &p.abonnements, Some(&r.parti)) };
        self.applique(ctx, neuf, &p.fiches);
        // dans cet ordre : un état commun en avance ferait prendre les nouveautés des autres pour des retraits d'ici
        if self.coffre.ecrit_abonnements(&self.abos).is_ok() {
            self.sale_abos = false;
            let _ = self.coffre.ecrit_commun(Some(&p.abonnements));
            if self.abos != p.abonnements {
                self.lien.prochaine = Some(Instant::now() + REPOS);
            }
            self.lien.commun = Some(p.abonnements);
        } else {
            self.sale_abos = true;
            self.dit(ctx, tr("Enregistrement impossible sur le disque"));
        }
    }

    /// Passe au nouvel état, et met articles, sélection et téléchargements en accord.
    fn applique(&mut self, ctx: &Context, neuf: Abonnements, fiches: &Fiches) {
        let avant = std::mem::replace(&mut self.abos, neuf);
        let abos = &self.abos;
        // lus sur une autre machine : à masquer ici aussi
        self.caches.extend(abos.lus.keys().filter(|id| !avant.lus.contains_key(*id) && self.sel.as_ref() != Some(*id)).cloned());
        self.caches.retain(|id| abos.lus.contains_key(id));
        let mut change = false;
        let partis: HashSet<&str> = avant.flux.iter().map(|f| f.url.as_str()).filter(|u| !abos.contient(u)).collect();
        if !partis.is_empty() {
            self.articles.retain(|a| !partis.contains(a.flux.as_str()) || abos.sauvegardes.contains(&a.id));
            self.erreurs.retain(|u, _| !partis.contains(u.as_str()));
            change = true;
        }
        for f in &abos.flux {
            if avant.flux.iter().any(|x| x.url == f.url && x.titre != f.titre) {
                self.articles.iter_mut().filter(|a| a.flux == f.url).for_each(|a| a.source = f.titre.clone());
                change = true;
            }
        }
        let presents: HashSet<String> = self.articles.iter().map(|a| a.id.clone()).collect();
        let manquants: Vec<_> = fiches.iter().filter(|(id, _)| abos.sauvegardes.contains(*id) && !presents.contains(*id)).map(|(id, f)| f.article(id)).collect();
        if !manquants.is_empty() {
            self.articles.extend(manquants);
            self.masques = None;
            self.articles.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
            change = true;
        }
        self.lien.a_completer.extend(abos.sauvegardes.difference(&avant.sauvegardes).cloned());
        let ajoutes: VecDeque<String> = abos.flux.iter().map(|f| f.url.clone()).filter(|u| !avant.contient(u) && !self.en_cours.contains(u)).collect();
        if matches!(&self.choix, Choix::Flux(u) if !abos.contient(u)) {
            self.choix = Choix::Tous;
        }
        if self.courant().is_none() {
            self.sel = None;
        }
        self.sale_articles |= change;
        if !ajoutes.is_empty() {
            self.telecharge(ctx, ajoutes);
        }
    }

    /// À chaque image : envoie les changements récents et complète les articles venus d'ailleurs.
    pub(super) fn suit_synchro(&mut self, ctx: &Context) {
        let focus = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let revient = focus && !self.lien.focus && self.lien.depart.is_none_or(|t| t.elapsed() >= RETOUR);
        // en partant, les changements en attente partent tout de suite, pour les retrouver sur une autre machine
        let part = !focus && self.lien.focus && self.lien.prochaine.is_some();
        self.lien.focus = focus;
        if revient || part || self.lien.prochaine.is_some_and(|t| Instant::now() >= t) {
            self.synchronise(ctx);
        }
        while !self.lien.a_completer.is_empty() && self.complets.values().filter(|c| matches!(c, Complet::EnCours)).count() < 3 {
            if let Some(id) = self.lien.a_completer.pop_front() {
                self.met_de_cote(ctx, &id);
            }
        }
    }

    /// Les abonnements viennent de changer ici.
    pub(super) fn prevoit_synchro(&mut self, ctx: &Context) {
        // après un échec, on attend la prochaine actualisation plutôt que d'insister
        if self.reg.synchro.is_some() && self.lien.erreur.is_none() {
            self.lien.prochaine = Some(Instant::now() + REPOS);
            ctx.request_repaint_after(REPOS);
        }
    }

    /// À la fermeture, la fenêtre déjà cachée. Rien n'est écrit ici : l'appli a pu être relancée entre-temps,
    /// et le prochain démarrage relira le fichier partagé.
    pub(super) fn synchro_de_fin(&self) {
        let (Some(compte), Some(secret)) = (&self.reg.synchro, &self.lien.secret) else { return };
        if self.lien.commun.as_ref() == Some(&self.abos) {
            return;
        }
        let google = drive::Cle::trouve(&self.coffre.cle_google());
        if let Ok(mut d) = synchro::ouvre(compte, secret, google.as_ref(), &copies::machine(), true) {
            let _ = synchro::synchronise(&mut *d, &self.abos, &self.fiches(), self.lien.commun.as_ref(), &self.presents());
        }
    }

    // ---- connexion ----

    pub(super) fn relie(&mut self, service: Service) {
        let mut c = Connexion {
            service,
            adresse: String::new(),
            nom: String::new(),
            mdp: String::new(),
            en_clair: false,
            cle: drive::Cle::trouve(&self.coffre.cle_google()).is_some(),
            erreur: None,
            debut: true,
            attente: None,
        };
        match &self.reg.synchro {
            Some(Compte::Nextcloud { serveur, .. }) if service == Service::Nextcloud => c.adresse = serveur.clone(),
            Some(Compte::Ftp { hote, port, dossier, nom, chiffre }) if service == Service::Ftp => {
                c.adresse = format!("{hote}:{port}/{dossier}");
                c.nom = nom.clone();
                c.en_clair = !chiffre;
            }
            _ => {}
        }
        self.lien.connexion = Some(c);
    }

    pub(super) fn annule_connexion(&mut self) {
        if let Some(a) = self.lien.connexion.take().and_then(|c| c.attente) {
            a.store(true, Ordering::Relaxed);
        }
    }

    fn demande_acces(&mut self, ctx: &Context) {
        let google = self.coffre.cle_google();
        let Some(c) = self.lien.connexion.as_mut().filter(|c| c.attente.is_none()) else { return };
        if c.service == Service::Drive && !c.cle {
            return self.choisit_cle(ctx);
        }
        // ce qui est faux se dit tout de suite, sans attendre le réseau
        let verifie = match c.service {
            Service::Nextcloud => nextcloud::serveur(&c.adresse).map(|_| ()),
            Service::Ftp if c.nom.trim().is_empty() || c.mdp.is_empty() => ftp::adresse(&c.adresse).and(Err(tr("Remplis l’identifiant et le mot de passe.").into())),
            Service::Ftp => ftp::adresse(&c.adresse).map(|_| ()),
            Service::Drive => Ok(()),
        };
        if let Err(e) = verifie {
            c.erreur = Some(e);
            c.debut = true;
            return;
        }
        let arret = Arc::new(AtomicBool::new(false));
        c.erreur = None;
        c.attente = Some(arret.clone());
        let (service, adresse, nom, mdp, en_clair) = (c.service, c.adresse.clone(), c.nom.trim().to_string(), c.mdp.clone(), c.en_clair);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let machine = copies::machine();
            let r = catch_unwind(AssertUnwindSafe(|| {
                let (compte, secret) = match service {
                    Service::Nextcloud => nextcloud::connecte(&synchro::client(&machine, false)?, &nextcloud::serveur(&adresse)?, navigateur, &arret)?,
                    Service::Drive => {
                        let cle = drive::Cle::trouve(&google).ok_or(tr("La clé Google est introuvable."))?;
                        drive::connecte(&synchro::client(&machine, false)?, &cle, navigateur, &arret)?
                    }
                    Service::Ftp => {
                        let (hote, port, dossier) = ftp::adresse(&adresse)?;
                        let compte = Compte::Ftp { hote, port, dossier, nom, chiffre: !en_clair };
                        synchro::ouvre(&compte, &mdp, None, &machine, false)?.lit()?;
                        (compte, mdp)
                    }
                };
                let garde = if arret.load(Ordering::Relaxed) { Err(String::new()) } else { synchro::garde(&compte, &secret) };
                if let Err(e) = garde {
                    // l'accès vient d'être créé pour rien : on le retire
                    synchro::deconnecte(&compte, Some(secret), &machine);
                    return Err(e);
                }
                Ok((compte, secret))
            }))
            .unwrap_or_else(|_| Err(tr("La connexion s’est arrêtée.").into()));
            let _ = tx.send(Msg::Connexion(arret, r));
            ctx.request_repaint();
        });
    }

    /// Le fichier de clé téléchargé depuis la console Google.
    fn choisit_cle(&mut self, ctx: &Context) {
        if std::mem::replace(&mut self.dialogue, true) {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let f = rfd::FileDialog::new().set_title(tr("Clé Google")).add_filter(tr("Clé Google (JSON)"), &["json"]).pick_file();
            let _ = tx.send(Msg::CleGoogle(f.map(|f| std::fs::read(f).unwrap_or_default())));
            ctx.request_repaint();
        });
    }

    pub(super) fn recoit_cle(&mut self, ctx: &Context, contenu: Option<Vec<u8>>) {
        self.dialogue = false;
        let (Some(t), Some(c)) = (contenu, self.lien.connexion.as_mut()) else { return };
        let r = drive::Cle::lit(&t).and_then(|_| self.coffre.ecrit_cle_google(&t).map_err(|_| tr("La clé n’a pas pu être enregistrée.").into()));
        c.erreur = r.err();
        c.cle = c.erreur.is_none();
        if c.cle {
            self.demande_acces(ctx);
        }
    }

    pub(super) fn recoit_connexion(&mut self, ctx: &Context, arret: Arc<AtomicBool>, r: Result<(Compte, String), String>) {
        // annulée juste après l'accord : l'accès est créé, il faut le retirer
        let Some(c) = self.lien.connexion.as_mut().filter(|c| c.attente.as_ref().is_some_and(|a| Arc::ptr_eq(a, &arret))) else {
            if let Ok((compte, secret)) = r {
                Self::retire_acces(compte, Some(secret));
            }
            return;
        };
        c.attente = None;
        match r {
            Err(e) => {
                c.erreur = Some(e);
                c.debut = true;
            }
            Ok((compte, secret)) => {
                let meme = self.reg.synchro.as_ref().is_some_and(|a| a.cle() == compte.cle());
                let commun = self.lien.commun.take().filter(|_| meme);
                if commun.is_none() {
                    let _ = self.coffre.ecrit_commun(None);
                }
                self.lien = Lien { commun, secret: Some(secret), numero: self.lien.numero + 1, ..Default::default() };
                let t = f!("{} relié", compte.service().nom_long());
                self.reg.synchro = Some(compte);
                self.sale_reg = true;
                self.dit(ctx, &t);
                self.synchronise(ctx);
            }
        }
    }

    /// Ne garde que les données d'ici. Le fichier partagé reste en place pour les autres machines.
    pub(super) fn delie(&mut self, ctx: &Context) {
        let Some(compte) = self.reg.synchro.take() else { return };
        let t = f!("{} déconnecté", compte.service().nom_long());
        Self::retire_acces(compte, self.lien.secret.take());
        let _ = self.coffre.ecrit_commun(None);
        self.lien = Lien { numero: self.lien.numero + 1, ..Default::default() };
        self.sale_reg = true;
        self.dit(ctx, &t);
    }

    fn retire_acces(compte: Compte, secret: Option<String>) {
        std::thread::spawn(move || synchro::deconnecte(&compte, secret, &copies::machine()));
    }

    /// La ligne sous « Synchronisation » dans les réglages.
    pub(super) fn etat_synchro(&self) -> String {
        let Some(c) = &self.reg.synchro else {
            return tr("Retrouve tes flux, tes articles lus et à lire plus tard sur toutes tes machines.").into();
        };
        let ou = c.affiche();
        match (&self.lien.erreur, self.lien.derniere) {
            _ if self.lien.en_cours => f!("{}. Synchronisation…", ou),
            (Some(e), _) => format!("{ou}. {}", erreur(e)),
            (None, Some(d)) => f!("{}. Synchronisé à {}", ou, super::heure(d)),
            (None, None) => ou,
        }
    }

    pub(super) fn fenetre_connexion(&mut self, ctx: &Context, p: &theme::Pal, ecran: Rect) {
        let Some(c) = &mut self.lien.connexion else { return };
        let attend = c.attente.is_some();
        let (note, couleur) = match &c.erreur {
            Some(e) => (erreur(e), p.accent_texte),
            None if attend && c.service == Service::Ftp => (tr("Connexion…").into(), p.ink),
            None if attend => (tr("Autorise Oto Reader dans ton navigateur, puis reviens ici.").into(), p.ink),
            None => {
                let t = match c.service {
                    Service::Nextcloud => tr("Ton navigateur s’ouvrira pour autoriser Oto Reader. Ton mot de passe ne passe pas par l’appli."),
                    Service::Ftp if c.en_clair => tr("Ton mot de passe passera en clair sur le réseau. Ne coche que pour un serveur chez toi."),
                    Service::Ftp => tr("La connexion est chiffrée. Le mot de passe est gardé dans le trousseau du système."),
                    Service::Drive if c.cle => tr("Ton navigateur s’ouvrira. Oto Reader ne verra que son propre fichier, pas le reste de ton Drive."),
                    Service::Drive => tr("Google demande une clé gratuite, à créer une seule fois sur console.cloud.google.com."),
                };
                (t.into(), p.dim)
            }
        };
        let titre = f!("Relier {}", if c.service == Service::Ftp { tr("un serveur FTP") } else { c.service.nom() });
        let champs = match c.service {
            Service::Nextcloud => vec![(tr("Adresse de ton Nextcloud"), &mut c.adresse, false)],
            Service::Ftp => vec![(tr("Adresse, par exemple ftp.exemple.fr/dossier"), &mut c.adresse, false), (tr("Identifiant"), &mut c.nom, false), (tr("Mot de passe"), &mut c.mdp, true)],
            Service::Drive => vec![],
        };
        let f = super::Fenetre {
            cle: "connexion",
            titre: &titre,
            champs,
            case: (c.service == Service::Ftp).then_some((tr("Accepter une connexion sans chiffrement"), &mut c.en_clair)),
            bouton: if c.service == Service::Drive && !c.cle { tr("Choisir la clé") } else { tr("Continuer") },
            note: &note,
            couleur,
            actif: !attend,
        };
        let r = super::demande(ctx, p, ecran, f, &mut c.debut);
        if r.change {
            c.erreur = None;
        }
        // pendant l'attente, on revient du navigateur en cliquant n'importe où dans la fenêtre
        if r.annule || (r.dehors && !attend) {
            self.annule_connexion();
        } else if r.valide {
            self.demande_acces(ctx);
        }
    }
}

/// Articles lus trop anciens : oubliés au fil des actualisations.
pub fn oublie(a: &mut Abonnements, presents: &HashSet<String>) -> bool {
    let n = (a.lus.len(), a.retires.len(), a.non_lus.len());
    fusion::oublie(a, presents, modele::maintenant());
    (a.lus.len(), a.retires.len(), a.non_lus.len()) != n
}
