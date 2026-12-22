//! Cross-type session transitions and probe readiness, using the shipped engine.
use crate::{
    configure,
    mpv::Mpv,
    player::{self, State},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn tick(m: &mut Mpv, s: &mut State) {
    let e = m.wait(0.01);
    let (id, error) = (e.id, e.error);
    assert_ne!(id, 24, "Event queue overflow");
    assert!(error >= 0, "Engine event error: {error}");
    if id == 8 {
        s.pending_load = false;
    }
    if id == 8 || id == 17 {
        player::apply(m, s).unwrap();
    }
}
fn until(m: &mut Mpv, s: &mut State, done: impl Fn(&Mpv, &State) -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    while !done(m, s) {
        tick(m, s);
        assert!(
            Instant::now() < end,
            "Session readiness timeout: vid={:?}, audio={:?}, position={:?}, duration={:?}, seeking={:?}",
            m.get("vid"),
            m.get("audio-out-params"),
            m.get("time-pos"),
            m.get("duration"),
            m.get("seeking")
        );
    }
}
fn silent_wav(path: &Path) {
    let bytes = 48000u32 * 2 * 4;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(48000u32.to_le_bytes());
    wav.extend(96000u32.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.resize(44 + bytes as usize, 0);
    std::fs::write(path, wav).unwrap();
}

#[test]
fn audio_video_replacements_do_not_reuse_stale_probe_readiness() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let temp = tempfile::tempdir().unwrap();
    let audio = temp.path().join("audio-only.wav");
    silent_wav(&audio);
    let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
    configure(&m, true, root).unwrap();
    m.option("ao", "null").unwrap();
    m.option("pause", "no").unwrap();
    m.option("autofit", "640x360").unwrap();
    m.init().unwrap();
    let mut s = State::new(temp.path(), true);
    for _ in 0..4 {
        player::load(&m, &mut s, audio.to_str().unwrap(), None).unwrap();
        assert!(
            !crate::probe_ready(&m, &s),
            "Outgoing video must not mark the new audio ready"
        );
        until(&mut m, &mut s, crate::probe_ready);
        assert!(s.applied.is_none());
        assert!(m.get("video-params/w").is_none());
        assert_eq!(
            m.get("audio-out-params/samplerate").as_deref(),
            Some("48000")
        );
        until(&mut m, &mut s, |m, _| {
            m.get("time-pos")
                .and_then(|v| v.parse::<f64>().ok())
                .is_some_and(|v| v > 0.15)
        });
        assert_eq!(m.get("audio-codec-name").as_deref(), Some("pcm_s16le"));
        player::load(
            &m,
            &mut s,
            root.join("verificacion/muestras/quality-fullsbs.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        assert!(
            !crate::probe_ready(&m, &s),
            "Outgoing audio must not mark the new video ready"
        );
        until(&mut m, &mut s, |m, s| {
            s.applied.is_some() && crate::probe_ready(m, s)
        });
        assert_eq!(m.get("video-params/w").as_deref(), Some("3840"));
        m.set("pause", "no").unwrap();
    }
    m.command(&["stop"]).unwrap();
    println!(
        "Four audio/video cycles: independent readiness, advancing audio clock and decoder metadata"
    );
}

#[test]
fn configuration_retains_unique_options_in_every_locale() {
    let temp = tempfile::tempdir().unwrap();
    let s = State::new(temp.path(), true);
    let original_language = crate::i18n::current();
    for index in 0..crate::i18n::LANGUAGES.len() {
        // Tests use thread-local language state and an isolated preference file.
        crate::i18n::save(temp.path(), index).unwrap();
        let menu = crate::configuration_menu(&s).unwrap();
        let entries = menu.entries().unwrap();
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| !matches!(e.id, 8503 | 8504)));
        let controls = entries
            .iter()
            .find(|e| e.children.iter().any(|row| row.id == 8534))
            .unwrap();
        let checked = controls
            .children
            .iter()
            .filter(|row| row.checked && matches!(row.id, 8531 | 8540..=8543))
            .map(|row| row.id)
            .collect::<Vec<_>>();
        assert_eq!(checked, [8540]);
        let labels: std::collections::BTreeSet<_> = entries
            .iter()
            .map(|e| crate::i18n::tr(&e.label).into_owned())
            .collect();
        assert_eq!(labels.len(), 3);
        assert!(labels.iter().all(|label| !label.trim().is_empty()));
        assert_eq!(entries.iter().filter(|e| e.id == 8554).count(), 1);
    }
    crate::i18n::save(temp.path(), original_language).unwrap();
}

#[test]
#[ignore = "Requires ENIGMAX_TEST_RESUME_ISO pointing to an authorized clear Blu-ray ISO"]
fn direct_disc_exact_seeks_keep_timing_and_restore_file_local_options() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = std::env::var("ENIGMAX_TEST_RESUME_ISO").unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
    configure(&m, true, root).unwrap();
    m.option("pause", "yes").unwrap();
    m.option("autofit", "640x360").unwrap();
    m.init().unwrap();
    m.register_mvc(Box::new(crate::mvc::Registry::new(
        &root.join("runtime/cine_mvc.dll"),
    )))
    .unwrap();
    let mut s = State::new(temp.path(), true);
    s.prefs.layout = cineplayer_core::stereo::Layout::Mono;
    for round in 0..3 {
        player::load(&m, &mut s, &path, None).unwrap();
        until(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("video-params/w").is_some()
        });
        assert_eq!(
            m.get("hr-seek-demuxer-offset")
                .unwrap()
                .parse::<f64>()
                .unwrap(),
            5.0
        );
        for target in [123.5, 35.25, 245.75] {
            m.command(&["seek", &target.to_string(), "absolute+exact"])
                .unwrap();
            until(&mut m, &mut s, |m, _| {
                m.get("seeking").as_deref() == Some("no")
                    && m.get("time-pos")
                        .and_then(|v| v.parse::<f64>().ok())
                        .is_some_and(|v| (v - target).abs() < 0.15)
            });
            println!(
                "Round {round}: requested {target}, actual {:?}",
                m.get("time-pos")
            );
        }
        player::load(
            &m,
            &mut s,
            root.join("verificacion/muestras/quality-fullsbs.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        until(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("video-params/w").as_deref() == Some("3840")
        });
        assert_eq!(
            m.get("hr-seek-demuxer-offset")
                .unwrap()
                .parse::<f64>()
                .unwrap(),
            0.0,
            "Disc preroll leaked into MKV"
        );
    }
}
