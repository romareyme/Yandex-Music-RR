//! Колесо волн под плашкой трека. Данные качаются в фоне, состояние живёт в UI-потоке.

use super::blob::{self, Blobs};
use super::covers::Images;
use crate::{App, WheelCard};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use yamusic_core::api::{self, Api, WheelItem};
use yamusic_core::config::log;

struct Home {
    ui: slint::Weak<App>,
    api: Arc<Api>,
    images: Images,
    blobs: Blobs,
    wheel: Vec<WheelItem>,
}

thread_local! {
    static HOME: RefCell<Option<Home>> = const { RefCell::new(None) };
}

fn with_home<R>(f: impl FnOnce(&mut Home) -> R) -> Option<R> {
    HOME.with(|h| h.borrow_mut().as_mut().map(f))
}

/// Вошли в аккаунт: загрузить колесо.
pub fn start(ui: &App, api: Arc<Api>, images: Images) {
    HOME.with(|h| {
        *h.borrow_mut() = Some(Home { ui: ui.as_weak(), api: api.clone(), images, blobs: Blobs::default(), wheel: Vec::new() });
    });
    ui.set_wheel(ModelRc::default());
    ui.on_reload_wheel(|| {
        with_home(|home| {
            if let Some(ui) = home.ui.upgrade() {
                request_wheel(&ui, home.api.clone());
            }
        });
    });
    request_wheel(ui, api);
}

fn request_wheel(ui: &App, api: Arc<Api>) {
    ui.set_wheel_state(0);
    std::thread::spawn(move || {
        let result = api.wheel(&[]);
        let _ = slint::invoke_from_event_loop(move || {
            with_home(|home| {
                if !Arc::ptr_eq(&home.api, &api) {
                    return;
                }
                let Some(ui) = home.ui.upgrade() else { return };
                match result {
                    Ok(items) => {
                        home.set_wheel(items);
                        ui.set_wheel_state(1);
                    }
                    Err(error) => {
                        ui.set_wheel_state(2);
                        log(format!("подборки волны: {error}"));
                    }
                }
            });
        });
    });
}

/// Карточка колеса по номеру.
pub fn wheel_item(i: usize) -> Option<WheelItem> {
    with_home(|h| h.wheel.get(i).cloned()).flatten()
}

impl Home {
    fn set_wheel(&mut self, items: Vec<WheelItem>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let rows: Vec<WheelCard> = items
            .iter()
            .map(|w| {
                let [r, g, b] = blob::tint(w.color);
                WheelCard {
                    name: w.name.clone().into(),
                    description: w.description.clone().into(),
                    cover: Default::default(),
                    round: w.round,
                    blob: if ui.global::<crate::T>().get_desktop() { Default::default() } else { self.blobs.get([r, g, b]) },
                    color: slint::Color::from_rgb_u8(r, g, b),
                }
            })
            .collect();
        let model = Rc::new(VecModel::from(rows));
        let base_px = if ui.global::<crate::T>().get_desktop() { 96.0 } else { 64.0 };
        let px = (base_px * ui.window().scale_factor()).round() as u32;
        for (i, w) in items.iter().enumerate() {
            let Some(uri) = &w.cover else { continue };
            let m = model.clone();
            self.images.get(&api::pic(uri, px), px, move |img| {
                if let Some(mut row) = m.row_data(i) {
                    row.cover = img.clone();
                    m.set_row_data(i, row);
                }
            });
        }
        ui.set_wheel(ModelRc::from(model));
        // У оригинала по центру вторая карточка, первая выглядывает слева.
        if items.len() > 1 {
            ui.set_wheel_offset(ui.get_wheel_home());
        }
        self.wheel = items;
    }
}
