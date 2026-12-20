//! L'icône, dessinée par calcul. Sert à la fenêtre et, par `build.rs`, au fichier .exe.

/// Distance signée à un rectangle aux coins arrondis : négative à l'intérieur.
fn arrondi(x: f32, y: f32, [gauche, haut, l, h]: [f32; 4], r: f32) -> f32 {
    let dx = (x - gauche - l / 2.0).abs() - l / 2.0 + r;
    let dy = (y - haut - h / 2.0).abs() - h / 2.0 + r;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

/// Une ligne de la liste et son point d'article non lu, sur une touche claire. Carré de `t` pixels, en RGBA.
pub fn rgba(t: usize) -> Vec<u8> {
    // dessiné sur une grille de 64, chaque pixel étant la moyenne de 16 points
    let pas = 64.0 / t as f32;
    let mut v = Vec::with_capacity(t * t * 4);
    for i in 0..t * t {
        let (mut somme, mut dedans) = ([0.0f32; 3], 0.0f32);
        for k in 0..16 {
            let p = |a: usize, n: usize| (a as f32 + (n as f32 + 0.5) / 4.0) * pas;
            let (x, y) = (p(i % t, k % 4), p(i / t, k / 4));
            let bord = arrondi(x, y, [0.0, 0.0, 64.0, 64.0], 14.0);
            if bord > 0.0 {
                continue;
            }
            dedans += 1.0;
            let c = if (x - 20.0).hypot(y - 22.0) < 9.0 {
                [255.0, 79.0, 31.0]
            } else if arrondi(x, y, [35.0, 17.5, 18.0, 9.0], 4.5) < 0.0 || arrondi(x, y, [11.0, 38.5, 42.0, 9.0], 4.5) < 0.0 {
                [17.0, 17.0, 17.0]
            } else if bord > -1.5 {
                // un filet, pour se détacher d'une barre des tâches claire
                [196.0, 196.0, 189.0]
            } else {
                [233.0, 233.0, 228.0]
            };
            (0..3).for_each(|j| somme[j] += c[j]);
        }
        v.extend(somme.map(|c| (c / dedans.max(1.0)) as u8));
        v.push((dedans / 16.0 * 255.0) as u8);
    }
    v
}
