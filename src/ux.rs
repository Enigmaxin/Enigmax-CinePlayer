//! On-demand navigation and preferences. No decoder or frame-time worker.
use crate::{
    mpv::Mpv,
    player::{self, State},
    popup::{self, Entry},
    windows,
};
use serde_json::{Value, json};
use std::{io::Write, path::Path};

pub const FIRST: u32 = 8500;
pub const LAST: u32 = 8999;
pub const UNDO: u32 = 8950;
pub const CANCEL: u32 = 8951;

#[derive(Clone)]
pub struct Snapshot {
    settings: cineplayer_core::stereo::Settings,
    subtitles: crate::playback_features::Preferences,
    parallax: f32,
    generation: u64,
}
impl Snapshot {
    pub fn capture(s: &State) -> Self {
        Self {
            settings: s.prefs.clone(),
            subtitles: s.features.prefs.clone(),
            parallax: s.parallax,
            generation: s.generation,
        }
    }
    pub fn restore(&self, m: &Mpv, s: &mut State) -> Result<(), String> {
        if self.generation != s.generation {
            return Ok(());
        }
        s.prefs.sub_pos = self.settings.sub_pos;
        s.prefs.left_gain = self.settings.left_gain;
        s.prefs.right_gain = self.settings.right_gain;
        s.prefs.crosstalk = self.settings.crosstalk;
        s.features.prefs.sub_scale = self.subtitles.sub_scale;
        s.features.prefs.sub_color = self.subtitles.sub_color.clone();
        s.parallax = self.parallax;
        crate::subtitle_clearance::set_position(m, s.prefs.sub_pos as f64)?;
        s.features.apply(m, s.passthrough)?;
        player::apply(m, s)?;
        s.save_visual()
    }
}
pub struct Ux {
    pub undo: Option<Snapshot>,
    recent: Vec<Value>,
    marks: Vec<Value>,
    queue: Vec<String>,
    pub autoplay: bool,
    pub hide_ms: u64,
    pub large: bool,
    pub pinned: bool,
    pub shortcuts: bool,
    keys: [String; 4],
    recorded: Option<(String, u64)>,
}
impl Default for Ux {
    fn default() -> Self {
        Self {
            undo: None,
            recent: vec![],
            marks: vec![],
            queue: vec![],
            autoplay: false,
            hide_ms: 450,
            large: false,
            pinned: false,
            shortcuts: true,
            keys: ["Ctrl+r", "Ctrl+g", "Ctrl+z", "Ctrl+b"].map(str::to_owned),
            recorded: None,
        }
    }
}
fn bounded(path: &Path) -> Value {
    if !path.metadata().is_ok_and(|m| m.len() <= 256 * 1024) {
        return Value::Null;
    }
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn write(path: &Path, v: &Value) -> Result<(), String> {
    let parent = path.parent().ok_or("Ruta de configuración inválida")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let _lock = player::state_lock(parent)?;
    let mut v = v.clone();
    let previous = bounded(path);
    for (field, cap) in [("recent", 20), ("marks", 200)] {
        let mut rows = v[field].as_array().cloned().unwrap_or_default();
        for row in previous[field]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| valid_path(r))
        {
            if !rows.iter().any(|r| {
                if field == "recent" {
                    r["path"] == row["path"]
                } else {
                    r["key"] == row["key"] && r["seconds"] == row["seconds"]
                }
            }) {
                rows.push(row.clone());
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r["updated"].as_u64().unwrap_or(0)));
        rows.truncate(cap);
        v[field] = json!(rows);
    }
    while v.to_string().len() > 240 * 1024 {
        if v["marks"].as_array().is_some_and(|r| !r.is_empty()) {
            v["marks"].as_array_mut().unwrap().pop();
        } else if v["recent"].as_array().is_some_and(|r| !r.is_empty()) {
            v["recent"].as_array_mut().unwrap().pop();
        } else {
            return Err("Configuración demasiado grande".into());
        }
    }
    let mut f = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    f.write_all(v.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    f.as_file().sync_all().map_err(|e| e.to_string())?;
    windows::replace_file(f.path(), path)
}
fn valid_path(v: &Value) -> bool {
    v["path"]
        .as_str()
        .is_some_and(|p| !p.is_empty() && p.len() <= 32768 && !p.chars().any(char::is_control))
}
impl Ux {
    pub fn load(dir: &Path) -> Self {
        let v = bounded(&dir.join("config/experience.json"));
        if v["version"] != 1 {
            return Self::default();
        }
        let mut u = Self {
            hide_ms: v["hide_ms"]
                .as_u64()
                .filter(|n| [450, 1000, 2000, 4000].contains(n))
                .unwrap_or(450),
            large: v["large"].as_bool().unwrap_or(false),
            pinned: v["pinned"].as_bool().unwrap_or(false),
            shortcuts: v["shortcuts"].as_bool().unwrap_or(true),
            ..Self::default()
        };
        if let Some(keys) = decode_keys(&v["keys"]) {
            u.keys = keys;
        }
        for (key, list, cap) in [("recent", &mut u.recent, 20), ("marks", &mut u.marks, 200)] {
            *list = v[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| valid_path(r) && r["title"].as_str().is_some_and(|s| s.len() <= 512))
                .take(cap)
                .cloned()
                .collect();
        }
        u
    }
    fn save(&self, dir: &Path) -> Result<(), String> {
        write(
            &dir.join("config/experience.json"),
            &json!({"version":1,"hide_ms":self.hide_ms,"large":self.large,"pinned":self.pinned,"shortcuts":self.shortcuts,"keys":self.keys,"recent":self.recent,"marks":self.marks}),
        )
    }
    pub fn configure(&self, m: &Mpv) -> Result<(), String> {
        m.set(
            "user-data/enigmax-large-controls",
            if self.large { "yes" } else { "no" },
        )?;
        m.command(&["script-message-to","enigmax_controls","experience",&json!({"hide":self.hide_ms as f64/1000.0,"pinned":self.pinned,"shortcuts":self.shortcuts,"large":self.large,"keys":self.keys}).to_string()])
    }
}
pub fn time(seconds: f64) -> String {
    let n = if seconds.is_finite() {
        seconds.max(0.0).floor() as u64
    } else {
        0
    };
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}
pub fn home_geometry(w: i32, h: i32) -> Vec<(u32, cineplayer_core::control_layout::Rect)> {
    if !(160..=8192).contains(&w) || !(100..=8192).contains(&h) {
        return vec![];
    }
    let height = (h / 7).clamp(18, 56);
    let gap = (h / 60).clamp(3, 12);
    let width = (w - 32).min(600);
    let top = (h - 3 * height - 2 * gap) / 2;
    [1, 8502, 8501]
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            (
                id,
                cineplayer_core::control_layout::Rect {
                    x: (w - width) / 2,
                    y: top + i as i32 * (height + gap),
                    w: width,
                    h: height,
                },
            )
        })
        .collect()
}
pub fn loaded(m: &Mpv, s: &mut State) -> Result<(), String> {
    if !s.automatic || s.pending_load || s.source.is_empty() {
        return Ok(());
    }
    let key = (s.source.clone(), s.generation);
    if s.ux.recorded.as_ref() == Some(&key) {
        return Ok(());
    }
    if m.get("video-params/w").is_none() {
        return Ok(());
    }
    s.ux.recorded = Some(key);
    s.ux.undo = None;
    s.ux.recent.retain(|r| r["path"] != s.source);
    s.ux.recent.insert(
        0,
        json!({"path":s.source,"title":s.display_title.chars().take(128).collect::<String>(),"updated":stamp()}),
    );
    s.ux.recent.truncate(20);
    s.ux.save(&s.dir)
}
fn disabled(label: &str) -> Entry {
    let mut e = Entry::action(0, label.into());
    e.enabled = false;
    e
}
pub fn configuration(root: &windows::Menu, s: &State) -> Result<(), String> {
    for (id, label) in [
        (8501, "Abrir recientes"),
        (8502, "Continuar último vídeo"),
        (8503, "Ajustes y su alcance"),
        (8504, "Controles y mando"),
        (8505, "Ayuda de navegación"),
        (8506, "Deshacer ajuste visual"),
    ] {
        root.item(id, label, false)?;
    }
    let appearance = windows::Menu::new()?;
    appearance.item(8530, "Controles grandes", s.ux.large)?;
    appearance.item(8531, "Mantener controles visibles", s.ux.pinned)?;
    for (i, n) in [450, 1000, 2000, 4000].iter().enumerate() {
        appearance.item(
            8540 + i as u32,
            &format!("{} · {n} ms", crate::i18n::tr("Ocultar controles tras")),
            s.ux.hide_ms == *n,
        )?;
    }
    root.submenu("Presentación de controles", appearance)?;
    Ok(())
}
pub fn navigation(root: &windows::Menu, s: &State) -> Result<(), String> {
    let nav = windows::Menu::new()?;
    for (id, label) in [
        (8501, "Abrir recientes"),
        (8510, "Ir a un tiempo…"),
        (8511, "Volver al salto anterior"),
        (8512, "Guardar marcador"),
        (8513, "Marcadores de esta película"),
        (8520, "Cola de reproducción"),
        (8590, "Recuperación de reproducción"),
    ] {
        if s.disc.native && matches!(id, 8512 | 8513) {
            continue;
        }
        nav.item(id, label, false)?;
    }
    root.submenu("Navegación", nav)
}
fn recent(m: &Mpv, s: &mut State) -> Result<(), String> {
    // Read the latest list only on demand; another instance may have opened a disc.
    let rows = Ux::load(&s.dir).recent;
    let rows = if rows.is_empty() {
        s.ux.recent.clone()
    } else {
        rows
    };
    let mut entries = vec![Entry::action(1, "Abrir vídeo…".into())];
    for (i, r) in rows.iter().enumerate() {
        entries.push(Entry::action(
            8600 + i as u32,
            r["title"].as_str().unwrap_or_default().into(),
        ));
    }
    if rows.is_empty() {
        entries.push(disabled("No hay vídeos recientes"));
    }
    let id = popup::show(m, "Abrir recientes", entries)?;
    if id == 1 {
        return crate::open(m, s, false);
    }
    if let Some(row) = id.checked_sub(8600).and_then(|i| rows.get(i as usize)) {
        player::load(m, s, row["path"].as_str().unwrap_or_default(), None)?;
    }
    Ok(())
}
fn seek_time(m: &Mpv, s: &State) -> Result<(), String> {
    if s.pending_load || crate::disc_menu::menu_active(m) {
        return Ok(());
    }
    let duration = m
        .get("duration")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or("No disponible")?;
    let mut position = m
        .get("time-pos")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, duration);
    let entries = |p: f64| {
        let mut rows = vec![disabled(&format!(
            "{} · {}",
            crate::i18n::tr("Tiempo de destino"),
            time(p)
        ))];
        for (base, label) in [(8710, "Horas"), (8720, "Minutos"), (8730, "Segundos")] {
            let mut e = Entry::action(base, label.into());
            e.controls = Some([Some(base + 1), Some(base + 2), None]);
            rows.push(e);
        }
        rows.push(Entry::action(8700, "Ir a este tiempo".into()));
        rows
    };
    let id = popup::show_live_panel(m, "Ir a un tiempo…", entries(position), &mut |id| {
        let step = match id / 10 {
            871 => 3600.0,
            872 => 60.0,
            873 => 1.0,
            _ => 0.0,
        };
        if id == 8700 {
            return Ok(vec![]);
        }
        position = (position + if id % 10 == 1 { -step } else { step })
            .clamp(0.0, (duration - 0.001).max(0.0));
        Ok(entries(position))
    })?;
    if id == 8700 {
        m.seek(position, true)?;
    }
    Ok(())
}
fn bookmarks(m: &Mpv, s: &mut State, add: bool) -> Result<(), String> {
    if s.disc.native {
        return crate::text(m, "Los marcadores requieren reproducción directa del disco");
    }
    let key =
        cineplayer_core::history::History::identity(Path::new(&s.source)).ok_or("No disponible")?;
    if add {
        let pos = m
            .get("time-pos")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|p| p.is_finite() && *p >= 0.0)
            .ok_or("No disponible")?;
        s.ux.marks.retain(|r| {
            !(r["key"] == key && r["seconds"].as_f64().is_some_and(|v| (v - pos).abs() < 0.5))
        });
        s.ux.marks.insert(0,json!({"path":s.source,"title":s.display_title.chars().take(128).collect::<String>(),"key":key,"seconds":pos,"playlist":s.title,"updated":stamp()}));
        s.ux.marks.truncate(200);
        return s.ux.save(&s.dir);
    }
    let rows =
        s.ux.marks
            .iter()
            .filter(|r| r["key"] == key)
            .cloned()
            .collect::<Vec<_>>();
    let entries = rows
        .iter()
        .enumerate()
        .map(|(i, r)| Entry::action(8800 + i as u32, time(r["seconds"].as_f64().unwrap_or(0.0))))
        .collect();
    let id = popup::show(m, "Marcadores de esta película", entries)?;
    if let Some(row) = id.checked_sub(8800).and_then(|i| rows.get(i as usize)) {
        let pos = row["seconds"]
            .as_f64()
            .filter(|p| p.is_finite() && *p >= 0.0)
            .ok_or("No disponible")?;
        let title = row["playlist"].as_i64().and_then(|v| i32::try_from(v).ok());
        if title.is_some_and(|t| t != s.title) && !s.disc.native {
            let path = s.source.clone();
            player::load(m, s, &path, title)?;
            s.resume = Some(pos.to_string());
        } else {
            m.seek(pos, true)?;
        }
    }
    Ok(())
}
pub fn recovery(m: &Mpv, s: &mut State) -> Result<(), String> {
    let mut entries = vec![
        Entry::action(8591, "Reintentar archivo".into()),
        Entry::action(1, "Abrir otro vídeo…".into()),
    ];
    if s.disc.worker {
        entries.insert(
            1,
            Entry::action(7405, "Reproducir película directamente".into()),
        );
    }
    let id = popup::show(m, "Recuperación de reproducción", entries)?;
    if id == 8591 {
        let path = s.disc.requested.clone().unwrap_or_else(|| s.source.clone());
        player::load(m, s, &path, None)
    } else if id != 0 {
        crate::action(m, s, crate::Action::Id(id))
    } else {
        Ok(())
    }
}
pub fn queue_next(m: &Mpv, s: &mut State) -> Result<bool, String> {
    if !s.ux.autoplay || s.ux.queue.is_empty() || s.disc.native {
        return Ok(false);
    }
    let path = s.ux.queue.remove(0);
    player::load(m, s, &path, None)?;
    Ok(true)
}
pub fn action(m: &Mpv, s: &mut State, id: u32) -> Result<(), String> {
    match id {
        8500 => {
            let menu = crate::configuration_menu(s)?;
            let id = menu.show(m)?;
            if id != 0 {
                crate::action(m, s, crate::Action::Id(id))?;
            }
            Ok(())
        }
        8501 => recent(m, s),
        8502 => player::resume_last(m, s),
        8510 => seek_time(m, s),
        8511 => m.command_async(&["revert-seek"], 0),
        8512 | 8513 => bookmarks(m, s, id == 8512),
        8506 => {
            if let Some(previous) = s.ux.undo.take() {
                previous.restore(m, s)?;
            }
            Ok(())
        }
        8503 => {
            windows::player_message(
                m,
                "Los ajustes de subtítulos, brillo por ojo y crosstalk se guardan automáticamente.\nEl paralaje vuelve a cero al abrir otro archivo.\nLos perfiles de pantalla se guardan solo cuando lo solicitas.\nCancelar ajustes recupera los valores al abrir el panel.",
                false,
            );
            Ok(())
        }
        8505 => {
            windows::player_message(
                m,
                "Menús: flechas para navegar, Intro para elegir y Escape para cerrar.\nRetroceso vuelve al menú anterior.\nEn los deslizadores, Izquierda y Derecha ajustan el valor.\nLos atajos se pueden cambiar en Controles y mando.",
                false,
            );
            Ok(())
        }
        8504 => {
            let mut toggle = Entry::action(8532, "Atajos de navegación adicionales".into());
            toggle.checked = s.ux.shortcuts;
            let mut rows = vec![toggle, Entry::action(8505, "Ayuda de navegación".into())];
            for (i, label) in [
                "Abrir recientes",
                "Ir a un tiempo…",
                "Deshacer ajuste visual",
                "Guardar marcador",
            ]
            .iter()
            .enumerate()
            {
                rows.push(Entry::action(
                    8560 + i as u32,
                    format!("{} · {}", crate::i18n::tr(label), s.ux.keys[i]),
                ));
            }
            let id = popup::show(m, "Controles y mando", rows)?;
            if id != 0 {
                action(m, s, id)?;
            }
            Ok(())
        }
        8520 => {
            let mut auto = Entry::action(8522, "Continuar con el siguiente archivo".into());
            auto.checked = s.ux.autoplay;
            let mut rows = vec![
                Entry::action(8521, "Añadir archivo a la cola…".into()),
                auto,
                Entry::action(8523, "Vaciar cola".into()),
            ];
            for path in &s.ux.queue {
                rows.push(disabled(
                    Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path),
                ));
            }
            let id = popup::show(m, "Cola de reproducción", rows)?;
            if id != 0 {
                action(m, s, id)?;
            }
            Ok(())
        }
        8521 => {
            if let Some(p) = windows::open_file(crate::owner(m), false)?
                && s.ux.queue.len() < 100
            {
                s.ux.queue.push(p.to_string_lossy().into_owned());
            }
            Ok(())
        }
        8522 => {
            s.ux.autoplay = !s.ux.autoplay;
            Ok(())
        }
        8523 => {
            s.ux.queue.clear();
            Ok(())
        }
        8530..=8532 | 8540..=8543 => {
            match id {
                8530 => s.ux.large = !s.ux.large,
                8531 => s.ux.pinned = !s.ux.pinned,
                8532 => s.ux.shortcuts = !s.ux.shortcuts,
                _ => s.ux.hide_ms = [450, 1000, 2000, 4000][(id - 8540) as usize],
            }
            s.ux.configure(m)?;
            s.ux.save(&s.dir)
        }
        8590 => recovery(m, s),
        8569 => summary(m, s),
        8560..=8563 => {
            let index = (id - 8560) as usize;
            let rows = KEYS
                .iter()
                .enumerate()
                .map(|(i, key)| {
                    let mut e = Entry::action(8740 + i as u32, (*key).into());
                    e.checked = s.ux.keys[index] == *key;
                    e
                })
                .collect();
            let choice = popup::show(m, "Escoger atajo", rows)?;
            if let Some(key) = choice.checked_sub(8740).and_then(|i| KEYS.get(i as usize)) {
                if s.ux
                    .keys
                    .iter()
                    .enumerate()
                    .any(|(i, k)| i != index && k == key)
                {
                    return crate::text(m, "Ese atajo ya está asignado");
                }
                s.ux.keys[index] = (*key).into();
                s.ux.configure(m)?;
                s.ux.save(&s.dir)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
const KEYS: [&str; 15] = [
    "Ctrl+r", "Ctrl+g", "Ctrl+z", "Ctrl+b", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10",
    "F11", "F12",
];
fn decode_keys(v: &Value) -> Option<[String; 4]> {
    let rows = v.as_array()?;
    if rows.len() != 4 {
        return None;
    }
    let mut result = Vec::new();
    for row in rows {
        let key = row.as_str()?;
        if !KEYS.contains(&key) || result.contains(&key.to_owned()) {
            return None;
        }
        result.push(key.to_owned());
    }
    result.try_into().ok()
}
fn stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
pub fn summary(m: &Mpv, s: &State) -> Result<(), String> {
    let mut entries = vec![disabled(&s.display_title)];
    for (label, key) in [
        ("Vídeo", "video-codec"),
        ("Color de entrada", "video-params/gamma"),
        ("Color de salida", "video-target-params/gamma"),
        ("Decodificador", "hwdec-current"),
        ("Audio de salida", "audio-out-params/format"),
        ("Canales de salida", "audio-out-params/hr-channels"),
    ] {
        if let Some(value) = m.get(key).filter(|v| !v.is_empty() && v != "unknown") {
            entries.push(disabled(&format!("{} · {value}", crate::i18n::tr(label))));
        }
    }
    entries.push(Entry::action(53, "Detalles técnicos".into()));
    if popup::show(m, "Información de reproducción", entries)? == 53 {
        crate::info(m, s);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_preferences_and_unbounded_lists_are_rejected_or_bounded() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("config")).unwrap();
        let p = d.path().join("config/experience.json");
        std::fs::write(&p,json!({"version":1,"hide_ms":999999,"large":"yes","recent":(0..100).map(|i|json!({"path":format!("movie-{i}.mkv"),"title":"Movie"})).collect::<Vec<_>>(),"marks":[{"path":"bad\npath","title":"x"}]}).to_string()).unwrap();
        let u = Ux::load(d.path());
        assert_eq!(u.hide_ms, 450);
        assert!(!u.large);
        assert_eq!(u.recent.len(), 20);
        assert!(u.marks.is_empty());
        u.save(d.path()).unwrap();
        assert_eq!(Ux::load(d.path()).recent, u.recent);
    }
    #[test]
    fn time_labels_handle_invalid_and_long_positions() {
        assert_eq!(time(f64::NAN), "00:00:00");
        assert_eq!(time(-4.0), "00:00:00");
        assert_eq!(time(3661.9), "01:01:01");
    }
    #[test]
    fn home_buttons_fit_and_do_not_overlap_at_every_supported_scale() {
        for w in [160, 320, 640, 1280, 1920, 3840, 8192] {
            for h in [100, 180, 360, 720, 1080, 2160, 8192] {
                let rows = home_geometry(w, h);
                assert_eq!(rows.len(), 3);
                assert!(!rows.iter().any(|(id, _)| *id == 8500));
                for (i, (_, r)) in rows.iter().enumerate() {
                    assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= w && r.y + r.h <= h);
                    for (_, b) in rows.iter().skip(i + 1) {
                        assert!(r.y + r.h <= b.y);
                    }
                }
            }
        }
    }
    #[test]
    fn shortcut_decode_rejects_reserved_keys_duplicates_and_commands() {
        for keys in [
            json!(["ESC", "F2", "F3", "F4"]),
            json!(["F2", "F2", "F3", "F4"]),
            json!(["q;quit", "F2", "F3", "F4"]),
            json!(["F2"]),
        ] {
            assert!(decode_keys(&keys).is_none());
        }
        assert_eq!(
            decode_keys(&json!(["F2", "F3", "F4", "F5"])).unwrap(),
            ["F2", "F3", "F4", "F5"].map(str::to_owned)
        );
    }
    #[test]
    fn independent_instances_merge_recent_and_bookmarks_under_a_shared_lock() {
        let d = tempfile::tempdir().unwrap();
        let mut first = Ux::default();
        let mut second = Ux::default();
        first
            .recent
            .push(json!({"path":"a.mkv","title":"A","updated":1}));
        first.save(d.path()).unwrap();
        second
            .recent
            .push(json!({"path":"b.mkv","title":"B","updated":2}));
        second.save(d.path()).unwrap();
        assert_eq!(
            Ux::load(d.path())
                .recent
                .iter()
                .map(|r| r["title"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["B", "A"]
        );
        first.large = true;
        first.save(d.path()).unwrap();
        let current = Ux::load(d.path());
        assert_eq!(current.recent.len(), 2);
        assert!(current.large);
    }
    #[test]
    fn serialized_history_stays_below_its_own_read_limit() {
        let d = tempfile::tempdir().unwrap();
        let u = Ux { marks:(0..200).map(|i|json!({"path":format!("{i}{}","x".repeat(8000)),"title":"A","key":i.to_string(),"seconds":20.0})).collect(),..Ux::default()};
        u.save(d.path()).unwrap();
        assert!(
            d.path()
                .join("config/experience.json")
                .metadata()
                .unwrap()
                .len()
                < 256 * 1024
        );
        assert!(!Ux::load(d.path()).marks.is_empty());
    }
    #[test]
    fn every_new_translatable_label_has_a_complete_catalog() {
        for (index, _) in crate::i18n::LANGUAGES.iter().enumerate() {
            let d = tempfile::tempdir().unwrap();
            crate::i18n::save(d.path(), index).unwrap();
            for key in [
                "Abrir recientes",
                "Tiempo de destino",
                "Cancelar ajustes",
                "Controles y mando",
                "Detalles técnicos",
                "Cambiar modo de visualización",
            ] {
                assert!(!crate::i18n::tr(key).is_empty());
                if index == 0 {
                    assert_ne!(crate::i18n::tr(key), key);
                }
            }
        }
    }
    fn real_player(root: &Path) -> Mpv {
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        crate::configure(&m, true, root).unwrap();
        m.option("geometry", "960x540").unwrap();
        m.option("ao", "null").unwrap();
        m.option("pause", "yes").unwrap();
        m.init().unwrap();
        m.register_mvc(Box::new(crate::mvc::Registry::new(
            &root.join("runtime/cine_mvc.dll"),
        )))
        .unwrap();
        m
    }
    fn wait_media(m: &mut Mpv, s: &mut State) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(12);
        loop {
            let e = m.wait(0.02);
            if e.id == 8 {
                s.pending_load = false;
            }
            if !s.pending_load && m.get("video-params/w").is_some() {
                break;
            }
            assert!(std::time::Instant::now() < end);
        }
        player::apply(m, s).unwrap();
    }
    fn driver(m: &mut Mpv, root: &Path, sequence: Value) {
        if m.user_data("user-data/enigmax-popup-qa-ready").as_deref() != Some("yes") {
            m.command(&[
                "load-script",
                root.join("verificacion/tests/stereo_popup.lua")
                    .to_str()
                    .unwrap(),
            ])
            .unwrap();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(4);
            while m.user_data("user-data/enigmax-popup-qa-ready").as_deref() != Some("yes") {
                m.wait(0.02);
                assert!(std::time::Instant::now() < end);
            }
        }
        m.set("user-data/enigmax-popup-test-error", "").unwrap();
        m.set(
            "user-data/enigmax-popup-test",
            &json!({"sequence":sequence}).to_string(),
        )
        .unwrap();
    }
    #[test]
    fn subtitle_cancel_and_undo_preserve_transport_and_pause_in_every_projection() {
        use cineplayer_core::stereo::{Delivery, Layout, Output};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for (layout, output, delivery) in [
            (Layout::Mono, Output::Original, Delivery::Native),
            (Layout::FullSbs, Output::Original, Delivery::Native),
            (Layout::FullOu, Output::Original, Delivery::Native),
            (Layout::FullSbs, Output::Anaglyph, Delivery::Native),
        ] {
            let d = tempfile::tempdir().unwrap();
            let mut m = real_player(root);
            let mut s = State::new(d.path(), true);
            player::load(
                &m,
                &mut s,
                root.join("verificacion/muestras/quality-pistas-qa.mkv")
                    .to_str()
                    .unwrap(),
                None,
            )
            .unwrap();
            wait_media(&mut m, &mut s);
            m.command(&[
                "sub-add",
                root.join("verificacion/muestras/depth-qa.srt")
                    .to_str()
                    .unwrap(),
                "select",
            ])
            .unwrap();
            s.prefs.layout = layout;
            s.prefs.output = output;
            s.prefs.delivery = delivery;
            player::apply(&m, &mut s).unwrap();
            let path = m.get("path");
            let generation = s.generation;
            let old = s.features.prefs.clone();
            let pipe = s.pipeline.clone();
            driver(&mut m, root, json!([7103, UNDO, 7104, CANCEL]));
            crate::playback_features::edit_subtitle_aspect(&m, &mut s, 7140).unwrap();
            assert!(
                m.user_data("user-data/enigmax-popup-test-error")
                    .unwrap_or_default()
                    .is_empty()
            );
            assert_eq!(s.features.prefs, old);
            assert_eq!(m.get("path"), path);
            assert_eq!(s.generation, generation);
            assert_eq!(s.pipeline, pipe);
            assert_eq!(m.get("pause").as_deref(), Some("yes"));
            assert_eq!(
                m.get("sub-scale").unwrap().parse::<f64>().unwrap(),
                old.sub_scale
            );
        }
    }
    #[test]
    fn precise_time_editor_and_invalid_iso_open_keep_the_current_movie() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let d = tempfile::tempdir().unwrap();
        let mut m = real_player(root);
        let mut s = State::new(d.path(), true);
        player::load(
            &m,
            &mut s,
            root.join("verificacion/muestras/quality-pistas-qa.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        wait_media(&mut m, &mut s);
        let path = m.get("path");
        driver(&mut m, root, json!([8732, 8732, 8700]));
        seek_time(&m, &s).unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let e = m.wait(0.02);
            let (id, cookie) = (e.id, e.userdata);
            if id == 5 && cookie & (1_u64 << 63) != 0 {
                m.seek_reply(cookie).unwrap();
            }
            if m.get("time-pos")
                .and_then(|v| v.parse::<f64>().ok())
                .is_some_and(|p| (p - 2.0).abs() < 0.1)
            {
                break;
            }
            assert!(std::time::Instant::now() < until);
        }
        let bad = d.path().join("truncated.iso");
        std::fs::write(&bad, b"not an iso").unwrap();
        assert!(player::load(&m, &mut s, bad.to_str().unwrap(), None).is_err());
        player::cancel_opening(&m, &mut s).unwrap();
        for _ in 0..10 {
            m.wait(0.01);
            player::poll_loading(&m, &mut s).unwrap();
        }
        assert_eq!(m.get("path"), path);
        assert!(!player::loading(&s));
        assert_eq!(m.get("pause").as_deref(), Some("yes"));
    }
    #[test]
    #[ignore = "Explicit read-only ISO cancellation test; requires ENIGMAX_UX_CANCEL_ISO"]
    fn cancel_real_iso_preparation_keeps_the_previous_movie() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let d = tempfile::tempdir().unwrap();
        let mut m = real_player(root);
        let mut s = State::new(d.path(), true);
        player::load(
            &m,
            &mut s,
            root.join("verificacion/muestras/quality-pistas-qa.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        wait_media(&mut m, &mut s);
        let path = m.get("path");
        let source = s.source.clone();
        let generation = s.generation;
        s.automatic = true;
        player::load(
            &m,
            &mut s,
            &std::env::var("ENIGMAX_UX_CANCEL_ISO").unwrap(),
            None,
        )
        .unwrap();
        assert!(player::loading(&s));
        player::cancel_opening(&m, &mut s).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < end {
            m.wait(0.02);
            player::poll_loading(&m, &mut s).unwrap();
        }
        assert_eq!(m.get("path"), path);
        assert_eq!(s.source, source);
        assert_eq!(s.generation, generation);
        assert!(!player::loading(&s));
        assert_eq!(
            m.user_data("user-data/enigmax-opening").as_deref(),
            Some("no")
        );
    }
    #[test]
    fn controls_preferences_persist_and_native_discs_do_not_autoplay_the_queue() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let d = tempfile::tempdir().unwrap();
        let m = real_player(root);
        let mut s = State::new(d.path(), true);
        for id in [8530, 8531, 8542] {
            action(&m, &mut s, id).unwrap();
        }
        let next = Ux::load(d.path());
        assert!(next.large && next.pinned);
        assert_eq!(next.hide_ms, 2000);
        s.disc.native = true;
        s.ux.autoplay = true;
        s.ux.queue.push("never-open.mkv".into());
        assert!(!queue_next(&m, &mut s).unwrap());
        assert_eq!(s.ux.queue.len(), 1);
    }
}
