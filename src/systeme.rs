//! Icône de la fenêtre et coins arrondis de Windows 11.

pub fn icone() -> egui::IconData {
    const T: usize = 64;
    egui::IconData { rgba: crate::icone::rgba(T), width: T as u32, height: T as u32 }
}

/// Le code de la langue du système, par exemple « fr-FR » ou « de_DE.UTF-8 ».
#[cfg(windows)]
pub fn langue() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut nom = [0u16; 85];
    // SAFETY : Windows écrit au plus `nom.len()` unités dans ce tableau.
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, nom.as_mut_ptr(), nom.len() as i32, 0) };
    String::from_utf16_lossy(&nom[..n.max(1) as usize - 1])
}

#[cfg(not(windows))]
pub fn langue() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty()).unwrap_or_default()
}

#[cfg(windows)]
pub fn arrondit(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
        let pref = DWMWCP_ROUND;
        // SAFETY : la fenêtre existe pendant sa création, et le pointeur vise un entier local de la taille annoncée.
        unsafe {
            DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as _, &pref as *const _ as *const _, std::mem::size_of_val(&pref) as u32);
        }
    }
}

#[cfg(not(windows))]
pub fn arrondit(_: &eframe::CreationContext<'_>) {}
