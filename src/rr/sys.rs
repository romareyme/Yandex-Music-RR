//! Desktop services used by the shared player interface.

use crate::platform::sys as desktop;
use crate::{App, T};
use slint::ComponentHandle;
use std::path::PathBuf;
use yamusic_core::config::{self, Config};

pub fn open_url(link: &str) {
    if let Some(url) = yamusic_core::api::client::browser_url(link) {
        desktop::open_url(&url);
    }
}

pub fn share(link: &str) {
    desktop::copy_text(link);
    crate::toast("Ссылка скопирована");
}

pub use desktop::hostname;

pub fn cache_base() -> PathBuf { config::cache_dir().to_owned() }

pub fn music_dir() -> Option<PathBuf> {
    let path = Config::load().download_dir;
    Some(if path.is_empty() { desktop::music_dir() } else { PathBuf::from(path) })
}

pub fn download_dir() -> Option<PathBuf> {
    let path = Config::load().download_dir;
    if path.is_empty() { music_dir().map(|dir| dir.join("Яндекс Музыка")) } else { Some(PathBuf::from(path)) }
}

pub fn storage_permission() -> bool { true }
pub fn scan_file(_: &std::path::Path) {}
pub fn night_mode() -> bool { !desktop::system_light_theme() }

pub fn animations_enabled() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
        let mut enabled = 1i32;
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut enabled as *mut i32).cast(), 0); }
        enabled != 0
    }
    #[cfg(not(windows))]
    { true }
}

pub fn status_bar_height() -> Option<f32> { None }

pub fn set_light_bars(light: bool) {
    #[cfg(windows)]
    if let Some(ui) = crate::UI.get().and_then(|weak| weak.upgrade()) {
        desktop::set_dark_titlebar(ui.window(), !light);
    }
    #[cfg(not(windows))]
    let _ = light;
}

pub fn configure_window(ui: &App) {
    let cfg = Config::load();
    let [width, height] = cfg.window_size.unwrap_or([1100, 780]);
    ui.window().set_size(slint::PhysicalSize::new(width.max(480), height.max(450)));
    if let Some([x, y]) = cfg.window_pos {
        ui.window().set_position(slint::PhysicalPosition::new(x, y));
    }
    if cfg.window_maximized {
        ui.window().set_maximized(true);
    }
    refresh_accent(ui);
}

pub fn refresh_accent(ui: &App) {
    let t = ui.global::<T>();
    #[cfg(windows)]
    let color = {
        use windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor;
        let mut argb = 0u32;
        let mut opaque = 0i32;
        (unsafe { DwmGetColorizationColor(&mut argb, &mut opaque) } >= 0)
            .then(|| slint::Color::from_argb_encoded(argb | 0xff00_0000))
    };
    #[cfg(not(windows))]
    let color: Option<slint::Color> = None;
    t.set_system_accent_available(color.is_some());
    if let Some(color) = color {
        t.set_system_accent(color);
    }
}
