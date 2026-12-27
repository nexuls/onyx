//! With answers as `ffprobe` gives them.

use super::*;

fn film(streams: &str, rest: &str) -> Option<Film> {
    read(format!("{{ \"streams\": [{streams}] {rest} }}").as_bytes())
}

const SOUND: &str = r#"{ "index": 1, "codec_type": "audio", "codec_name": "aac",
    "tags": { "language": "und" } }"#;

#[test]
fn a_film_from_a_phone_stands_upright() {
    let picture = r#"{ "index": 0, "codec_type": "video", "codec_name": "hevc",
        "width": 1920, "height": 1080, "avg_frame_rate": "30000/1001",
        "r_frame_rate": "90000/1", "side_data_list": [{ "rotation": -90 }] }"#;
    let rest = r#", "format": { "duration": "12.5", "tags": { "TITLE": " Sea " } }"#;
    let film = film(&format!("{picture}, {SOUND}"), rest).unwrap();
    let vision = film.vision.unwrap();
    assert_eq!(Some(vision.size), Size::new(1080, 1920));
    assert_eq!(vision.rate, Rate::MOST);
    assert_eq!(vision.colours, Colours::High);
    assert_eq!(film.duration, Some(Duration::from_millis(12_500)));
    assert_eq!(film.title.as_deref(), Some("Sea"));
    assert_eq!(film.sounds[0].language, None);
}

#[test]
fn pixels_that_are_not_square_make_it_wider() {
    let picture = r#"{ "index": 0, "codec_type": "video", "width": 720, "height": 576,
        "sample_aspect_ratio": "64:45", "avg_frame_rate": "25/1", "r_frame_rate": "50/1" }"#;
    let vision = film(picture, "").unwrap().vision.unwrap();
    assert_eq!(Some(vision.size), Size::new(1024, 576));
    assert!((vision.rate.per_second() - 50.0).abs() < 1e-9);
    assert_eq!(vision.colours, Colours::AsTold);
}

#[test]
fn a_song_with_a_cover_is_no_film() {
    let cover = r#"{ "index": 0, "codec_type": "video", "width": 500, "height": 500,
        "disposition": { "attached_pic": 1 } }"#;
    let song = film(&format!("{cover}, {SOUND}"), "").unwrap();
    assert_eq!((song.vision, song.sounds.len()), (None, 1));
    assert_eq!(song.cover.map(|it| it.size), Size::new(500, 500));
    assert_eq!(film(cover, ""), None);
    assert_eq!(read(b"no film at all"), None);
}

#[test]
fn subtitles_are_words_or_pictures() {
    let track = |codec: &str| {
        format!(r#"{{ "index": 2, "codec_type": "subtitle", "codec_name": "{codec}" }}"#)
    };
    let all = ["mov_text", "hdmv_pgs_subtitle", "dvb_teletext"].map(track);
    let film = film(&format!("{SOUND}, {}", all.join(",")), "").unwrap();
    let scripts: Vec<_> = film.subtitles.iter().map(|it| it.script).collect();
    assert_eq!(scripts, [Script::Words, Script::Pictures]);
}

#[test]
fn chapters_come_in_their_order() {
    let rest = r#", "format": { "duration": "100" }, "chapters": [
        { "start_time": "50.0", "tags": { "title": "Two" } },
        { "start_time": "0.0" }, { "start_time": "120.0" }, { "start_time": "-3" } ]"#;
    let film = film(SOUND, rest).unwrap();
    let titles: Vec<_> = film.chapters.iter().map(|it| it.title.as_deref()).collect();
    assert_eq!(titles, [None, Some("Two")]);
    let at = |seconds| film.chapter_at(Duration::from_secs(seconds));
    assert_eq!(at(49), Some(&film.chapters[0]));
    assert_eq!(at(50), Some(&film.chapters[1]));
}

#[test]
fn films_for_brighter_screens_are_recognised() {
    for (name, colours) in [
        ("smpte2084", Colours::Pq),
        ("arib-std-b67", Colours::Hlg),
        ("bt709", Colours::AsTold),
    ] {
        let picture = format!(
            r#"{{ "index": 0, "codec_type": "video", "width": 3840, "height": 2160,
            "color_space": "bt2020nc", "color_transfer": "{name}" }}"#
        );
        let vision = film(&picture, "").unwrap().vision.unwrap();
        assert_eq!(vision.colours, colours);
    }
}
