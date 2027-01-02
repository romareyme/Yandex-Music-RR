//! Закрепления и порядок принадлежат конкретному аккаунту на этом устройстве.
use super::*;
use crate::{Library, LibraryItem, T};
use std::collections::HashSet;
mod order;
use order::ordered;
use yamusic_core::config;

type Pin = (String, String, Option<String>);

fn account_dir() -> std::path::PathBuf {
    let uid: String = now::uid().bytes().map(|b| format!("{b:02x}")).collect();
    config::dir().join("library").join(uid)
}

fn save(name: &str, data: Value) {
    if now::uid().is_empty() {
        crate::toast("Дождитесь загрузки профиля");
        return;
    }
    let dir = account_dir();
    if std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(dir.join(name), data.to_string()))
        .is_err()
    {
        crate::toast("Не удалось сохранить изменения на устройстве");
    }
}
fn pins() -> Vec<Pin> {
    std::fs::read(account_dir().join("pins.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn target(key: &Key) -> Option<String> {
    match key {
        Key::Playlist(u, k) => Some(format!("playlist:{u}:{k}")),
        Key::Likes => Some("likes".into()),
        _ => None,
    }
}
fn order_file(key: &Key) -> Option<String> {
    let id = target(key)?;
    let hex: String = id.bytes().map(|b| format!("{b:02x}")).collect();
    Some(format!("order-{hex}.json"))
}

pub(super) fn prepare(ui: &App, e: &mut Entry) {
    let lib = ui.global::<Library>();
    let settings = ui.global::<T>();
    let playlist = matches!(e.key, Key::Playlist(..));
    lib.set_can_grid(matches!(e.key, Key::Playlists | Key::Albums));
    lib.set_can_pin(playlist && e.data.is_some() && !now::uid().is_empty());
    lib.set_available(!now::uid().is_empty() && target(&e.key).is_some() && e.data.as_ref().is_some_and(|d| !d.tracks().is_empty()));
    let Some(d) = e.data.as_mut() else { return };
    if lib.get_can_grid() {
        for (_, tab) in &mut d.tabs {
            for b in tab.iter_mut().filter(|b| matches!(b.kind, ROWS | GRID)) {
                b.kind = if settings.get_grid() { GRID } else { ROWS };
            }
        }
    }
    if lib.get_can_pin() {
        lib.set_pinned(pins().iter().any(|(id, _, _)| Some(id) == target(&e.key).as_ref()));
    }
    if let Some(file) = order_file(&e.key) {
        if let Some(b) = d.head.iter_mut().find(|b| b.kind == TRACKS) {
            if let Some(saved) = std::fs::read(account_dir().join(file))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
            {
                let indexes = ordered(b.tracks.iter().map(|t| t.id.as_str()), &saved);
                if indexes.iter().enumerate().any(|(i, j)| i != *j) {
                    let mut old: Vec<_> = std::mem::take(&mut b.tracks).into_iter().map(Some).collect();
                    b.tracks = indexes.into_iter().filter_map(|i| old[i].take()).collect();
                }
            }
        }
    }
    if matches!(e.key, Key::Home | Key::Collection) {
        d.head.retain(|b| {
            b.title != "Закреплённые"
                && !(settings.get_hide_extras() && b.title == "Разделы")
                && !(settings.get_hide_recent() && b.title == "Недавно добавленные")
                && !(settings.get_hide_history() && b.title == "Продолжить слушать")
        });
        let cards: Vec<_> = pins()
            .into_iter()
            .map(|(target, title, uri)| LCard {
                title,
                target,
                covers: uri.into_iter().collect(),
                ..Default::default()
            })
            .collect();
        if !cards.is_empty() {
            let at = if e.key == Key::Home { 2.min(d.head.len()) } else { 0 };
            d.head.insert(at, Block::cards(CARDS, "Закреплённые", cards));
        }
    }
}

#[derive(Default)]
struct Editor {
    tracks: Vec<Track>,
    shown: Vec<usize>,
    order: Vec<usize>,
    selected: HashSet<usize>,
    key: Option<Key>,
    model: Rc<VecModel<LibraryItem>>,
}
impl Editor {
    fn refresh(&mut self, ui: &App) {
        let lib = ui.global::<Library>();
        let text = lib.get_query().trim().to_lowercase();
        let tracks = &self.tracks;
        self.shown = self.order.iter().copied().filter(|&i| tracks[i].matches(&text)).collect();
        match lib.get_sort() {
            1 => self
                .shown
                .sort_by_key(|&i| std::cmp::Reverse((tracks[i].added_at.as_deref(), tracks[i].pub_date, tracks[i].year))),
            2 => self.shown.sort_by_cached_key(|&i| tracks[i].title.to_lowercase()),
            3 => self.shown.sort_by_cached_key(|&i| tracks[i].artists.to_lowercase()),
            4 => self.shown.sort_by_key(|&i| tracks[i].duration_ms),
            _ => {}
        }
        let current = ui.global::<crate::Now>().get_track_id();
        self.model = Rc::new(VecModel::from(
            self.shown
                .iter()
                .map(|&i| {
                    let t = &tracks[i];
                    LibraryItem {
                        title: t.title.as_str().into(),
                        artist: t.artists.as_str().into(),
                        length: now::time(t.duration_ms as f32 / 1000.).into(),
                        selected: self.selected.contains(&i),
                        playing: t.id == current.as_str(),
                    }
                })
                .collect::<Vec<_>>(),
        ));
        lib.set_rows(ModelRc::from(self.model.clone()));
        lib.set_count(self.selected.len() as i32);
    }
    fn finish(&mut self, ui: &App) {
        let lib = ui.global::<Library>();
        lib.set_active(false);
        lib.set_rows(ModelRc::default());
        ui.invoke_refocus();
        *self = Self::default();
    }
}

pub(super) fn bind(ui: &App) {
    let lib = ui.global::<Library>();
    lib.set_active(false);
    lib.on_pin(|| {
        with(|s| {
            let Some(e) = s.top() else { return };
            let (Some(key), Some(data), Some(ui)) = (target(&e.key), e.data.as_ref(), s.ui.upgrade()) else {
                return;
            };
            let mut list = pins();
            if let Some(i) = list.iter().position(|p| p.0 == key) {
                list.remove(i);
                crate::toast("Плейлист откреплён");
            } else {
                list.insert(
                    0,
                    (key.clone(), data.title.clone(), data.head.first().and_then(|b| b.image.clone())),
                );
                crate::toast("Закреплено на главной и в коллекции");
            }
            ui.global::<Library>().set_pinned(list.iter().any(|p| p.0 == key));
            save("pins.json", serde_json::json!(list));
            crate::interaction::feedback();
        });
    });
    let editor = Rc::new(RefCell::new(Editor::default()));
    let (ed, weak) = (editor.clone(), ui.as_weak());
    lib.on_begin(move || {
        let Some(ui) = weak.upgrade() else { return };
        with(|s| {
            let Some(e) = s.top() else { return };
            let Some(data) = e.data.as_ref() else { return };
            let mut ed = ed.borrow_mut();
            ed.key = Some(e.key.clone());
            ed.tracks = data.tracks().to_vec();
            ed.order = (0..ed.tracks.len()).collect();
            let lib = ui.global::<Library>();
            lib.set_title(data.title.as_str().into());
            lib.set_query("".into());
            lib.set_sort(0);
            ed.refresh(&ui);
            lib.set_active(true);
        });
    });
    let (ed, weak) = (editor.clone(), ui.as_weak());
    lib.on_refresh(move || {
        if let Some(ui) = weak.upgrade() {
            ed.borrow_mut().refresh(&ui)
        }
    });
    let (ed, weak) = (editor.clone(), ui.as_weak());
    lib.on_choose(move |i| {
        let Some(ui) = weak.upgrade() else { return };
        let mut ed = ed.borrow_mut();
        if i < 0 {
            if ed.selected.is_empty() {
                ed.selected = ed.shown.iter().copied().collect();
            } else {
                ed.selected.clear();
            }
            ed.refresh(&ui);
        } else if let Some(&j) = ed.shown.get(i as usize) {
            if !ed.selected.remove(&j) {
                ed.selected.insert(j);
            }
            if let Some(mut item) = ed.model.row_data(i as usize) {
                item.selected = ed.selected.contains(&j);
                ed.model.set_row_data(i as usize, item);
            }
            ui.global::<Library>().set_count(ed.selected.len() as i32);
        }
        crate::interaction::feedback();
    });
    let (ed, weak) = (editor.clone(), ui.as_weak());
    lib.on_move_row(move |i, delta| {
        let Some(ui) = weak.upgrade() else { return };
        let mut ed = ed.borrow_mut();
        if i < 0 || i as usize >= ed.order.len() || ed.shown != ed.order {
            return;
        }
        let to = (i + delta).clamp(0, ed.order.len() as i32 - 1) as usize;
        let old = ed.order.remove(i as usize);
        ed.order.insert(to, old);
        if let Some(name) = ed.key.as_ref().and_then(order_file) {
            save(
                &name,
                serde_json::json!(ed.order.iter().map(|&i| &ed.tracks[i].id).collect::<Vec<_>>()),
            );
        }
        ed.refresh(&ui);
        crate::interaction::feedback();
    });
    let (ed, weak) = (editor.clone(), ui.as_weak());
    lib.on_close(move || {
        if let Some(ui) = weak.upgrade() {
            ed.borrow_mut().finish(&ui);
            with(|s| s.show());
        }
    });
    let weak = ui.as_weak();
    lib.on_perform(move |action| {
        let Some(ui) = weak.upgrade() else { return };
        let mut ed = editor.borrow_mut();
        let mut chosen: Vec<_> = ed.shown.iter().copied().filter(|i| ed.selected.contains(i)).collect();
        let visible: HashSet<_> = ed.shown.iter().copied().collect();
        chosen.extend(ed.order.iter().copied().filter(|i| ed.selected.contains(i) && !visible.contains(i)));
        let tracks: Vec<_> = chosen.into_iter().map(|i| ed.tracks[i].clone()).collect();
        if tracks.is_empty() {
            return;
        }
        ed.finish(&ui);
        with(|s| {
            if action == 0 {
                let (kind, id, title) = s.list_source();
                s.play(tracks, 0, kind, id, title);
            } else {
                crate::toast(format!("В очереди ещё {}", tracks_word(tracks.len() as u64)));
                s.player.send(Cmd::Enqueue { tracks, next: false });
            }
            s.show();
        });
    });
}
