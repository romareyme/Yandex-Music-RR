//! Recent playback in the desktop sidebar. Its history stays on this device.

use super::{App, Recent, RecentTrack, IMAGES};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use yamusic_core::api::{self, Api, Track};
use yamusic_core::config::{self, log};
use yamusic_core::player::{After, Cmd, ListKind, Player, Shared, Source};

#[path = "recent_history.rs"]
mod history;
use history::{remember, Entry, LIMIT};

impl Entry {
    fn from_track(track: &Track) -> Self {
        Self {
            id: track.id.clone(),
            title: track.title.clone(),
            artists: track.artists.clone(),
            cover: track.cover.clone(),
        }
    }

    fn from_json(value: &Value) -> Option<Self> {
        let id = value["id"].as_str()?.to_owned();
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            title: value["title"].as_str()?.to_owned(),
            artists: value["artists"].as_str().unwrap_or_default().to_owned(),
            cover: value["cover"].as_str().map(str::to_owned),
        })
    }
}

#[derive(Default)]
struct Session {
    api: Option<Arc<Api>>,
    uid: String,
    entries: Vec<Entry>,
    request: u64,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
}

fn path(uid: &str) -> PathBuf {
    let account = uid.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    config::dir().join("recent").join(format!("{account}.json"))
}

fn load(uid: &str) -> Vec<Entry> {
    std::fs::read(path(uid))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(Entry::from_json)
        .take(LIMIT)
        .collect()
}

fn save(uid: &str, entries: &[Entry]) {
    let path = path(uid);
    let temp = path.with_extension("tmp");
    let values = entries.iter().map(|e| json!({
        "id": e.id, "title": e.title, "artists": e.artists, "cover": e.cover,
    })).collect::<Vec<_>>();
    let data = serde_json::to_vec(&values).expect("recent history consists of strings");
    if let Err(error) = std::fs::create_dir_all(path.parent().expect("history directory"))
        .and_then(|()| std::fs::write(&temp, data))
        .and_then(|()| std::fs::rename(&temp, &path))
    {
        log(format!("локальная история: {error}"));
    }
}

pub fn bind(ui: &App, api: Arc<Api>, player: &Player) {
    SESSION.with(|s| s.borrow_mut().api = Some(api));
    let recent = ui.global::<Recent>();
    recent.on_history(|| super::pages::open("history"));
    let weak = ui.as_weak();
    let player = player.clone();
    recent.on_play(move |id| {
        let id = id.to_string();
        let state = player.state();
        let request = SESSION.with(|s| {
            let mut s = s.borrow_mut();
            if s.uid != state.uid || s.uid.is_empty() || !s.entries.iter().any(|e| e.id == id) {
                return None;
            }
            s.request = s.request.wrapping_add(1);
            Some((s.api.clone()?, s.request))
        });
        let Some((api, request)) = request else { return };
        if state.track.as_ref().is_some_and(|track| track.id == id) {
            if !state.playing {
                player.send(Cmd::Resume);
            }
            return;
        }

        let weak = weak.clone();
        let player = player.clone();
        std::thread::spawn(move || {
            let result = api.tracks(std::slice::from_ref(&id));
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let current = SESSION.with(|session| {
                    let s = session.borrow();
                    s.request == request && s.uid == state.uid &&
                        s.api.as_ref().is_some_and(|active| Arc::ptr_eq(active, &api))
                });
                if !current || !ui.get_logged_in() || player.state().uid != state.uid {
                    return;
                }
                let track = result.ok().and_then(|tracks| tracks.into_iter().find(|t| t.id == id));
                if let Some(track) = track {
                    player.send(Cmd::PlayList {
                        source: Source::List { kind: ListKind::Tracks, id, title: "Недавно слушали".into() },
                        tracks: vec![track],
                        start: 0,
                        after: After::Wave(Source::Wave),
                    });
                } else {
                    super::toast("Не удалось открыть трек из истории");
                }
            });
        });
    });
}

pub fn clear(ui: &App) {
    SESSION.with(|s| *s.borrow_mut() = Session::default());
    ui.global::<Recent>().set_tracks(ModelRc::default());
}

pub fn update(ui: &App, state: &Shared) {
    if state.uid.is_empty() || !ui.get_logged_in() {
        return;
    }
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let mut changed = s.uid != state.uid;
        if changed {
            s.uid.clone_from(&state.uid);
            s.entries = load(&state.uid);
        }
        if state.playing && !state.loading {
            if let Some(track) = state.track.as_ref().filter(|track| !track.id.is_empty()) {
                if remember(&mut s.entries, Entry::from_track(track)) {
                    save(&s.uid, &s.entries);
                    changed = true;
                }
            }
        }
        if changed {
            show(ui, &s.entries);
        }
    });
}

fn show(ui: &App, entries: &[Entry]) {
    let rows = Rc::new(VecModel::from(entries.iter().map(|e| RecentTrack {
        id: e.id.as_str().into(),
        title: e.title.as_str().into(),
        artist: e.artists.as_str().into(),
        ..Default::default()
    }).collect::<Vec<_>>()));
    let px = (32.0 * ui.window().scale_factor()).round() as u32;
    IMAGES.with(|images| {
        for (index, entry) in entries.iter().enumerate() {
            let Some(cover) = &entry.cover else { continue };
            let rows = Rc::downgrade(&rows);
            images.get(&api::pic(cover, px), px, move |cover| {
                if let Some(rows) = rows.upgrade() {
                    if let Some(mut row) = rows.row_data(index) {
                        row.cover = cover.clone();
                        rows.set_row_data(index, row);
                    }
                }
            });
        }
    });
    ui.global::<Recent>().set_tracks(ModelRc::from(rows));
}
