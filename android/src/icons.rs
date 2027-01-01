//! Встроенная графика на случай недоступности спрайта и отдельных иконок.
use crate::Icons;

/// Иконки, для которых в спрайте веб-версии нет похожих.
const OWN_ICONS: &[(&str, &str)] = &[
    (
        "ui_kit_ic_profile_24",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="8" r="4"/><path d="M4.5 20c1.4-3.3 4.2-5 7.5-5s6.1 1.7 7.5 5"/></svg>"##,
    ),
    (
        "ic_logout_24",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 4H6.5A2.5 2.5 0 0 0 4 6.5v11A2.5 2.5 0 0 0 6.5 20H10"/><path d="M15 8l4 4-4 4M19 12H9"/></svg>"##,
    ),
];

fn fallback(name: &str) -> Option<slint::Image> {
    let path = match name {
        "ic_play_32" | "ui_kit_ic_play_24" => "M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z",
        "ic_pause_32" => "M5 4H9V20H5Z M15 4H19V20H15Z",
        "ic_like_unactive_24" | "ic_like_active_24" => "M12 21L4 13C-3 5 7 -1 12 6C17 -1 27 5 20 13Z",
        "ic_dislike_24" => "M9 4C3 1 -1 8 4 13L12 21L20 13C25 8 21 1 15 4L11 10L15 12L12 16",
        "ic_search_24" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15L21 21",
        "ic_android_my_wibe" => "M2 10V14M7 6V18M12 2V22M17 8V16M22 10V14",
        "ic_landing_default" => "M3 10L12 3L21 10V21H15V14H9V21H3Z",
        "ic_android_concerts_light_theme_default" => "M2 6H22V10A2 2 0 0 0 22 14V18H2V14A2 2 0 0 0 2 10Z M15 7V9M15 11V13M15 15V17",
        "ic_android_my_music_test_default" => "M3 4V20M8 4V20M13 5L18 4L21 19L16 20Z",
        "ic_arrow_mid_down_24" => "M5 9L12 16L19 9",
        "ui_kit_ic_list_24" | "ic_playlist_24" => "M3 5H21M3 12H12M3 19H12M16 11L22 15L16 19Z",
        "ic_share_new_24" => {
            "M8 11L16 6M8 13L16 18M8 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0M22 5a3 3 0 1 1-6 0 3 3 0 1 1 6 0M22 19a3 3 0 1 1-6 0 3 3 0 1 1 6 0"
        }
        "ic_more_24" => "M4 12h.2M12 12h.2M20 12h.2",
        "ic_repeat_default_40" => "M3 11V9Q3 6 6 6H20L17 3M20 6L17 9M21 13V15Q21 18 18 18H4L7 21M4 18L7 15",
        "ic_repeat_active_1_40" => "M3 11Q3 5 7 5H20L17 2M21 13Q21 19 17 19H4L7 22M10 11L13 9V15",
        "ic_shuffle_default_40" | "ic_shuffle_active_40" => {
            "M3 6C11 6 13 18 21 18L18 15M21 18L18 21M3 18Q7 18 10 14M14 10Q18 6 21 6L18 3M21 6L18 9"
        }
        "ic_lyrics_default_40" | "ic_tracklyrics_24" => "M3 4H21V17H11L6 21V17H3Z M7 9H17M7 13H14",
        "ui_kit_ic_download_24" => "M12 3V16M7 11L12 16L17 11M4 20H20",
        "ic_timer_24" => "M21 13a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 8V13L16 15M9 1H15",
        "ui_kit_ic_filter_24" | "ic_sort_24" => "M3 6H21M3 12H21M3 18H21M8 4V8M15 10V14M10 16V20",
        "ui_kit_ic_circle_attention_outline_16" => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 11V17M12 7V7.2",
        "ui_kit_ic_add_24" => "M3 12H21M12 3V21",
        "ui_kit_ic_full_screen_24" => "M3 9V3H9M15 3H21V9M21 15V21H15M9 21H3V15",
        "ic_arrow_right_small" => "M9 5L16 12L9 19",
        "ui_kit_ic_done_24" => "M4 12L10 18L20 6",
        "ui_kit_ic_open_new_24" => "M10 4H4V20H20V14M14 3H21V10M21 3L10 14",
        _ => {
            let svg = OWN_ICONS.iter().find(|(id, _)| *id == name)?.1;
            return slint::Image::load_from_svg_data(svg.as_bytes()).ok();
        }
    };
    let style = match name {
        "ic_play_32" | "ui_kit_ic_play_24" | "ic_pause_32" | "ic_like_active_24" => "fill='white'",
        "ic_more_24" => "stroke='white' stroke-width='4'",
        _ => "fill='none' stroke='white' stroke-width='2'",
    };
    let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path {style} stroke-linecap='round' stroke-linejoin='round' d='{path}'/></svg>");
    slint::Image::load_from_svg_data(svg.as_bytes()).ok()
}

pub fn load_icons(mut icon: impl FnMut(&str) -> Option<slint::Image>) -> Icons {
    let mut icon = |name: &str| icon(name).or_else(|| fallback(name)).unwrap_or_default();
    Icons {
        logo: icon("ic_yandex_music_logo_ru"),
        search: icon("ic_search_24"),
        play: icon("ic_play_32"),
        pause: icon("ic_pause_32"),
        like: icon("ic_like_unactive_24"),
        liked: icon("ic_like_active_24"),
        tab_wave: icon("ic_android_my_wibe"),
        tab_home: icon("ic_landing_default"),
        tab_concerts: icon("ic_android_concerts_light_theme_default"),
        tab_collection: icon("ic_android_my_music_test_default"),
        chevron_down: icon("ic_arrow_mid_down_24"),
        queue: icon("ui_kit_ic_list_24"),
        share: icon("ic_share_new_24"),
        more: icon("ic_more_24"),
        dislike: icon("ic_dislike_24"),
        repeat: icon("ic_repeat_default_40"),
        repeat_one: icon("ic_repeat_active_1_40"),
        shuffle: icon("ic_shuffle_default_40"),
        shuffle_on: icon("ic_shuffle_active_40"),
        lyrics: icon("ic_lyrics_default_40"),
        download: icon("ui_kit_ic_download_24"),
        timer: icon("ic_timer_24"),
        sound: icon("ui_kit_ic_filter_24"),
        listeners: icon("ic_listeners_16"),
        explicit: icon("ui_kit_ic_circle_attention_outline_16"),
        info: icon("ui_kit_ic_circle_attention_outline_16"),
        add: icon("ui_kit_ic_add_24"),
        fullscreen: icon("ui_kit_ic_full_screen_24"),
        arrow_right: icon("ic_arrow_right_small"),
        check: icon("ui_kit_ic_done_24"),
        sort: icon("ic_sort_24"),
        text: icon("ic_tracklyrics_24"),
        trailer: icon("ic_trailer_24"),
        play_small: icon("ui_kit_ic_play_24"),
        chart: icon("ic_chart_crown_20"),
        book: icon("ic_book_24"),
        kids: icon("ui_kit_ic_kids_24"),
        podcast: icon("ic_podcast_24"),
        clip: icon("ic_clip_24"),
        best: icon("ic_lightning_16"),
        playlist: icon("ic_playlist_24"),
        album: icon("ic_album_24"),
        profile: icon("ui_kit_ic_profile_24"),
        logout: icon("ic_logout_24"),
        open: icon("ui_kit_ic_open_new_24"),
    }
}
