#![windows_subsystem = "windows"]
#[cfg(test)]
mod audio_audit;
mod cinema_dialog;
mod controls;
mod detection;
mod disc_menu;
mod display;
mod formats;
mod i18n;
mod mpv;
mod mvc;
#[cfg(test)]
mod parallax_audit;
mod playback_features;
mod player;
mod popup;
#[cfg(test)]
mod quality_audit;
#[cfg(test)]
mod render_audit;
#[cfg(test)]
mod session_audit;
#[cfg(test)]
mod stability_audit;
mod subtitle_clearance;
mod subtitles;
mod sync_probe;
mod text_import;
mod updater;
mod ux;
mod windows;
mod zoom;
use cineplayer_core::stereo::{Algorithm, Glasses, Layout, Output};
use mpv::{ClientMessage, EndFile, Mpv};
use player::{State, apply};
use std::{
    ffi::CStr,
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(test)]
const VERSION: &str = cineplayer_core::APP_VERSION;
const APP_NAME_VERSION: &str = concat!("Enigmax CinePlayer ", env!("CARGO_PKG_VERSION"));

fn configure(m: &Mpv, probe: bool, dir: &std::path::Path) -> Result<(), String> {
    for (k, v) in [
        ("config", "no"),
        ("load-scripts", "no"),
        ("osc", "no"),
        ("osd-bar", "no"),
        ("input-default-bindings", "yes"),
        ("input-vo-keyboard", "yes"),
        ("input-terminal", "no"),
        ("terminal", "no"),
        ("idle", "yes"),
        ("force-window", "immediate"),
        ("keep-open", "yes"),
        (
            "title",
            concat!(
                "Enigmax CinePlayer ",
                env!("CARGO_PKG_VERSION"),
                "${?user-data/enigmax-title: — ${user-data/enigmax-title}}"
            ),
        ),
        ("vo", "gpu-next,gpu"),
        ("gpu-api", "d3d11"),
        ("gpu-context", "d3d11"),
        ("hwdec", "auto"),
        // mpv probes safe direct methods, copy methods, then software. Preserve
        // its buffered retry logic instead of reloading the movie ourselves.
        ("hwdec-software-fallback", "3"),
        ("vd-lavc-dr", "auto"),
        ("d3d11-warp", "auto"),
        ("d3d11-exclusive-fs", "no"),
        ("target-colorspace-hint", "auto"),
        ("ao", "wasapi"),
        ("audio-channels", "auto-safe"),
        ("video-sync", "audio"),
        ("speed", "1"),
        ("interpolation", "no"),
        ("volume-max", "100"),
        ("cache", "auto"),
        ("demuxer-max-bytes", "64MiB"),
        ("demuxer-max-back-bytes", "8MiB"),
        ("autofit-larger", "90%x90%"),
        ("autofit-smaller", "640x360"),
        ("auto-window-resize", "no"),
        ("keepaspect-window", "no"),
        ("keepaspect", "yes"),
        ("drag-and-drop", "replace"),
        ("stop-screensaver", "yes"),
        ("sub-auto", "fuzzy"),
        ("screenshot-format", "png"),
    ] {
        m.option(k, v)?;
    }
    let cpus = std::thread::available_parallelism().map_or(1, usize::from);
    m.option(
        "vd-lavc-threads",
        &cineplayer_core::performance::decoder_threads(cpus).to_string(),
    )?;
    let script = dir.join("assets/enigmax_controls.lua");
    if !script.is_file() {
        return Err("Falta el módulo de controles inferiores".into());
    }
    // mpv parses scripts as a Windows path list, even for one script.
    let script = script.to_str().ok_or("Ruta Unicode inválida")?;
    m.option("scripts", &script.replace(';', r"\;"))?;
    m.option(
        "script-opts",
        &format!(
            "enigmax-client={},enigmax-nohud={}",
            m.name(),
            if probe && std::env::var_os("ENIGMAX_PROBE_WINDOW").is_some() {
                "yes"
            } else {
                "no"
            }
        ),
    )?;
    if probe {
        if let Some(path) = std::env::var_os("ENIGMAX_PROBE_LOG") {
            m.option("log-file", path.to_str().ok_or("Ruta de log inválida")?)?;
            m.option("msg-level", "all=debug")?;
        }
        m.option(
            "pause",
            if std::env::var_os("ENIGMAX_PROBE_PLAY_SECONDS").is_some() {
                "no"
            } else {
                "yes"
            },
        )?;
        if std::env::var_os("ENIGMAX_PROBE_AUDIO_REAL").is_some() {
            m.option("ao", "wasapi")?;
            m.option("volume", "0")?;
        } else {
            m.option("ao", "null")?;
        }
    }
    Ok(())
}

fn bind(m: &Mpv) -> Result<(), String> {
    zoom::bind(m)?;
    for key in [
        "z",
        "Z",
        "x",
        "Ctrl++",
        "Ctrl+-",
        "Ctrl+KP_ADD",
        "Ctrl+KP_SUBTRACT",
        "Ctrl+Shift+LEFT",
        "Ctrl+Shift+RIGHT",
    ] {
        m.command(&["keybind", key, "ignore"])?;
    }
    let name = m.name();
    for (key, action) in [
        ("m", "menu"),
        ("Ctrl+3", "stereo-menu"),
        ("MBTN_RIGHT", "menu"),
        ("Ctrl+o", "open"),
        ("Ctrl+s", "sub"),
        ("1", "original"),
        ("F1", "help"),
        ("q", "quit"),
        ("Q", "quit"),
    ] {
        m.command(&[
            "keybind",
            key,
            &format!("script-message-to {name} {action}"),
        ])?;
    }
    for (key, seek) in [
        ("LEFT", "-5"),
        ("RIGHT", "5"),
        ("UP", "60"),
        ("DOWN", "-60"),
        ("Shift+LEFT", "-1 exact"),
        ("Shift+RIGHT", "1 exact"),
        ("WHEEL_LEFT", "-10"),
        ("WHEEL_RIGHT", "10"),
    ] {
        m.command(&[
            "keybind",
            key,
            &format!("no-osd seek {seek}; script-message-to enigmax_controls show"),
        ])?;
    }
    for (key, delta) in [("9", "-2"), ("/", "-2"), ("0", "2"), ("*", "2")] {
        m.command(&[
            "keybind",
            key,
            &format!("no-osd add volume {delta}; script-message-to enigmax_controls show"),
        ])?;
    }
    Ok(())
}

fn owner(m: &Mpv) -> usize {
    m.get("window-id").and_then(|v| v.parse().ok()).unwrap_or(0)
}
fn text(m: &Mpv, s: &str) -> Result<(), String> {
    m.command(&["show-text", s, "7000"])
}
fn chapter_entries(m: &Mpv) -> Vec<(usize, f64, String)> {
    let raw = m.get("chapter-list").unwrap_or_default();
    let data: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    data.as_array()
        .into_iter()
        .flatten()
        .take(10000)
        .enumerate()
        .filter_map(|(i, c)| {
            let time = c
                .get("time")?
                .as_f64()
                .filter(|t| t.is_finite() && *t >= 0.0)?;
            let title = c.get("title").and_then(|t| t.as_str()).unwrap_or("");
            let title = title
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect::<String>();
            Some((i, time, title))
        })
        .collect()
}
fn chapter_navigation(m: &Mpv, step: Option<i32>) -> Result<(), String> {
    let entries = chapter_entries(m);
    if entries.is_empty() {
        return text(m, "Este vídeo no contiene capítulos");
    }
    let current = m
        .get("chapter")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(-1);
    if let Some(step) = step {
        let index = (current + step).clamp(0, entries.last().map(|e| e.0 as i32).unwrap_or(0));
        return m.command_async(&["set", "chapter", &index.to_string()], 3);
    }
    let items = entries
        .iter()
        .map(|(index, time, title)| {
            let seconds = *time as u64;
            let mut entry = popup::Entry::action(
                50000 + *index as u32,
                format!(
                    "{:02}  {}\n{:02}:{:02}:{:02}",
                    index + 1,
                    if title.is_empty() {
                        i18n::tr("Capítulo")
                    } else {
                        std::borrow::Cow::Borrowed(title.as_str())
                    },
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60,
                ),
            );
            entry.checked = *index as i32 == current;
            entry
        })
        .collect();
    let id = popup::show_anchored(
        m,
        "Capítulos",
        items,
        cineplayer_core::control_layout::Button::Chapters,
    )?;
    if id >= 50000 && entries.iter().any(|e| e.0 == (id - 50000) as usize) {
        m.command_async(&["set", "chapter", &(id - 50000).to_string()], 3)?;
    }
    Ok(())
}
fn help(m: &Mpv, s: &mut State) -> Result<(), String> {
    let mut entries = vec![popup::Entry::action(8504, "Controles y mando".into())];
    for key in [
        "Ctrl+O: abrir vídeo",
        "Clic derecho / M: menú general",
        "Ctrl+3: vídeo 3D",
        "Espacio: pausa",
        "F / doble clic: pantalla completa",
        "−10 / +10 y flechas: buscar",
        "1: tamaño original",
        "Q: cerrar",
    ] {
        let mut row = popup::Entry::action(0, key.into());
        row.enabled = false;
        entries.push(row);
    }
    if popup::show(m, APP_NAME_VERSION, entries)? == 8504 {
        ux::action(m, s, 8504)?;
    }
    Ok(())
}

fn runtime_error(m: &Mpv, dir: &std::path::Path, context: &str, error: &str) {
    // Keep one bounded diagnostic, never a modal dialog on the event consumer.
    let text = format!(
        "{context}: {}",
        error.chars().take(8192).collect::<String>()
    );
    let _ = std::fs::create_dir_all(dir.join("config"));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let logged = std::fs::write(
        dir.join("config/ultimo-error-reproduccion.log"),
        format!(
            "Unix: {stamp}\n{text}\nArchivo: {}\nPosición: {}\n",
            m.get("path")
                .unwrap_or_default()
                .chars()
                .take(8192)
                .collect::<String>(),
            m.get("time-pos").unwrap_or_default()
        ),
    )
    .is_ok();
    if context == "Archivo" || m.get("idle-active").as_deref() == Some("no") {
        let notice = error
            .split_once(" (libmpv ")
            .and_then(|(_, suffix)| suffix.split_once(')'))
            .and_then(|(code, _)| code.parse::<i32>().ok())
            .map(|code| {
                std::borrow::Cow::Owned(format!(
                    "{} (libmpv {code})",
                    i18n::tr("No se pudo reproducir el archivo")
                ))
            })
            .or_else(|| i18n::known_message(error))
            .unwrap_or_else(|| {
                i18n::tr(if logged {
                    "No se pudo completar la operación. Consulta el registro de reproducción."
                } else {
                    "No se pudo completar la operación."
                })
            });
        let display = format!("{}\n{notice}", i18n::tr(context));
        let _ = m.command_async(&["show-text", &display, "5000"], 0);
    }
}

enum Action {
    Id(u32),
    Track(String, String),
    Device(String),
}
type TrackMenus = (windows::Menu, windows::Menu, Vec<(u32, Action)>);
fn track_menus(m: &Mpv, s: &State) -> Result<TrackMenus, String> {
    let mut actions = Vec::new();
    let tracks = windows::Menu::new()?;
    let subs = windows::Menu::new()?;
    if let Some(output) = ux::audio_output(m) {
        let requested = ["PCM", "S/PDIF", "HDMI"][s.passthrough.min(2) as usize];
        let actual = if output.starts_with("PCM · ") {
            let channels = m.get("audio-out-params/hr-channels").unwrap_or_default();
            if channels.is_empty() {
                "PCM".into()
            } else {
                format!(
                    "PCM · {}",
                    if channels == "mono" {
                        "Mono"
                    } else {
                        &channels
                    }
                )
            }
        } else {
            output
        };
        let label = if requested == "PCM" && actual.starts_with("PCM") {
            format!("{}: {actual}", i18n::tr("Salida"))
        } else {
            format!("{requested} → {actual}")
        };
        tracks.label(&label)?;
        tracks.separator();
    }
    subs.item(300, "Desactivados", m.get("sid").as_deref() == Some("no"))?;
    actions.push((300, Action::Track("sid".into(), "no".into())));
    // One consistent snapshot instead of up to 1,536 synchronous property
    // queries. The decoder can keep working while the native menu is open.
    let snapshot: serde_json::Value =
        serde_json::from_str(&m.get("track-list").unwrap_or_default()).unwrap_or_default();
    for (i, entry) in snapshot.as_array().into_iter().flatten().enumerate() {
        let kind = entry["type"].as_str().unwrap_or_default();
        if kind != "audio" && kind != "sub" {
            continue;
        }
        let Some(track) = entry["id"]
            .as_i64()
            .filter(|id| *id >= 0)
            .map(|id| id.to_string())
        else {
            continue;
        };
        // Keep legacy identifiers and reserve a disjoint range for large track lists.
        let id = if i < 256 {
            400 + i as u32
        } else {
            20_000
                + u32::try_from(i)
                    .ok()
                    .filter(|v| *v < 30_000)
                    .ok_or("Demasiadas pistas")?
        };
        let label =
            cineplayer_core::track_info::label_with(entry, &track, |s| i18n::tr(s).into_owned());
        let selected = entry["selected"].as_bool().unwrap_or(false);
        if kind == "audio" {
            tracks.literal_item(id, &label, selected)?;
        } else {
            subs.literal_item(id, &label, selected)?;
        }
        actions.push((
            id,
            Action::Track(if kind == "audio" { "aid" } else { "sid" }.into(), track),
        ));
    }
    if !actions
        .iter()
        .any(|(_, a)| matches!(a,Action::Track(k,_) if k=="aid"))
    {
        tracks.label("Este archivo no contiene pistas de audio")?;
    }
    subs.separator();
    subs.item(2, "Añadir subtítulos…\tCtrl+S", false)?;

    tracks.separator();
    let audio = windows::Menu::new()?;
    for (id, label, value) in [
        (40, "TV / altavoces: decodificar a PCM", 0),
        (41, "Salida Óptica/Coaxial", 1),
        (42, "Salida Bitstream HDMI", 2),
    ] {
        audio.item(id, label, s.passthrough == value)?;
    }
    tracks.submenu("Salida de audio", audio)?;

    let devices = windows::Menu::new()?;
    devices.item(
        100,
        "Dispositivo predeterminado de Windows",
        s.device.is_empty(),
    )?;
    actions.push((100, Action::Device("auto".into())));
    let devices_json: serde_json::Value =
        serde_json::from_str(&m.get("audio-device-list").unwrap_or_default()).unwrap_or_default();
    for (i, d) in devices_json
        .as_array()
        .into_iter()
        .flatten()
        .take(128)
        .enumerate()
    {
        if let Some(name) = d["name"]
            .as_str()
            .filter(|n| !n.is_empty() && *n != "auto")
            .map(str::to_owned)
        {
            let label = d["description"].as_str().unwrap_or(&name);
            let id = 101 + i as u32;
            devices.literal_item(id, label, s.device == name)?;
            actions.push((id, Action::Device(name)));
        }
    }
    tracks.submenu("Dispositivo de sonido", devices)?;
    playback_features::audio_menu(&tracks, s)?;
    let language = windows::Menu::new()?;
    for (i, key) in [
        "Automático",
        "Español · forzados",
        "Versión original · subtítulos en español",
        "Español (España)",
        "Español (Latinoamérica)",
    ]
    .into_iter()
    .enumerate()
    {
        language.item(
            7010 + i as u32,
            key,
            s.features.prefs.track_rule as usize == i,
        )?;
    }
    tracks.submenu("Idioma preferido", language)?;
    playback_features::subtitle_menu(&subs, m)?;
    if m.get("current-tracks/sub/external-filename")
        .is_some_and(|p| s.imports.original(&p) == p && p.to_ascii_lowercase().ends_with(".srt"))
    {
        subs.item(8587, "Recargar SRT al cambiar", m.watching_srt())?;
    }
    if s.input_layout(m).packed() {
        let stereo = windows::Menu::new()?;
        for (i, mode) in cineplayer_core::ass3d::Mode::ALL.iter().enumerate() {
            stereo.item(1100 + i as u32, mode.label(), s.prefs.ass_mode == *mode)?;
        }
        stereo.item(1104, "Información de detección ASS", false)?;
        subs.submenu("Subtítulos 3D", stereo)?;
    }
    actions.push((2, Action::Id(2)));
    for i in 0..player::SUB_POSITIONS.len() {
        let id = player::SUB_POSITION_FIRST + i as u32;
        actions.push((id, Action::Id(id)));
    }
    Ok((tracks, subs, actions))
}
fn choose_track(m: &Mpv, s: &mut State, sub: bool) -> Result<(), String> {
    loop {
        let (audio, subs, actions) = track_menus(m, s)?;
        let id = if sub {
            subs.show_titled(m, "Pista de subtítulos")?
        } else {
            audio.show_titled(m, "Pista de audio")?
        };
        if (7140..=7142).contains(&id)
            || (1140..=1152).contains(&id)
            || (7100..=7107).contains(&id)
            || (7120..=7125).contains(&id)
        {
            if playback_features::edit_subtitle_aspect(m, s, id)? {
                continue;
            }
            return Ok(());
        }
        if let Some((_, a)) = actions.into_iter().find(|(n, _)| *n == id) {
            action(m, s, a)?;
        } else if (40..=42).contains(&id)
            || (7100..=7131).contains(&id)
            || id == 8587
            || (1100..=1104).contains(&id)
            || (7010..=7014).contains(&id)
            || (7020..=7022).contains(&id)
        {
            action(m, s, Action::Id(id))?;
        }
        return Ok(());
    }
}
type MenuActions = Vec<(u32, Action)>;
fn build_menu(m: &Mpv, s: &State, remaining: bool) -> Result<(windows::Menu, MenuActions), String> {
    let root = windows::Menu::new()?;
    root.item(1, "Abrir vídeo…\tCtrl+O", false)?;
    root.item(8582, "Abrir carpeta Blu-ray / UHD…", false)?;
    root.item(8501, "Abrir recientes", false)?;
    root.separator();
    ux::navigation(&root, s)?;

    disc_menu::add_menu(&root, s)?;
    root.separator();
    let compact = remaining
        && m.get("osd-width")
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|w| w < 800);
    player::menu(
        &root,
        m,
        s,
        !remaining || compact || (!s.source.is_empty() && !s.effective(m).packed()),
    )?;
    if compact {
        if m.get("chapter-list/count")
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|n| n > 0)
        {
            root.item(8571, "Ir a un capítulo", false)?;
        }
        if s.effective(m).packed() {
            root.item(8572, "Intercambiar ojos izquierdo / derecho", false)?;
        }
    }
    let image = windows::Menu::new()?;
    let ar = windows::Menu::new()?;
    for (id, label, aspect) in [
        (20, "Original", None),
        (21, "16:9", Some(16.0 / 9.0)),
        (22, "4:3", Some(4.0 / 3.0)),
        (23, "1,85:1", Some(1.85)),
        (24, "2,35:1", Some(2.35)),
        (25, "2,39:1", Some(2.39)),
    ] {
        ar.item(id, label, s.prefs.aspect == aspect)?;
    }
    image.submenu("Relación de aspecto final", ar)?;
    if !s.disc.native && !s.pending_load && m.get("video-params/w").is_some() {
        zoom::menu(m, &image, s)?;
    }
    let hdr = windows::Menu::new()?;
    hdr.item(
        30,
        "Automático (HDR si Windows y pantalla lo permiten)",
        !s.hdr_sdr,
    )?;
    hdr.item(31, "Convertir siempre a SDR", s.hdr_sdr)?;
    image.submenu("Color / HDR", hdr)?;
    image.submenu("Calidad / consumo", player::quality_menu(s)?)?;
    image.item(
        7003,
        "Desentrelazado automático",
        s.features.prefs.deinterlace,
    )?;
    let profile = windows::Menu::new()?;
    profile.item(7030, "Guardar en esta pantalla", false)?;
    profile.item(7031, "Olvidar esta pantalla", false)?;
    image.submenu("Perfil de pantalla / pistas", profile)?;
    root.submenu("Imagen", image)?;
    playback_features::menu(&root, s)?;
    let mut actions = Vec::new();
    if !remaining || compact {
        let (tracks, subs, track_actions) = track_menus(m, s)?;
        actions.extend(track_actions);
        root.submenu("Pista de audio", tracks)?;
        root.submenu("Pista de subtítulos", subs)?;
    }
    root.separator();
    root.item(50, "Pausa / continuar\tEspacio", false)?;
    root.item(
        51,
        "Pantalla completa\tF",
        m.get("fullscreen").as_deref() == Some("yes"),
    )?;
    if s.source.is_empty() {
        root.label("Ventana al tamaño original\t1")?;
    } else {
        root.item(52, "Ventana al tamaño original\t1", false)?;
    }
    root.item(8569, "Información de reproducción", false)?;
    root.item(54, "Ayuda\tF1", false)?;
    root.submenu("Configuración", configuration_menu(s)?)?;
    let about = windows::Menu::new()?;
    about.label(APP_NAME_VERSION)?;
    about.item(56, "Información del programa…", false)?;
    about.item(57, "Buscar actualizaciones…", false)?;
    root.submenu("Acerca de", about)?;
    root.item(55, "Cerrar\tQ", false)?;
    Ok((root, actions))
}
fn configuration_menu(s: &State) -> Result<windows::Menu, String> {
    let configuration = windows::Menu::new()?;
    let language = windows::Menu::new()?;
    for (index, (_, name)) in i18n::LANGUAGES.iter().enumerate() {
        language.literal_item(
            i18n::FIRST_ID + index as u32,
            name,
            index == i18n::current(),
        )?;
    }
    configuration.submenu("Idioma", language)?;
    ux::configuration(&configuration, s)?;
    configuration.item(8554, "Cambiar modo de visualización", false)?;
    Ok(configuration)
}
fn menu(m: &Mpv, s: &State, remaining: bool) -> Result<Option<Action>, String> {
    let (root, mut actions) = build_menu(m, s, remaining)?;
    let id = root.show(m)?;
    Ok(if id == 0 {
        None
    } else if let Some(pos) = actions.iter().position(|(n, _)| *n == id) {
        Some(actions.swap_remove(pos).1)
    } else {
        Some(Action::Id(id))
    })
}

fn open(m: &Mpv, s: &mut State, sub: bool) -> Result<(), String> {
    if let Some(path) = windows::open_file(owner(m), sub)? {
        let value = path.to_str().ok_or("Ruta no representable como Unicode")?;
        if sub {
            let actual = s
                .imports
                .prepare(value, m.get("container-fps").and_then(|v| v.parse().ok()))?;
            if actual == value {
                m.command(&["sub-add", value, "select"])?;
            } else {
                m.command(&[
                    "sub-add",
                    &actual,
                    "select",
                    path.file_name().and_then(|v| v.to_str()).unwrap_or("SRT"),
                ])?;
            }
        } else {
            player::open_media(m, s, value)?;
        }
    }
    Ok(())
}
fn finish_startup(m: &Mpv, s: &mut State, restart: bool) -> Result<(), String> {
    if s.choose_startup(m, restart)? {
        player::ask_view(m, s)?;
    }
    Ok(())
}
fn record_checkpoint(m: &Mpv, s: &mut State, pos: &str, duration: &str, path: &str) {
    if m.get("path").as_deref() == Some(path) {
        s.checkpoint(pos, duration);
    }
}
fn record_coalesced_checkpoint(m: &Mpv, s: &mut State) {
    if let Some(body) = m.user_data("user-data/enigmax-checkpoint") {
        let mut parts = body.splitn(3, '|');
        if let (Some(pos), Some(duration), Some(path)) = (parts.next(), parts.next(), parts.next())
        {
            record_checkpoint(m, s, pos, duration, path);
        }
    }
}
fn original(m: &Mpv) -> Result<(), String> {
    m.set("fullscreen", "no")?;
    m.set("window-scale", "1")
}
fn about_text(engine: &str, ffmpeg: &str) -> String {
    i18n::tr(&format!("{APP_NAME_VERSION}\nReproductor multimedia para Windows (x64)\nSoftware gratuito (freeware)\nhttps://github.com/Enigmaxin/Enigmax-CinePlayer\n\nMotor de reproducción: {}\nFFmpeg: {}\n\n¿Se te ocurre alguna mejora o has detectado un problema? Colabora para que la app siga evolucionando:\n\n✉ enigmaxcineplayer@gmail.com",engine,ffmpeg)).into_owned()
}

fn info(m: &Mpv, s: &State) {
    use cineplayer_core::information::known;
    let get = |key: &str| m.get(key).and_then(|v| known(&v));
    let mut lines = vec!["ARCHIVO".to_owned()];
    let filename = cineplayer_core::media::title(&s.source, "");
    if !s.display_title.is_empty() && s.display_title != filename {
        lines.push(s.display_title.clone());
    }
    let mut file = vec![filename];
    if let Some(format) = get("file-format")
        && !file[0]
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(&format))
    {
        file.push(format);
    }
    if let Ok(metadata) = std::fs::metadata(&s.source) {
        file.push(cineplayer_core::media::size(metadata.len()));
    }
    lines.push(file.join(" · "));
    let tracks: serde_json::Value = m
        .get("track-list")
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default();
    let properties = [
        "video-format",
        "video-dec-params",
        "video-dec-params/w",
        "video-dec-params/h",
        "video-dec-params/hw-pixelformat",
        "video-dec-params/pixelformat",
        "container-fps",
        "video-bitrate",
        "hwdec-current",
        "current-vo",
        "frame-drop-count",
        "video-params/gamma",
        "video-target-params/gamma",
        "video-target-params/primaries",
    ]
    .into_iter()
    .filter_map(|key| m.get(key).map(|v| (key.to_owned(), v)))
    .collect();
    let video = cineplayer_core::information::video(&properties, &tracks);
    if !video.is_empty() {
        lines.push("VÍDEO".into());
        lines.extend(video.into_iter().map(|line| {
            line.split(" · ")
                .map(|part| {
                    for label in ["perfil", "nivel", "Mastering máx."] {
                        if let Some(value) =
                            part.strip_prefix(label).and_then(|s| s.strip_prefix(' '))
                        {
                            return format!("{} {value}", i18n::tr(label));
                        }
                    }
                    part.to_owned()
                })
                .collect::<Vec<_>>()
                .join(" · ")
        }));
        if s.input_layout(m).packed() {
            lines.push(format!(
                "3D: {} → {}",
                i18n::tr(s.input_layout(m).label()),
                i18n::tr(s.prefs.output.label())
            ));
        }
    }
    for (kind, heading) in [("audio", "AUDIOS"), ("sub", "SUBTÍTULOS")] {
        let Some(tracks) = tracks.as_array() else {
            continue;
        };
        lines.push(heading.into());
        let mut found = false;
        for t in tracks.iter().filter(|t| t["type"].as_str() == Some(kind)) {
            found = true;
            let mut details: Vec<String> = ["codec", "lang", "title"]
                .into_iter()
                .filter_map(|k| t[k].as_str().and_then(known))
                .collect();
            if kind == "audio" {
                for (key, suffix) in [
                    ("demux-samplerate", "Hz"),
                    ("demux-channel-count", "canales"),
                ] {
                    if let Some(n) = t[key].as_u64().filter(|n| *n > 0) {
                        details.push(if key == "demux-channel-count" && n == 1 {
                            "Mono".into()
                        } else {
                            format!("{n} {}", i18n::tr(suffix))
                        });
                    }
                }
                if let Some(n) = t["demux-bitrate"].as_u64().filter(|n| *n > 0) {
                    details.push(cineplayer_core::media::bitrate(Some(n.to_string())));
                }
            }
            if !details.is_empty() {
                let selected = if t["selected"].as_bool() == Some(true) {
                    "● "
                } else {
                    ""
                };
                let id = t["id"]
                    .as_u64()
                    .map(|v| format!("{v} · "))
                    .unwrap_or_default();
                lines.push(format!("{selected}{id}{}", details.join(" · ")));
            }
        }
        if !found {
            lines.push("Sin pistas".into());
        }
        if kind == "audio" {
            let output: Vec<_> = ["audio-out-params/format", "audio-out-params/hr-channels"]
                .into_iter()
                .filter_map(get)
                .collect();
            if !output.is_empty() {
                lines.push(format!("Salida: {}", output.join(" · ")));
            }
        }
    }
    let entries = lines
        .into_iter()
        .map(|label| {
            let mut e = popup::Entry::action(0, label);
            e.enabled = false;
            e.emphasized = e.label.starts_with("COLOR · ");
            e
        })
        .collect();
    let _ = popup::show_information(m, "Información de audio y vídeo", entries);
}

fn action(m: &Mpv, s: &mut State, a: Action) -> Result<(), String> {
    if s.closing {
        return Ok(());
    }
    match a {
        Action::Track(k, v) => return m.command_async(&["set", &k, &v], 3),
        Action::Device(d) => {
            m.set("audio-device", &d)?;
            s.device = if d == "auto" { String::new() } else { d };
            return Ok(());
        }
        Action::Id(id) => match id {
            8571 => return chapter_navigation(m, None),
            8572 => return player::action(m, s, 1024),
            8554 => return player::choose_graphic_view(m, s),
            ux::FIRST..=ux::LAST => return ux::action(m, s, id),
            7411 => return disc_menu::quick_menu(m, s),
            7403..=7410 => return disc_menu::navigate(m, s, id),
            1140..=1152 | 7100..=7107 | 7120..=7125 | 7140..=7142 => {
                if playback_features::edit_subtitle_aspect(m, s, id)? {
                    return choose_track(m, s, true);
                }
                return Ok(());
            }
            i18n::FIRST_ID..=i18n::LAST_ID => {
                i18n::save(&s.dir, (id - i18n::FIRST_ID) as usize)?;
                return text(m, "Idioma actualizado");
            }
            7000..=7131 => return playback_features::action(m, s, id),
            1 => return open(m, s, false),
            2 => return open(m, s, true),
            26..=29 => return zoom::action(m, s, id),
            20..=25 => {
                s.prefs.aspect = match id {
                    21 => Some(16.0 / 9.0),
                    22 => Some(4.0 / 3.0),
                    23 => Some(1.85),
                    24 => Some(2.35),
                    25 => Some(2.39),
                    _ => None,
                }
            }
            30..=31 => {
                let sdr = id == 31;
                s.hdr_sdr = sdr;
                s.applied = None;
                apply(m, s)?;
                return text(
                    m,
                    if sdr {
                        "Salida SDR"
                    } else {
                        "Color automático: revisa HDR en Windows"
                    },
                );
            }
            40..=42 => {
                let mode = (id - 40) as u8;
                let old = m.get("audio-spdif").unwrap_or_default();
                let old_ex = m.get("audio-exclusive").unwrap_or_else(|| "no".into());
                let result = (|| {
                    m.set("audio-exclusive", if mode == 0 { "no" } else { "yes" })?;
                    m.set(
                        "audio-spdif",
                        match mode {
                            1 => "ac3,dts",
                            2 => "ac3,eac3,dts,dts-hd,truehd",
                            _ => "",
                        },
                    )
                })();
                if let Err(e) = result {
                    let _ = m.set("audio-spdif", &old);
                    let _ = m.set("audio-exclusive", &old_ex);
                    return Err(e);
                }
                s.passthrough = mode;
                s.features.invalidate();
                s.features.apply(m, mode)?;
                return text(
                    m,
                    if mode == 0 {
                        "Audio decodificado a PCM"
                    } else {
                        "Passthrough: requiere HDMI/SPDIF y receptor compatibles"
                    },
                );
            }
            50 => return m.command_async(&["cycle", "pause"], 2),
            51 => return m.command_async(&["cycle", "fullscreen"], 2),
            52 => return original(m),
            53 => {
                info(m, s);
                return Ok(());
            }
            54 => return help(m, s),
            56 => {
                windows::about(
                    m,
                    &about_text(
                        &m.get("mpv-version")
                            .unwrap_or_else(|| i18n::tr("No disponible").into_owned()),
                        &m.get("ffmpeg-version")
                            .unwrap_or_else(|| i18n::tr("No disponible").into_owned()),
                    ),
                );
                return Ok(());
            }
            57 => {
                updater::start_manual(m.shutdown_signal());
                return Ok(());
            }
            55 => {
                player::cancel_loading(s);
                s.capture_position(m);
                s.flush_history();
                m.reset_seeks();
                s.closing = true;
                return m.command_async(&["quit"], 0);
            }
            1000..=6095 => return player::action(m, s, id),
            _ => return Ok(()),
        },
    }
    s.applied = None;
    apply(m, s)?;
    text(m, s.prefs.output.label())
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let dvd_session = args.first().is_some_and(|a| a == "--dvd-menu-session");
    let disc_session = dvd_session || args.first().is_some_and(|a| a == "--disc-menu-session");
    let disc_direct = args.first().is_some_and(|a| a == "--disc-direct-session");
    if disc_session || disc_direct {
        args.remove(0);
        if args.len() != 1 {
            return Err("Sesión de disco inválida".into());
        }
    }
    let probe = args.first().is_some_and(|v| v == "--probe");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("Ruta de aplicación desconocida")?;
    if !probe {
        i18n::load(dir);
    }
    // Declared before m so its HICONs outlive the mpv window on every exit path.
    let mut branding = windows::Branding::new()?;
    let mut controls = controls::Controls::default();
    let _disc_dependencies = if disc_session && !dvd_session {
        disc_menu::native_dependencies(dir)?
    } else {
        Vec::new()
    };
    let mut m = Mpv::new(&dir.join("libmpv-2.dll"))?;
    configure(&m, probe, dir)?;
    if disc_session {
        if !dvd_session {
            disc_menu::runtime_ready(dir)?;
        }
        m.option("disc-menu", "yes")?;
    }
    if let Ok(value) = std::env::var("ENIGMAX_DISC_FULLSCREEN") {
        m.option("fullscreen", if value == "yes" { "yes" } else { "no" })?;
    }
    m.init()?;
    for (i, p) in [
        "sid",
        "sub-ass-extradata",
        "sub-text/ass-full",
        "metadata",
        "video-params/w",
        "aid",
        "track-list",
        "display-names",
        "user-data/enigmax-health",
        "user-data/enigmax-checkpoint",
        "user-data/enigmax-cursor",
        "audio-device-list",
        "chapter-list",
        "current-tracks/sub/codec",
        "osd-width",
        "osd-height",
    ]
    .iter()
    .enumerate()
    {
        m.observe_string(p, 100 + i as u64)?;
    }
    m.register_mvc(Box::new(mvc::Registry::new(
        &dir.join("runtime/cine_mvc.dll"),
    )))?;
    bind(&m)?;
    if disc_session {
        m.set("user-data/enigmax-disc-session", "yes")?;
        for (key, nav) in [("Ctrl+m", "menu"), ("Ctrl+p", "popup")] {
            m.command(&["keybind", key, &format!("discnav {nav}")])?;
        }
    }
    let startup_probe = if probe {
        std::env::var_os("ENIGMAX_PROBE_STARTUP_CONFIG").map(PathBuf::from)
    } else {
        None
    };
    let mut state = if let Some(config) = &startup_probe {
        State::new(config, false)
    } else {
        State::new(dir, probe)
    };
    if !probe {
        updater::start(m.shutdown_signal());
    }
    let mut output = None;
    state.ux.private = std::env::var_os("ENIGMAX_PRIVATE").is_some();
    state.disc.worker = disc_session;
    state.disc.dvd_session = dvd_session;
    if disc_direct {
        state.disc.decision = Some(
            std::path::absolute(&args[0])
                .map_err(|e| e.to_string())?
                .to_str()
                .ok_or("Ruta Unicode inválida")?
                .to_owned(),
        );
    }
    if disc_session {
        state.prefs.layout = Layout::Mono;
        state.prefs.output = Output::Original;
        state.prefs.delivery = cineplayer_core::stereo::Delivery::Native;
        state.prefs.aspect = None;
    }
    let file = if probe {
        if args.len() != 4 {
            return Err(
                "Uso: EnigmaxCinePlayer --probe archivo original|fsbs|hsbs|hou|mvc[-ana][-gm|-ab|-rb|-rg][-cpu] captura.png".into(),
            );
        }
        let probe_mode = args[2].to_str().ok_or("Modo de prueba inválido")?;
        let parts = probe_mode.split('-').collect::<Vec<_>>();
        state.prefs.layout = if parts[0] == "original" {
            Layout::Mono
        } else {
            Layout::parse(parts[0]).ok_or("Formato de prueba inválido")?
        };
        state.prefs.output = if parts.contains(&"ana") {
            Output::Anaglyph
        } else if parts.contains(&"right") {
            Output::Right
        } else if parts[0] == "original"
            || parts.contains(&"both")
            || parts.contains(&"sbs1080")
            || parts.contains(&"sbs2160")
            || parts.contains(&"framepack")
        {
            Output::Original
        } else {
            Output::Left
        };
        state.prefs.delivery = if parts.contains(&"framepack") {
            cineplayer_core::stereo::Delivery::FramePack
        } else if parts.contains(&"sbs1080") {
            cineplayer_core::stereo::Delivery::FullSbs
        } else if parts.contains(&"sbs2160") {
            cineplayer_core::stereo::Delivery::Anamorphic
        } else {
            cineplayer_core::stereo::Delivery::Native
        };
        state.prefs.glasses = if parts.contains(&"gm") {
            Glasses::GreenMagenta
        } else if parts.contains(&"ab") {
            Glasses::AmberBlue
        } else if parts.contains(&"rb") {
            Glasses::RedBlue
        } else if parts.contains(&"rg") {
            Glasses::RedGreen
        } else {
            Glasses::RedCyan
        };
        state.prefs.algorithm = if parts.contains(&"color") {
            Algorithm::Color
        } else if parts.contains(&"mono") {
            Algorithm::Mono
        } else if parts.contains(&"half") {
            Algorithm::Half
        } else {
            Algorithm::Dubois
        };
        if parts.contains(&"suboff") {
            state.prefs.ass_mode = cineplayer_core::ass3d::Mode::Off;
        }
        state.prefs.swap = parts.contains(&"swap");
        if parts.contains(&"cal") {
            state.prefs.left_gain = 1.1;
            state.prefs.right_gain = 0.9;
        }
        if parts.contains(&"subforce") {
            state.prefs.ass_mode = if state.prefs.layout.horizontal() {
                cineplayer_core::ass3d::Mode::Sbs
            } else {
                cineplayer_core::ass3d::Mode::Ou
            };
        }
        state.prefs.quality = if parts.contains(&"low") {
            cineplayer_core::stereo::Quality::Low
        } else if parts.contains(&"high") {
            cineplayer_core::stereo::Quality::High
        } else if parts.contains(&"cpu") {
            cineplayer_core::stereo::Quality::Compatibility
        } else {
            cineplayer_core::stereo::Quality::Balanced
        };
        state.hdr_sdr = parts.contains(&"sdr");
        output = Some(PathBuf::from(&args[3]));
        Some(&args[1])
    } else {
        if args.len() > 1 {
            return Err("Abre un único vídeo cada vez".into());
        }
        args.first()
    };
    if startup_probe.is_some() {
        state.begin_startup(&m)?;
    } else if let Some(file) = file {
        let path = std::path::absolute(file).map_err(|e| e.to_string())?;
        if probe && !path.is_file() && !path.is_dir() {
            return Err(format!("No existe el archivo: {}", path.display()));
        }
        let path = path.to_str().ok_or("Ruta Unicode inválida")?;
        if probe && std::env::var_os("ENIGMAX_PROBE_DIRECT").is_some() {
            m.command(&["loadfile", path, "replace"])?;
        } else if disc_direct {
            // The parent process already resolved the menu/movie choice.
            player::load(&m, &mut state, path, None)?;
        } else {
            player::open_media(&m, &mut state, path)?;
        }
    } else if !probe {
        controls.idle_draw(&m, &state)?;
    }
    let started = Instant::now();
    let play_seconds = std::env::var("ENIGMAX_PROBE_PLAY_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2)
        .clamp(2, 120);
    let trace = std::env::var_os("ENIGMAX_CINEPLAYER_TRACE").is_some();
    let mut ready = None;
    let mut redirecting = false;
    let mut probe_sub_added = false;
    let mut sync_probe = if probe && std::env::var_os("ENIGMAX_PROBE_SYNC").is_some() {
        Some(sync_probe::SyncProbe::new(
            output.as_ref().ok_or("Falta ruta de informe")?,
        )?)
    } else {
        None
    };
    loop {
        if m.shutdown_requested() {
            action(&m, &mut state, Action::Id(55))?;
            break;
        }
        // Loading, structural probes and position restoration need timed wakeups. Normal
        // playback sleeps until libmpv delivers an event unless watching a subtitle.
        let e = m.wait(if probe {
            0.2
        } else if player::loading(&state)
            || state.resume.is_some()
            || state.detection.as_ref().is_some_and(|p| p.waiting())
        {
            0.1
        } else {
            -1.0
        });
        let id = e.id;
        let reply = (e.userdata, e.error);
        // Do not issue more commands after quit. END_FILE/QUIT can precede
        // SHUTDOWN while older control messages are still queued.
        if id == 1
            || (id == 7 && !e.data.is_null() && unsafe { (*e.data.cast::<EndFile>()).reason } == 3)
        {
            state.flush_history();
            m.reset_seeks();
            break;
        }
        if trace {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("diagnostico-eventos.txt"))
            {
                let _ = writeln!(f, "event {id}");
            }
        }
        let client_args = if id == 16 && !e.data.is_null() {
            let data = unsafe { &*e.data.cast::<ClientMessage>() };
            if data.count > 0 && data.count <= 16 && !data.args.is_null() {
                unsafe { std::slice::from_raw_parts(data.args, data.count as usize) }
                    .iter()
                    .filter_map(|p| {
                        if p.is_null() {
                            None
                        } else {
                            let value = unsafe { CStr::from_ptr(*p) };
                            (value.to_bytes().len() <= 8192)
                                .then(|| value.to_string_lossy().into_owned())
                        }
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        let client = client_args.first().cloned();
        let end_error = if id == 7 && !e.data.is_null() {
            let data = unsafe { &*e.data.cast::<EndFile>() };
            if data.reason == 4 {
                Some(data.error)
            } else {
                None
            }
        } else {
            None
        };
        if matches!(id, 6 | 8 | 16 | 17 | 22) && m.get("idle-active").is_none() {
            // The core can already be shutting down before its queued SHUTDOWN
            // reaches this client. Discard stale UI work in that interval.
            continue;
        }
        if id == 6 {
            m.reset_seeks();
            if let Err(e) = controls.hide(&m) {
                if probe {
                    return Err(e);
                }
                runtime_error(&m, dir, "Controles", &e);
            }
            if !state.pending_load {
                state.cancel_startup(&m)?;
                zoom::reset_output(&m)?;
                state.new_open();
            }
            state.pending_load = true;
            redirecting = false;
            let incoming = m
                .get("playlist-pos")
                .and_then(|n| m.get(&format!("playlist/{n}/filename")))
                .or_else(|| m.get("path"));
            if let Some(path) = incoming
                && !path.starts_with("bd://")
                && !path.starts_with("dvd://")
                && !path.starts_with("dvda://")
                && !path.starts_with("cine-mvc://")
                && !path.starts_with("cine-disc://")
                && path != state.source
            {
                // Drag and drop reaches mpv as loadfile. Redirect at START_FILE,
                // before the ISO can fail the ordinary media demuxer.
                match player::load(&m, &mut state, &path, None) {
                    Ok(()) => {
                        redirecting = true;
                        continue;
                    }
                    Err(e) => {
                        if probe {
                            return Err(e);
                        }
                        runtime_error(&m, dir, "Apertura del archivo", &e);
                    }
                }
            }
        }
        let mut disc_detail = String::new();
        if end_error.is_some()
            && !redirecting
            && !state.disc_direct
            && state.raw.is_none()
            && !state.titles.is_empty()
        {
            match player::fallback_disc(&m, &mut state) {
                Ok(true) => continue,
                Err(detail) => {
                    let _ = std::fs::write(dir.join("config/disc-fallback-error.txt"), &detail);
                    disc_detail = detail;
                }
                _ => {}
            }
        }
        if let Some(err) = end_error
            && !redirecting
        {
            let detail = if disc_detail.is_empty() {
                m.mvc()?.error()
            } else {
                disc_detail
            };
            let msg = format!(
                "{} (libmpv {err}). {detail}",
                i18n::tr("No se pudo reproducir el archivo")
            );
            if probe {
                return Err(msg);
            } else if state.disc.native && state.disc.worker && !state.closing {
                if windows::choose(
                    &m,
                    "No se pudo reproducir el archivo",
                    &msg,
                    &[
                        (7405, "Reproducir película directamente"),
                        (7400, "Cancelar"),
                    ],
                )? == 7405
                {
                    disc_menu::navigate(&m, &mut state, 7405)?;
                }
            } else if state.startup_choice {
                state.cancel_startup(&m)?;
                let _ = std::fs::write(dir.join("config/startup-error.txt"), &msg);
            } else {
                runtime_error(&m, dir, "Archivo", &msg);
            }
        }
        if id == 1 {
            break;
        }
        if id == 7 {
            m.reset_seeks();
            state.features.display.update(owner(&m), false, 0.0);
            state.pending_load = true;
            let _ = controls.hide(&m);
        }
        if id == 5 {
            if reply.0 & (1_u64 << 63) != 0
                && let Err(e) = m.seek_reply(reply.0)
            {
                if probe {
                    return Err(e);
                }
                runtime_error(&m, dir, "Búsqueda", &e);
            }
            if reply.1 < 0 && reply.0 != 0 && !state.pending_load {
                if probe {
                    return Err(format!("Comando asíncrono {}: libmpv {}", reply.0, reply.1));
                }
                runtime_error(
                    &m,
                    dir,
                    if reply.0 == 3 {
                        "Cambio de pista"
                    } else {
                        "Control de reproducción"
                    },
                    &format!(
                        "El motor no pudo completar la operación (libmpv {}). Puede haber terminado la reproducción o cambiado el archivo.",
                        reply.1
                    ),
                );
            }
        }
        if id == 8 {
            state.pending_load = false;
            state.features.loaded();
            if let Some(path) = m.get("path")
                && !path.starts_with("bd://")
                && !path.starts_with("dvd://")
                && !path.starts_with("dvda://")
                && !path.starts_with("cine-mvc://")
                && !path.starts_with("cine-disc://")
                && path != state.source
            {
                player::load(&m, &mut state, &path, None)?;
                continue;
            }
            state.applied = None;
            if probe
                && !probe_sub_added
                && let Ok(file) = std::env::var("ENIGMAX_PROBE_SUB_FILE")
            {
                m.command(&["sub-add", &file, "select"])?;
                probe_sub_added = true;
            }
            if probe && let Ok(sid) = std::env::var("ENIGMAX_PROBE_SID") {
                m.set("sid", &sid)?;
            }
            if probe && state.resume.is_none() {
                state.resume = std::env::var("ENIGMAX_PROBE_START")
                    .ok()
                    .filter(|v| !v.is_empty());
            }
        }
        if id == 22 && matches!(reply.0, 100 | 101 | 106 | 113) {
            state.features.invalidate();
        }
        if id == 22 && reply.0 == 109 {
            record_coalesced_checkpoint(&m, &mut state);
        }
        if id == 17 {
            state.restore_window(&m);
        }
        if id == 22
            && reply.0 == 111
            && !probe
            && !state.device.is_empty()
            && !state.pending_load
            && let Ok(devices) = serde_json::from_str::<Vec<serde_json::Value>>(
                &m.get("audio-device-list").unwrap_or_default(),
            )
            && devices.iter().any(|d| {
                d["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("wasapi/"))
            })
            && !devices.iter().any(|d| d["name"] == state.device)
        {
            // Never route an encoded stream to an unverified device.
            if state.passthrough == 0 && m.set("audio-device", "auto").is_ok() {
                state.device.clear();
            }
            let _ = text(&m, &i18n::tr("Dispositivo desconectado"));
        }
        if id == 22 && reply.0 == 110 {
            controls::Controls::cursor(
                &m,
                &m.user_data("user-data/enigmax-cursor").unwrap_or_default(),
            )?;
        }
        if id == 22 && reply.0 == 112 {
            controls.chapters_changed();
        }
        if id == 22 && reply.0 == 113 {
            controls.tracks_changed();
        }
        if id == 22
            && matches!(reply.0, 114 | 115)
            && state.zoom.active()
            && !state.pending_load
            && let Err(e) = zoom::refresh(&m, &state)
        {
            runtime_error(&m, dir, "Zoom", &e);
        }
        state.restore_tracks(&m)?;
        if (id == 8 || (id == 22 && matches!(reply.0, 107 | 108)))
            && let Err(error) = playback_features::screen_and_tracks(&m, &mut state, id == 8)
        {
            if probe {
                return Err(error);
            }
            runtime_error(&m, dir, "Perfil de pantalla / pistas", &error);
        }
        if id == 8 || id == 17 || (id == 22 && matches!(reply.0, 100 | 105 | 106)) {
            controls.tracks_changed();
            state.capture_tracks(&m);
        }
        let subs_changed = if !state.pending_load && (id == 22 || id == 8) {
            match player::subtitle_event(&m, &mut state) {
                Ok(changed) => changed,
                Err(e) => {
                    if probe {
                        return Err(e);
                    }
                    runtime_error(&m, dir, "ASS 3D", &e);
                    state.prefs.ass_mode = cineplayer_core::ass3d::Mode::Off;
                    state.applied = None;
                    true
                }
            }
        } else {
            false
        };
        if id == 8 || id == 17 || subs_changed {
            if let Err(e) = branding.apply(owner(&m)) {
                if probe {
                    return Err(e);
                }
                runtime_error(&m, dir, "Icono de ventana", &e);
            }
            match apply(&m, &mut state) {
                Ok(()) => {
                    if state.applied.is_some() && ready.is_none() {
                        ready = Some(Instant::now());
                    }
                }
                Err(e) => {
                    if probe {
                        return Err(e);
                    }
                    runtime_error(&m, dir, "Presentación de vídeo", &e);
                    state.prefs.layout = Layout::Mono;
                    state.prefs.output = Output::Original;
                    state.applied = None;
                    apply(&m, &mut state)?;
                }
            }
        }
        if let Some(cmd) = client {
            if trace {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join("diagnostico-eventos.txt"))
                {
                    let _ = writeln!(f, "client {cmd}; window {}", owner(&m));
                }
            }
            let result = match cmd.as_str() {
                "controls-ready" => {
                    controls.ready();
                    state.ux.configure(&m)?;
                    if probe && std::env::var_os("ENIGMAX_PROBE_CONTROLS").is_some() {
                        m.command(&["script-message-to", "enigmax_controls", "pin", "yes"])?;
                    }
                    Ok(())
                }
                "zoom" => zoom::input(&m, &mut state, &client_args),
                "controls-invalidate" => {
                    controls.invalidate_panel();
                    Ok(())
                }
                "controls-hide" => controls.hide(&m),
                "controls-draw" | "controls-input"
                    if state.pending_load || m.get("idle-active").as_deref() != Some("no") =>
                {
                    Ok(())
                }
                "controls-draw" => client_args
                    .get(1)
                    .ok_or_else(|| "Faltan datos de controles".to_owned())
                    .and_then(|body| controls.draw(&m, body)),
                "controls-input" => {
                    if let (Some(kind), Some(body)) = (client_args.get(1), client_args.get(2)) {
                        controls
                            .input(&m, kind, body)
                            .and_then(|input| match input {
                                controls::Input::None => Ok(()),
                                controls::Input::DiscMenu => disc_menu::quick_menu(&m, &mut state),
                                controls::Input::Info => ux::summary(&m, &state),
                                controls::Input::AdjustParallax(delta) => {
                                    player::wheel_parallax(&m, &mut state, delta)
                                }
                                controls::Input::Parallax => player::action(&m, &mut state, 1550),
                                controls::Input::Swap => player::action(&m, &mut state, 1024),
                                controls::Input::Audio => choose_track(&m, &mut state, false),
                                controls::Input::Subtitles => choose_track(&m, &mut state, true),
                                controls::Input::Options => menu(&m, &state, true).and_then(|a| {
                                    if let Some(a) = a {
                                        action(&m, &mut state, a)
                                    } else {
                                        Ok(())
                                    }
                                }),
                                controls::Input::Chapters => chapter_navigation(&m, None),
                                controls::Input::ChapterStep(step) => {
                                    chapter_navigation(&m, Some(step))
                                }
                                controls::Input::Menu => player::choose_view(&m, &mut state),
                            })
                    } else {
                        Err("Faltan datos del ratón".into())
                    }
                }
                "stereo-menu" => player::stereo_menu(&m, &state)
                    .and_then(|menu| menu.show(&m))
                    .and_then(|id| {
                        if id == 0 {
                            Ok(())
                        } else {
                            action(&m, &mut state, Action::Id(id))
                        }
                    }),
                "menu" => menu(&m, &state, false).and_then(|a| {
                    if let Some(a) = a {
                        action(&m, &mut state, a)
                    } else {
                        Ok(())
                    }
                }),
                "toggle-pause" => {
                    if !disc_menu::menu_active(&m)
                        && !state.pending_load
                        && m.get("idle-active").as_deref() == Some("no")
                    {
                        m.command_async(&["cycle", "pause"], 1)
                    } else {
                        Ok(())
                    }
                }
                "quit" => action(&m, &mut state, Action::Id(55)),
                "checkpoint" => {
                    if let (Some(pos), Some(duration), Some(path)) =
                        (client_args.get(1), client_args.get(2), client_args.get(3))
                    {
                        record_checkpoint(&m, &mut state, pos, duration, path);
                    }
                    Ok(())
                }
                "playback-health" => playback_features::screen_and_tracks(&m, &mut state, false),
                "open" => open(&m, &mut state, false),
                "idle-draw" => controls.idle_draw(&m, &state),
                "idle-click" => {
                    let point = client_args
                        .get(1)
                        .and_then(|v| v.parse().ok())
                        .zip(client_args.get(2).and_then(|v| v.parse().ok()));
                    if let Some(id) = point.and_then(|(x, y)| controls.idle_hit(&m, x, y)) {
                        action(&m, &mut state, Action::Id(id))
                    } else {
                        Ok(())
                    }
                }
                "ux" => {
                    if let Some(id) = client_args
                        .get(1)
                        .and_then(|v| v.parse::<u32>().ok())
                        .filter(|id| (ux::FIRST..=ux::LAST).contains(id))
                    {
                        action(&m, &mut state, Action::Id(id))
                    } else {
                        Ok(())
                    }
                }
                "cancel-opening" => player::cancel_opening(&m, &mut state),
                "queue-next" => {
                    if !state.pending_load
                        && m.get("eof-reached").as_deref() == Some("yes")
                        && client_args.get(1) == m.get("path").as_ref()
                    {
                        ux::queue_next(&m, &mut state).map(|_| ())
                    } else {
                        Ok(())
                    }
                }
                "startup-draw" => controls.startup_draw(&m, &state),
                "startup-choice" => finish_startup(
                    &m,
                    &mut state,
                    client_args.get(1).is_some_and(|v| v == "restart"),
                ),
                "startup-click" => {
                    let point = client_args
                        .get(1)
                        .and_then(|x| x.parse::<i32>().ok())
                        .zip(client_args.get(2).and_then(|y| y.parse::<i32>().ok()));
                    if let Some(restart) = point.and_then(|(x, y)| controls.startup_hit(&m, x, y)) {
                        finish_startup(&m, &mut state, restart)
                    } else {
                        Ok(())
                    }
                }
                "sub" => open(&m, &mut state, true),
                "original" => original(&m),
                "help" => help(&m, &mut state),
                _ => Ok(()),
            };
            if let Err(e) = result {
                if state.closing {
                    break;
                }
                if probe {
                    return Err(e);
                }
                runtime_error(&m, dir, "Acción del usuario", &e);
            }
        }
        // Do not process queued seek/track/UI replies once the user requested
        // quit. mpv_terminate_destroy performs the complete native teardown.
        if state.closing {
            break;
        }
        if let Err(error) = player::poll_loading(&m, &mut state) {
            if probe {
                return Err(error);
            }
            runtime_error(&m, dir, "Preparación del vídeo", &error);
        }
        if state.closing {
            break;
        }
        if id == 8 || id == 17 || subs_changed || (id == 22 && reply.0 == 103) {
            if !state.pending_load {
                state.display_title = cineplayer_core::media::title(
                    &state.source,
                    &m.get("metadata").unwrap_or_default(),
                );
            }
            player::ask_resume(&m, &mut state)?;
            player::ask_view(&m, &mut state)?;
        }
        state.restore_position(&m)?;
        if let Err(error) = state.remember_ready(&m) {
            let _ = std::fs::write(dir.join("config/last-video-error.txt"), error);
        }
        if let Err(error) = ux::loaded(&m, &mut state) {
            runtime_error(&m, dir, "Historial", &error);
        }
        if let Err(error) = player::poll_detection(&m, &mut state) {
            if probe {
                return Err(error);
            }
            runtime_error(&m, dir, "Detección estructural 3D", &error);
        }
        if !state.pending_load
            && let Err(error) = state.features.apply(&m, state.passthrough)
        {
            if probe {
                return Err(error);
            }
            runtime_error(&m, dir, "Opciones de reproducción", &error);
        }
        if let Err(e) = controls.sync(&m, &state) {
            if probe {
                return Err(e);
            }
            runtime_error(&m, dir, "Controles", &e);
        }
        if let Err(error) = state.features.poll(
            &m,
            state.raw.is_some(),
            state.prefs.quality == cineplayer_core::stereo::Quality::Low,
            state.pending_load,
            state.automatic,
        ) {
            if probe {
                return Err(error);
            }
            runtime_error(&m, dir, "Lectura adaptativa", &error);
        }
        if let Some(sync) = &mut sync_probe {
            sync.tick(&m, &mut state)?;
        }
        if probe {
            // Audio-only playback never creates a video pipeline. Wait for its
            // actual output instead of requiring State::applied indefinitely.
            if ready.is_none() && probe_ready(&m, &state) {
                ready = Some(Instant::now());
            }
            if started.elapsed() > Duration::from_secs(play_seconds + 30) {
                return Err("Tiempo agotado al probar la reproducción".into());
            }
            if ready.is_some_and(|t| t.elapsed() > Duration::from_secs(play_seconds)) {
                let ui = std::env::var_os("ENIGMAX_PROBE_CONTROLS").is_some();
                if ui && !controls.rendered() {
                    return Err("No se han renderizado los controles inferiores".into());
                }
                let path = output.as_ref().ok_or("Falta captura")?;
                // There is no video image to capture in an audio-only session.
                // Still emit the real decoder/clock report below; never invent
                // a replacement screenshot or fail successful audio decoding.
                if m.get("video-params/w").is_some() {
                    m.command(&[
                        "screenshot-to-file",
                        path.to_str().ok_or("Ruta de captura inválida")?,
                        if ui
                            || startup_probe.is_some()
                            || std::env::var_os("ENIGMAX_PROBE_WINDOW").is_some()
                        {
                            "window"
                        } else {
                            "subtitles"
                        },
                    ])?;
                }
                let report = [
                    "title",
                    "pause",
                    "user-data/enigmax-startup",
                    "scale",
                    "dscale",
                    "hdr-compute-peak",
                    "demuxer-max-bytes",
                    "demuxer-max-back-bytes",
                    "current-ao",
                    "sub-delay",
                    "sub-start",
                    "sub-end",
                    "glsl-shaders",
                    "current-vo",
                    "blend-subtitles",
                    "sub-ass-video-aspect-override",
                    "vf",
                    "vo-passes",
                    "time-pos",
                    "duration",
                    "audio-delay",
                    "avsync",
                    "total-avsync-change",
                    "frame-drop-count",
                    "decoder-frame-drop-count",
                    "audio-pts",
                    "estimated-vf-fps",
                    "demuxer-cache-state",
                    "mpv-version",
                    "video-crop",
                    "video-aspect-override",
                    "video-params/w",
                    "video-params/h",
                    "video-out-params/dw",
                    "video-out-params/dh",
                    "video-out-params/stereo-in",
                    "osd-width",
                    "osd-height",
                    "hwdec-current",
                    "hwdec",
                    "hwdec-software-fallback",
                    "vd-lavc-threads",
                    "display-hidpi-scale",
                    "video-params/primaries",
                    "video-params/gamma",
                    "target-trc",
                    "target-prim",
                    "sid",
                    "sub-text",
                    "audio-codec-name",
                    "audio-params",
                    "audio-out-params",
                    "audio-device",
                    "audio-spdif",
                    "audio-exclusive",
                    "audio-channels",
                    "track-list",
                    "chapter-list",
                ]
                .iter()
                .map(|p| format!("{p}: {}", m.get(p).unwrap_or_default()))
                .collect::<Vec<_>>()
                .join("\n");
                std::fs::write(
                    path.with_extension("txt"),
                    format!(
                        "{}\nMPLS: {}\nMVC: {:?}\nPipeline: {}\nError MVC: {}\nASS 3D: {}",
                        format_args!(
                            "{report}\nVentana / monitor: {}",
                            windows::display_geometry(owner(&m)).unwrap_or_default()
                        ),
                        state.title,
                        state.raw,
                        state.pipeline,
                        m.mvc()?.error(),
                        state
                            .subtitles
                            .status(state.prefs.ass_mode, state.effective(&m))
                    ),
                )
                .map_err(|e| e.to_string())?;
                break;
            }
        }
    }
    state.flush_history();
    Ok(())
}
fn probe_ready(m: &Mpv, s: &State) -> bool {
    !s.pending_load
        && (s.applied.is_some()
            || (m.get("vid").as_deref() == Some("no")
                && m.get("audio-out-params/samplerate")
                    .and_then(|v| v.parse::<u32>().ok())
                    .is_some_and(|rate| rate > 0)
                && m.get("time-pos").is_some()))
}

fn main() {
    if let Err(e) = run() {
        let is_probe = std::env::args_os().nth(1).is_some_and(|v| v == "--probe");
        let logged = std::env::current_exe()
            .is_ok_and(|exe| std::fs::write(exe.with_file_name("ultimo-error.txt"), &e).is_ok());
        if !is_probe {
            let notice = i18n::known_message(&e).unwrap_or_else(|| {
                i18n::tr(if logged {
                    "No se pudo iniciar CinePlayer. Consulta el registro de inicio."
                } else {
                    "No se pudo iniciar CinePlayer."
                })
            });
            windows::message(&notice, true);
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cineplayer_core::stereo::Settings;
    #[test]
    fn portable_root_with_list_separators_keeps_script_and_shader_intact() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Sala;; Cine 正");
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(
            dir.join("assets/enigmax_controls.lua"),
            r#"
            mp.observe_property('glsl-shaders','native',function(_,v)
                if v and #v==1 then mp.set_property('user-data/qa-shader', v[1]) end
            end)"#,
        )
        .unwrap();
        let mut m =
            Mpv::new(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("libmpv-2.dll"))
                .unwrap();
        configure(&m, true, &dir).unwrap();
        m.init().unwrap();
        let path = dir.join("fx.glsl");
        let path = path.to_str().unwrap();
        player::set_shader(&m, path).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while m.user_data("user-data/qa-shader").as_deref() != Some(path) {
            assert!(std::time::Instant::now() < end);
            m.wait(0.02);
        }
    }
    #[test]
    #[ignore = "ENIGMAX_MEDIA_CASES: private read-only playback fixtures"]
    fn formats140_real_transports() {
        use std::path::Path;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for spec in std::env::var("ENIGMAX_MEDIA_CASES").unwrap().lines() {
            let (kind, path) = spec.split_once('|').unwrap();
            let temp = tempfile::tempdir().unwrap();
            let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
            configure(&m, true, root).unwrap();
            m.option("vo", "null").unwrap();
            m.option("ao", "null").unwrap();
            m.option("pause", "yes").unwrap();
            if kind == "menu" {
                m.option("disc-menu", "yes").unwrap();
            }
            m.init().unwrap();
            m.register_mvc(Box::new(mvc::Registry::new(
                &root.join("runtime/cine_mvc.dll"),
            )))
            .unwrap();
            let mut s = State::new(temp.path(), true);
            s.disc.worker = kind == "menu";
            s.disc.dvd_session = s.disc.worker;
            if kind == "mvc" {
                s.prefs.layout = Layout::Mvc;
                s.prefs.output = Output::Original;
            }
            eprintln!("CASE {kind} {path}");
            player::load(&m, &mut s, path, None).unwrap();
            if matches!(kind, "dsd_msbf" | "dst" | "codec2" | "aac") {
                let deadline = Instant::now() + Duration::from_secs(8);
                while m.get("audio-params/samplerate").is_none() || m.get("time-pos").is_none() {
                    assert!(Instant::now() < deadline, "audio load: {path}");
                    m.wait(0.01);
                }
                assert_eq!(m.get("audio-codec-name").as_deref(), Some(kind));
                if kind == "aac" {
                    assert_eq!(m.get("aid").as_deref(), Some("2"));
                }
                if matches!(kind, "dsd_msbf" | "dst") {
                    assert_eq!(s.disc.media, formats::Media::Sacd);
                    assert_eq!(m.get("chapter-list/count").as_deref(), Some("2"));
                }
                for target in [2.4, 0.15, 3.8, 0.0] {
                    m.command(&["seek", &target.to_string(), "absolute+exact"])
                        .unwrap();
                    while m.get("seeking").as_deref() != Some("no")
                        || m.get("time-pos")
                            .and_then(|v| v.parse::<f64>().ok())
                            .is_none_or(|t| (t - target).abs() > 0.06)
                    {
                        assert!(
                            Instant::now() < deadline,
                            "seek {path} {target} {:?}",
                            m.get("time-pos")
                        );
                        m.wait(0.01);
                    }
                }
                continue;
            }
            let end = Instant::now() + Duration::from_secs(12);
            while Instant::now() < end
                && (m.get("video-params/w").is_none() || m.get("time-pos").is_none())
            {
                m.wait(0.01);
            }
            eprintln!(
                "Transport {:?} {:?} {:?} {:?} {:?}",
                m.get("path"),
                m.get("video-params/w"),
                m.get("chapter-list/count"),
                m.get("audio-codec-name"),
                m.get("duration")
            );
            if kind == "pair" {
                let tt = std::env::var("ENIGMAX_TTML").unwrap();
                let file = s.imports.prepare(&tt, None).unwrap();
                m.command(&["sub-add", &file, "select"]).unwrap();
                m.command(&["seek", "0.5", "absolute+exact"]).unwrap();
                let until = Instant::now() + Duration::from_secs(6);
                while m.get("sub-text").as_deref() != Some("Hola") {
                    m.wait(0.01);
                    assert!(Instant::now() < until);
                }
                assert_eq!(s.imports.original(&file), tt);
                s.pending_load = false;
                for (id, width, height) in [
                    (1007, 640, 240),
                    (1008, 320, 240),
                    (1009, 320, 240),
                    (1010, 640, 240),
                    (1011, 640, 240),
                    (1012, 640, 180),
                    (1013, 320, 180),
                    (1014, 320, 360),
                    (1015, 320, 240),
                    (1000, 320, 240),
                ] {
                    if id == 1011 {
                        s.disc.conversion = Some(
                            formats::conversion(
                                &m,
                                id,
                                Some(std::env::var("ENIGMAX_RIGHT_EYE").unwrap()),
                            )
                            .unwrap(),
                        );
                        player::load(&m, &mut s, path, None).unwrap();
                    } else {
                        player::action(&m, &mut s, id).unwrap();
                    }
                    let end = Instant::now() + Duration::from_secs(8);
                    eprintln!("input {id}");
                    loop {
                        let event = m.wait(0.01);
                        if event.id == 8 {
                            s.pending_load = false;
                        }
                        if !s.pending_load
                            && m.get("video-params/w") == Some(width.to_string())
                            && m.get("video-params/h") == Some(height.to_string())
                        {
                            break;
                        }
                        assert!(
                            Instant::now() < end,
                            "{:?} {:?} {:?}",
                            m.get("lavfi-complex"),
                            m.get("video-params/w"),
                            m.get("video-params/h")
                        );
                    }
                    assert!(m.get("audio-codec-name").is_some());
                }
            }
            let w = match kind {
                "mpls" => "1280",
                "spatial" => "3840",
                "pair" => "320",
                "mvc" => "3840",
                "ssif" => "1920",
                "mjpeg" | "avs2" | "avs3" | "evc" | "jpegxs" => "320",
                "dvd" | "menu" => "720",
                _ => panic!(),
            };
            assert_eq!(m.get("video-params/w").as_deref(), Some(w));
            if kind == "mpls" {
                assert_eq!(s.title, 1060);
                assert_eq!(m.get("path").as_deref(), Some("bd://mpls/01060"));
            }
            if kind == "spatial" {
                assert_eq!(s.disc.media, formats::Media::Spatial(1, 0));
                assert_eq!(s.input_layout(&m), Layout::FullSbs);
            }
            if kind == "dvd" {
                assert_eq!(m.get("chapter-list/count").as_deref(), Some("3"));
            }
            if kind == "ssif" {
                assert_eq!(s.input_layout(&m), Layout::Mvc);
            }
            m.set("pause", "no").unwrap();
            let end = Instant::now() + Duration::from_secs(6);
            while !m
                .get("time-pos")
                .and_then(|p| p.parse::<f64>().ok())
                .is_some_and(|p| p > 0.15)
            {
                m.wait(0.01);
                assert!(Instant::now() < end, "no clock");
            }
            if kind == "dvd" {
                m.command(&["seek", "6.0", "absolute+exact"]).unwrap();
                let end = Instant::now() + Duration::from_secs(5);
                while m.get("chapter").as_deref() != Some("1") {
                    m.wait(0.01);
                    assert!(Instant::now() < end, "chapter {:?}", m.get("time-pos"));
                }
            }
        }
    }
    #[test]
    fn quit_enters_terminal_state_before_pending_control_replies() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut state = State::new(temp.path(), true);
        m.command_async(&["set", "invalid-property-for-shutdown-test", "x"], 3)
            .unwrap();
        let start = Instant::now();
        action(&m, &mut state, Action::Id(55)).unwrap();
        assert!(state.closing);
        // A queued action must not change preferences or submit more commands.
        action(&m, &mut state, Action::Id(31)).unwrap();
        assert!(!state.hdr_sdr);
        drop(m);
        assert!(start.elapsed() < Duration::from_secs(10));
    }
    #[test]
    fn chapter_navigation_reads_real_metadata_and_clamps_boundaries() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("pause", "yes"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        m.command(&[
            "loadfile",
            fixture_dir().join("chapters-qa.mkv").to_str().unwrap(),
        ])
        .unwrap();
        let until = Instant::now() + Duration::from_secs(8);
        while chapter_entries(&m).len() != 3 {
            m.wait(0.02);
            assert!(Instant::now() < until, "No se cargan los capítulos");
        }
        let entries = chapter_entries(&m);
        assert_eq!(entries[1].1, 8.0);
        assert_eq!(entries[1].2, "Segundo capítulo");
        for (step, expected) in [(-1, 0), (1, 1), (1, 2), (1, 2), (-1, 1)] {
            chapter_navigation(&m, Some(step)).unwrap();
            let until = Instant::now() + Duration::from_secs(3);
            while m.get("chapter").as_deref() != Some(&expected.to_string()) {
                m.wait(0.02);
                assert!(Instant::now() < until, "No se llega al capítulo {expected}");
            }
        }
    }
    fn fixture_dir() -> PathBuf {
        std::env::var_os("ENIGMAX_TEST_FIXTURES")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("verificacion/muestras")
            })
    }
    #[test]
    fn obsolete_depth_profiles_cannot_shift_real_video() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut s = State::new(temp.path(), true);
        for (name, layout) in [
            ("fullsbs.mkv", Layout::FullSbs),
            ("hsbs.mkv", Layout::HalfSbs),
            ("fullou.mkv", Layout::FullOu),
            ("hou.mkv", Layout::HalfOu),
        ] {
            s.prefs.layout = layout;
            s.prefs.output = Output::Original;
            player::load(
                &m,
                &mut s,
                root.join("verificacion/muestras")
                    .join(name)
                    .to_str()
                    .unwrap(),
                None,
            )
            .unwrap();
            pump(&mut m, &mut s, |m, s| {
                !s.pending_load && m.get("time-pos").is_some()
            });
            m.set("sid", "no").unwrap();
            for (output, delivery) in [
                (Output::Original, cineplayer_core::stereo::Delivery::Native),
                (
                    Output::Original,
                    cineplayer_core::stereo::Delivery::Anamorphic,
                ),
                (
                    Output::Original,
                    cineplayer_core::stereo::Delivery::FramePack,
                ),
                (Output::Anaglyph, cineplayer_core::stereo::Delivery::Native),
            ] {
                s.prefs.output = output;
                s.prefs.delivery = delivery;
                s.prefs = Settings::decode(&(s.prefs.encode() + "convergence=-0.02\n")).unwrap();
                s.applied = None;
                apply(&m, &mut s).unwrap();
                settle(&mut m, &mut s);
                let before = m.screenshot_pixels().unwrap();
                s.prefs = Settings::decode(&(s.prefs.encode() + "convergence=0.02\n")).unwrap();
                s.applied = None;
                apply(&m, &mut s).unwrap();
                settle(&mut m, &mut s);
                let after = m.screenshot_pixels().unwrap();
                assert!(
                    changed_pixels(&before, &after) <= 30,
                    "Obsolete profile changed {name} {output:?} {delivery:?}"
                );
            }
        }
    }
    #[test]
    fn obsolete_depth_profiles_preserve_subtitles_and_authored_ass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option(
            "log-file",
            root.join("verificacion/subtitle-depth.log")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        m.option("msg-level", "all=v").unwrap();
        m.init().unwrap();
        for (i, p) in ["sid", "sub-ass-extradata", "sub-text/ass-full"]
            .iter()
            .enumerate()
        {
            m.observe_string(p, 100 + i as u64).unwrap();
        }
        let mut s = State::new(temp.path(), true);
        s.prefs.layout = Layout::HalfSbs;
        s.prefs.output = Output::Original;
        player::load(
            &m,
            &mut s,
            root.join("verificacion/muestras/ass3d-black.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        pump(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("time-pos").is_some()
        });
        m.seek(1.0, true).unwrap();
        settle(&mut m, &mut s);
        fn centers(shot: &(usize, usize, Vec<u8>), horizontal: bool) -> [f64; 2] {
            let (w, h, pixels) = shot;
            let mut sums = [0_u64; 2];
            let mut counts = [0_u64; 2];
            for y in 0..*h {
                for x in 0..*w {
                    let i = (y * w + x) * 4;
                    if pixels[i..i + 3].iter().all(|v| *v > 200) {
                        let eye = if horizontal {
                            usize::from(x >= w / 2)
                        } else {
                            usize::from(y >= h / 2)
                        };
                        sums[eye] += x as u64;
                        counts[eye] += 1;
                    }
                }
            }
            assert!(
                counts.iter().all(|n| *n > 20),
                "Missing subtitle eye: {counts:?}"
            );
            [
                sums[0] as f64 / counts[0] as f64,
                sums[1] as f64 / counts[1] as f64,
            ]
        }
        for extension in ["srt", "ass", "sup"] {
            if extension == "sup" {
                player::load(
                    &m,
                    &mut s,
                    root.join("verificacion/muestras/depth-qa-pgs.mkv")
                        .to_str()
                        .unwrap(),
                    None,
                )
                .unwrap();
                pump(&mut m, &mut s, |m, s| {
                    !s.pending_load && m.get("time-pos").is_some()
                });
                m.set("sid", "1").unwrap();
            } else {
                m.command(&[
                    "sub-add",
                    root.join(format!("verificacion/muestras/depth-qa.{extension}"))
                        .to_str()
                        .unwrap(),
                    "select",
                ])
                .unwrap();
            }
            settle(&mut m, &mut s);
            m.seek(0.0, true).unwrap();
            m.set("pause", "no").unwrap();
            settle(&mut m, &mut s);
            m.set("pause", "yes").unwrap();
            for layout in [
                Layout::FullSbs,
                Layout::HalfSbs,
                Layout::FullOu,
                Layout::HalfOu,
            ] {
                s.prefs.layout = layout;
                s.prefs.ass_mode = cineplayer_core::ass3d::Mode::Off;
                let mut measurements = vec![];
                for depth in [-0.02, 0.0, 0.02] {
                    s.prefs = Settings::decode(&format!("{}sub_depth={depth}\n", s.prefs.encode()))
                        .unwrap();
                    s.applied = None;
                    apply(&m, &mut s).unwrap();
                    settle(&mut m, &mut s);
                    m.command(&[
                        "screenshot-to-file",
                        root.join(format!(
                            "verificacion/depth-{extension}-{layout:?}-{depth:.2}.png"
                        ))
                        .to_str()
                        .unwrap(),
                        "subtitles",
                    ])
                    .unwrap();
                    measurements.push(centers(
                        &m.screenshot_pixels().unwrap(),
                        layout.horizontal(),
                    ));
                }
                assert!(
                    (measurements[2][0] - measurements[0][0]).abs() < 0.5,
                    "Left {extension} {layout:?}: {measurements:?}"
                );
                assert!(
                    (measurements[2][1] - measurements[0][1]).abs() < 0.5,
                    "Right {extension} {layout:?}: {measurements:?}"
                );
                println!("{extension} {layout:?}: measured subtitle centers {measurements:?}");
            }
        }
        // Keep the live decode position: seeking here hides stale GOP packets
        // during the gpu-next -> gpu switch on hardware decoders.
        let paused_at: f64 = m.get("time-pos").unwrap().parse().unwrap();
        // Restore the stereoscopic ASS. Its original disparity remains;
        // obsolete profile depth must not shift either authored eye position.
        m.command(&[
            "sub-add",
            root.join("verificacion/muestras/ass3d-sbs.ass")
                .to_str()
                .unwrap(),
            "select",
        ])
        .unwrap();
        s.prefs.layout = Layout::HalfSbs;
        s.prefs.ass_mode = cineplayer_core::ass3d::Mode::Sbs;
        settle(&mut m, &mut s);
        let mut measurements = vec![];
        for depth in [-0.02, 0.02] {
            s.prefs =
                Settings::decode(&format!("{}sub_depth={depth}\n", s.prefs.encode())).unwrap();
            s.applied = None;
            apply(&m, &mut s).unwrap();
            settle(&mut m, &mut s);
            measurements.push(centers(&m.screenshot_pixels().unwrap(), true));
        }
        assert!(
            (measurements[1][0] - measurements[0][0]).abs() < 0.5,
            "Packed ASS left {measurements:?}"
        );
        assert!(
            (measurements[1][1] - measurements[0][1]).abs() < 0.5,
            "Packed ASS right {measurements:?}"
        );
        assert_eq!(m.get("pause").as_deref(), Some("yes"));
        let after: f64 = m.get("time-pos").unwrap().parse().unwrap();
        assert!((paused_at - after).abs() < 0.05, "{paused_at} -> {after}");
        drop(m);
        let log = std::fs::read(root.join("verificacion/subtitle-depth.log")).unwrap();
        let log = String::from_utf8_lossy(&log);
        assert!(log.contains("playback restart complete"));
        for error in ["Missing reference picture", "Error while decoding frame"] {
            assert!(!log.contains(error), "{error} in subtitle-depth.log");
        }
    }
    fn settle(m: &mut Mpv, s: &mut State) {
        let until = Instant::now() + Duration::from_millis(400);
        pump(m, s, |_, _| Instant::now() >= until);
    }
    fn changed_pixels(a: &(usize, usize, Vec<u8>), b: &(usize, usize, Vec<u8>)) -> usize {
        let w = a.0.min(b.0).min(960);
        let h = a.1.min(b.1).min(540);
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let ai = ((y * a.1 / h) * a.0 + x * a.0 / w) * 4;
                let bi = ((y * b.1 / h) * b.0 + x * b.0 / w) * 4;
                a.2[ai..ai + 3]
                    .iter()
                    .zip(&b.2[bi..bi + 3])
                    .any(|(a, b)| a.abs_diff(*b) > 32)
            })
            .count()
    }
    #[test]
    #[ignore = "ENIGMAX_TEST_CLEAR_DISC_ISO: clear single-clip Blu-ray with two audio tracks, subtitles and duration > 120s"]
    fn clear_iso_fallback_seeks_tracks_and_quit() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = std::env::var("ENIGMAX_TEST_CLEAR_DISC_ISO").unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        if let Some(log) = std::env::var_os("ENIGMAX_TEST_ISO_LOG") {
            m.option("log-file", log.to_str().unwrap()).unwrap();
            m.option("msg-level", "all=debug").unwrap();
        }
        m.init().unwrap();
        m.register_mvc(Box::new(mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        let mut state = State::new(temp.path(), true);
        player::load(&m, &mut state, &path, None).unwrap();
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let e = m.wait(0.05);
            if e.id == 8 {
                state.pending_load = false;
                apply(&m, &mut state).unwrap();
                println!("Native ISO opened without a fallback");
                break;
            }
            if e.id == 7 && !e.data.is_null() && unsafe { (*e.data.cast::<EndFile>()).reason } == 4
            {
                assert!(player::fallback_disc(&m, &mut state).unwrap());
                break;
            }
            assert!(
                Instant::now() < until,
                "No load result from the Blu-ray reader"
            );
        }
        pump(&mut m, &mut state, |m, s| {
            !s.pending_load && m.get("video-params/w").is_some() && m.get("duration").is_some()
        });
        let duration = m.get("duration").unwrap().parse::<f64>().unwrap();
        assert!(duration.is_finite() && duration > 120.);
        println!(
            "ISO direct={}, width={:?}, duration={duration}",
            state.disc_direct,
            m.get("video-params/w")
        );
        for target in [120.0, duration * 0.5, duration - 10., 30.0] {
            m.seek(target, true).unwrap();
            pump(&mut m, &mut state, |m, _| {
                m.get("time-pos")
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| (v - target).abs() < 0.15)
            });
            println!("ISO seek {target}: {:?}", m.get("time-pos"));
        }
        let (_, _, tracks) = track_menus(&m, &state).unwrap();
        let mut audio = 0;
        let mut sub = 0;
        for (_, track) in tracks {
            if let Action::Track(key, value) = track {
                if key == "aid" && audio < 2 {
                    action(&m, &mut state, Action::Track(key.clone(), value.clone())).unwrap();
                    pump(&mut m, &mut state, |m, _| {
                        m.get(&key).as_deref() == Some(value.as_str())
                    });
                    audio += 1;
                }
                if key == "sid" && value != "no" && sub == 0 {
                    action(&m, &mut state, Action::Track(key.clone(), value.clone())).unwrap();
                    pump(&mut m, &mut state, |m, _| {
                        m.get(&key).as_deref() == Some(value.as_str())
                    });
                    sub += 1;
                }
            }
        }
        assert_eq!((audio, sub), (2, 1));
        action(&m, &mut state, Action::Id(55)).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let event = m.wait(0.05);
            if event.id != 0 {
                println!("ISO quit event={} error={}", event.id, event.error);
            }
            if event.id == 1 {
                break;
            }
            assert!(Instant::now() < until);
        }
    }
    #[test]
    fn clear_disc_stream_is_verified_and_malformed_or_multiclip_is_rejected() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        for dir in ["AACS", "BDMV/PLAYLIST", "BDMV/STREAM"] {
            std::fs::create_dir_all(temp.path().join(dir)).unwrap();
        }
        std::fs::write(
            temp.path().join("AACS/Unit_Key_RO.inf"),
            b"synthetic metadata only",
        )
        .unwrap();
        let playlist = |count: u16| {
            let mut b = vec![0u8; 42];
            b[..8].copy_from_slice(b"MPLS0300");
            b[8..12].copy_from_slice(&32u32.to_be_bytes());
            b[38..40].copy_from_slice(&count.to_be_bytes());
            for _ in 0..count {
                b.extend_from_slice(&20u16.to_be_bytes());
                let mut item = [0u8; 20];
                item[..5].copy_from_slice(b"00001");
                item[12..16].copy_from_slice(&63000u32.to_be_bytes());
                item[16..20].copy_from_slice(&333000u32.to_be_bytes());
                b.extend_from_slice(&item);
            }
            b
        };
        let mpls = temp.path().join("BDMV/PLAYLIST/00000.mpls");
        std::fs::write(&mpls, playlist(1)).unwrap();
        let stream = temp.path().join("BDMV/STREAM/00001.m2ts");
        std::fs::copy(fixture_dir().join("disc-clear.m2ts"), &stream).unwrap();
        let registry = mvc::Registry::new(&root.join("runtime/cine_mvc.dll"));
        let info = registry
            .prepare_disc(temp.path().to_str().unwrap(), 0, "cine-disc://test")
            .unwrap();
        assert!((info.duration - 6.0).abs() < 0.001);
        // A synthetic disc with no Blu-ray index fails the normal open.
        // Its clear MPEG-TS clip must still play through the fallback exactly once.
        {
            let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
            configure(&m, true, root).unwrap();
            m.option("pause", "yes").unwrap();
            m.init().unwrap();
            m.register_mvc(Box::new(mvc::Registry::new(
                &root.join("runtime/cine_mvc.dll"),
            )))
            .unwrap();
            let mut state = State::new(temp.path(), true);
            state.source = temp.path().to_str().unwrap().to_string();
            state.title = 0;
            state.titles.push(mvc::Title {
                playlist: 0,
                clips: 1,
                duration: 6.,
                stereo: 0,
                repeated: 0,
            });
            m.set("bluray-device", &state.source).unwrap();
            m.command(&["loadfile", "bd://mpls/00000", "replace"])
                .unwrap();
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                let e = m.wait(0.05);
                assert_ne!(e.id, 8, "Unexpected native open of incomplete test disc");
                if e.id == 7 && !e.data.is_null() {
                    assert_eq!(unsafe { (*e.data.cast::<EndFile>()).reason }, 4);
                    break;
                }
                assert!(Instant::now() < until);
            }
            assert!(player::fallback_disc(&m, &mut state).unwrap());
            pump(&mut m, &mut state, |m, s| {
                // Stream metadata can precede the first decoded frame.
                !s.pending_load
                    && m.get("video-params/w").is_some()
                    && m.with_frame("video", |w, h, _, bytes| {
                        w > 0 && h > 0 && !bytes.is_empty()
                    })
                    .unwrap_or(false)
            });
            assert!(state.disc_direct && m.get("path").unwrap().starts_with("cine-disc://"));
            assert!(
                !player::fallback_disc(&m, &mut state).unwrap(),
                "No retry loops"
            );
            println!("Recovered synthetic disc after native error, no retry loop");
        }
        std::fs::write(&mpls, playlist(2)).unwrap();
        assert!(
            registry
                .prepare_disc(temp.path().to_str().unwrap(), 0, "cine-disc://bad")
                .is_err()
        );
        std::fs::write(&mpls, playlist(1)).unwrap();
        std::fs::write(&stream, vec![0xa5u8; 65536]).unwrap();
        assert!(
            registry
                .prepare_disc(temp.path().to_str().unwrap(), 0, "cine-disc://bad")
                .is_err()
        );
    }
    #[test]
    fn all_context_actions_are_reachable_from_the_four_toolbar_menus() {
        fn leaves(entries: &[popup::Entry], out: &mut std::collections::BTreeMap<u32, String>) {
            for e in entries {
                if !e.children.is_empty() {
                    leaves(&e.children, out);
                } else if e.enabled && e.id > 0 {
                    out.insert(e.id, e.label.clone());
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut s = State::new(root, true);
        player::load(
            &m,
            &mut s,
            fixture_dir().join("metadata-qa.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        pump(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("track-list/count").as_deref() == Some("5")
        });
        s.titles.push(mvc::Title::default());
        let full = build_menu(&m, &s, false).unwrap().0;
        let remaining = build_menu(&m, &s, true).unwrap().0;
        let (audio, subs, _) = track_menus(&m, &s).unwrap();
        let items = full.entries().unwrap();
        let configuration = items.iter().find(|e| e.label == "Configuración").unwrap();
        let mut configuration_actions = std::collections::BTreeMap::new();
        leaves(&configuration.children, &mut configuration_actions);
        for id in [8501, 8502, 8503, 8504, 8505, 8506, 8550, 8551, 8552, 8553] {
            assert!(!configuration_actions.contains_key(&id));
        }
        for id in [8533, 8534, 8530, 8531, 8540, 8541, 8542, 8543, 8554] {
            assert!(configuration_actions.contains_key(&id));
        }
        let navigation = items.iter().find(|e| e.label == "Navegación").unwrap();
        assert!(items.iter().any(|e| e.id == 8501));
        assert!(!navigation.children.iter().any(|e| e.id == 8501));
        let playback = items.iter().find(|e| e.label == "Reproducción").unwrap();
        assert_eq!(playback.children.iter().filter(|e| e.enabled).count(), 4);
        let audio_items = audio.entries().unwrap();
        assert!(
            audio_items
                .iter()
                .any(|e| e.label == "Filtros"
                    && e.children.iter().filter(|c| c.enabled).count() == 3)
        );
        assert!(!audio_items.iter().any(|e| e.id == 7060));
        assert!(
            !subs
                .entries()
                .unwrap()
                .iter()
                .any(|e| e.id == 58 || e.id == 7130)
        );

        let stereo = player::stereo_menu(&m, &s).unwrap().entries().unwrap();
        assert_eq!(stereo.iter().filter(|e| e.id == 1550).count(), 1);
        assert!(!items.iter().any(|e| e.id == 1550));
        let stereo_root = items
            .iter()
            .find(|e| e.label.starts_with("Vídeo 3D"))
            .unwrap();
        assert_eq!(
            stereo_root.children.iter().filter(|e| e.id == 1550).count(),
            1
        );
        assert!(!stereo.iter().any(|e| e.label == "Avanzado"));
        let advanced = &stereo;
        let brightness = advanced
            .iter()
            .find(|e| e.label == "Ajuste de brillo por ojo")
            .unwrap();
        assert_eq!(brightness.id, 1062);
        assert!(brightness.children.is_empty());
        assert!(!advanced.iter().any(|e| matches!(e.id, 1064 | 1068)));
        let index = advanced.iter().position(|e| e.id == 1062).unwrap();
        assert_eq!(
            (advanced[index + 1].id, advanced[index + 1].label.as_str()),
            (1066, "Crosstalk")
        );
        assert!(advanced.iter().any(|e| e.label == "Algoritmo anaglifo"));
        assert!(!advanced.iter().any(|e| e.label == "Método de color"));
        assert!(
            !brightness
                .children
                .iter()
                .any(|e| e.id == 1069 || e.id == 1070)
        );
        assert!(stereo.iter().any(|e| e.label == "Formato 3D de entrada"));
        let subtitle_entries = subs.entries().unwrap();
        let appearance = subtitle_entries.iter().find(|e| e.id == 7140).unwrap();
        assert_eq!(appearance.label, "Aspecto de subtítulos…");
        assert!(appearance.enabled && appearance.children.is_empty());
        assert!(
            !subtitle_entries
                .iter()
                .any(|e| matches!(e.id, 7141 | 7142 | 7131))
        );
        let mut all = std::collections::BTreeMap::new();
        let mut toolbar = std::collections::BTreeMap::new();
        leaves(&full.entries().unwrap(), &mut all);
        for menu in [remaining, player::stereo_menu(&m, &s).unwrap(), audio, subs] {
            leaves(&menu.entries().unwrap(), &mut toolbar);
        }
        assert_eq!(
            all, toolbar,
            "An action was omitted or renamed in one access path"
        );
        let labels: Vec<_> = items
            .iter()
            .find(|e| e.label == "Imagen")
            .unwrap()
            .children
            .iter()
            .map(|e| e.label.clone())
            .collect();
        let hdr = labels.iter().position(|l| l == "Color / HDR").unwrap();
        assert_eq!(labels[hdr + 1], "Calidad / consumo");
        assert!(
            !player::stereo_menu(&m, &s)
                .unwrap()
                .labels()
                .iter()
                .any(|l| l == "Calidad / consumo")
        );
        assert!(
            all.values()
                .any(|l| l.starts_with("Español") && l.contains("AAC"))
        );
        assert!(all.values().any(|l| l.contains("SRT")));
    }
    #[test]
    fn low_consumption_limits_resources_and_restores_every_existing_profile() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        m.option("autofit", "640x360").unwrap();
        m.init().unwrap();
        let mut s = State::new(root, true);
        player::load(
            &m,
            &mut s,
            fixture_dir().join("ass3d-hsbs.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        pump(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("video-params/w").is_some()
        });
        s.prefs.layout = Layout::HalfSbs;
        s.prefs.output = Output::Anaglyph;
        s.prefs.ass_mode = cineplayer_core::ass3d::Mode::Off;
        let keys = [
            "demuxer-max-bytes",
            "demuxer-max-back-bytes",
            "scale",
            "dscale",
            "hdr-compute-peak",
            "hwdec",
            "tone-mapping",
        ];
        for old in [
            cineplayer_core::stereo::Quality::Balanced,
            cineplayer_core::stereo::Quality::High,
            cineplayer_core::stereo::Quality::Compatibility,
        ] {
            s.prefs.quality = old;
            s.applied = None;
            apply(&m, &mut s).unwrap();
            settle(&mut m, &mut s);
            let original = keys.map(|k| m.get(k));
            let before = m.screenshot_pixels_kind("window").unwrap();
            player::action(&m, &mut s, 1053).unwrap();
            settle(&mut m, &mut s);
            assert_eq!(m.get("scale").as_deref(), Some("bilinear"));
            assert_eq!(m.get("hdr-compute-peak").as_deref(), Some("no"));
            assert!(
                m.get("demuxer-max-bytes").unwrap().parse::<u64>().unwrap() <= 16 * 1024 * 1024
            );
            assert_eq!(m.get("demuxer-max-back-bytes").as_deref(), Some("0"));
            assert_eq!(m.get("video-dec-params/w").as_deref(), Some("1920"));
            s.prefs.quality = old;
            s.applied = None;
            apply(&m, &mut s).unwrap();
            settle(&mut m, &mut s);
            assert_eq!(
                keys.map(|k| m.get(k)),
                original,
                "Low settings leaked into {old:?}"
            );
            let after = m.screenshot_pixels_kind("window").unwrap();
            assert_eq!((before.0, before.1), (after.0, after.1));
            let changed = before
                .2
                .as_chunks::<4>()
                .0
                .iter()
                .zip(after.2.as_chunks::<4>().0.iter())
                .filter(|(a, b)| a != b)
                .count();
            assert!(
                changed <= (before.0 * before.1 / 100).max(30),
                "Rendered output was not restored: {old:?}, changed {changed}"
            );
        }
    }
    #[test]
    fn toolbar_menu_keeps_all_other_context_options_including_disc_titles() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut state = State::new(root, true);
        state.titles.push(mvc::Title::default());
        let all = build_menu(&m, &state, false).unwrap().0.labels();
        let remaining = build_menu(&m, &state, true).unwrap().0.labels();
        let expected: Vec<_> = all
            .into_iter()
            .filter(|s| {
                !s.starts_with("Vídeo 3D") && s != "Pista de audio" && s != "Pista de subtítulos"
            })
            .collect();
        assert_eq!(remaining, expected);
        assert!(remaining.iter().any(|s| s.starts_with("Títulos Blu-ray")));
        assert!(remaining.iter().any(|s| s == "Acerca de"));
    }
    #[test]
    fn native_fullscreen_covers_monitor_and_software_decode_is_available() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("hwdec", "no").unwrap(); // exercise the final fallback path from startup
        m.option("pause", "no").unwrap();
        m.init().unwrap();
        let file = fixture_dir().join("fullsbs.mkv");
        m.command(&["loadfile", file.to_str().unwrap()]).unwrap();
        fn wait_for(m: &mut Mpv, condition: impl Fn(&Mpv) -> bool) {
            let limit = Instant::now() + Duration::from_secs(10);
            while Instant::now() < limit {
                m.wait(0.05);
                if condition(m) {
                    return;
                }
            }
            panic!(
                "Fullscreen/software state not reached: {:?}; {:?}",
                m.get("time-pos"),
                windows::display_geometry(owner(m))
            );
        }
        wait_for(&mut m, |m| {
            m.get("time-pos")
                .and_then(|v| v.parse::<f64>().ok())
                .is_some_and(|v| v > 0.2)
        });
        assert_eq!(m.get("hwdec-current").as_deref(), Some("no"));
        println!(
            "Software verified; initial geometry: {:?}",
            windows::display_geometry(owner(&m))
        );
        for renderer in ["gpu-next", "gpu"] {
            m.set("vo", renderer).unwrap();
            for _ in 0..2 {
                m.set("fullscreen", "yes").unwrap();
                wait_for(&mut m, |m| {
                    windows::display_geometry(owner(m))
                        .is_some_and(|g| g["client"] == g["monitor"] && g["borderStyle"] == 0)
                });
                let geometry = windows::display_geometry(owner(&m)).unwrap();
                assert_eq!(geometry["perMonitorV2"], true, "{geometry}");
                println!("Fullscreen {renderer}: {geometry}");
                m.set("fullscreen", "no").unwrap();
                wait_for(&mut m, |m| {
                    windows::display_geometry(owner(m)).is_some_and(|g| g["borderStyle"] != 0)
                });
            }
        }
    }
    #[test]
    fn live_glasses_inversion_2d_and_full_sbs_change_rendered_pixels() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let samples = fixture_dir();
        for (sample, layout, has_ass) in [
            ("fullsbs.mkv", Layout::FullSbs, false),
            ("ass3d-hsbs.mkv", Layout::HalfSbs, true),
            ("ass3d-hou.mkv", Layout::HalfOu, true),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
            configure(&m, true, root).unwrap();
            m.init().unwrap();
            for (i, p) in ["sid", "sub-ass-extradata", "sub-text/ass-full"]
                .iter()
                .enumerate()
            {
                m.observe_string(p, 100 + i as u64).unwrap();
            }
            let mut s = State::new(temp.path(), true);
            s.prefs.layout = layout;
            s.prefs.output = Output::Anaglyph;
            player::load(&m, &mut s, samples.join(sample).to_str().unwrap(), None).unwrap();
            pump(&mut m, &mut s, |m, s| {
                !s.pending_load
                    && m.get("time-pos").is_some()
                    && (!has_ass
                        || s.subtitles
                            .active(s.prefs.ass_mode, s.effective(m))
                            .is_some())
            });
            let mut previous = None;
            for id in 1200..=1204 {
                player::action(&m, &mut s, id).unwrap();
                settle(&mut m, &mut s);
                let shot = m.screenshot_pixels().unwrap();
                if let Some(old) = previous {
                    assert!(
                        changed_pixels(&old, &shot) > 30,
                        "Gafas {id}: no cambian los píxeles de {sample}"
                    );
                }
                previous = Some(shot);
            }
            player::action(&m, &mut s, 1200).unwrap();
            settle(&mut m, &mut s);
            let before = m.screenshot_pixels().unwrap();
            player::action(&m, &mut s, 1024).unwrap();
            settle(&mut m, &mut s);
            let swapped = m.screenshot_pixels().unwrap();
            assert!(
                changed_pixels(&before, &swapped) > 30,
                "Invertir no cambia {sample}"
            );
            player::action(&m, &mut s, 1210).unwrap();
            settle(&mut m, &mut s);
            assert_eq!(s.prefs.output, Output::Left);
            assert!(!s.prefs.swap);
            let left = m.screenshot_pixels().unwrap();
            assert!(
                changed_pixels(&swapped, &left) > 30,
                "2D no cambia {sample}"
            );
            for (id, w, h) in [(1221, 16, 9), (1222, 1920, 2205)] {
                player::action(&m, &mut s, id).unwrap();
                settle(&mut m, &mut s);
                let shot = m.screenshot_pixels().unwrap();
                // Legacy gpu screenshots use the source display size (video.c:
                // gl_video_screenshot), independently of MAIN texture dimensions.
                // Verify the declared target texture, executed pass and final aspect.
                if id == 1222 {
                    let source = std::fs::read_to_string(m.get("glsl-shaders").unwrap()).unwrap();
                    assert!(source.contains(&format!("//!WIDTH {w}\n//!HEIGHT {h}")));
                    assert!(
                        m.get("vo-passes")
                            .unwrap()
                            .contains("Enigmax Frame Packing")
                    );
                } else {
                    assert!(!m.get("glsl-shaders").unwrap_or_default().contains("3840"));
                }
                assert!(
                    (shot.0 as f64 / shot.1 as f64 - w as f64 / h as f64).abs() < 0.01,
                    "Aspecto Full SBS {sample}"
                );
                if id == 1222 {
                    let gap = ((shot.1 as f64 * 0.5) as usize).min(shot.1 - 1);
                    assert!(
                        shot.2[gap * shot.0 * 4..(gap + 1) * shot.0 * 4]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|p| p[..3].iter().all(|v| *v < 5)),
                        "Separación FramePack no negra"
                    );
                    if !has_ass {
                        let pixel = |s: &(usize, usize, Vec<u8>), y: f64| {
                            let i =
                                ((s.1 as f64 * y) as usize * s.0 + (s.0 as f64 * 0.2) as usize) * 4;
                            s.2[i..i + 3].to_vec()
                        };
                        let upper = pixel(&shot, 0.25);
                        let lower = pixel(&shot, 0.75);
                        assert!(upper.iter().zip(&lower).any(|(a, b)| a.abs_diff(*b) > 80));
                        player::action(&m, &mut s, 1024).unwrap();
                        settle(&mut m, &mut s);
                        let swapped = m.screenshot_pixels().unwrap();
                        assert!(
                            upper
                                .iter()
                                .zip(pixel(&swapped, 0.75))
                                .all(|(a, b)| a.abs_diff(b) < 5)
                        );
                        assert!(
                            lower
                                .iter()
                                .zip(pixel(&swapped, 0.25))
                                .all(|(a, b)| a.abs_diff(b) < 5)
                        );
                        player::action(&m, &mut s, 1024).unwrap();
                        settle(&mut m, &mut s);
                    }
                }
            }
            player::action(&m, &mut s, 1020).unwrap();
            settle(&mut m, &mut s);
            assert_eq!(s.prefs.delivery, cineplayer_core::stereo::Delivery::Native);
            assert!(
                m.get("glsl-shaders").unwrap_or_default().is_empty(),
                "Original debe evitar la textura de resolución fija"
            );
            println!(
                "{sample}: cinco gafas, inversión, 2D y ambos tamaños Full SBS verificados por píxeles"
            );
        }
    }
    #[test]
    fn each_user_open_resets_view_but_keeps_glasses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut s = State::new(root, false);
        s.prefs.layout = Layout::FullSbs;
        s.prefs.output = Output::Anaglyph;
        s.prefs.glasses = Glasses::GreenMagenta;
        s.prefs.swap = true;
        s.view_choice_made = true;
        s.new_open();
        assert!(!s.view_choice_made);
        assert_eq!(s.prefs.layout, Layout::Auto);
        assert_eq!(s.prefs.output, Output::Left);
        assert_eq!(s.prefs.glasses, Glasses::GreenMagenta);
        assert!(!s.prefs.swap);
        s.view_choice_made = true;
        s.new_open();
        assert!(!s.view_choice_made);
        assert!(APP_NAME_VERSION.ends_with(VERSION));
    }
    fn pump(m: &mut Mpv, s: &mut State, condition: impl Fn(&Mpv, &State) -> bool) {
        let limit = Instant::now() + Duration::from_secs(10);
        while Instant::now() < limit {
            let event = m.wait(0.05);
            let (id, cookie) = (event.id, event.userdata);
            if id == 5 && cookie & (1_u64 << 63) != 0 {
                m.seek_reply(cookie).unwrap();
            }
            if id == 8 {
                s.pending_load = false;
            }
            let changed = if id == 22 || id == 8 {
                player::subtitle_event(m, s).unwrap()
            } else {
                false
            };
            if id == 8 || id == 17 || changed {
                apply(m, s).unwrap();
            }
            s.restore_tracks(m).unwrap();
            s.capture_tracks(m);
            s.restore_position(m).unwrap();
            s.remember_ready(m).unwrap();
            if condition(m, s) {
                return;
            }
        }
        panic!(
            "No se alcanzó el estado esperado: {} · VO {:?} · posición {:?} · pausa {:?} · archivo {:?} · geometría {:?}",
            s.subtitles.status(s.prefs.ass_mode, s.effective(m)),
            m.get("current-vo"),
            m.get("time-pos"),
            m.get("pause"),
            m.get("path"),
            windows::display_geometry(owner(m)),
        );
    }
    #[test]
    fn asynchronous_seek_tracks_stop_reload_and_quit() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut s = State::new(root, true);
        m.seek(10.0, false).unwrap(); // no file: no command and no error dialog
        assert!(m.seek(f64::NAN, true).is_err());
        let file = fixture_dir().join("pistas-qa.mkv");
        for round in 0..3 {
            player::load(&m, &mut s, file.to_str().unwrap(), None).unwrap();
            pump(&mut m, &mut s, |m, s| {
                !s.pending_load && m.get("track-list/count").as_deref() == Some("5")
            });
            let (_, _, tracks) = track_menus(&m, &s).unwrap();
            assert_eq!(
                tracks
                    .iter()
                    .filter(|(_, a)| matches!(a, Action::Track(..)))
                    .count(),
                5
            ); // two audio, two subtitles, subtitles off
            action(&m, &mut s, Action::Track("aid".into(), "2".into())).unwrap();
            action(&m, &mut s, Action::Track("sid".into(), "2".into())).unwrap();
            pump(&mut m, &mut s, |m, _| {
                m.get("aid").as_deref() == Some("2") && m.get("sid").as_deref() == Some("2")
            });
            let start = Instant::now();
            for i in 0..100 {
                m.seek((i % 20) as f64, true).unwrap();
            }
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "Las búsquedas no deben esperar a la decodificación"
            );
            pump(&mut m, &mut s, |m, _| {
                m.get("time-pos")
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| (v - 19.0).abs() < 0.15)
            });
            m.seek(1e8, true).unwrap();
            pump(&mut m, &mut s, |m, _| {
                m.get("time-pos")
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| (29.8..=30.1).contains(&v))
            });
            action(&m, &mut s, Action::Track("sid".into(), "no".into())).unwrap();
            pump(&mut m, &mut s, |m, _| m.get("sid").as_deref() == Some("no"));
            m.seek(1.0, true).unwrap();
            m.command_async(&["stop"], 0).unwrap();
            m.reset_seeks();
            let until = Instant::now() + Duration::from_secs(5);
            while m.get("idle-active").as_deref() != Some("yes") && Instant::now() < until {
                m.wait(0.05);
            }
            assert_eq!(
                m.get("idle-active").as_deref(),
                Some("yes"),
                "Cierre de archivo en ciclo {round}"
            );
            m.seek(10.0, false).unwrap();
        }
        action(&m, &mut s, Action::Id(55)).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let event = m.wait(0.05);
            if event.id == 1 {
                break;
            }
            assert!(
                Instant::now() < until,
                "El cierre debe completar sin diálogos"
            );
        }
    }
    #[test]
    #[ignore = "Requires ENIGMAX_TEST_MVC_ISO pointing to an explicitly authorized user ISO"]
    fn mvc_seeks_and_quit_during_decode() {
        let path = std::env::var("ENIGMAX_TEST_MVC_ISO").expect("Provide authorized ISO path");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        m.register_mvc(Box::new(mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        let mut s = State::new(root, true);
        s.prefs.layout = Layout::Mvc;
        s.prefs.output = Output::Anaglyph;
        player::load(&m, &mut s, &path, None).unwrap();
        pump(&mut m, &mut s, |m, s| {
            !s.pending_load && s.raw.is_some() && m.get("time-pos").is_some()
        });
        assert!(
            !chapter_entries(&m).is_empty(),
            "La ISO MVC pierde los capítulos del título"
        );
        println!("Capítulos MVC importados: {}", chapter_entries(&m).len());
        let start = Instant::now();
        for i in 0..100 {
            m.seek((i % 60 + 1) as f64, true).unwrap();
        }
        println!("MVC: 100 seek requests submitted in {:?}", start.elapsed());
        pump(&mut m, &mut s, |m, _| {
            m.get("time-pos")
                .and_then(|v| v.parse::<f64>().ok())
                .is_some_and(|v| (v - 40.0).abs() < 0.15)
        });
        m.seek(120.0, true).unwrap();
        let shutdown = Instant::now();
        action(&m, &mut s, Action::Id(55)).unwrap();
        loop {
            if m.wait(0.05).id == 1 {
                break;
            }
            assert!(
                shutdown.elapsed() < Duration::from_secs(10),
                "MVC no terminó durante el cierre"
            );
        }
        drop(m);
        assert!(shutdown.elapsed() < Duration::from_secs(10));
        println!(
            "MVC quit including decoder destruction: {:?}",
            shutdown.elapsed()
        );
    }
    #[test]
    fn ass_stereo_track_switch_seek_and_external_subtitles() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        for (i, key) in ["sid", "sub-ass-extradata", "sub-text/ass-full"]
            .iter()
            .enumerate()
        {
            m.observe_string(key, i as u64).unwrap();
        }
        let mut s = State::new(root, true);
        s.prefs.layout = Layout::HalfSbs;
        s.prefs.output = Output::Anaglyph;
        player::load(
            &m,
            &mut s,
            fixture_dir().join("ass3d-hsbs.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        let active = |m: &Mpv, s: &State| {
            s.subtitles
                .active(s.prefs.ass_mode, s.effective(m))
                .is_some()
                && m.get("current-vo").as_deref() == Some("gpu")
        };
        pump(&mut m, &mut s, active);
        assert_eq!(m.get("blend-subtitles").as_deref(), Some("video"));
        let generation = s.generation;
        player::action(&m, &mut s, 1201).unwrap();
        assert_eq!(s.prefs.output, Output::Anaglyph);
        assert_eq!(s.prefs.glasses, Glasses::GreenMagenta);
        assert_eq!(
            s.generation, generation,
            "La elección de gafas no debe recargar el archivo SBS"
        );
        player::action(&m, &mut s, 1210).unwrap();
        assert_eq!(s.prefs.output, Output::Left);
        assert_eq!(m.get("sid").as_deref(), Some("1"));
        player::action(&m, &mut s, 1200).unwrap();
        assert_eq!(s.prefs.output, Output::Anaglyph);
        assert_eq!(s.prefs.glasses, Glasses::RedCyan);
        assert_eq!(
            m.get("sub-ass-video-aspect-override").as_deref(),
            Some("0.500000")
        );
        m.set("sid", "2").unwrap();
        pump(&mut m, &mut s, |m, s| {
            s.subtitles.header.is_none() && m.get("current-vo").as_deref() == Some("gpu")
        });
        assert_eq!(m.get("blend-subtitles").as_deref(), Some("video"));
        assert_eq!(m.get("cine-sub-packed").as_deref(), Some("no"));
        assert_eq!(m.get("cine-sub-layout").as_deref(), Some("1"));
        m.set("sid", "1").unwrap();
        pump(&mut m, &mut s, active);
        m.command(&["seek", "1", "absolute+exact"]).unwrap();
        pump(&mut m, &mut s, |m, s| {
            active(m, s)
                && m.get("time-pos")
                    .is_some_and(|v| v.parse::<f64>().unwrap_or(0.0) >= 0.9)
        });
        m.set("sid", "no").unwrap();
        pump(&mut m, &mut s, |m, s| {
            s.subtitles.header.is_none() && m.get("current-vo").as_deref() == Some("gpu-next")
        });
        player::load(
            &m,
            &mut s,
            fixture_dir().join("ass3d-black.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        pump(&mut m, &mut s, |m, s| {
            !s.pending_load && m.get("track-list/count").as_deref() == Some("1")
        });
        m.command(&[
            "sub-add",
            fixture_dir().join("ass3d-sbs.ass").to_str().unwrap(),
            "select",
        ])
        .unwrap();
        pump(&mut m, &mut s, active);
        player::action(&m, &mut s, 1022).unwrap();
        assert_eq!(m.get("track-list/count").as_deref(), Some("2"));
        assert_eq!(m.get("sid").as_deref(), Some("1"));
        assert_eq!(m.get("video-crop").as_deref(), Some(""));
        assert!(m.get("glsl-shaders").is_some_and(|v| !v.is_empty()));
        for (sample, layout, expected_dw, expected_dh) in [
            ("ass3d-tagged-fullsbs.mkv", Layout::FullSbs, "3840", "1080"),
            ("ass3d-tagged-fullou.mkv", Layout::FullOu, "1920", "2160"),
            ("ass3d-hsbs.mkv", Layout::HalfSbs, "1920", "1080"),
            ("ass3d-hou.mkv", Layout::HalfOu, "1920", "1080"),
        ] {
            s.prefs.layout = layout;
            s.prefs.output = Output::Original;
            player::load(
                &m,
                &mut s,
                fixture_dir().join(sample).to_str().unwrap(),
                None,
            )
            .unwrap();
            pump(&mut m, &mut s, |m, s| {
                !s.pending_load
                    && m.get("video-out-params/dw").as_deref() == Some(expected_dw)
                    && m.get("video-out-params/dh").as_deref() == Some(expected_dh)
                    && m.get("video-out-params/stereo-in").as_deref() == Some("mono")
            });
            assert_eq!(m.get("video-out-params/stereo-in").as_deref(), Some("mono"));
        }
    }
}

#[cfg(test)]
mod information_audit {
    use super::*;
    #[test]
    fn information_panel_keeps_source_color_visible_across_stereo_and_hdr_changes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        m.option("autofit", "960x540").unwrap();
        m.init().unwrap();
        m.command(&[
            "load-script",
            root.join("verificacion/tests/information_panel.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let mut s = State::new(temp.path(), true);
        let dest = root.join(format!("verificacion/{VERSION}/information"));
        std::fs::create_dir_all(&dest).unwrap();
        for (name, file, layout, hdr) in [
            ("sdr", "color-limited.mkv", Layout::Mono, false),
            ("hdr", "color-hdr.mkv", Layout::Mono, true),
            ("sbs", "ass3d-fullsbs.mkv", Layout::FullSbs, false),
            ("ou", "ass3d-fullou.mkv", Layout::FullOu, false),
            ("sdr-after-hdr", "color-limited.mkv", Layout::Mono, false),
        ] {
            s.prefs.layout = layout;
            s.prefs.output = Output::Original;
            player::load(
                &m,
                &mut s,
                root.join("verificacion/muestras")
                    .join(file)
                    .to_str()
                    .unwrap(),
                None,
            )
            .unwrap();
            let until = Instant::now() + Duration::from_secs(12);
            loop {
                let event = m.wait(0.02);
                if event.id == 8 {
                    s.pending_load = false;
                }
                player::poll_loading(&m, &mut s).unwrap();
                if !s.pending_load && m.get("video-dec-params/gamma").is_some() {
                    break;
                }
                assert!(Instant::now() < until, "Load timeout: {name}");
            }
            player::apply(&m, &mut s).unwrap();
            let until = Instant::now() + Duration::from_millis(350);
            while Instant::now() < until {
                m.wait(0.02);
            }
            let capture = dest.join(format!("{name}.png"));
            m.set("user-data/enigmax-info-audit", capture.to_str().unwrap())
                .unwrap();
            info(&m, &s);
            let labels: Vec<String> =
                serde_json::from_str(&m.user_data("user-data/enigmax-info-labels").unwrap())
                    .unwrap();
            let color = labels.iter().find(|l| l.starts_with("COLOR · "));
            if hdr {
                assert!(
                    color.is_some_and(|c| c.contains("HDR")),
                    "{name}: {labels:?}"
                );
            } else if let Some(color) = color {
                assert!(color.contains("SDR"), "Unexpected stale HDR label: {color}");
            } else {
                let gamma = m.get("video-dec-params/gamma").unwrap_or_default();
                assert!(
                    cineplayer_core::information::known(&gamma).is_none(),
                    "Recognized gamma was hidden: {gamma}"
                );
            }
            assert!(
                !labels
                    .iter()
                    .any(|l| l.contains("No disponible") || l.contains("no confirmados")),
                "{labels:?}"
            );
            assert!(capture.is_file(), "Missing screenshot: {name}");
            assert_eq!(
                m.user_data("user-data/enigmax-popup-state").as_deref(),
                Some("")
            );
        }
    }
}
