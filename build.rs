//! Donne à l'appli la clé publique des versions, et son icône à l'exécutable Windows.

#[path = "src/icone.rs"]
mod icone;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icone.rs");
    println!("cargo:rerun-if-changed=dotreader.pub");
    // sans ce fichier, l'appli ne propose pas de mise à jour
    if let Ok(t) = std::fs::read_to_string("dotreader.pub") {
        let cle = t.lines().nth(1).map(str::trim).filter(|c| !c.is_empty()).expect("dotreader.pub : clé minisign attendue");
        println!("cargo:rustc-env=DOTREADER_CLE_PUBLIQUE={cle}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = std::path::Path::new(&std::env::var("OUT_DIR").expect("donné par cargo")).join("dotreader.ico");
    std::fs::write(&ico, fichier_ico(&[16, 24, 32, 48, 64, 256])).expect("écriture de l'icône");
    let mut r = winresource::WindowsResource::new();
    r.set_icon(&ico.to_string_lossy()).set("ProductName", "Oto Reader").set("FileDescription", "Oto Reader");
    r.compile().expect("ressources Windows (windres avec MinGW, rc avec MSVC)");
}

/// Une icône Windows : un en-tête, une table, puis chaque image en BMP de bas en haut.
fn fichier_ico(tailles: &[usize]) -> Vec<u8> {
    let mut tete = vec![0, 0, 1, 0, tailles.len() as u8, 0];
    let mut corps = vec![];
    for &t in tailles {
        // le masque, exigé par le format, reste vide : la transparence est dans l'image
        let masque = t.div_ceil(32) * 4 * t;
        let poids = (40 + t * t * 4 + masque) as u32;
        let decalage = (6 + 16 * tailles.len() + corps.len()) as u32;
        let cote = if t >= 256 { 0 } else { t as u8 };
        tete.extend([cote, cote, 0, 0, 1, 0, 32, 0]);
        tete.extend(poids.to_le_bytes());
        tete.extend(decalage.to_le_bytes());
        for v in [40u32, t as u32, 2 * t as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            corps.extend(v.to_le_bytes());
        }
        for ligne in icone::rgba(t).chunks(t * 4).rev() {
            for p in ligne.chunks(4) {
                corps.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        corps.resize(corps.len() + masque, 0);
    }
    tete.extend(corps);
    tete
}
