//! Runtime regressions: real DLLs, paused redraw, live transport and bounds.
use crate::{
    configure,
    mpv::Mpv,
    player::{self, State},
};
use cineplayer_core::stereo::{Delivery, Layout, Output, Quality};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn pump(m: &mut Mpv, seconds: f64) {
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    while Instant::now() < end {
        m.wait(0.01);
    }
}
fn engine(root: &Path) -> Mpv {
    let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
    configure(&m, true, root).unwrap();
    m.option("autofit", "960x540").unwrap();
    m.option("hwdec", "no").unwrap();
    m.init().unwrap();
    m
}
fn load(m: &mut Mpv, s: &mut State, root: &Path, name: &str) {
    player::load(
        m,
        s,
        root.join("verificacion/muestras")
            .join(name)
            .to_str()
            .unwrap(),
        None,
    )
    .unwrap();
    let end = Instant::now() + Duration::from_secs(12);
    loop {
        if m.wait(0.02).id == 8 {
            break;
        }
        assert!(Instant::now() < end);
    }
    s.pending_load = false;
    m.set("pause", "yes").unwrap();
    m.seek(0.5, true).unwrap();
    pump(m, 0.2);
}
fn identity(m: &Mpv) -> Vec<Option<String>> {
    [
        "path",
        "aid",
        "sid",
        "vf",
        "glsl-shaders",
        "current-vo",
        "pause",
        "video-params/w",
        "video-params/h",
        "audio-delay",
        "sub-delay",
    ]
    .iter()
    .map(|p| m.get(p))
    .collect()
}
#[test]
fn paused_parallax_changes_pixels_without_reloading_or_shader_variants() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    load(&mut m, &mut s, root, "depth-qa-pgs.mkv");
    m.set("sid", "1").unwrap();
    for (layout, delivery, output) in [
        (Layout::FullSbs, Delivery::Native, Output::Original),
        (Layout::HalfSbs, Delivery::Native, Output::Original),
        (Layout::FullOu, Delivery::Native, Output::Original),
        (Layout::HalfOu, Delivery::Native, Output::Original),
        (Layout::FullSbs, Delivery::Anamorphic, Output::Original),
        (Layout::HalfOu, Delivery::Anamorphic, Output::Original),
        (Layout::FullSbs, Delivery::FramePack, Output::Original),
        (Layout::HalfOu, Delivery::FramePack, Output::Original),
        (Layout::FullSbs, Delivery::Native, Output::Anaglyph),
        (Layout::HalfOu, Delivery::Native, Output::Anaglyph),
    ] {
        s.prefs.layout = layout;
        s.prefs.delivery = delivery;
        s.prefs.output = output;
        s.prefs.aspect = Some(16.0 / 9.0);
        s.applied = None;
        player::apply(&m, &mut s).unwrap();
        player::set_parallax(&m, &mut s, 0.0).unwrap();
        pump(&mut m, 0.15);
        let before = identity(&m);
        let generation = s.generation;
        let time = m.get("time-pos");
        let zero = m.screenshot_pixels_kind("window").unwrap().2;
        player::set_parallax(&m, &mut s, 0.02).unwrap();
        pump(&mut m, 0.12);
        let plus = m.screenshot_pixels_kind("window").unwrap().2;
        assert_ne!(
            plus, zero,
            "No paused redraw: {layout:?}/{delivery:?}/{output:?}"
        );
        player::set_parallax(&m, &mut s, -0.02).unwrap();
        pump(&mut m, 0.12);
        let minus = m.screenshot_pixels_kind("window").unwrap().2;
        assert_ne!(minus, plus, "Wrong signed parallax");
        player::set_parallax(&m, &mut s, 0.0).unwrap();
        pump(&mut m, 0.12);
        assert_eq!(
            m.screenshot_pixels_kind("window").unwrap().2,
            zero,
            "Zero did not restore pixels"
        );
        assert_eq!(identity(&m), before);
        assert_eq!(s.generation, generation);
        assert_eq!(m.get("time-pos"), time);
        println!(
            "Paused {layout:?}/{delivery:?}/{output:?}: +/−/zero, stable transport and shader"
        );
    }
    assert!(player::set_parallax(&m, &mut s, f32::NAN).is_err());
    assert!(player::set_parallax(&m, &mut s, 0.03).is_err());
    s.new_open();
    assert_eq!(s.parallax, 0.0);
}
#[test]
fn rapid_live_updates_preserve_tracks_clock_and_bounded_state() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    load(&mut m, &mut s, root, "quality-pistas-qa.mkv");
    s.prefs.layout = Layout::HalfSbs;
    s.prefs.output = Output::Anaglyph;
    m.set("sid", "no").unwrap();
    player::apply(&m, &mut s).unwrap();
    player::set_parallax(&m, &mut s, 0.0).unwrap();
    m.set("pause", "no").unwrap();
    pump(&mut m, 0.15);
    let before = identity(&m);
    let generation = s.generation;
    let start = m.get("time-pos").unwrap().parse::<f64>().unwrap();
    let mut ms = Vec::new();
    for i in 0..160 {
        let value = ((i * 17 % 41) as f32 - 20.0) / 1000.0;
        let now = Instant::now();
        player::set_parallax(&m, &mut s, value).unwrap();
        ms.push(now.elapsed().as_secs_f64() * 1000.0);
        pump(&mut m, 0.01);
    }
    assert_eq!(identity(&m), before);
    assert_eq!(s.generation, generation);
    let end = m.get("time-pos").unwrap().parse::<f64>().unwrap();
    assert!(end > start + 0.5, "Clock stalled");
    ms.sort_by(f64::total_cmp);
    println!(
        "160 live updates: median={:.3}ms p99={:.3}ms max={:.3}ms; clock {start:.3}->{end:.3}; drops={:?}",
        ms[80],
        ms[158],
        ms[159],
        m.get("frame-drop-count")
    );
    m.set("pause", "yes").unwrap();
    s.prefs.quality = Quality::Compatibility;
    s.applied = None;
    player::apply(&m, &mut s).unwrap();
    assert!(!player::parallax_supported(&m, &s));
    assert!(player::set_parallax(&m, &mut s, 0.01).is_err());
    assert_eq!(s.prefs.quality, Quality::Compatibility);
    assert_eq!(
        m.get("cine-video-parallax")
            .unwrap()
            .parse::<f64>()
            .unwrap(),
        0.0
    );
    load(&mut m, &mut s, root, "depth-qa-pgs.mkv");
    assert_eq!(s.parallax, 0.0);
}

#[test]
fn slider_and_back_keep_the_editor_live_in_each_output_projection() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    load(&mut m, &mut s, root, "depth-qa-pgs.mkv");
    m.set("sid", "1").unwrap();
    m.command(&[
        "load-script",
        root.join("verificacion/tests/stereo_popup.lua")
            .to_str()
            .unwrap(),
    ])
    .unwrap();
    pump(&mut m, 0.2);
    m.set("user-data/enigmax-toolbar-popup", "yes").unwrap();
    let mut controls = crate::controls::Controls::default();
    controls.ready();
    for (layout, delivery, output) in [
        (Layout::FullSbs, Delivery::Native, Output::Original),
        (Layout::HalfSbs, Delivery::Anamorphic, Output::Original),
        (Layout::HalfOu, Delivery::Native, Output::Original),
        (Layout::FullSbs, Delivery::FramePack, Output::Original),
        (Layout::FullSbs, Delivery::Native, Output::Anaglyph),
    ] {
        s.prefs.layout = layout;
        s.prefs.delivery = delivery;
        s.prefs.output = output;
        s.applied = None;
        player::apply(&m, &mut s).unwrap();
        controls.sync(&m, &s).unwrap();
        pump(&mut m, 0.15);
        let source = m.get("path");
        let generation = s.generation;
        let plan = serde_json::json!({"sequence":[16040,16000,16020,"@back-button",1550,16030,16020,"@escape"],"delay":0.06,"eye":1,"case":format!("{layout:?}/{delivery:?}/{output:?}")});
        m.set("user-data/enigmax-popup-test", &plan.to_string())
            .unwrap();
        player::action(&m, &mut s, 1550).unwrap();
        assert_eq!(s.parallax, 0.0);
        assert_eq!(s.generation, generation);
        assert_eq!(m.get("path"), source);
        assert_eq!(
            m.user_data("user-data/enigmax-popup-state").as_deref(),
            Some("")
        );
        assert_eq!(m.user_data("user-data/enigmax-popup-test-error"), None);
        pump(&mut m, 0.15); // allow Lua's close observer before reusing its client name
        println!(
            "{layout:?}/{delivery:?}/{output:?}: slider extremes, zero, Back and reopen from second eye"
        );
    }
    let entries = player::stereo_menu(&m, &s).unwrap().entries().unwrap();
    assert!(entries.iter().any(|e| e.id == 1550));
    assert!(!entries.iter().any(|e| e.label == "Avanzado"));
    assert!(entries.iter().any(|e| e.id == 1062));
}
#[test]
fn source_dimensions_remain_uhd_in_smaller_windows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for size in ["640x360", "1280x720"] {
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("autofit", size).unwrap();
        m.init().unwrap();
        let mut s = State::new(temp.path(), true);
        load(&mut m, &mut s, root, "quality-uhd_hdr10.mkv");
        m.set("geometry", size).unwrap();
        s.prefs.layout = Layout::Mono;
        s.prefs.quality = Quality::High;
        player::apply(&m, &mut s).unwrap();
        pump(&mut m, 0.35);
        println!(
            "{size} {:?}",
            [
                "video-dec-params/w",
                "video-dec-params/h",
                "video-out-params/w",
                "video-out-params/h",
                "video-dec-params/gamma",
                "osd-width",
                "osd-height",
                "hwdec-current",
                "scale",
                "dscale"
            ]
            .map(|k| (k, m.get(k)))
        );
        assert_eq!(
            format!(
                "{}x{}",
                m.get("osd-width").unwrap(),
                m.get("osd-height").unwrap()
            ),
            size
        );
        for field in ["video-dec-params", "video-out-params"] {
            assert_eq!(m.get(&format!("{field}/w")).as_deref(), Some("3840"));
            assert_eq!(m.get(&format!("{field}/h")).as_deref(), Some("2160"));
        }
    }
}

#[test]
fn zoom_live_eyes_and_reset() {
    use crate::zoom::{self, Zoom};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    for (file, layout, delivery, output) in [
        (
            "quality-uhd_hdr10.mkv",
            Layout::Mono,
            Delivery::Native,
            Output::Original,
        ),
        (
            "quality-fullsbs.mkv",
            Layout::FullSbs,
            Delivery::Native,
            Output::Original,
        ),
        (
            "quality-fullou.mkv",
            Layout::FullOu,
            Delivery::Native,
            Output::Original,
        ),
        (
            "quality-hsbs.mkv",
            Layout::HalfSbs,
            Delivery::Native,
            Output::Original,
        ),
        (
            "quality-hou.mkv",
            Layout::HalfOu,
            Delivery::Native,
            Output::Original,
        ),
        (
            "quality-hou.mkv",
            Layout::HalfOu,
            Delivery::Anamorphic,
            Output::Original,
        ),
        (
            "quality-ass3d-fullsbs.mkv",
            Layout::FullSbs,
            Delivery::Anamorphic,
            Output::Original,
        ),
        (
            "quality-fullsbs.mkv",
            Layout::FullSbs,
            Delivery::FramePack,
            Output::Original,
        ),
        (
            "quality-fullsbs.mkv",
            Layout::FullSbs,
            Delivery::Native,
            Output::Left,
        ),
        (
            "quality-hou.mkv",
            Layout::HalfOu,
            Delivery::Native,
            Output::Anaglyph,
        ),
    ] {
        s.new_open();
        load(&mut m, &mut s, root, file);
        m.set("geometry", "960x540").unwrap();
        s.prefs.layout = layout;
        s.prefs.output = output;
        s.prefs.delivery = delivery;
        m.set("sid", if file.contains("ass3d") { "1" } else { "no" })
            .unwrap();
        if file.contains("ass3d") {
            s.prefs.ass_mode = cineplayer_core::ass3d::Mode::Sbs;
            crate::subtitles::refresh(&m, &mut s);
        }
        s.applied = None;
        player::apply(&m, &mut s).unwrap();
        pump(&mut m, 0.25);
        if file.contains("ass3d") {
            m.seek(1.0, true).unwrap();
            pump(&mut m, 0.25);
            println!("sub: {:?} {:?}", m.get("sub-text"), m.get("current-vo"));
        }
        let initial = m.screenshot_pixels_kind("window").unwrap().2;
        let source = m.get("video-dec-params/w");
        let pos = m.get("time-pos");
        let tracks = [m.get("aid"), m.get("sid")];
        let generation = s.generation;
        let mut previous = initial.clone();
        for z in [
            Zoom::Manual(120),
            Zoom::Manual(150),
            Zoom::Manual(200),
            Zoom::Original,
        ] {
            zoom::set(&m, &mut s, z).unwrap();
            pump(&mut m, 0.18);
            let pixels = m.screenshot_pixels_kind("window").unwrap().2;
            let diff =
                |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(x, y)| x.abs_diff(**y) > 8).count();
            if file.contains("ass3d") {
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] > 50)
                        .count()
                        > 150
                );
            }
            let changed = diff(&pixels, &previous);
            let residual = diff(&pixels, &initial);
            println!(
                "{file} {delivery:?} {output:?} {z:?}: {changed} changed, {residual} residual, {:?} {:?}",
                m.get("glsl-shader-opts"),
                m.get("osd-dimensions")
            );
            if !file.contains("ass3d") {
                assert!(changed > 1000);
            } else {
                println!(
                    "lit: {} -> {}",
                    initial
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] > 50)
                        .count(),
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] > 50)
                        .count()
                );
            }
            if z == Zoom::Original {
                assert!(residual < initial.len() / 100);
            }
            assert_eq!(source, m.get("video-dec-params/w"));
            assert_eq!(tracks, [m.get("aid"), m.get("sid")]);
            assert_eq!(pos, m.get("time-pos"));
            assert_eq!(generation, s.generation);
            previous = pixels;
        }
        zoom::action(&m, &mut s, 27).unwrap();
        pump(&mut m, 0.1);
        zoom::action(&m, &mut s, 29).unwrap();
    }
}
#[test]
fn zoom_subtitle_visibility() {
    use crate::zoom::{self, Zoom};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    load(&mut m, &mut s, root, "depth-qa-pgs.mkv");
    m.set("geometry", "960x540").unwrap();
    m.seek(1.0, true).unwrap();
    pump(&mut m, 0.2);
    for ext in ["pgs", "srt", "ass"] {
        if ext != "pgs" {
            m.command(&[
                "sub-add",
                root.join(format!("verificacion/muestras/depth-qa.{ext}"))
                    .to_str()
                    .unwrap(),
                "select",
            ])
            .unwrap();
        }
        let track = if ext == "pgs" {
            "1".into()
        } else {
            m.get("sid").unwrap()
        };
        for (layout, output) in [
            (Layout::Mono, Output::Left),
            (Layout::HalfSbs, Output::Original),
            (Layout::HalfSbs, Output::Anaglyph),
        ] {
            s.prefs.layout = layout;
            s.prefs.output = output;
            m.set("sid", &track).unwrap();
            s.features.invalidate();
            s.features.apply(&m, 0).unwrap();
            s.applied = None;
            player::apply(&m, &mut s).unwrap();
            pump(&mut m, 0.25);
            m.command(&["seek", "1", "absolute+exact"]).unwrap();
            pump(&mut m, 0.3);
            for z in [Zoom::Original, Zoom::Manual(200), Zoom::Original] {
                zoom::set(&m, &mut s, z).unwrap();
                pump(&mut m, 0.2);
                let shot = m.screenshot_pixels_kind("window").unwrap().2;
                let lit = shot
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[0] > 50 || p[1] > 50 || p[2] > 50)
                    .count();
                println!("{ext} {output:?} {z:?}: {lit}");
                assert!(lit > 25);
            }
        }
    }
}

#[test]
fn zoom_fill_resize_slider_and_next_file() {
    use crate::zoom::{self, Zoom};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    let mut s = State::new(temp.path(), true);
    load(&mut m, &mut s, root, "quality-fullsbs.mkv");
    s.prefs.layout = Layout::Mono;
    s.prefs.output = Output::Original;
    s.prefs.aspect = Some(2.39);
    m.set("geometry", "960x540").unwrap();
    m.set("sid", "no").unwrap();
    player::apply(&m, &mut s).unwrap();
    pump(&mut m, 0.2);
    zoom::action(&m, &mut s, 27).unwrap();
    for size in ["960x540", "800x600"] {
        m.set("geometry", size).unwrap();
        pump(&mut m, 0.25);
        zoom::refresh(&m, &s).unwrap();
        pump(&mut m, 0.15);
        let dim: serde_json::Value =
            serde_json::from_str(&m.get("osd-dimensions").unwrap()).unwrap();
        println!("fill {size} {dim}");
        assert!(
            dim["mt"].as_i64().unwrap() <= 0
                && dim["mb"].as_i64().unwrap() <= 0
                && dim["ml"].as_i64().unwrap() < 0
        );
    }
    zoom::action(&m, &mut s, 26).unwrap();
    m.command(&[
        "load-script",
        root.join("verificacion/tests/stereo_popup.lua")
            .to_str()
            .unwrap(),
    ])
    .unwrap();
    pump(&mut m, 0.2);
    m.set("user-data/enigmax-toolbar-popup", "yes").unwrap();
    let plan = serde_json::json!({"sequence":[18200,18100,18150,"@escape"],"delay":0.08,"eye":0,"case":"zoom"});
    m.set("user-data/enigmax-popup-test", &plan.to_string())
        .unwrap();
    zoom::action(&m, &mut s, 28).unwrap();
    assert!(matches!(s.zoom, Zoom::Manual(149..=151)));
    let pos = m.get("time-pos").unwrap().parse::<f64>().unwrap();
    let generation = s.generation;
    m.set("pause", "no").unwrap();
    for p in (101..=200).step_by(3) {
        zoom::set(&m, &mut s, Zoom::Manual(p)).unwrap();
        pump(&mut m, 0.015);
    }
    assert_eq!(s.generation, generation);
    assert!(m.get("time-pos").unwrap().parse::<f64>().unwrap() > pos);
    s.new_open();
    load(&mut m, &mut s, root, "quality-pistas-qa.mkv");
    assert_eq!(s.zoom, Zoom::Original);
    assert_eq!(m.get("video-zoom").unwrap().parse::<f64>().unwrap(), 0.);
}

#[test]
#[ignore = "requires CINE_ZOOM_FIXTURES with synthetic letter, pillar, sbs and ou clips"]
fn zoom_bars_and_input() {
    use crate::{bind, zoom};
    let samples = std::env::var_os("CINE_ZOOM_FIXTURES").expect("missing zoom samples");
    use cineplayer_core::stereo::Delivery;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = tempfile::tempdir().unwrap();
    let mut m = Mpv::new(&dir.join("libmpv-2.dll")).unwrap();
    configure(&m, true, dir).unwrap();
    m.init().unwrap();
    bind(&m).unwrap();
    let mut s = State::new(tmp.path(), true);
    fn wait(m: &mut Mpv) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(330) {
            m.wait(0.01);
        }
    }
    for (file, layout, delivery) in [
        ("letter", Layout::Mono, Delivery::Native),
        ("pillar", Layout::Mono, Delivery::Native),
        ("sbs", Layout::FullSbs, Delivery::Anamorphic),
        ("sbs", Layout::FullSbs, Delivery::Native),
        ("ou", Layout::FullOu, Delivery::Anamorphic),
        ("ou", Layout::FullOu, Delivery::Native),
    ] {
        s.new_open();
        player::load(
            &m,
            &mut s,
            &format!("{}/{file}.mkv", Path::new(&samples).display()),
            None,
        )
        .unwrap();
        let start = Instant::now();
        while m.wait(0.02).id != 8 {
            assert!(start.elapsed() < Duration::from_secs(10));
        }
        s.pending_load = false;
        s.prefs.layout = layout;
        s.prefs.output = Output::Original;
        s.prefs.delivery = delivery;
        m.set("geometry", "960x540").unwrap();
        m.set("pause", "yes").unwrap();
        wait(&mut m);
        s.applied = None;
        player::apply(&m, &mut s).unwrap();
        wait(&mut m);
        if file == "letter" {
            for key in ["Alt+KP_ADD", "KP9", "Ctrl+KP6", "e", "Alt+BS"] {
                m.command(&["keypress", key]).unwrap();
                let start = Instant::now();
                loop {
                    assert!(start.elapsed() < Duration::from_secs(3), "{key}");
                    let e = m.wait(0.02);
                    if e.id != 16 || e.data.is_null() {
                        continue;
                    }
                    let a = zoom_message(e);
                    if a[0] == "zoom" {
                        zoom::input(&m, &mut s, &a).unwrap();
                        break;
                    }
                }
                println!("{key} {:?} {:?}", s.zoom, s.zoom_pan);
                match key {
                    "Ctrl+KP6" => assert!(s.zoom_pan[0] > 0.),
                    "Alt+BS" => assert!(!s.zoom.active()),
                    _ => assert!(s.zoom.active()),
                }
            }
            for k in ["video-pan-x", "video-zoom", "panscan", "video-align-y"] {
                m.set(k, "0.1").unwrap();
            }
            zoom::action(&m, &mut s, 29).unwrap();
            for k in ["video-pan-x", "video-zoom", "panscan", "video-align-y"] {
                assert_eq!(m.get(k).unwrap().parse::<f64>().unwrap(), 0.);
            }
        }
        for id in [26, 27, 27, 29, 28, 27, 29] {
            let t = Instant::now();
            if id == 28 {
                zoom::set(&m, &mut s, zoom::Zoom::Manual(160)).unwrap();
            } else {
                zoom::action(&m, &mut s, id).unwrap();
            }
            let ms = t.elapsed().as_millis();
            wait(&mut m);
            let (w, h, pix) = m.screenshot_pixels_kind("window").unwrap();
            let active = |x: usize, y: usize| {
                let i = (y * w + x) * 4;
                pix[i..i + 3].iter().copied().max().unwrap() > 60
            };
            let black = pix
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[..3].iter().all(|v| *v <= 60))
                .count();
            let top = (0..h).take_while(|y| !active(w / 4, *y)).count();
            let left = (0..w).take_while(|x| !active(*x, h / 4)).count();
            let sample = |x: usize, y: usize| pix[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
            println!(
                "{file} {delivery:?} {id} {:?} {ms}ms {w}x{h} top={top} left={left} dark={:.1}% colors={:?}/{:?} opts={:?}",
                s.zoom,
                100. * black as f64 / (w * h) as f64,
                sample(w / 4, h / 4),
                sample(w * 3 / 4, h * 3 / 4),
                m.get("glsl-shader-opts")
            );
            if id == 27 {
                assert!(top <= 2 && left <= 2 && black < w * h / 50);
                if layout != Layout::Mono {
                    assert_ne!(sample(w / 4, h / 4), sample(w * 3 / 4, h * 3 / 4));
                }
            }
        }
    }
}

fn zoom_message(e: &crate::mpv::Event) -> Vec<String> {
    let msg = unsafe { &*e.data.cast::<crate::mpv::ClientMessage>() };
    assert!(msg.count > 0 && !msg.args.is_null());
    unsafe { std::slice::from_raw_parts(msg.args, msg.count as usize) }
        .iter()
        .map(|p| {
            unsafe { std::ffi::CStr::from_ptr(*p) }
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>()
}
#[test]
fn zoom_mouse_drag_and_single_click() {
    use crate::zoom;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = tempfile::tempdir().unwrap();
    let mut m = engine(root);
    crate::bind(&m).unwrap();
    let mut s = State::new(tmp.path(), true);
    load(&mut m, &mut s, root, "quality-fullsbs.mkv");
    s.prefs.layout = Layout::Mono;
    s.prefs.output = Output::Original;
    s.prefs.aspect = Some(16. / 9.);
    m.set("geometry", "960x540").unwrap();
    player::apply(&m, &mut s).unwrap();
    pump(&mut m, 0.3);
    zoom::set(&m, &mut s, zoom::Zoom::Manual(150)).unwrap();
    pump(&mut m, 0.3);
    for (drag, delay) in [(true, 90), (false, 90), (true, 0), (false, 0)] {
        let previous = s.zoom_pan;
        m.command(&["mouse", "340", "220"]).unwrap();
        pump(&mut m, 0.1);
        m.command(&["keydown", "MBTN_LEFT"]).unwrap();
        std::thread::sleep(Duration::from_millis(delay));
        if drag {
            m.command(&["mouse", "480", "260"]).unwrap();
        }
        std::thread::sleep(Duration::from_millis(delay));
        m.command(&["keyup", "MBTN_LEFT"]).unwrap();
        let mut pause = 0;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(650) {
            let e = m.wait(0.02);
            if e.id != 16 || e.data.is_null() {
                continue;
            }
            let a = zoom_message(e);
            match a[0].as_str() {
                "zoom" => zoom::input(&m, &mut s, &a).unwrap(),
                "toggle-pause" => pause += 1,
                _ => {}
            }
        }
        println!("drag={drag} pan={:?} pause={pause}", s.zoom_pan);
        assert_eq!(pause, usize::from(!drag));
        assert_eq!(s.zoom_pan != previous, drag);
        assert!(s.zoom_pan[0] > 0.05 && s.zoom_pan[1] > 0.02);
    }
}
