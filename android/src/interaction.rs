//! Действия плеера, визуализация и кратковременная отмена удаления из любимых.
use crate::{media, App, Now, T, UI};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use yamusic_core::api::Track;
use yamusic_core::audio::output::TAP;
use yamusic_core::player::{Cmd, Player, Shared};

thread_local! {
    static UNDO: RefCell<Option<(String, Track)>> = const { RefCell::new(None) };
    static EXPIRE: slint::Timer = slint::Timer::default();
}

pub fn feedback() {
    if let Some(ui) = UI.get().and_then(|w| w.upgrade()) {
        if ui.global::<T>().get_haptics() && ui.global::<Now>().get_foreground() {
            media::haptic();
        }
    }
}

pub fn clear(ui: &App) {
    UNDO.with(|u| u.borrow_mut().take());
    EXPIRE.with(|t| t.stop());
    ui.global::<Now>().set_can_undo(false);
    ui.global::<Now>().set_timer_open(false);
}

pub fn toggle(p: &Player, track: Track) {
    feedback();
    if let Some(ui) = UI.get().and_then(|w| w.upgrade()) {
        clear_undo(&ui);
        if p.is_liked(&track.id) {
            UNDO.with(|u| *u.borrow_mut() = Some((p.state().uid, track.clone())));
            ui.global::<Now>().set_can_undo(true);
            let weak = ui.as_weak();
            EXPIRE.with(|t| {
                t.start(slint::TimerMode::SingleShot, Duration::from_secs(5), move || {
                    if let Some(ui) = weak.upgrade() {
                        clear_undo(&ui);
                    }
                })
            });
        }
    }
    p.send(Cmd::LikeTrack(track, None));
}

fn clear_undo(ui: &App) {
    UNDO.with(|u| u.borrow_mut().take());
    ui.global::<Now>().set_can_undo(false);
}

pub fn bind(ui: &App, p: &Player) {
    let now = ui.global::<Now>();
    now.on_feedback(feedback);
    let player = p.clone();
    now.on_add_like(move || {
        if let Some(t) = player.state().track {
            if !player.is_liked(&t.id) {
                toggle(&player, t);
            } else {
                feedback();
            }
        }
    });
    let (weak, player) = (ui.as_weak(), p.clone());
    now.on_undo_like(move || {
        let Some(ui) = weak.upgrade() else { return };
        if let Some((uid, t)) = UNDO.with(|u| u.borrow_mut().take()) {
            if uid == player.state().uid && !player.is_liked(&t.id) {
                player.send(Cmd::LikeTrack(t, None));
                feedback();
            }
        }
        clear_undo(&ui);
    });
}

#[derive(Default)]
pub struct Visual {
    id: String,
    levels: Rc<VecModel<f32>>,
    writes: u32,
    checkpoint: (String, u64, bool),
}

impl Visual {
    pub fn update(&mut self, ui: &App, state: &Shared) {
        let now = ui.global::<Now>();
        let id = state.track.as_ref().map(|t| t.id.as_str()).unwrap_or_default();
        if self.id != id {
            self.id = id.to_owned();
            self.levels = Rc::new(VecModel::from(vec![0.; 64]));
            now.set_levels(ModelRc::from(self.levels.clone()));
            self.writes = TAP.snapshot().0;
        }
        let checkpoint = (id.to_owned(), (state.position / 5.) as u64, state.playing);
        if !state.loading && !state.uid.is_empty() && !id.is_empty() && self.checkpoint != checkpoint {
            self.checkpoint = checkpoint;
            let file = yamusic_core::config::dir().join("last-track.json");
            let pos = if state.position + 2. < state.duration { state.position } else { 0. };
            let data = serde_json::json!([state.uid, id, pos, yamusic_core::config::now_secs()]);
            let _ = std::fs::write(file, data.to_string());
        }
        let listen = state.playing && !id.is_empty() && state.duration > 0. && now.get_foreground();
        TAP.listen(listen);
        if !listen {
            return;
        }
        let (seq, samples, _) = TAP.snapshot();
        if self.writes == seq {
            return;
        }
        self.writes = seq;
        let bin = ((64. * state.position / state.duration) as usize).min(63);
        let peak = samples.iter().map(|x| x.abs()).fold(0f32, f32::max).sqrt().min(1.);
        if peak > self.levels.row_data(bin).unwrap_or_default() {
            self.levels.set_row_data(bin, peak);
        }
    }
}

/// Используем только уменьшенную картинку, без размытия в каждом кадре.
pub fn backdrop(ui: &App, img: &Image) {
    let Some(buf): Option<SharedPixelBuffer<Rgba8Pixel>> = img.to_rgba8() else {
        return;
    };
    let Some(src) = image::RgbaImage::from_raw(buf.width(), buf.height(), buf.as_bytes().to_vec()) else {
        return;
    };
    let small = image::imageops::resize(&src, 32, 32, image::imageops::FilterType::Triangle);
    if let Some(p) = small.pixels().max_by_key(|p| {
        let [r, g, b, _] = p.0;
        (r.max(g).max(b) - r.min(g).min(b)) as u16 * 3 + r.max(g).max(b) as u16
    }) {
        let [r, g, b, _] = p.0;
        let mix = |c: u8| 128 + c / 2;
        ui.global::<T>().set_sampled(slint::Color::from_rgb_u8(mix(r), mix(g), mix(b)));
    }
    let blur = image::imageops::blur(&small, 5.);
    ui.global::<Now>()
        .set_atmosphere(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(blur.as_raw(), 32, 32)));
}
