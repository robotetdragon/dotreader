//! Articles masqués : leur titre contient un mot choisi dans les réglages.

/// Une lettre sans accent, pour que « Élection » et « election » se valent.
fn plat(c: char) -> &'static [char] {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => &['a'],
        'ç' => &['c'],
        'è' | 'é' | 'ê' | 'ë' => &['e'],
        'ì' | 'í' | 'î' | 'ï' => &['i'],
        'ñ' => &['n'],
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => &['o'],
        'ù' | 'ú' | 'û' | 'ü' => &['u'],
        'ý' | 'ÿ' => &['y'],
        'œ' => &['o', 'e'],
        'æ' => &['a', 'e'],
        _ => &[],
    }
}

/// Les mots d'un texte, en minuscules et sans accents. « + » et « # » comptent, pour « C++ » ou « C# ».
pub fn mots(t: &str) -> Vec<String> {
    let mut v = vec![String::new()];
    for c in t.chars().flat_map(char::to_lowercase) {
        let mot = v.last_mut().expect("jamais vide");
        if c.is_alphanumeric() || matches!(c, '+' | '#') {
            match plat(c) {
                [] => mot.push(c),
                l => mot.extend(l),
            }
        } else if !mot.is_empty() {
            v.push(String::new());
        }
    }
    v.retain(|m| !m.is_empty());
    v
}

/// Le même mot, au pluriel près.
fn pareil(a: &str, b: &str) -> bool {
    let pluriel = |a: &str, b: &str| a.strip_suffix(['s', 'x']) == Some(b);
    a == b || pluriel(a, b) || pluriel(b, a)
}

/// Le titre contient-il l'une de ces expressions, en mots entiers ?
pub fn contient(titre: &str, masques: &[Vec<String>]) -> bool {
    let t = mots(titre);
    masques.iter().filter(|m| !m.is_empty()).any(|m| t.windows(m.len()).any(|f| f.iter().zip(m).all(|(a, b)| pareil(a, b))))
}

/// Ajoute les expressions saisies, séparées par des virgules, sauf celles déjà présentes.
pub fn ajoute(liste: &mut Vec<String>, saisie: &str) {
    for s in saisie.split(',').map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")) {
        let m = mots(&s);
        if !m.is_empty() && !liste.iter().any(|l| mots(l) == m) {
            liste.push(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mots_entiers() {
        let m = |t: &str, e: &str| contient(t, &[mots(e)]);
        assert!(m("Les bons plans du week-end", "bon plan"));
        assert!(m("PROMO : -10 % sur la console", "promo"));
        assert!(m("L’élection de 2027", "Election"));
        assert!(m("Deux bijoux à voir", "bijou"));
        assert!(m("Apprendre le C++ en dix jours", "c++"));
        // ni un morceau de mot, ni des mots séparés
        assert!(!m("La promotion 2026 est sortie", "promo"));
        assert!(!m("Un bon choix de plan", "bon plan"));
        assert!(!m("C’est la fin", "c++"));
        assert!(!m("Un titre", ""));
    }

    #[test]
    fn ajout_sans_doublon() {
        let mut v = vec!["Promo".to_string()];
        ajoute(&mut v, " promo,  bon   plan , , !!");
        assert_eq!(v, ["Promo", "bon plan"]);
    }
}
