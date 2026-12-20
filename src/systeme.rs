//! Icône de la fenêtre et coins arrondis de Windows 11.

pub fn icone() -> egui::IconData {
    const T: usize = 64;
    egui::IconData { rgba: crate::icone::rgba(T), width: T as u32, height: T as u32 }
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
