//! Общий интерфейс Яндекс Музыки RR поверх `yamusic-core`.

mod blob;
mod covers;
pub(crate) mod download;
mod home;
pub(crate) mod interaction;
mod icons;
#[cfg(target_os = "android")]
pub(crate) mod media;
#[cfg(not(target_os = "android"))]
#[path = "../../src/rr/media.rs"]
pub(crate) mod media;
#[cfg(target_os = "android")]
mod mood;
pub(crate) mod now;
#[cfg(target_os = "android")]
mod original;
pub(crate) mod pages;
pub(crate) mod profile;
#[cfg(target_os = "android")]
pub(crate) mod sys;
#[cfg(not(target_os = "android"))]
#[path = "../../src/rr/sys.rs"]
pub(crate) mod sys;
#[cfg(target_os = "android")]
mod vector;
#[cfg(target_os = "android")]
mod wave_gl;
#[cfg(not(target_os = "android"))]
#[path = "../../src/rr/recent.rs"]
mod recent;

use covers::Images;
use icons::load_icons;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use yamusic_core::api::{self, auth, Api, Track};
use yamusic_core::config::{self, log, Config};
#[cfg(target_os = "android")]
use yamusic_core::config::Secrets;
#[cfg(target_os = "android")]
use yamusic_core::data::assets;
use yamusic_core::player::{After, Cmd, ListKind, Player, Repeat, Source, Status};

#[cfg(target_os = "android")]
slint::include_modules!();
#[cfg(not(target_os = "android"))]
include!(concat!(env!("OUT_DIR"), "/rr_ui.rs"));

pub(crate) static UI: std::sync::OnceLock<slint::Weak<App>> = std::sync::OnceLock::new();

/// Короткое сообщение над мини-плеером, с любого потока.
pub fn toast(text: impl Into<String>) {
    let text = text.into();
    let Some(weak) = UI.get().cloned() else { return };
    let _ = slint::invoke_from_event_loop(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.global::<Now>().set_toast(text.as_str().into());
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_secs(3), move || {
            if let Some(ui) = weak.upgrade() {
                if ui.global::<Now>().get_toast() == text.as_str() {
                    ui.global::<Now>().set_toast("".into());
                }
            }
        });
    });
}

thread_local! {
    pub(crate) static IMAGES: Images = Images::new();
}

/// Таймер сна: пауза в назначенное время или когда доиграет трек `after_track`.
#[derive(Default)]
struct SleepTimer {
    at: Option<Instant>,
    after_track: Option<String>,
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    // Slint ставит платформу раз на процесс: второе окно в живом процессе останется чёрным.
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        sys::relaunch(&app);
        std::process::exit(0);
    }
    sys::init(&app);
    config::init(config::resolve_app_dir(&sys::config_base()), sys::cache_base().join("yamusic-rs"), Secrets::noop());
    // cpal на Android сам берёт 44,1 кГц. Пока выход не на частоте микшера, sinc не запускается,
    // а систему слышно: она пересчитывает поток быстрым ресемплером.
    let rate = match sys::output_sample_rate() {
        Some(rate) => rate,
        None => {
            log("частота устройства не прочиталась, берём 48 кГц");
            48_000
        }
    };
    yamusic_core::audio::output::set_device_rate(rate);
    if let Err(e) = slint::android::init_with_event_listener(app, on_lifecycle) {
        log(format!("slint: {e}"));
        return;
    }
    if let Err(e) = run() {
        log(format!("окно: {e}"));
    }
}

/// Приложение скрыто или системе не хватает памяти: обложки скачаются заново, когда понадобятся,
/// а освобождённое аллокатор сразу отдаёт системе.
#[cfg(target_os = "android")]
fn on_lifecycle(event: &slint::android::android_activity::PollEvent<'_>) {
    use slint::android::android_activity::{MainEvent, PollEvent};
    if let PollEvent::Main(MainEvent::ConfigChanged { .. } | MainEvent::Resume { .. }) = event {
        if let Some(ui) = UI.get().and_then(|w| w.upgrade()) {
            profile::apply_theme(&ui);
        }
    }
    if let PollEvent::Main(MainEvent::Pause | MainEvent::Resume { .. } | MainEvent::Stop) = event {
        let active = matches!(event, PollEvent::Main(MainEvent::Resume { .. }));
        if !active { yamusic_core::audio::output::TAP.listen(false); }
        if let Some(ui) = UI.get().and_then(|w| w.upgrade()) {
            ui.global::<Now>().set_foreground(active);
            if active {
                ui.global::<T>().set_system_motion(sys::animations_enabled());
                if let Some(top) = sys::status_bar_height() { ui.global::<T>().set_top(top); }
            }
        }
    }
    if let PollEvent::Main(MainEvent::Stop | MainEvent::LowMemory) = event {
        IMAGES.with(|i| i.clear());
        // M_PURGE_ALL у scudo, Android 12+. На старых версиях вызов просто ничего не делает.
        const M_PURGE_ALL: i32 = -104;
        unsafe extern "C" {
            fn mallopt(param: i32, value: i32) -> i32;
        }
        unsafe { mallopt(M_PURGE_ALL, 0) };
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop(start_hidden: bool) -> Result<(), slint::PlatformError> {
    run_app(start_hidden)
}

#[cfg(target_os = "android")]
fn run() -> Result<(), slint::PlatformError> {
    run_app(false)
}

fn run_app(_start_hidden: bool) -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    let _ = UI.set(ui.as_weak());
    ui.global::<T>().set_system_motion(sys::animations_enabled());
    ui.global::<Now>().set_version(env!("CARGO_PKG_VERSION").into());
    if let Some(top) = sys::status_bar_height() {
        ui.global::<T>().set_top(top);
    }
    #[cfg(target_os = "android")]
    let shader = match original::Apk::open_installed() {
        Some(mut apk) => {
            original::register_fonts(&mut apk);
            let mut missing = false;
            set_icons(&ui, load_icons(|name| {
                let image = apk.icon(name).and_then(|svg| slint::Image::load_from_svg_data(svg.as_bytes()).ok());
                missing |= image.is_none();
                image
            }));
            if missing {
                load_web_assets(&ui, false);
            }
            original::wave_shader(&mut apk)
        }
        None => {
            log("Яндекс Музыка не установлена: шрифты и иконки с music.yandex.ru, волна своя");
            set_icons(&ui, load_icons(|_| None));
            load_web_assets(&ui, true);
            // Свой фон: три мягких пятна из палитры настроения кружат над заголовком.
            // Комментарии в .frag только латиницей: часть драйверов GLSL ES не берёт остальное.
            Some(include_str!("wave.frag").to_string())
        }
    };

    #[cfg(not(target_os = "android"))]
    {
        ui.global::<T>().set_desktop(true);
        ui.global::<T>().set_top(12.);
        set_icons(&ui, load_icons(|_| None));
        sys::configure_window(&ui);
    }

    #[cfg(target_os = "android")]
    let wave: Rc<RefCell<Option<wave_gl::Wave>>> = Default::default();
    #[cfg(target_os = "android")]
    if let Some(src) = shader {
        install_wave(&ui, src, wave.clone());
    }

    let weak = ui.as_weak();
    let player = Player::spawn(std::sync::Arc::new(move || {
        media::changed();
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_refresh();
            }
        });
    }));

    // Громкость на телефоне задают кнопки системы, своего ползунка у оригинала нет.
    #[cfg(target_os = "android")]
    player.send(Cmd::Volume(1.0));
    #[cfg(not(target_os = "android"))]
    media::bind(&ui, &player, _start_hidden)?;
    media::start(player.clone());
    profile::bind(&ui, &player);
    {
        let (weak, p) = (ui.as_weak(), player.clone());
        ui.global::<Prof>().on_logout(move || {
            let Some(ui) = weak.upgrade() else { return };
            logout(&ui, &p);
        });
    }
    let cfg = Config::load();
    api::QUALITY.store(cfg.quality, std::sync::atomic::Ordering::Relaxed);
    ui.global::<Now>().set_quality(quality_index(cfg.quality));
    if let Some(token) = cfg.token {
        logged_in(&ui, &token, &player);
        player.send(Cmd::Login(token));
        #[cfg(not(target_os = "android"))]
        refresh_desktop_token(&ui, &player);
    } else {
        start_login(&ui, player.clone());
    }

    let sleep: Rc<RefCell<SleepTimer>> = Default::default();
    bind_player(&ui, &player, &sleep);
    interaction::bind(&ui, &player);
    {
        let p = player.clone();
        ui.on_play_wheel(move |i| {
            let Some(w) = home::wheel_item(i as usize) else { return };
            let source = match w.station() {
                Some(station) => Source::Seed { station, header: "Моя волна".into(), title: w.name },
                None => Source::Wave,
            };
            p.send(Cmd::Wave(source));
            p.send(Cmd::Resume);
        });
    }
    {
        let weak = ui.as_weak();
        let p = player.clone();
        ui.on_retry_login(move || {
            if let Some(ui) = weak.upgrade() {
                start_login(&ui, p.clone());
            }
        });
    }
    ui.on_open_login(|| sys::open_url("https://ya.ru/device"));

    #[cfg(not(target_os = "android"))]
    let update_platform = Rc::new(media::update_hook(&ui, &player));
    // Плеер шлёт notify на каждое событие, а позиция трека меняется и без событий.
    let refresh = {
        let weak = ui.as_weak();
        let player = player.clone();
        #[cfg(target_os = "android")]
        let wave = wave.clone();
        let queue: Rc<RefCell<Vec<String>>> = Default::default();
        let visual = Rc::new(RefCell::new(interaction::Visual::default()));
        let last = Rc::new(std::cell::Cell::new(Instant::now()));
        move || {
            if let Some(ui) = weak.upgrade() {
                if !ui.global::<Now>().get_foreground() && last.get().elapsed() < Duration::from_millis(850) { return; }
                last.set(Instant::now());
                sync(&ui, &player, #[cfg(target_os = "android")] &wave, &queue, &mut visual.borrow_mut());
                tick_sleep(&ui, &player, &sleep);
                #[cfg(not(target_os = "android"))]
                update_platform();
            }
        }
    };
    ui.on_refresh(refresh.clone());
    ui.on_light_bars_changed(sys::set_light_bars);
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(200), refresh);

    #[cfg(target_os = "android")]
    return ui.run();

    #[cfg(not(target_os = "android"))]
    media::run(&ui, _start_hidden)
}

fn logged_in(ui: &App, token: &str, player: &Player) {
    let api = Arc::new(Api::new(token));
    let images = IMAGES.with(|i| i.clone());
    home::start(ui, api.clone(), images.clone());
    pages::start(ui, api.clone(), player.clone());
    now::start(ui, api.clone(), images);
    let p = player.clone();
    let a = api.clone();
    ui.global::<Now>().on_download(move || {
        let s = p.state();
        if let Some(t) = s.track.clone() {
            download::start(a.clone(), std::path::Path::new(""), yamusic_core::data::save::Naming::Plain, vec![t]);
        }
    });
    #[cfg(not(target_os = "android"))]
    recent::bind(ui, api.clone(), player);
    profile::start(ui, api);
    ui.set_logged_in(true);
    ui.invoke_tab_clicked(1);
}

fn logout(ui: &App, player: &Player) {
    player.send(Cmd::Logout);
    let mut c = Config::load();
    if let Some(token) = c.token.clone() {
        std::thread::spawn(move || {
            if let Err(e) = auth::revoke(&token) {
                log(format!("выход: токен не отозван: {e}"));
            }
        });
    }
    c.forget_token();
    c.forget_refresh();
    c.token_expires = None;
    c.save();
    profile::clear(ui);
    #[cfg(not(target_os = "android"))]
    recent::clear(ui);
    interaction::clear(ui);
    let _ = std::fs::remove_file(config::dir().join("last-track.json"));
    ui.set_started(false);
    ui.set_tab(0);
    ui.global::<Pages>().set_shown(false);
    start_login(ui, player.clone());
}

/// Кнопки плеера, шторок и плашки волны.
fn bind_player(ui: &App, player: &Player, sleep: &Rc<RefCell<SleepTimer>>) {
    let now = ui.global::<Now>();
    let p = player.clone();
    now.on_play_pause(move || p.send(Cmd::PlayPause));
    let p = player.clone();
    now.on_next(move || { interaction::feedback(); p.send(Cmd::Next); });
    let p = player.clone();
    now.on_prev(move || { interaction::feedback(); p.send(Cmd::Prev); });
    let p = player.clone();
    now.on_like(move || {
        if let Some(t) = p.state().track {
            interaction::toggle(&p, t);
        }
    });
    let p = player.clone();
    now.on_dislike(move || p.send(Cmd::Dislike(None)));
    let p = player.clone();
    now.on_seek(move |f| {
        let s = p.state();
        if s.duration > 0.0 {
            p.send(Cmd::Seek(f.clamp(0.0, 1.0) * s.duration));
        }
    });
    let p = player.clone();
    now.on_toggle_repeat(move || {
        let next = match p.state().repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        p.send(Cmd::Repeat(next));
    });
    let p = player.clone();
    now.on_toggle_shuffle(move || p.send(Cmd::Shuffle(!p.state().shuffle)));
    let p = player.clone();
    now.on_track_wave(move || {
        let Some(t) = p.state().track else { return };
        p.send(Cmd::Wave(Source::Seed { station: format!("track:{}", t.id), header: "Моя волна по треку".into(), title: t.title }));
        p.send(Cmd::Resume);
    });
    let p = player.clone();
    now.on_share(move || {
        if let Some(t) = p.state().track {
            sys::share(&track_link(&t));
        }
    });
    let p = player.clone();
    now.on_trailer(move || {
        let (Some(t), Some(api)) = (p.state().track, now::api()) else { return };
        let Some(album) = t.album_id else { return };
        let p = p.clone();
        std::thread::spawn(move || match api.trailer(&format!("albums/{album}")) {
            Ok((title, tracks)) => {
                p.send(Cmd::PlayList { source: Source::List { kind: ListKind::Album, id: album, title }, tracks, start: 0, after: After::Wave(Source::Wave) });
                p.send(Cmd::Resume);
            }
            Err(e) => log(format!("трейлер: {e}")),
        });
    });
    let p = player.clone();
    now.on_play_similar(move |i| {
        let tracks = now::similar();
        if (i as usize) < tracks.len() {
            p.send(Cmd::PlayList {
                source: Source::List { kind: ListKind::Tracks, id: String::new(), title: "Похожие треки".into() },
                tracks,
                start: i as usize,
                after: After::Wave(Source::Wave),
            });
            p.send(Cmd::Resume);
        }
    });
    let p = player.clone();
    now.on_add_to_playlist(move |i| {
        let (Some(t), Some((uid, list)), Some(api)) = (p.state().track, now::playlist(i as usize), now::api()) else { return };
        std::thread::spawn(move || match api.add_to_playlist(&uid, &list.kind, &[t]) {
            Ok(()) => {
                toast(format!("Добавлено в «{}»", list.title));
                let _ = slint::invoke_from_event_loop(now::reload_playlists);
            }
            Err(e) => log(format!("добавить в плейлист: {e}")),
        });
    });
    now.on_like_artist(|i| now::toggle_artist_like(i as usize));
    let p = player.clone();
    now.on_open_artist(move |i| {
        if i < 0 {
            pages::open_artists(&p.state().track.map(|t| t.artist_list).unwrap_or_default());
        } else if let Some(id) = now::artist_id(i) {
            pages::open(&format!("artist:{id}"));
        }
    });
    let p = player.clone();
    now.on_open_album(move || {
        if let Some(a) = p.state().track.and_then(|t| t.album_id) {
            pages::open(&format!("album:{a}"));
        }
    });
    let p = player.clone();
    now.on_open_source(move || {
        let Source::List { kind, id, .. } = p.state().source else { return };
        match kind {
            ListKind::Album => pages::open(&format!("album:{id}")),
            ListKind::Playlist => pages::open(&format!("playlist:{id}")),
            ListKind::Artist => pages::open(&format!("artist:{id}")),
            ListKind::Likes => pages::open("likes:"),
            ListKind::Tracks => {}
        }
    });
    let p = player.clone();
    now.on_back_to_wave(move || {
        p.send(Cmd::Wave(Source::Wave));
        p.send(Cmd::Resume);
    });
    let p = player.clone();
    now.on_jump(move |i| p.send(Cmd::Jump(i as usize)));
    let weak = ui.as_weak();
    now.on_set_quality(move |i| {
        let q = [3, 0, 1, 2][i.clamp(0, 3) as usize];
        api::QUALITY.store(q, std::sync::atomic::Ordering::Relaxed);
        let mut c = Config::load();
        c.quality = q;
        c.save();
        if let Some(ui) = weak.upgrade() {
            ui.global::<Now>().set_quality(i);
        }
    });
    let (s, p) = (sleep.clone(), player.clone());
    now.on_start_timer(move |minutes, end_of_track| {
        *s.borrow_mut() = if end_of_track {
            SleepTimer { at: None, after_track: p.state().track.map(|t| t.id) }
        } else {
            SleepTimer { at: Some(Instant::now() + Duration::from_secs(minutes.max(1) as u64 * 60)), after_track: None }
        };
    });
    let s = sleep.clone();
    now.on_stop_timer(move || *s.borrow_mut() = SleepTimer::default());
    now.on_load_devices(now::load_devices);
    let p = player.clone();
    now.on_select_device(move |i| {
        if i < 0 {
            p.send(Cmd::TransferDevice(
                None,
                Box::new(|res| match res {
                    Ok(()) => {
                        let _ = slint::invoke_from_event_loop(|| now::mark_active_device(None));
                    }
                    Err(e) => toast(format!("Не удалось переключить: {e}")),
                }),
            ));
            return;
        }
        let Some(dev) = now::device(i as usize) else { return };
        let (id, title) = (dev.id, dev.title);
        p.send(Cmd::TransferDevice(
            Some(id.clone()),
            Box::new(move |res| match res {
                Ok(()) => {
                    toast(format!("Воспроизведение переведено на «{title}»"));
                    let _ = slint::invoke_from_event_loop(move || now::mark_active_device(Some(&id)));
                }
                Err(e) => toast(format!("Не удалось переключить: {e}")),
            }),
        ));
    });
}

/// Качество из настроек → пункт шторки. «Автоматическое» хранится как 3, на десктопе его нет.
fn quality_index(q: u8) -> i32 {
    match q {
        3 => 0,
        0 => 1,
        1 => 2,
        _ => 3,
    }
}

pub(crate) fn track_link(t: &Track) -> String {
    match &t.album_id {
        Some(a) => format!("https://music.yandex.ru/album/{a}/track/{}", t.id),
        None => format!("https://music.yandex.ru/track/{}", t.id),
    }
}

fn tick_sleep(ui: &App, player: &Player, sleep: &Rc<RefCell<SleepTimer>>) {
    let mut t = sleep.borrow_mut();
    let s = player.state();
    let now = ui.global::<Now>();
    let left = match (&t.at, &t.after_track) {
        (Some(at), _) => at.saturating_duration_since(Instant::now()).as_secs_f32(),
        (None, Some(id)) if s.track.as_ref().is_some_and(|t| &t.id == id) => (s.duration - s.position).max(0.1),
        // Заиграл следующий трек: тот, на котором ставили таймер, доиграл.
        (None, Some(_)) => 0.0,
        (None, None) => {
            now.set_timer_on(false);
            return;
        }
    };
    if left <= 0.0 {
        if s.playing {
            player.send(Cmd::PlayPause);
        }
        *t = SleepTimer::default();
    }
    now.set_timer_on(left > 0.0);
    now.set_timer_left(timer_text(left.ceil()).into());
}

fn timer_text(sec: f32) -> String {
    let s = sec.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Состояние плеера → свойства окна и сцена волны.
fn sync(ui: &App, player: &Player, #[cfg(target_os = "android")] wave: &Rc<RefCell<Option<wave_gl::Wave>>>, queue: &Rc<RefCell<Vec<String>>>, visual: &mut interaction::Visual) {
    let s = player.state();
    if !s.uid.is_empty() && now::uid() != s.uid && ui.get_logged_in() {
        now::set_uid(&s.uid);
        pages::preferences_changed();
    }
    now::track_changed(s.track.as_ref());
    pages::source_changed(&s);
    let now = ui.global::<Now>();
    now.set_track_id(s.track.as_ref().map(|t| t.id.as_str()).unwrap_or("").into());
    visual.update(ui, &s);
    #[cfg(not(target_os = "android"))]
    recent::update(ui, &s);
    now.set_playing(s.playing);
    now.set_format(s.format.as_str().into());
    now.set_reconnecting(s.reconnecting);
    now.set_loading(s.loading);
    if s.playing && ui.get_logged_in() && !ui.get_started() {
        media::request_notifications();
        ui.set_started(true);
    }
    now.set_liked(s.track.as_ref().is_some_and(|t| player.is_liked(&t.id)));
    now.set_duration_seconds(s.duration.max(0.0));
    now.set_progress(if s.duration > 0.0 { (s.position / s.duration).clamp(0.0, 1.0) } else { 0.0 });
    now.set_position_text(now::time(s.position).into());
    if s.duration > 0.0 {
        now.set_duration_text(now::time(s.duration).into());
    }
    now.set_lyric(now::lyric_at(s.position));
    now.set_shuffle(s.shuffle);
    now.set_repeat(match s.repeat {
        Repeat::Off => 0,
        Repeat::All => 1,
        Repeat::One => 2,
    });
    let source = match &s.source {
        Source::Wave => "Моя волна",
        Source::Seed { header, .. } => header.as_str(),
        Source::List { title, .. } => title.as_str(),
    };
    now.set_source(source.into());
    let pill = match &s.source {
        Source::Wave => "",
        Source::Seed { title, .. } if !title.is_empty() => title.as_str(),
        Source::Seed { header, .. } => header.as_str(),
        Source::List { title, .. } => title.as_str(),
    };
    now.set_pill(pill.into());
    let status = match &s.status {
        Status::LoggedOut => "",
        Status::Connecting => "Подключаемся…",
        Status::Ready if s.track.is_none() => "Загружаем волну…",
        Status::Ready => "",
        Status::Failed(e) => e.as_str(),
    };
    let status = s.error.as_ref().map(|(e, _)| e.as_str()).unwrap_or(status);
    now.set_status(status.into());

    let queue_changed = {
        let q = queue.borrow();
        q.len() != s.upcoming.len() || q.iter().zip(&s.upcoming).any(|(a, b)| a != &b.id)
    };
    if queue_changed {
        set_queue(ui, &s.upcoming);
        let mut q = queue.borrow_mut();
        q.clear();
        q.extend(s.upcoming.iter().map(|t| t.id.clone()));
    }
    #[cfg(target_os = "android")]
    if wave.borrow_mut().as_mut().is_some_and(|w| w.set_mood(s.track.as_ref().and_then(|t| t.mood))) {
        ui.window().request_redraw();
    }
}

fn set_queue(ui: &App, tracks: &[Track]) {
    let model = Rc::new(VecModel::from(tracks.iter().map(now::track_row).collect::<Vec<_>>()));
    let px = (52.0 * ui.window().scale_factor()).round() as u32;
    IMAGES.with(|images| {
        for (i, t) in tracks.iter().enumerate() {
            let Some(uri) = &t.cover else { continue };
            let m = model.clone();
            images.get(&api::pic(uri, px), px, move |img| {
                if let Some(mut row) = m.row_data(i) {
                    row.cover = img.clone();
                    m.set_row_data(i, row);
                }
            });
        }
    });
    ui.global::<Now>().set_queue(ModelRc::from(model));
}

/// A refresh must not restore a session after the user logs out or switches accounts.
#[cfg(not(target_os = "android"))]
fn refresh_desktop_token(ui: &App, player: &Player) {
    let c = Config::load();
    let (Some(access), Some(refresh), Some(expires)) = (c.token, c.refresh_token, c.token_expires) else { return };
    if expires > config::now_secs() + 30 * 86400 { return; }
    let weak = ui.as_weak();
    let player = player.clone();
    std::thread::spawn(move || {
        let token = match auth::refresh(&refresh) {
            Ok(token) => token,
            Err(error) => {
                log(format!("продление входа: {error}"));
                return;
            }
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let mut c = Config::load();
            if c.token.as_deref() != Some(&access) || !ui.get_logged_in() { return; }
            c.token = Some(token.access.clone());
            c.refresh_token = token.refresh.or(Some(refresh));
            c.token_expires = token.expires_in.map(|duration| config::now_secs() + duration);
            c.save();
            logged_in(&ui, &token.access, &player);
            if player.state().uid.is_empty() {
                player.send(Cmd::Login(token.access));
            } else {
                player.send(Cmd::UpdateToken(token.access));
            }
        });
    });
}

/// Вход по коду: показать код, открыть ya.ru/device, ждать подтверждения в фоне.
fn start_login(ui: &App, player: Player) {
    ui.set_logged_in(false);
    ui.set_login_code("".into());
    ui.set_login_retry(false);
    ui.set_login_hint("Получаем код…".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let set = |code: String, hint: String| {
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_login_retry(code.is_empty());
                    ui.set_login_code(code.into());
                    ui.set_login_hint(hint.into());
                }
            });
        };
        let code = match auth::device_code(env!("APP_NAME"), sys::hostname().as_deref()) {
            Ok(c) => c,
            Err(e) => return set(String::new(), format!("Не удалось получить код: {e}")),
        };
        set(code.user_code.clone(), "Введите код на ya.ru/device. При открытии страницы код скопируется.".into());
        let deadline = std::time::Instant::now() + Duration::from_secs(code.expires_in);
        while std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_secs(code.interval));
            match auth::poll(&code.device_code) {
                auth::Poll::Pending => continue,
                auth::Poll::Failed(e) => return set(String::new(), e),
                auth::Poll::Done(token) => {
                    let mut c = Config::load();
                    c.token = Some(token.access.clone());
                    c.refresh_token = token.refresh;
                    c.token_expires = token.expires_in.map(|s| config::now_secs() + s);
                    c.save();
                    player.send(Cmd::Login(token.access.clone()));
                    let weak = weak.clone();
                    let player = player.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade() {
                            logged_in(&ui, &token.access, &player);
                        }
                    });
                    return;
                }
            }
        }
        set(String::new(), "Срок действия кода истёк. Запросите новый код.".into());
    });
}

fn set_icons(ui: &App, icons: Icons) {
    ui.set_icons(icons.clone());
    ui.global::<Now>().set_icons(icons);
}

/// Сетевые запросы не должны задерживать первый кадр. Создаём Image только в UI-потоке.
#[cfg(target_os = "android")]
fn load_web_assets(ui: &App, fonts: bool) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut src = assets::Source::web();
        if let Some(sprite) = assets::Sprite::load(&mut src) {
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut apk = if fonts { None } else { original::Apk::open_installed() };
                set_icons(&ui, load_icons(|name| {
                    apk.as_mut()
                        .and_then(|a| a.icon(name))
                        .and_then(|svg| slint::Image::load_from_svg_data(svg.as_bytes()).ok())
                        .or_else(|| web_icon(&sprite, name))
                }));
            });
        }
        if !fonts {
            return;
        }
        let faces: Vec<_> = assets::FONTS.iter().filter_map(|name| {
            let woff = src.read(&format!("app/fonts/{name}.woff"))?;
            assets::woff_to_sfnt(&woff)
        }).collect();
        let _ = slint::invoke_from_event_loop(move || {
            use slint::fontique_012::fontique;
            let Some(ui) = weak.upgrade() else { return };
            let mut collection = slint::fontique_012::shared_collection();
            for face in faces {
                collection.register_fonts(fontique::Blob::new(Arc::new(face)), None);
            }
            ui.global::<T>().set_display_font("YS Text".into());
            ui.window().request_redraw();
        });
    });
}

/// Иконка по имени из оригинала: своя или из спрайта веб-версии.
#[cfg(target_os = "android")]
fn web_icon(sprite: &assets::Sprite, name: &str) -> Option<slint::Image> {
    let id = WEB_ICONS.iter().find(|(android, _)| *android == name)?.1;
    let vars = std::collections::HashMap::from([
        ("--ym-logo-color-primary-back", "transparent"),
        ("--ym-logo-text-color", "#fff"),
        ("currentColor", "#fff"),
    ]);
    let svg = sprite.svg(id, &vars)?;
    slint::Image::load_from_svg_data(svg.as_bytes()).ok()
}

/// Иконки Android и ближайшие к ним символы спрайта веб-версии.
#[cfg(target_os = "android")]
const WEB_ICONS: &[(&str, &str)] = &[
    ("ic_yandex_music_logo_ru", "musicLogoLeftRu"),
    ("ic_lightning_16", "lightning_xxs"),
    ("ic_search_24", "search_xs"),
    ("ic_play_32", "play_m"),
    ("ic_pause_32", "pause_m"),
    ("ic_like_unactive_24", "like_xs"),
    ("ic_like_active_24", "liked_xs"),
    ("ic_android_my_wibe", "navigationMyVibe_xs"),
    ("ic_landing_default", "home_m"),
    ("ic_android_concerts_light_theme_default", "navigationConcerts_xs"),
    ("ic_android_my_music_test_default", "navigationCollection_xs"),
    ("ic_arrow_mid_down_24", "arrowDown_xs"),
    ("ui_kit_ic_list_24", "playQueue_xs"),
    ("ic_share_new_24", "share_m"),
    ("ic_more_24", "more_xs"),
    ("ic_dislike_24", "dislike_xs"),
    ("ic_repeat_default_40", "repeat_xs"),
    ("ic_repeat_active_1_40", "repeat_one_xs"),
    ("ic_shuffle_default_40", "shuffle_xs"),
    ("ic_shuffle_active_40", "shuffle_xs"),
    ("ic_lyrics_default_40", "syncLyrics_m"),
    ("ui_kit_ic_download_24", "download_xxs"),
    ("ic_timer_24", "history_m"),
    ("ui_kit_ic_filter_24", "filter_xs"),
    ("ic_listeners_16", "users_xxxs"),
    ("ui_kit_ic_circle_attention_outline_16", "info_xxs"),
    ("ui_kit_ic_add_24", "add_xxs"),
    ("ui_kit_ic_full_screen_24", "fullscreen_xs"),
    ("ic_arrow_right_small", "arrowRight_xxs"),
    ("ui_kit_ic_done_24", "check_xs"),
    ("ic_sort_24", "filter_xs"),
    ("ic_tracklyrics_24", "lyrics_xxs"),
    ("ic_trailer_24", "trailer_xs"),
    ("ui_kit_ic_play_24", "play_xs"),
    ("ic_chart_crown_20", "crown_xxs"),
    ("ic_book_24", "note_xs"),
    ("ui_kit_ic_kids_24", "kids_m"),
    ("ic_podcast_24", "podcasts_xxs"),
    ("ic_clip_24", "clip_xxs"),
    ("ic_playlist_24", "playlist_xs"),
    ("ic_album_24", "album_xs"),
    ("ui_kit_ic_open_new_24", "link_xxs"),
];

/// Шейдер волны рисуется перед интерфейсом в каждом кадре, пока окно на экране.
#[cfg(target_os = "android")]
fn install_wave(ui: &App, fragment: String, wave: Rc<RefCell<Option<wave_gl::Wave>>>) {
    let weak = ui.as_weak();
    let res = ui.window().set_rendering_notifier(move |state, api| match state {
        slint::RenderingState::RenderingSetup => {
            let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
                log("волна: рендерер не на OpenGL");
                return;
            };
            // SAFETY: Slint вызывает колбэк с текущим контекстом GL своего окна.
            let gl = unsafe { glow::Context::from_loader_function_cstr(|name| get_proc_address(name)) };
            match unsafe { wave_gl::Wave::new(gl, &fragment) } {
                Ok(w) => *wave.borrow_mut() = Some(w),
                Err(e) => log(format!("волна: {e}")),
            }
        }
        slint::RenderingState::BeforeRendering => {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.get_wave_visible() {
                return;
            }
            if let Some(w) = wave.borrow_mut().as_mut() {
                let size = ui.window().size();
                let shift = (ui.get_wave_shift() * ui.window().scale_factor()).round() as i32;
                let motion = if ui.get_wave_moving() { wave_gl::Motion::Moving } else { wave_gl::Motion::Still };
                unsafe { w.draw(size.width, size.height, shift, motion) };
                if w.animating() || motion == wave_gl::Motion::Moving {
                    ui.window().request_redraw();
                }
            }
        }
        slint::RenderingState::RenderingTeardown => *wave.borrow_mut() = None,
        _ => {}
    });
    if let Err(e) = res {
        log(format!("волна: {e:?}"));
    }
}
