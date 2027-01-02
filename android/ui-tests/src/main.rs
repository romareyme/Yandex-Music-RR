//! Проверки Android-интерфейса без телефона, аккаунта и сети.
//! cargo run --manifest-path android/ui-tests/Cargo.toml
//! Кадры со сгенерированными данными сохраняются в android/ui-tests/target/screens.
use slint::{
    platform::{self, software_renderer::*},
    ComponentHandle,
};
use std::{rc::Rc, time::Duration};
slint::include_modules!();
#[path = "../../src/icons.rs"]
mod icons;
use platform::{PointerEventButton, WindowEvent};
use std::cell::Cell;
fn tap(app: &App, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}
fn hold(app: &App, x: f32, y: f32) {
    let button = PointerEventButton::Left;
    let position = slint::LogicalPosition::new(x, y);
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    platform::update_timers_and_animations();
    for _ in 0..15 {
        std::thread::sleep(Duration::from_millis(50));
        platform::update_timers_and_animations();
        let _ = app.window().take_snapshot().unwrap();
    }
    platform::update_timers_and_animations();
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}
fn swipe(app: &App, x: f32, y: f32, dx: f32, dy: f32) {
    let pos = |k: f32| slint::LogicalPosition::new(x + dx * k, y + dy * k);
    let button = PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pos(0.),
        button,
    });
    for i in 1..=6 {
        std::thread::sleep(Duration::from_millis(12));
        platform::update_timers_and_animations();
        app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pos(i as f32 / 6.),
        });
    }
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pos(1.),
        button,
    });
    platform::update_timers_and_animations();
}
fn counter() -> (Rc<Cell<usize>>, impl Fn()) {
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    (count, move || c.set(c.get() + 1))
}
struct Mock;
impl platform::Platform for Mock {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn platform::WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}
fn snap(app: &App, name: &str) {
    platform::update_timers_and_animations();
    let _ = app.window().take_snapshot().unwrap();
    std::thread::sleep(Duration::from_millis(580));
    platform::update_timers_and_animations();
    let buf = app.window().take_snapshot().unwrap();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screens");
    std::fs::create_dir_all(&dir).unwrap();
    image::save_buffer(
        dir.join(format!("{name}.png")),
        buf.as_bytes(),
        buf.width(),
        buf.height(),
        image::ColorType::Rgba8,
    )
    .unwrap();
    println!("{name}");
}
fn main() {
    platform::set_platform(Box::new(Mock)).unwrap();
    let app = App::new().unwrap();
    app.window().set_size(slint::PhysicalSize::new(390, 844));
    app.global::<T>().set_top(28.);
    let now = app.global::<Now>();
    let icons = icons::load_icons(|_| None);
    assert!(icons.play.size().width > 0);
    app.set_icons(icons.clone());
    now.set_icons(icons);
    app.set_login_code("ABCD-1234".into());
    app.set_login_hint(
        "Введите код на ya.ru/device. При открытии страницы код скопируется.".into(),
    );
    app.show().unwrap();
    snap(&app, "login");
    app.set_login_code("".into());
    app.set_login_hint("Срок действия кода истёк. Запросите новый код.".into());
    app.set_login_retry(true);
    snap(&app, "retry");
    let (retry, on_retry) = counter();
    app.on_retry_login(on_retry);
    tap(&app, 195., 525.);
    assert_eq!(retry.get(), 1, "Повторный запрос кода");
    app.set_logged_in(true);
    app.set_started(true);
    now.set_has_track(true);
    now.set_title("Ночной экспресс в Сочи".into());
    now.set_artists("Апрель и океан".into());
    now.set_artist("Апрель".into());
    now.set_source("Очень длинное название любимого плейлиста".into());
    now.set_playing(true);
    now.set_liked(true);
    now.set_progress(0.39);
    now.set_duration_seconds(243.);
    now.set_position_text("1:35".into());
    now.set_duration_text("4:03".into());
    now.set_bg(slint::Color::from_rgb_u8(66, 46, 99));
    now.set_has_lyrics(true);
    let art=slint::Image::load_from_svg_data(br#"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 400'><defs><linearGradient id='sky' x2='0' y2='1'><stop stop-color='rgb(57,37,106)'/><stop offset='.72' stop-color='rgb(255,123,128)'/><stop offset='1' stop-color='rgb(255,218,141)'/></linearGradient></defs><rect width='400' height='400' fill='url(#sky)'/><circle cx='240' cy='195' r='86' fill='rgb(255,213,142)'/><path fill='rgb(71,47,113)' d='M0 164L95 253L174 208L350 277L400 170V400H0Z'/><path fill='rgb(26,22,55)' d='M0 195L140 307L302 257L400 207V400H0Z'/></svg>"#).unwrap();
    now.set_cover(art.clone());
    now.set_cover_big(art.clone());
    now.set_avatar(art.clone());
    now.set_format("MP3 320".into());
    now.set_levels(slint::ModelRc::new(slint::VecModel::from(
        (0..64)
            .map(|i| {
                if i < 25 {
                    0.15 + ((i * 71) % 18) as f32 / 24.
                } else {
                    0.
                }
            })
            .collect::<Vec<_>>(),
    )));
    now.set_atmosphere(slint::Image::load_from_svg_data(br#"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'><defs><linearGradient id='g' x2='0.8' y2='1'><stop stop-color='rgb(59,42,119)'/><stop offset='.46' stop-color='rgb(171,83,115)'/><stop offset='1' stop-color='rgb(32,26,71)'/></linearGradient></defs><rect width='64' height='64' fill='url(#g)'/></svg>"#).unwrap());
    snap(&app, "wave");
    app.global::<Pages>().set_shown(true);
    app.set_tab(1);
    let pages = app.global::<Pages>();
    let palette = app.global::<T>();
    let icons = app.get_icons();
    let quick = [
        ("Любимые", icons.liked, 0xb3417d),
        ("Скачано", icons.download, 0x2d9d97),
        ("История", icons.timer, 0x7155db),
        ("Концерты", icons.tab_concerts, 0xd66c3a),
    ];
    let cards = quick
        .into_iter()
        .map(|(name, cover, rgb)| PCard {
            title: name.into(),
            cover,
            bg: slint::Color::from_argb_encoded(0xff000000 | rgb),
            fg: slint::Color::from_argb_encoded(0xff000000 | rgb).brighter(0.25),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let mix = PBlock {
        kind: 7,
        text: "wave".into(),
        title: "Персональный микс".into(),
        subtitle: "Моя волна".into(),
        bg: slint::Color::from_rgb_u8(95, 64, 174),
        ..Default::default()
    };
    let shortcuts = PBlock {
        kind: 9,
        cards: slint::ModelRc::new(slint::VecModel::from(cards)),
        ..Default::default()
    };
    let names = ["По дороге домой", "Вечерний свет", "Белые ночи"];
    let mut covers = vec![art.clone()];
    for (a, b, shape) in [
        (
            "#072226",
            "#38dfbd",
            "M55 315Q54 69 307 85L196 206L328 315Z",
        ),
        ("#ee8a45", "#f9db9a", "M200 45L370 330H30Z"),
    ] {
        let svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 400'><rect width='400' height='400' fill='{a}'/><circle cx='200' cy='200' r='175' fill='none' stroke='{b}' stroke-width='3'/><path fill='{b}' d='{shape}'/></svg>");
        covers.push(slint::Image::load_from_svg_data(svg.as_bytes()).unwrap());
    }
    now.set_queue(slint::ModelRc::new(slint::VecModel::from(
        names
            .iter()
            .enumerate()
            .map(|(i, name)| Row {
                title: (*name).into(),
                subtitle: "Апрель и океан".into(),
                cover: covers[(i + 1) % 3].clone(),
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )));
    let cards = names
        .iter()
        .enumerate()
        .map(|(i, &name)| PCard {
            title: name.into(),
            subtitle: "Плейлист".into(),
            cover: covers[i].clone(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let recent = PBlock {
        kind: 1,
        title: "Продолжить слушать".into(),
        cards: slint::ModelRc::new(slint::VecModel::from(cards)),
        ..Default::default()
    };
    let rows = names
        .iter()
        .enumerate()
        .map(|(i, &name)| PRow {
            title: name.into(),
            subtitle: "Апрель и океан".into(),
            cover: covers[i].clone(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let tracks = PBlock {
        kind: 3,
        title: "Недавно добавленные".into(),
        rows: slint::ModelRc::new(slint::VecModel::from(rows)),
        ..Default::default()
    };
    pages.set_page(PPage {
        title: "Главная".into(),
        root: true,
        has_search: true,
        blocks: slint::ModelRc::new(slint::VecModel::from(vec![mix, shortcuts, recent, tracks])),
        ..Default::default()
    });
    palette.set_dark(true);
    snap(&app, "home");
    let overview_model = pages.get_page();
    let (added, add) = counter();
    pages.on_enqueue(move |_, _| add());
    swipe(&app, 178., 646., -98., 0.);
    assert_eq!(added.get(), 1, "Добавление свайпом");
    let (menu, open_menu) = counter();
    pages.on_menu(move |_, _| open_menu());
    hold(&app, 178., 646.);
    assert_eq!(menu.get(), 1, "Удержание строки открывает меню");
    let lib = app.global::<Library>();
    lib.set_active(true);
    lib.set_title("По дороге домой".into());
    lib.set_rows(slint::ModelRc::new(slint::VecModel::from(
        names
            .iter()
            .enumerate()
            .map(|(i, &name)| LibraryItem {
                title: name.into(),
                artist: "Апрель и океан".into(),
                length: "3:43".into(),
                selected: i != 1,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )));
    lib.set_count(2);
    snap(&app, "library");
    let (pick, on_pick) = counter();
    lib.on_choose(move |_| on_pick());
    tap(&app, 143., 215.);
    assert_eq!(pick.get(), 1, "Выбор строки");
    let (moved, on_move) = counter();
    lib.on_move_row(move |i, d| {
        if i == 0 && d == 1 {
            on_move()
        }
    });
    swipe(&app, 361., 218., 0., 69.);
    assert_eq!(moved.get(), 1, "Перетаскивание за ручку");
    lib.set_active(false);
    app.global::<Prof>().set_screen(5);
    snap(&app, "appearance");
    tap(&app, 325., 245.);
    assert_eq!(app.global::<Prof>().get_theme(), 3, "Выбор AMOLED");
    tap(&app, 345., 374.);
    assert_eq!(palette.get_palette(), 5, "Автоматический цвет");
    palette.set_palette(0);
    app.global::<Prof>().set_theme(0);
    app.global::<Prof>().set_screen(0);
    palette.set_dark(false);
    snap(&app, "mini");
    let (play, on_play) = counter();
    now.on_play_pause(on_play);
    tap(&app, 359., 748.);
    assert_eq!(play.get(), 1, "Пауза в мини-плеере");
    assert!(!now.get_player_open());
    let (next, on_next) = counter();
    now.on_next(on_next);
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerPressed {
            position: slint::LogicalPosition::new(220., 748.),
            button,
        },
        WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(92., 748.),
        },
        WindowEvent::PointerReleased {
            position: slint::LogicalPosition::new(92., 748.),
            button,
        },
    ] {
        app.window().dispatch_event(event);
    }
    assert_eq!(next.get(), 1, "Свайп переключает трек ровно один раз");
    assert!(!now.get_player_open(), "Свайп не должен открывать плеер");
    swipe(&app, 143., 748., 0., -80.);
    assert!(now.get_player_open(), "Открытие из мини-плеера");
    snap(&app, "player");
    swipe(&app, 247., 278., -98., 0.);
    assert_eq!(next.get(), 2, "Свайп обложки переключает один трек");
    let (love, on_love) = counter();
    now.on_add_like(on_love);
    tap(&app, 180., 240.);
    std::thread::sleep(Duration::from_millis(95));
    platform::update_timers_and_animations();
    tap(&app, 180., 240.);
    assert_eq!(love.get(), 1, "Двойное нажатие на обложку");
    hold(&app, 195., 610.);
    assert!(now.get_timer_open(), "Удержание открывает таймер");
    assert_eq!(play.get(), 1, "Удержание не ставит на паузу");
    now.set_timer_open(false);
    now.set_timer_on(true);
    now.set_timer_left("17:42".into());
    snap(&app, "after-timer");
    tap(&app, 195., 661.);
    assert!(
        now.get_timer_open(),
        "Таймер открывается по оставшемуся времени"
    );
    now.set_timer_open(false);
    now.set_timer_on(false);
    snap(&app, "timer-closed");
    tap(&app, 195., 610.);
    assert_eq!(play.get(), 2, "Пауза в полном плеере");
    let seek = Rc::new(Cell::new(-1f32));
    let value = seek.clone();
    now.on_seek(move |v| value.set(v));
    tap(&app, 195., 532.);
    assert!(
        (seek.get() - 0.5).abs() < 0.01,
        "Перемотка в середину трека"
    );
    now.set_playing(false);
    snap(&app, "paused");
    now.set_playing(true);
    tap(&app, 195., 702.);
    assert!(now.get_lyrics_mode(), "Открыть текст");
    tap(&app, 195., 215.);
    now.set_has_lyrics(false);
    snap(&app, "no-lyrics");
    tap(&app, 195., 610.);
    assert_eq!(
        play.get(),
        3,
        "После смены трека без текста доступны кнопки"
    );
    now.set_lyrics_mode(false);
    now.set_has_lyrics(true);
    swipe(&app, 195., 778., 0., -97.);
    snap(&app, "queue");
    tap(&app, 24., 52.);
    assert!(now.get_player_open(), "Из очереди возвращаемся в плеер");
    now.set_title("Ночной экспресс в Сочи, полная версия концерта под открытым небом".into());
    palette.set_type_size(2);
    snap(&app, "long-title");
    now.set_title("Ночной экспресс в Сочи".into());
    palette.set_type_size(1);
    app.global::<T>().set_system_motion(false);
    app.window().set_size(slint::PhysicalSize::new(320, 600));
    snap(&app, "narrow");
    app.window().set_size(slint::PhysicalSize::new(800, 390));
    snap(&app, "wide");
    tap(&app, 24., 52.);
    assert!(!now.get_player_open(), "Свернуть плеер");
    app.window().set_size(slint::PhysicalSize::new(390, 844));
    pages.set_page(PPage {
        loading: true,
        title: "История".into(),
        ..Default::default()
    });
    snap(&app, "loading");
    pages.set_page(PPage {
        error: "Нет подключения к интернету".into(),
        title: "История".into(),
        ..Default::default()
    });
    snap(&app, "error");
    let (again, on_again) = counter();
    pages.on_retry(on_again);
    tap(&app, 195., 236.);
    assert_eq!(again.get(), 1, "Повторная загрузка страницы");
    palette.set_desktop(true);
    palette.set_top(12.);
    palette.set_dark(true);
    app.window().set_size(slint::PhysicalSize::new(1200, 780));
    app.set_tab(1);
    let home = PPage {
        title: "Главная".into(), root: true, has_search: true,
        blocks: slint::ModelRc::new(slint::VecModel::from(vec![mix_for_desktop(), PBlock {
            kind: 3, title: "Недавние треки".into(),
            rows: slint::ModelRc::new(slint::VecModel::from(vec![PRow {
                title: now.get_title(), subtitle: now.get_artists(), cover: now.get_cover(),
                ..Default::default()
            }])),
            ..Default::default()
        }])),
        ..Default::default()
    };
    pages.set_page(home);
    snap(&app, "desktop-home");
    let prior_seek = seek.get();
    tap(&app, 650., 756.);
    assert!(seek.get() > prior_seek + 0.1, "Перемотка с нижней панели");
    let prior = play.get();
    tap(&app, 600., 723.);
    assert_eq!(play.get(), prior + 1, "Кнопка воспроизведения на нижней панели");
    let pointer = |x, y| slint::LogicalPosition::new(x, y);
    let move_pointer = |position| app.window().dispatch_event(WindowEvent::PointerMoved { position });
    let sample = |x: usize, y: usize| {
        platform::update_timers_and_animations();
        let frame = app.window().take_snapshot().unwrap();
        let i = (y * frame.width() as usize + x) * 4;
        <[u8; 4]>::try_from(&frame.as_bytes()[i..i + 4]).unwrap()
    };
    palette.set_animation(2);
    palette.set_system_motion(true);
    for (position, x, y) in [(pointer(110., 134.), 192, 126), (pointer(600., 711.), 584, 711)] {
        move_pointer(pointer(1180., 686.));
        let idle = sample(x, y);
        move_pointer(position);
        let _ = sample(x, y);
        std::thread::sleep(Duration::from_millis(55));
        let entering = sample(x, y);
        std::thread::sleep(Duration::from_millis(250));
        let hovered = sample(x, y);
        assert_ne!(idle, entering, "Кнопка подсвечивается при наведении");
        assert_ne!(entering, hovered, "Подсветка проходит через промежуточный кадр");
    }
    palette.set_system_motion(false);
    move_pointer(pointer(1180., 686.));
    move_pointer(pointer(110., 134.));
    let still = sample(192, 126);
    std::thread::sleep(Duration::from_millis(110));
    assert_eq!(still, sample(192, 126), "В режиме уменьшенного движения подсветка сразу принимает конечное состояние");
    move_pointer(pointer(1180., 686.));
    palette.set_system_motion(true);
    let position = slint::LogicalPosition::new(380., 276.);
    let button = PointerEventButton::Right;
    let (context, on_context) = counter();
    pages.on_menu(move |_, _| on_context());
    app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(context.get(), 1, "Правый клик открывает меню трека");
    let (enqueued, on_enqueued) = counter();
    pages.on_enqueue(move |_, _| on_enqueued());
    tap(&app, 1112., 276.);
    assert_eq!(enqueued.get(), 1, "Кнопка в строке добавляет трек в очередь");
    let volume = Rc::new(Cell::new(-1f32));
    let value = volume.clone();
    let ui = app.as_weak();
    now.on_set_volume(move |v| {
        value.set(v);
        if let Some(app) = ui.upgrade() {
            app.global::<Now>().set_volume(v);
        }
    });
    tap(&app, 1148., 735.);
    assert!((volume.get() - 0.5).abs() < 0.01, "Громкость с нижней панели");
    tap(&app, 1060., 735.);
    assert!(app.get_queue_sidebar(), "Очередь открывается в боковой панели");
    assert!(!now.get_player_open(), "Боковая очередь не закрывает страницу плеером");
    snap(&app, "desktop-docked-queue");
    let (queue_choices, queue_choice) = counter();
    now.on_jump(move |i| { if i == 0 { queue_choice(); } });
    tap(&app, 1030., 260.);
    assert_eq!(queue_choices.get(), 1, "Трек можно выбрать в боковой очереди");
    tap(&app, 1172., 38.);
    assert!(!app.get_queue_sidebar(), "Боковую очередь можно закрыть");
    tap(&app, 117., 731.);
    assert!(now.get_player_open(), "Обложка открывает полный плеер");
    snap(&app, "desktop-player-before-queue");
    tap(&app, 1175., 37.);
    snap(&app, "desktop-queue");
    tap(&app, 24., 36.);
    assert!(now.get_player_open(), "Первое нажатие закрывает только очередь");
    snap(&app, "desktop-player");
    tap(&app, 24., 36.);
    assert!(!now.get_player_open(), "Второе нажатие закрывает полноэкранный плеер");
    app.invoke_refocus();
    let previous = play.get();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    assert_eq!(play.get(), previous + 1, "Пробел запускает или ставит на паузу");
    pages.set_page(overview_model);
    snap(&app, "desktop-overview");
    let home_frame = app.window().take_snapshot().unwrap();
    let desktop_sidebar_pixel = home_frame.as_bytes()[20..24].to_vec();
    assert_eq!(desktop_sidebar_pixel.as_slice(), &home_frame.as_bytes()[1200..1204], "Панель и главная используют один фон");
    app.set_desktop_queue_open(true);
    snap(&app, "desktop-layout");
    app.set_desktop_queue_open(false);
    app.set_tab(2);
    pages.set_query("вечер".into());
    pages.set_page(PPage { title: "Поиск".into(), root: true, search: true, ..Default::default() });
    let (cleared, on_clear) = counter();
    pages.on_search_submit(move |query| { if query.is_empty() { on_clear(); } });
    snap(&app, "desktop-search");
    tap(&app, 971., 41.);
    assert_eq!(cleared.get(), 1, "Кнопка очистки сбрасывает поиск");
    assert!(pages.get_query().is_empty());

    app.set_tab(0);
    pages.set_shown(false);
    now.set_pill("Ночные поездки".into());
    now.set_track_id("desktop-wave-demo".into());
    app.set_wheel_state(1);
    let wave_titles = [
        ("Моя волна", "Персональный микс", [105, 73, 179]),
        ("Ночные поездки", "Настроение", [75, 96, 167]),
        ("Тёплый вечер", "В стиле артиста", [186, 98, 72]),
        ("Открытия", "Новая музыка", [72, 152, 141]),
        ("Спокойствие", "Настроение", [81, 132, 150]),
        ("Больше энергии", "Настроение", [181, 85, 140]),
        ("Снова в дороге", "Настроение", [146, 111, 172]),
        ("Лёгкое утро", "Персональный микс", [148, 127, 75]),
        ("После полуночи", "Настроение", [79, 107, 163]),
        ("Любимые треки", "Персональный микс", [174, 77, 103]),
        ("Новые имена", "Новая музыка", [75, 135, 101]),
        ("Звуки города", "В стиле артиста", [117, 93, 158]),
    ];
    let wave_cards = wave_titles.iter().enumerate().map(|(i, (name, description, [r, g, b]))| WheelCard {
        name: (*name).into(), description: (*description).into(),
        cover: if i == 0 { Default::default() } else { covers[(i - 1) % covers.len()].clone() },
        color: slint::Color::from_rgb_u8(*r, *g, *b), round: i == 2,
        ..Default::default()
    }).collect::<Vec<_>>();
    app.set_wheel(slint::ModelRc::new(slint::VecModel::from(wave_cards)));
    palette.set_system_motion(true);
    palette.set_animation(2);
    app.global::<Recent>().set_tracks(slint::ModelRc::new(slint::VecModel::from(vec![
        RecentTrack { id: "desktop-wave-demo".into(), title: now.get_title(), artist: now.get_artists(), cover: now.get_cover() },
        RecentTrack { id: "older-test".into(), title: "Вечерний свет".into(), artist: "Север".into(), cover: covers[1].clone() },
    ])));
    snap(&app, "desktop-wave");
    let wave_background = app.window().take_snapshot().unwrap();
    assert_eq!(&wave_background.as_bytes()[20..24], desktop_sidebar_pixel.as_slice(), "Фон панели совпадает на главной и на волне");
    assert_eq!(&wave_background.as_bytes()[20..24], &wave_background.as_bytes()[1200..1204], "Панель совпадает с фоном волны в тёмной теме");
    let (replayed, on_replay) = counter();
    app.global::<Recent>().on_play(move |id| {
        if id == "older-test" { on_replay(); }
    });
    tap(&app, 120., 368.);
    assert_eq!(replayed.get(), 1, "Трек можно открыть из истории сбоку");
    let played = play.get();
    tap(&app, 600., 723.);
    assert_eq!(play.get(), played + 1, "На волне работает обычный нижний плеер");
    let wave_frame = app.window().take_snapshot().unwrap();
    std::thread::sleep(Duration::from_millis(170));
    platform::update_timers_and_animations();
    let next_frame = app.window().take_snapshot().unwrap();
    assert!(wave_frame.as_bytes() != next_frame.as_bytes(), "Индикатор волны движется во время игры");
    palette.set_system_motion(false);
    let wave_frame = app.window().take_snapshot().unwrap();
    std::thread::sleep(Duration::from_millis(170));
    platform::update_timers_and_animations();
    let next_frame = app.window().take_snapshot().unwrap();
    assert!(wave_frame.as_bytes() == next_frame.as_bytes(), "Системное отключение движения останавливает эффекты");
    tap(&app, 600., 756.);
    assert!((seek.get() - 0.5).abs() < 0.02, "Перемотка в нижнем плеере");
    assert!(!now.get_player_open(), "Перемотка не раскрывает полный плеер");
    let skipped = next.get();
    swipe(&app, 530., 756., 136., 0.);
    assert!((seek.get() - 0.76).abs() < 0.02, "Перетаскивание меняет позицию");
    assert_eq!(next.get(), skipped, "Перемотка не переключает трек");
    let scroll = |x, y, delta_y| {
        let position = slint::LogicalPosition::new(x, y);
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0., delta_y });
    };
    now.set_progress(0.5);
    scroll(600., 756., 60.);
    scroll(600., 756., 60.);
    platform::update_timers_and_animations();
    std::thread::sleep(Duration::from_millis(170));
    platform::update_timers_and_animations();
    assert!((seek.get() - (0.5 + 10. / 243.)).abs() < 0.008, "Быстрая прокрутка суммирует шаги перемотки");
    assert_eq!(next.get(), skipped, "Колёсико не меняет трек");

    let new_seek = seek.get();
    now.set_volume(0.5);
    scroll(1094., 736., 60.);
    assert!((volume.get() - 0.55).abs() < 0.005, "Колёсико над динамиком повышает громкость");
    scroll(1148., 736., -60.);
    assert!((volume.get() - 0.5).abs() < 0.005, "Колёсико над ползунком снижает громкость");
    assert_eq!(seek.get(), new_seek, "Громкость не запускает перемотку");
    tap(&app, 1094., 736.);
    tap(&app, 1136., 667.);
    assert!((volume.get() - 0.75).abs() < 0.02, "Ползунок во всплывающей панели меняет громкость");
    tap(&app, 1094., 736.);

    palette.set_dark(false);
    snap(&app, "desktop-wave-light");
    let light = app.window().take_snapshot().unwrap();
    assert_eq!(&light.as_bytes()[20..24], &light.as_bytes()[1200..1204], "Панель совпадает с фоном волны в светлой теме");
    let pixel = |x: usize, y: usize| (y * light.width() as usize + x) * 4;
    for (x, y) in [(7, 9), (234, 84), (847, 75), (813, 710)] {
        let i = pixel(x, y);
        assert!(light.as_bytes()[i..i + 3].iter().all(|c| *c > 215),
            "Светлая тема применяется к боковой панели, фону, подборкам и плееру, точка ({x}, {y})");
    }
    palette.set_dark(true);
    let (selected, choose_station) = counter();
    app.on_play_wheel(move |index| { if index == 1 { choose_station(); } });
    tap(&app, 1085., 173.);
    assert_eq!(selected.get(), 1, "Выбор подборки мышью");
    tap(&app, 536., 305.);
    assert!(now.get_player_open(), "Обложка раскрывает плеер");
    now.set_player_open(false);
    app.window().set_size(slint::PhysicalSize::new(1920, 1080));
    snap(&app, "desktop-wave-full-hd");
    let full = app.window().take_snapshot().unwrap();
    let pixel = |x: usize, y: usize| (y * full.width() as usize + x) * 4;
    let background = pixel(235, 120);
    for (x, y) in [(280, 120), (1880, 935)] {
        let i = pixel(x, y);
        assert!(full.as_bytes()[i..i + 3] != full.as_bytes()[background..background + 3],
            "Панели заполняют широкий экран по ширине и высоте, точка ({x}, {y})");
    }
    app.window().set_size(slint::PhysicalSize::new(740, 650));
    snap(&app, "desktop-wave-compact");
    scroll(450., 420., -260.);
    tap(&app, 550., 310.);
    assert_eq!(selected.get(), 2, "В узком окне подборки доступны после прокрутки");
    app.window().set_size(slint::PhysicalSize::new(1200, 780));
    app.set_wheel(slint::ModelRc::default());
    app.set_wheel_state(2);
    now.set_has_track(false);
    now.set_pill("".into());
    snap(&app, "desktop-wave-idle");
    let (reloaded, reload) = counter();
    app.on_reload_wheel(reload);
    tap(&app, 900., 190.);
    assert_eq!(reloaded.get(), 1, "Можно повторить загрузку подборок");

    println!("Все проверки пройдены");
}

fn mix_for_desktop() -> PBlock {
    PBlock {
        kind: 7,
        text: "wave".into(),
        title: "Персональный микс".into(),
        subtitle: "Моя волна".into(),
        bg: slint::Color::from_rgb_u8(95, 64, 174),
        ..Default::default()
    }
}
