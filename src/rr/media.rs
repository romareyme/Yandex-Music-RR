//! Media keys, tray and native window behavior for the shared interface.

use crate::platform::{self, sys, MediaEvent};
use crate::{App, Now, T};
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use slint::ComponentHandle;
use std::cell::Cell;
use yamusic_core::config::Config;
use yamusic_core::player::{Cmd, Player};

pub fn changed() {}
pub fn start(_: Player) {}
pub fn haptic() {}
pub fn request_notifications() {}

pub fn files() {
    let Some(dir) = super::sys::download_dir() else { return };
    match std::fs::create_dir_all(&dir) {
        Ok(()) => sys::open_url(&dir.to_string_lossy()),
        Err(_) => crate::toast("Не удалось открыть папку загрузок"),
    }
}

pub fn bind(ui: &App, player: &Player, _start_hidden: bool) -> Result<(), slint::PlatformError> {
    let cfg = Config::load();
    let now = ui.global::<Now>();
    now.set_volume(cfg.volume.clamp(0., 1.));
    player.send(Cmd::Volume(now.get_volume()));

    let weak = ui.as_weak();
    let p = player.clone();
    now.on_set_volume(move |volume| {
        let Some(ui) = weak.upgrade() else { return };
        let volume = volume.clamp(0., 1.);
        ui.global::<Now>().set_volume(volume);
        p.send(Cmd::Volume(volume));
    });
    let weak = ui.as_weak();
    let p = player.clone();
    platform::install_media(player, move |event| {
        let p = p.clone();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let state = p.state();
            match event {
                MediaEvent::Play if !state.playing => p.send(Cmd::Resume),
                MediaEvent::Pause if state.playing => p.send(Cmd::PlayPause),
                MediaEvent::Play | MediaEvent::Pause => {}
                MediaEvent::PlayPause => p.send(Cmd::PlayPause),
                MediaEvent::Next => p.send(Cmd::Next),
                MediaEvent::Prev => p.send(Cmd::Prev),
                MediaEvent::Seek(seconds) => p.send(Cmd::Seek(seconds)),
                MediaEvent::SeekBy(seconds) => p.send(Cmd::Seek((state.position + seconds).clamp(0., state.duration))),
                MediaEvent::Volume(volume) => ui.global::<Now>().invoke_set_volume(volume),
                MediaEvent::Repeat(repeat) => p.send(Cmd::Repeat(repeat)),
                MediaEvent::Shuffle(shuffle) => p.send(Cmd::Shuffle(shuffle)),
                MediaEvent::Raise => reveal(&ui),
                MediaEvent::Quit => quit(&ui),
            }
        });
    });

    let weak = ui.as_weak();
    let p = player.clone();
    platform::tray::install(move |event| {
        let Some(ui) = weak.upgrade() else { return };
        use platform::tray::Event;
        match event {
            Event::Toggle if sys::is_shown(ui.window()) && !ui.window().is_minimized() => {
                minimize_to_tray(&ui);
            }
            Event::Toggle | Event::Show => reveal(&ui),
            Event::PlayPause => p.send(Cmd::PlayPause),
            Event::Prev => p.send(Cmd::Prev),
            Event::Next => p.send(Cmd::Next),
            Event::Updates => sys::open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest")),
            Event::Terms => sys::open_url("https://yandex.ru/legal/music_mobile_agreement/"),
            Event::Recommendations => sys::open_url("https://music.yandex.ru/legal/recommendations/ru/#music"),
            Event::Support => sys::open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues")),
            Event::Quit => quit(&ui),
        }
    }, {
        let weak = ui.as_weak();
        let p = player.clone();
        move || {
            let s = p.state();
            platform::tray::MenuState {
                minimized: weak.upgrade().is_none_or(|ui| !sys::is_shown(ui.window()) || ui.window().is_minimized()),
                playing: s.playing,
                can_prev: s.track.is_some(),
                can_next: s.track.is_some(),
            }
        }
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            if platform::tray_active() {
                minimize_to_tray(&ui);
            } else {
                quit(&ui);
            }
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |_window, event| {
        if let (Some(ui), WindowEvent::Focused(focused)) = (weak.upgrade(), event) {
            ui.global::<Now>().set_foreground(*focused);
            if *focused {
                super::profile::apply_theme(&ui);
                super::sys::refresh_accent(&ui);
                ui.global::<T>().set_system_motion(super::sys::animations_enabled());
            }
        }
        EventResult::Propagate
    });
    Ok(())
}

pub fn run(ui: &App, start_hidden: bool) -> Result<(), slint::PlatformError> {
    if !start_hidden || !platform::tray_active() {
        ui.show()?;
        sys::prepare(ui.window());
        super::sys::set_light_bars(ui.get_light_bars());
    } else {
        ui.global::<Now>().set_foreground(false);
    }
    let result = slint::run_event_loop_until_quit();
    persist(ui);
    platform::cleanup_tray();
    sys::cleanup();
    result
}

fn minimize_to_tray(ui: &App) {
    persist(ui);
    ui.global::<Now>().set_foreground(false);
    sys::hide(ui.window());
    super::IMAGES.with(|images| images.clear());
    sys::trim_memory();
}

fn reveal(ui: &App) {
    if ui.show().is_ok() {
        sys::prepare(ui.window());
        super::sys::set_light_bars(ui.get_light_bars());
        ui.window().set_minimized(false);
        sys::raise(ui.window());
        ui.global::<Now>().set_foreground(true);
    }
}

fn quit(ui: &App) {
    persist(ui);
    let _ = slint::quit_event_loop();
}

fn persist(ui: &App) {
    let mut cfg = Config::load();
    cfg.volume = ui.global::<Now>().get_volume();
    if sys::is_shown(ui.window()) && !ui.window().is_minimized() {
        cfg.window_maximized = ui.window().is_maximized();
        if !cfg.window_maximized {
            let pos = ui.window().position();
            let size = ui.window().size();
            cfg.window_pos = Some([pos.x, pos.y]);
            cfg.window_size = Some([size.width, size.height]);
        }
    }
    cfg.save();
}

pub fn update_hook(ui: &App, player: &Player) -> impl Fn() {
    let cfg = Config::load();
    let handles = platform::PlatformHandles::spawn(player, cfg.discord_enabled, cfg.discord_app_id);
    let last = Cell::new((false, false));
    let weak = ui.as_weak();
    move || {
        if let Some(ui) = weak.upgrade() {
            let now = ui.global::<Now>();
            let state = (now.get_has_track(), now.get_playing());
            if last.replace(state) != state {
                handles.update_taskbar(ui.window(), state.0, state.1);
                #[cfg(target_os = "linux")]
                platform::tray::refresh();
            }
        }
    }
}
