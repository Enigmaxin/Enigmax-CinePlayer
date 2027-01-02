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
        s.features.prefs.style = self.subtitles.style;
        s.features.prefs.sub_color = self.subtitles.sub_color.clone();
        s.parallax = self.parallax;
        crate::subtitle_clearance::set_position(m, s.prefs.sub_pos as f64)?;
        s.features.apply(m, s.passthrough)?;
        player::apply(m, s)?;
        s.save_visual()
    }
}
pub struct Ux {
    pub private: bool,
    saved_options: std::cell::RefCell<Value>,
    original: std::cell::RefCell<[Vec<Value>; 2]>,
    pub undo: Option<Snapshot>,
    recent: Vec<Value>,
    marks: Vec<Value>,
    queue: Vec<String>,
    pending_queue: Option<(usize, String)>,
    pub mark_revision: u64,
    pub autoplay: bool,
    pub hide_ms: u64,
    hide_custom: bool,
    pub large: bool,
    pub xr: bool,
    pub pinned: bool,
    pub shortcuts: bool,
    keys: [String; 4],
    recorded: Option<(String, u64)>,
}
impl Default for Ux {
    fn default() -> Self {
        Self {
            private: false,
            saved_options: Default::default(),
            original: Default::default(),
            undo: None,
            recent: vec![],
            marks: vec![],
            queue: vec![],
            pending_queue: None,
            mark_revision: 0,
            autoplay: false,
            hide_ms: 450,
            hide_custom: false,
            large: false,
            xr: false,
            pinned: false,
            shortcuts: true,
            keys: ["Ctrl+r", "Ctrl+g", "Ctrl+z", "Ctrl+b"].map(str::to_owned),
            recorded: None,
        }
    }
}
fn same_recent(a: &Value, b: &Value) -> bool {
    a["path"] == b["path"]
        || a["identity"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && b["identity"] == id)
}
fn merge_recent(rows: &mut Vec<Value>, row: &Value) {
    if let Some(old) = rows.iter_mut().find(|r| same_recent(r, row)) {
        if row["updated"].as_u64().unwrap_or(0) > old["updated"].as_u64().unwrap_or(0) {
            *old = row.clone();
        }
    } else {
        rows.push(row.clone());
    }
}
fn same_mark(a: &Value, b: &Value) -> bool {
    a["key"] == b["key"]
        && a["playlist"] == b["playlist"]
        && a["seconds"]
            .as_f64()
            .zip(b["seconds"].as_f64())
            .is_some_and(|(x, y)| (x - y).abs() < 0.5)
}
impl Ux {
    pub fn latest_title(&self, path: &str) -> Option<&str> {
        self.recent.iter().find(|r| r["path"] == path)?["title"]
            .as_str()
            .filter(|t| !t.is_empty())
    }
    pub fn progress(&self, dir: &Path, path: &str) -> Option<(f64, f64)> {
        let key = self.recent.iter().find(|r| r["path"] == path)?["identity"].as_str()?;
        let history = cineplayer_core::history::History::read(&dir.join("config/resume.json"));
        let pos = history.get(key)?;
        (pos.duration > 0.).then_some((pos.seconds, pos.duration))
    }
    pub fn markers(&self, key: &str, title: i32) -> Vec<f64> {
        self.marks
            .iter()
            .filter(|v| v["key"] == key && v["playlist"] == title)
            .filter_map(|v| v["seconds"].as_f64())
            .collect()
    }
    pub(crate) fn cancel_queue_request(&mut self) {
        self.pending_queue = None;
    }
    // Keep the index of the exact occurrence being opened, even when two
    // entries have the same path. A removal of that entry cancels confirmation.
    fn edit_queue(&mut self, from: usize, to: Option<usize>) {
        if from >= self.queue.len() || to.is_some_and(|i| i >= self.queue.len()) {
            return;
        }
        let entry = self.queue.remove(from);
        if let Some(i) = to {
            self.queue.insert(i, entry);
        }
        self.pending_queue = self.pending_queue.take().and_then(|(i, path)| {
            let next = if i == from {
                to?
            } else {
                let shifted = i - usize::from(i > from);
                shifted + usize::from(to.is_some_and(|dest| dest <= shifted))
            };
            Some((next, path))
        });
    }
    fn confirm_queue(&mut self, path: &str, title: i32) {
        if let Some((i, expected)) = self.pending_queue.take()
            && self.queue.get(i) == Some(&expected)
            && {
                let input = Path::new(&expected);
                let current = Path::new(path);
                match crate::formats::playlist(input) {
                    Ok(Some((root, id))) => root == current && id == title,
                    Ok(None) => input == current || crate::disc_menu::source(input) == current,
                    Err(_) => false,
                }
            }
        {
            self.queue.remove(i);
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
fn write(
    path: &Path,
    v: &Value,
    original: &[Vec<Value>; 2],
    saved_options: &Value,
    remove: Option<usize>,
) -> Result<(), String> {
    let parent = path.parent().ok_or("Ruta de configuración inválida")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let _lock = player::state_lock(parent)?;
    let mut v = v.clone();
    let previous = bounded(path);
    // Saving a recent item must not write stale preferences over another window.
    if previous["version"] == 1 {
        for group in [
            &["xr"][..],
            &["large"],
            &["pinned", "hide_ms", "hide_custom"],
            &["shortcuts"],
            &["keys"],
        ] {
            if group.iter().all(|&k| v[k] == saved_options[k]) {
                for &k in group {
                    if let Some(value) = previous.get(k) {
                        v[k] = value.clone();
                    }
                }
            }
        }
    }
    for (i, (field, cap)) in [("recent", 20), ("marks", 200)].into_iter().enumerate() {
        let mut rows = v[field].as_array().cloned().unwrap_or_default();
        // Only propagate our edits. Never resurrect rows removed by another session.
        let deleted = original[i]
            .iter()
            .filter(|r| remove == Some(i) && !rows.contains(r))
            .collect::<Vec<_>>();
        rows.retain(|r| !original[i].contains(r));
        for row in previous[field]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| valid_path(r))
        {
            if deleted.contains(&row)
                || (field == "recent"
                    && deleted.iter().any(|r| {
                        same_recent(r, row) && r["updated"].as_u64() >= row["updated"].as_u64()
                    }))
            {
                continue;
            }
            if field == "recent" {
                merge_recent(&mut rows, row);
            } else if let Some(old) = rows.iter_mut().find(|r| same_mark(r, row)) {
                if row["updated"].as_u64().unwrap_or(0) > old["updated"].as_u64().unwrap_or(0) {
                    *old = row.clone();
                }
            } else {
                rows.push(row.clone());
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r["updated"].as_u64().unwrap_or(0)));
        rows.truncate(cap);
        v[field] = json!(rows);
    }
    let mut bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    if bytes.len() > 240 * 1024 {
        let mut length = bytes.len();
        for field in ["marks", "recent"] {
            if let Some(rows) = v[field].as_array_mut() {
                while length > 240 * 1024 {
                    let Some(last) = rows.pop() else {
                        break;
                    };
                    length -= last.to_string().len() + usize::from(!rows.is_empty());
                }
            }
        }
        bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
        if bytes.len() > 240 * 1024 {
            return Err("Configuración demasiado grande".into());
        }
    }
    let mut f = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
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
            hide_custom: v["hide_custom"].as_bool().unwrap_or(false),
            hide_ms: v["hide_ms"]
                .as_u64()
                .filter(|n| [450, 1000, 2000, 4000].contains(n))
                .unwrap_or(450),
            large: v["large"].as_bool().unwrap_or(false),
            xr: v["xr"].as_bool().unwrap_or(false),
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
        let recent = std::mem::take(&mut u.recent);
        for row in recent {
            merge_recent(&mut u.recent, &row);
        }
        u.recent
            .sort_by_key(|r| std::cmp::Reverse(r["updated"].as_u64().unwrap_or(0)));
        u.saved_options.replace(u.options());
        u.original.replace([u.recent.clone(), u.marks.clone()]);
        u
    }
    fn save(&self, dir: &Path) -> Result<(), String> {
        self.persist(dir, None)
    }
    fn options(&self) -> Value {
        json!({"version":1,"hide_ms":self.hide_ms,"hide_custom":self.hide_custom,"large":self.large,"xr":self.xr,"pinned":self.pinned,"shortcuts":self.shortcuts,"keys":self.keys})
    }
    fn persist(&self, dir: &Path, remove: Option<usize>) -> Result<(), String> {
        self.persist_changes(dir, remove, &[])
    }
    fn persist_changes(
        &self,
        dir: &Path,
        remove: Option<usize>,
        explicit: &[&str],
    ) -> Result<(), String> {
        let options = self.options();
        let mut data = options.clone();
        data["recent"] = json!(self.recent);
        data["marks"] = json!(self.marks);
        let mut baseline = if self.saved_options.borrow().is_null() {
            Self::default().options()
        } else {
            self.saved_options.borrow().clone()
        };
        // An explicit preset can reset a value even if it already looks
        // selected in this window. Other fields still follow the latest file.
        for &key in explicit {
            baseline[key] = Value::Null;
        }
        write(
            &dir.join("config/experience.json"),
            &data,
            &self.original.borrow(),
            &baseline,
            remove,
        )?;
        self.saved_options.replace(options);
        self.original
            .replace([self.recent.clone(), self.marks.clone()]);
        Ok(())
    }
    fn delay(&self) -> u64 {
        if self.xr && !self.hide_custom && self.hide_ms == 450 {
            2000
        } else {
            self.hide_ms
        }
    }
    pub fn configure(&self, m: &Mpv) -> Result<(), String> {
        m.set(
            "user-data/enigmax-large-controls",
            if self.large { "yes" } else { "no" },
        )?;
        m.set("user-data/enigmax-xr", if self.xr { "yes" } else { "no" })?;
        m.command(&["script-message-to","enigmax_controls","experience",&json!({"hide":self.delay() as f64/1000.0,"pinned":self.pinned,"shortcuts":self.shortcuts,"large":self.large,"xr":self.xr,"keys":self.keys}).to_string()])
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
    if !s.automatic || s.pending_load || player::loading(s) || s.source.is_empty() {
        return Ok(());
    }
    let key = (&s.source, s.generation);
    if s.ux.recorded.as_ref().is_some_and(|(p, g)| (p, *g) == key) {
        return Ok(());
    }
    if m.get("video-params/w").is_none() && m.get("audio-out-params/samplerate").is_none() {
        return Ok(());
    }
    s.ux.confirm_queue(&s.source, s.title);
    s.ux.recorded = Some((s.source.clone(), s.generation));
    s.ux.undo = None;
    if s.ux.private {
        return Ok(());
    }
    let row = json!({"path":s.source,"title":s.display_title.chars().take(128).collect::<String>(),"identity":s.current_key(),"updated":stamp()});
    s.ux.recent.retain(|r| !same_recent(r, &row));
    s.ux.recent.insert(0, row);
    s.ux.recent.truncate(20);
    s.ux.save(&s.dir)
}
fn disabled(label: &str) -> Entry {
    let mut e = Entry::action(0, label.into());
    e.enabled = false;
    e
}
pub fn configuration(root: &windows::Menu, s: &State) -> Result<(), String> {
    let appearance = windows::Menu::new()?;
    let timed = !s.ux.pinned;
    let preset = !s.ux.xr && timed && s.features.prefs.cursor;
    appearance.item(
        8534,
        "Estándar",
        preset && !s.ux.large && s.ux.hide_ms == 450,
    )?;
    appearance.item(
        8533,
        "TV / VR",
        preset && s.ux.large && s.ux.hide_ms == 4000,
    )?;
    appearance.item(8535, "Gafas XR", s.ux.xr)?;
    appearance.separator();
    appearance.item(8530, "Controles grandes", s.ux.large)?;
    appearance.separator();
    appearance.label("Visibilidad")?;
    appearance.item(8531, "Siempre visibles", s.ux.pinned)?;
    for (i, n) in [450, 1000, 2000, 4000].iter().enumerate() {
        let value = if *n == 450 {
            crate::i18n::tr("0,45 s").into_owned()
        } else {
            format!("{} s", n / 1000)
        };
        appearance.item(
            8540 + i as u32,
            &format!("{} {value}", crate::i18n::tr("Ocultar controles tras")),
            timed && s.ux.delay() == *n,
        )?;
    }
    root.submenu("Presentación de controles", appearance)?;
    Ok(())
}
pub fn navigation(root: &windows::Menu, s: &State) -> Result<(), String> {
    let nav = windows::Menu::new()?;
    for (id, label) in [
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
        if s.source.is_empty() && matches!(id, 8510..=8513) {
            nav.label(label)?;
        } else {
            nav.item(id, label, false)?;
        }
    }
    nav.item(8580, "Sesión privada", s.ux.private)?;
    root.submenu("Navegación", nav)
}
fn recent(m: &Mpv, s: &mut State) -> Result<(), String> {
    // Read the latest list only on demand; another instance may have opened a disc.
    let rows = Ux::load(&s.dir).recent;
    s.ux.recent = rows.clone();
    s.ux.original.borrow_mut()[0] = rows.clone();
    let history = cineplayer_core::history::History::read(&s.dir.join("config/resume.json"));
    let mut entries = vec![Entry::action(1, "Abrir vídeo…".into())];
    for (i, r) in rows.iter().enumerate() {
        let title = r["title"].as_str().unwrap_or_default();
        let mut label = title.to_owned();
        if rows.iter().filter(|v| v["title"] == title).count() > 1
            && let Some(parent) = r["path"]
                .as_str()
                .and_then(|p| Path::new(p).parent())
                .and_then(|p| p.file_name())
        {
            label = format!("{} · {label}", parent.to_string_lossy());
        }
        if let Some(pos) = r["identity"]
            .as_str()
            .and_then(|k| history.get(k))
            .filter(|p| p.duration > 0.0)
        {
            label = format!(
                "{:.0}% · {} · −{} · {label}",
                (pos.seconds / pos.duration * 100.0).clamp(0.0, 100.0),
                time(pos.seconds),
                time(pos.duration - pos.seconds)
            );
        }
        let mut row = Entry::action(8600 + i as u32, label);
        row.controls = Some([None, Some(8640 + i as u32), Some(8660 + i as u32)]);
        row.control_labels = Some(["", "…", "×"]);
        entries.push(row);
    }
    if rows.is_empty() {
        entries.push(disabled("No hay vídeos recientes"));
    }
    if !rows.is_empty() {
        entries.push(Entry::action(8581, "Limpiar recientes".into()));
    }
    let id = popup::show_information(m, "Abrir recientes", entries)?;
    if id == 8581
        && popup::show(
            m,
            "Limpiar recientes",
            vec![
                Entry::action(1, "Cancelar".into()),
                Entry::action(2, "Limpiar recientes".into()),
            ],
        )? == 2
    {
        s.ux.recent.clear();
        return s.ux.persist(&s.dir, Some(0));
    }
    if (8640..8680).contains(&id) {
        let index = ((id - 8640) % 20) as usize;
        if index >= rows.len() {
            return Ok(());
        }
        if id < 8660 {
            let item = &rows[index];
            let date = item["updated"]
                .as_u64()
                .and_then(windows::local_time)
                .map(|[y, m, d, h, t]| format!("{y}-{m:02}-{d:02} · {h:02}:{t:02}"))
                .unwrap_or_default();
            let path = item["path"].as_str().unwrap_or_default();
            let key = item["identity"].as_str().unwrap_or_default();
            let mut choices = vec![disabled(&date), disabled(path)];
            if !key.is_empty() && history.get(key).is_some() {
                choices.push(Entry::action(2, "Reanudar reproducción".into()));
                choices.push(Entry::action(3, "Empezar de nuevo".into()));
            }
            choices.push(Entry::action(4, "Abrir ubicación".into()));
            choices.push(Entry::action(1, "Localizar archivo…".into()));
            match popup::show_information(m, "Abrir recientes", choices)? {
                1 => {
                    if let Some(file) = windows::open_file(crate::owner(m), false)? {
                        player::open_media(m, s, file.to_str().ok_or("Ruta Unicode inválida")?)?;
                    }
                }
                id @ (2 | 3) => player::open_recent(m, s, path, key, id == 2)?,
                4 if Path::new(path).is_absolute() => {
                    let dir = Path::new(path).parent().ok_or("Ruta Unicode inválida")?;
                    let explorer = std::env::var_os("SystemRoot")
                        .map(std::path::PathBuf::from)
                        .ok_or("Windows")?
                        .join("explorer.exe");

                    std::process::Command::new(explorer)
                        .arg(dir)
                        .spawn()
                        .map_err(|e| e.to_string())?;
                }
                _ => {}
            }
            return Ok(());
        }
        s.ux.recent.remove(index);
        return s.ux.persist(&s.dir, Some(0));
    }
    if id == 1 {
        return crate::open(m, s, false);
    }
    if let Some(row) = id.checked_sub(8600).and_then(|i| rows.get(i as usize)) {
        player::open_recent(m, s, row["path"].as_str().unwrap_or_default(), "", false)?;
    }
    Ok(())
}
fn entered_time(digits: &str) -> Option<f64> {
    if digits.is_empty() || digits.len() > 6 || !digits.bytes().all(|d| d.is_ascii_digit()) {
        return None;
    }
    let n = digits.parse::<u32>().ok()?;
    let (h, m, s) = (n / 10000, n / 100 % 100, n % 100);
    (s < 60 && (digits.len() <= 4 || m < 60)).then_some((h * 3600 + m * 60 + s) as f64)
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
    let mut digits = String::new();
    let id = popup::show_live_panel(m, "Ir a un tiempo…", entries(position), &mut |id| {
        if (8750..8760).contains(&id) {
            if digits.len() == 6 {
                digits.clear();
            }
            digits.push((b'0' + (id - 8750) as u8) as char);
            let valid = entered_time(&digits).filter(|v| *v < duration);
            if let Some(t) = valid {
                position = t;
            }
            let mut rows = entries(position);
            rows[0].label = format!(
                "{}  →  {}",
                digits,
                valid.map(time).unwrap_or_else(|| "—".into())
            );
            rows.last_mut().unwrap().enabled = valid.is_some();
            return Ok(rows);
        }
        digits.clear();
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
            !(r["key"] == key
                && r["playlist"] == s.title
                && r["seconds"].as_f64().is_some_and(|v| (v - pos).abs() < 0.5))
        });
        s.ux.marks.insert(0,json!({"path":s.source,"title":s.display_title.chars().take(128).collect::<String>(),"key":key,"seconds":pos,"playlist":s.title,"updated":stamp()}));
        s.ux.marks.truncate(200);
        s.ux.mark_revision = s.ux.mark_revision.wrapping_add(1);
        return s.ux.save(&s.dir);
    }
    let mut rows =
        s.ux.marks
            .iter()
            .filter(|r| r["key"] == key)
            .cloned()
            .collect::<Vec<_>>();
    rows.sort_by(|a, b| {
        a["playlist"]
            .as_i64()
            .cmp(&b["playlist"].as_i64())
            .then_with(|| {
                a["seconds"]
                    .as_f64()
                    .partial_cmp(&b["seconds"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    let entries = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let t = time(r["seconds"].as_f64().unwrap_or_default());
            let label = match r["playlist"].as_i64() {
                Some(n) if n >= 0 => format!("MPLS {n:05} · {t}"),
                _ => t,
            };
            let label = if let Some(n) = r["name"].as_str().filter(|n| !n.is_empty()) {
                format!("{label} · {n}")
            } else {
                label
            };
            let mut item = Entry::action(8800 + i as u32, label);
            item.controls = Some([None, Some(11000 + i as u32), Some(11200 + i as u32)]);
            item.control_labels = Some(["", "✎", "×"]);
            item
        })
        .collect();
    let id = popup::show(m, "Marcadores de esta película", entries)?;
    if (11000..11400).contains(&id)
        && let Some(row) = rows.get(((id - 11000) % 200) as usize)
        && let Some(i) = s.ux.marks.iter().position(|v| v == row)
    {
        if id >= 11200 {
            s.ux.marks.remove(i);
        } else if let Some(name) =
            windows::mark_name(crate::owner(m), row["name"].as_str().unwrap_or_default())
        {
            s.ux.marks[i]["name"] = json!(name);
            s.ux.marks[i]["updated"] = json!(stamp());
        } else {
            return Ok(());
        }
        s.ux.mark_revision = s.ux.mark_revision.wrapping_add(1);
        return s.ux.persist(&s.dir, Some(1));
    }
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
fn parse_list(base: &Path, text: &str, room: usize) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let path = Path::new(line);
        if files.len() >= room
            || line.len() > 32760
            || line.chars().any(char::is_control)
            || line.contains("://")
            || line.starts_with(['\\', '/'])
            || (line.contains(':') && (!path.is_absolute() || line.matches(':').count() != 1))
        {
            return Err("M3U / M3U8 · 100".into());
        }
        let path = base.join(path);
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "m3u" | "m3u8" | "pls" | "url" | "lnk" | "asx" | "cue" | "xspf" | "ffconcat"
        ) {
            return Err("M3U / M3U8".into());
        }
        files.push(path.to_str().ok_or("Ruta Unicode inválida")?.to_owned());
    }
    if files.is_empty() {
        return Err("M3U / M3U8".into());
    }
    Ok(files)
}
fn playlist(m: &Mpv, s: &mut State, save: bool) -> Result<(), String> {
    let Some(path) = windows::output_file(crate::owner(m), save, false)? else {
        return Ok(());
    };
    let parent = path.parent().ok_or("M3U")?;
    if !path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("m3u") || v.eq_ignore_ascii_case("m3u8"))
    {
        return Err("M3U / M3U8".into());
    }
    if save {
        if s.ux.queue.is_empty()
            || s.ux
                .queue
                .iter()
                .any(|p| Path::new(p) == path || p.contains(['\n', '\r']))
        {
            return Err("M3U".into());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        write!(tmp, "#EXTM3U\r\n{}\r\n", s.ux.queue.join("\r\n")).map_err(|e| e.to_string())?;
        tmp.as_file().sync_all().map_err(|e| e.to_string())?;
        windows::replace_file(tmp.path(), &path)
    } else {
        use std::io::Read;
        let mut text = String::new();
        std::fs::File::open(&path)
            .and_then(|f| f.take(1048577).read_to_string(&mut text))
            .map_err(|e| e.to_string())?;
        if text.len() > 1048576 {
            return Err("M3U / M3U8".into());
        }
        let files = parse_list(parent, &text, 100 - s.ux.queue.len())?;
        s.ux.queue.extend(files);
        Ok(())
    }
}
fn play_queued(m: &Mpv, s: &mut State, i: usize) -> Result<(), String> {
    let path = s.ux.queue.get(i).cloned().ok_or("No disponible")?;
    s.ux.pending_queue = None;
    player::open_media(m, s, &path)?;
    s.ux.pending_queue = Some((i, path));
    Ok(())
}
pub fn queue_next(m: &Mpv, s: &mut State) -> Result<bool, String> {
    if !s.ux.autoplay || s.ux.queue.is_empty() || s.disc.native || player::loading(s) {
        return Ok(false);
    }
    play_queued(m, s, 0)?;
    Ok(true)
}
fn tools(m: &Mpv, s: &State) -> Result<(), String> {
    let mut rows = vec![];
    if !s.disc.native && !s.source.is_empty() {
        let a = m.get("ab-loop-a").and_then(|v| v.parse::<f64>().ok());
        let b = m.get("ab-loop-b").and_then(|v| v.parse::<f64>().ok());
        rows.push(Entry::action(
            1,
            format!(
                "A–B    {}  →  {}",
                a.map(time).unwrap_or_else(|| "…".into()),
                b.map(time).unwrap_or_else(|| "…".into())
            ),
        ));
        if m.get("video-params/w").is_some() {
            rows.push(Entry::action(2, "Avanzar un fotograma".into()));
            let mut capture = Entry::action(0, "PNG".into());
            capture.children = vec![
                Entry::action(3, "Vídeo".into()),
                Entry::action(4, "Ventana".into()),
            ];
            rows.push(capture)
        }
        if s.passthrough == 0 {
            let mut speed = Entry::action(0, "Velocidad".into());
            let current = m
                .get("speed")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.);
            for n in [50, 75, 90, 100, 110, 125, 150, 200] {
                let mut row = Entry::action(n, format!("{}×", n as f64 / 100.));
                row.checked = (current - n as f64 / 100.).abs() < 0.001;
                speed.children.push(row);
            }
            rows.push(speed);
        }
    }
    let mut pin = Entry::action(5, "Siempre visible".into());
    pin.checked = m.get("ontop").as_deref() == Some("yes");
    rows.push(pin);
    let mut timer = Entry::action(0, "Pausar después de…".into());
    for n in [0, 15, 30, 45, 60, 90, 120] {
        timer.children.push(Entry::action(
            300 + n,
            if n == 0 {
                "Cancelar".into()
            } else {
                format!("{n} min")
            },
        ));
    }
    rows.push(timer);
    match popup::show(m, "Herramientas…", rows)? {
        1 => m.command(&["ab-loop"]),
        2 => m.command(&["frame-step"]),
        id @ (3 | 4) => {
            if let Some(path) = windows::output_file(crate::owner(m), true, true)? {
                if !path
                    .extension()
                    .is_some_and(|v| v.eq_ignore_ascii_case("png"))
                    || path == Path::new(&s.source)
                {
                    return Err("PNG".into());
                }
                m.command(&[
                    "screenshot-to-file",
                    path.to_str().ok_or("PNG")?,
                    if id == 3 { "video" } else { "window" },
                ])?;
            }
            Ok(())
        }
        5 => m.command(&["cycle", "ontop"]),
        n @ 50..=200 => m.set("speed", &(n as f64 / 100.).to_string()),
        n @ 300..=420 => m.command(&[
            "script-message-to",
            "enigmax_controls",
            "sleep-pause",
            &((n - 300) * 60).to_string(),
        ]),
        _ => Ok(()),
    }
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
        8580 => {
            // A timer checkpoint may predate the change of privacy mode.
            m.set("user-data/enigmax-checkpoint", "")?;
            s.ux.private = !s.ux.private;
            Ok(())
        }
        8582 => {
            if let Some(path) = windows::folder(crate::owner(m)) {
                player::open_media(m, s, path.to_str().ok_or("Ruta Unicode inválida")?)?;
            }
            Ok(())
        }
        8587 => m.toggle_srt(&s.imports),
        8586 => tools(m, s),
        8501 => recent(m, s),
        8502 => player::resume_last(m, s),
        8510 => seek_time(m, s),
        8511 => m.command_async(&["revert-seek"], 0),
        8512 | 8513 => bookmarks(m, s, id == 8512),
        8506 => {
            if let Some(previous) = s.ux.undo.take()
                && let Err(error) = previous.restore(m, s)
            {
                s.ux.undo = Some(previous);
                return Err(error);
            }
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
        8524 | 8525 => playlist(m, s, id == 8525),
        8520 => {
            let mut auto = Entry::action(8522, "Continuar con el siguiente archivo".into());
            auto.checked = s.ux.autoplay;
            let mut rows = vec![
                Entry::action(8521, "Añadir archivo a la cola…".into()),
                auto,
                Entry::action(8524, "Abrir M3U…".into()),
            ];
            if !s.ux.queue.is_empty() {
                rows.push(Entry::action(8525, "Guardar M3U…".into()));
                rows.push(Entry::action(8523, "Vaciar cola".into()));
            }
            for (i, path) in s.ux.queue.iter().enumerate() {
                let mut row = Entry::action(
                    0,
                    Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path)
                        .to_owned(),
                );
                row.children = vec![
                    Entry::action(10000 + i as u32, "Reproducir ahora".into()),
                    Entry::action(10100 + i as u32, "Mover al principio".into()),
                    Entry::action(10200 + i as u32, "Quitar de la cola".into()),
                ];
                if i > 0 {
                    row.children
                        .push(Entry::action(10300 + i as u32, "↑".into()));
                }
                if i + 1 < s.ux.queue.len() {
                    row.children
                        .push(Entry::action(10400 + i as u32, "↓".into()));
                }
                rows.push(row);
            }
            let id = popup::show(m, "Cola de reproducción", rows)?;
            if (10000..10500).contains(&id) {
                let i = (id % 100) as usize;
                if i < s.ux.queue.len() {
                    match id / 100 {
                        100 => play_queued(m, s, i)?,
                        103 | 104 => {
                            let j = if id / 100 == 103 {
                                i.saturating_sub(1)
                            } else {
                                i + 1
                            };
                            s.ux.edit_queue(i, Some(j));
                        }
                        101 => s.ux.edit_queue(i, Some(0)),
                        _ => s.ux.edit_queue(i, None),
                    }
                }
            } else if id != 0 {
                action(m, s, id)?;
            }
            Ok(())
        }
        8521 => {
            let files = windows::queue_files(crate::owner(m))?;
            if s.ux.queue.len() + files.len() > 100 {
                return Err(format!(
                    "{} · {} / 100",
                    crate::i18n::tr("Cola de reproducción"),
                    s.ux.queue.len() + files.len()
                ));
            }
            s.ux.queue
                .extend(files.into_iter().map(|p| p.to_string_lossy().into_owned()));
            Ok(())
        }
        8522 => {
            s.ux.autoplay = !s.ux.autoplay;
            Ok(())
        }
        8523 => {
            s.ux.pending_queue = None;
            s.ux.queue.clear();
            Ok(())
        }
        8535 => {
            s.ux.xr = true;
            s.ux.configure(m)?;
            s.ux.persist_changes(&s.dir, None, &["xr"])
        }
        8533 | 8534 => {
            s.ux.xr = false;
            s.ux.hide_custom = false;
            s.ux.large = id == 8533;
            s.ux.hide_ms = if s.ux.large { 4000 } else { 450 };
            s.ux.pinned = false;
            if !s.features.prefs.cursor {
                crate::action(m, s, crate::Action::Id(7002))?;
            }
            s.ux.configure(m)?;
            s.ux.persist_changes(&s.dir, None, &["xr", "large", "pinned"])
        }
        8530..=8532 | 8540..=8543 => {
            match id {
                8530 => s.ux.large = !s.ux.large,
                8531 => s.ux.pinned = true,
                8532 => s.ux.shortcuts = !s.ux.shortcuts,
                _ => {
                    s.ux.pinned = false;
                    s.ux.hide_custom = true;
                    s.ux.hide_ms = [450, 1000, 2000, 4000][(id - 8540) as usize];
                }
            }
            s.ux.configure(m)?;
            s.ux.persist_changes(
                &s.dir,
                None,
                match id {
                    8530 => &["large"],
                    8532 => &["shortcuts"],
                    _ => &["pinned"],
                },
            )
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
pub(crate) fn stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
pub(crate) fn audio_output(m: &Mpv) -> Option<String> {
    let f = m.get("audio-out-params/format")?;
    let lower = f.to_ascii_lowercase();
    if let Some(name) = lower.strip_prefix("spdif-") {
        return Some(format!("Bitstream · {}", name.to_ascii_uppercase()));
    }
    if ["u8", "s16", "s32", "float", "double", "s64", "s24"]
        .iter()
        .any(|k| lower.starts_with(k))
    {
        return Some(format!("PCM · {f}"));
    }
    None
}
pub(crate) fn metrics(m: &Mpv) -> Vec<Entry> {
    let mut rows = Vec::new();
    for (section, keys) in [
        (
            "Vídeo",
            &[
                ("Vídeo", "video-format"),
                ("Decodificador", "hwdec-current"),
                ("Color de salida", "video-target-params/gamma"),
                ("FPS", "container-fps"),
                ("Hz", "display-fps"),
            ][..],
        ),
        (
            "Audio",
            &[
                ("Audio", "audio-codec-name"),
                ("Canales de salida", "audio-out-params/hr-channels"),
            ][..],
        ),
        (
            "Rendimiento",
            &[
                ("A/V · s", "avsync"),
                ("Descartes de vídeo", "frame-drop-count"),
                ("Descartes del decodificador", "decoder-frame-drop-count"),
                ("Caché · s", "demuxer-cache-duration"),
            ][..],
        ),
    ] {
        let mut lines = Vec::new();
        if section == "Vídeo"
            && let (Some(w), Some(h)) = (m.get("video-params/w"), m.get("video-params/h"))
        {
            lines.push(format!("{w} × {h}"));
            let decoded = m.get("video-dec-params").unwrap_or_default();
            let dv = m
                .get("current-tracks/video/dolby-vision-profile")
                .and_then(|v| v.parse::<u32>().ok());
            let tracks = json!([{"type":"video","selected":true,"dolby-vision-profile":dv}]);
            let props = std::collections::BTreeMap::from([("video-dec-params".into(), decoded)]);
            if let Some(color) = cineplayer_core::information::video(&props, &tracks).first()
                && ["SDR", "HDR", "Dolby Vision"]
                    .iter()
                    .any(|prefix| color.starts_with(prefix))
            {
                lines.push(format!(
                    "{} · {}",
                    crate::i18n::tr("Color de entrada"),
                    crate::i18n::tr(color)
                ));
            }
        }
        if section == "Audio"
            && let Some(v) = audio_output(m)
        {
            lines.push(v)
        }
        for &(label, key) in keys {
            if let Some(value) = m
                .get(key)
                .and_then(|v| cineplayer_core::information::known(&v))
                .map(|v| {
                    if key == "hwdec-current" && v == "no" {
                        "CPU".into()
                    } else {
                        v
                    }
                })
                .filter(|v| v != "no")
            {
                let v = if let Ok(x) = value.parse::<f64>() {
                    if !x.is_finite() || (matches!(key, "display-fps" | "container-fps") && x <= 0.)
                    {
                        continue;
                    }
                    format!("{x:.3}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string()
                } else {
                    value
                };
                let alert = matches!(key, "frame-drop-count" | "decoder-frame-drop-count")
                    && v.parse::<u64>().is_ok_and(|n| n > 0);
                lines.push(format!(
                    "{}{} · {v}",
                    if alert { "! " } else { "" },
                    crate::i18n::tr(label)
                ));
            }
        }
        if !lines.is_empty() {
            let mut header = disabled(&crate::i18n::tr(section));
            header.emphasized = true;
            rows.push(header);
            rows.extend(lines.into_iter().map(|l| disabled(&l)));
        }
    }
    rows
}
pub fn summary(m: &Mpv, s: &State) -> Result<(), String> {
    let mut entries = vec![
        disabled(&s.display_title),
        Entry::action(53, "Detalles técnicos".into()),
        Entry::action(8585, "Copiar diagnóstico".into()),
    ];
    entries.extend(metrics(m));
    match popup::show_information(m, "Información de reproducción", entries)? {
        53 => crate::info(m, s),
        8585 => {
            let mut lines = vec![format!("CinePlayer {}", env!("CARGO_PKG_VERSION"))];
            lines.extend(
                metrics(m)
                    .into_iter()
                    .map(|e| e.label)
                    .filter(|l| !l.contains(['\\', '/', '\n', '\r']) || l.starts_with("A/V")),
            );
            windows::copy_info(crate::owner(m), &lines.join("\r\n"))?;
        }
        _ => {}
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
    fn local_playlist_preserves_order_and_rejects_remote_or_recursive_entries() {
        let base = Path::new(r"E:\Pruebas");
        let a = parse_list(base, "\u{feff}#EXTM3U\r\nUNO ñ.mkv\nD:\\Dos.iso\n", 2).unwrap();
        assert_eq!(a, [r"E:\Pruebas\UNO ñ.mkv", r"D:\Dos.iso"]);
        for v in [
            "https://host/foo",
            "a.m3u",
            "a.m3u8",
            "a\nb",
            r"\\host\media",
            "file:///D:/a",
            "a\0b",
        ] {
            assert!(parse_list(base, v, 1).is_err())
        }
    }
    #[test]
    fn recent_identity_survives_case_change_stale_writes_and_deletion() {
        let d = tempfile::tempdir().unwrap();
        let mut a = Ux::default();
        let mut b = Ux::default();
        a.recent
            .push(json!({"path":"Demo.mkv","title":"new","identity":"demo|12|23","updated":200}));
        b.recent
            .push(json!({"path":"DEMO.MKV","title":"old","identity":"demo|12|23","updated":100}));
        a.save(d.path()).unwrap();
        b.save(d.path()).unwrap();
        let mut check = Ux::load(d.path());
        assert_eq!(check.recent, a.recent);
        check.recent.clear();
        check.persist(d.path(), Some(0)).unwrap();
        b.save(d.path()).unwrap();
        assert!(Ux::load(d.path()).recent.is_empty());
        assert!(!same_recent(
            &json!({"path":"X","identity":"X|1"}),
            &json!({"path":"x","identity":"x|2"})
        ));
    }
    #[test]
    fn deleted_rows_stay_deleted_when_another_instance_saves_settings() {
        let d = tempfile::tempdir().unwrap();
        let mut u = Ux::default();
        u.recent.push(json!({"path":"a","title":"A","updated":1}));
        u.marks
            .push(json!({"key":"a","path":"a","title":"A","seconds":3,"playlist":1}));
        u.save(d.path()).unwrap();
        let mut old = Ux::load(d.path());
        u.recent.clear();
        u.persist(d.path(), Some(0)).unwrap();
        u.marks.clear();
        u.persist(d.path(), Some(1)).unwrap();
        old.large = true;
        old.save(d.path()).unwrap();
        let v = Ux::load(d.path());
        assert!(v.large && v.marks.is_empty() && v.recent.is_empty());
    }
    #[test]
    fn private_session_leaves_no_position_or_recent_entry() {
        let d = tempfile::tempdir().unwrap();
        let mut s = State::new(d.path(), false);
        s.ux.private = true;
        s.source = "private.mkv".into();
        s.remember_last().unwrap();
        s.flush_history();
        drop(s);
        for f in ["last-video.json", "resume.json", "experience.json"] {
            assert!(!d.path().join("config").join(f).exists())
        }
    }
    #[test]
    fn srt_changes_roundtrip_on_live_engine() {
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
        m.command(&[
            "sub-add",
            root.join("verificacion/muestras/depth-qa.srt")
                .to_str()
                .unwrap(),
            "select",
        ])
        .unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while m.get("current-tracks/sub/codec").as_deref() != Some("subrip") {
            m.wait(0.01);
            assert!(std::time::Instant::now() < end);
        }
        let keys = [
            "sub-outline-size",
            "sub-shadow-offset",
            "sub-back-color",
            "sub-line-spacing",
            "sub-margin-x",
            "sub-border-style",
        ];
        let initial = keys.map(|k| m.get(k));
        for id in [7205, 7215, 7223, 7231, 7242] {
            crate::playback_features::action(&m, &mut s, id).unwrap();
        }
        assert_eq!(s.features.prefs.style, [5, 5, 3, 1, 2]);
        assert_eq!(m.get("sub-border-style").as_deref(), Some("background-box"));
        crate::playback_features::action(&m, &mut s, 7131).unwrap();
        assert_eq!(keys.map(|k| m.get(k)), initial);
    }
    #[test]
    fn numeric_seek_accepts_minutes_and_validates_fields() {
        assert_eq!(entered_time("9000"), Some(5400.0));
        assert_eq!(entered_time("012436"), Some(5076.0));
        for bad in ["", "9x", "0060", "016000", "1234567"] {
            assert_eq!(entered_time(bad), None);
        }
    }
    #[test]
    fn complementary_queue_accepts_disc_aliases() {
        for (input, root) in [
            (r"D:\Film\BDMV\PLAYLIST\00007.mpls", r"D:\Film"),
            (r"D:\Film\VIDEO_TS\VIDEO_TS.IFO", r"D:\Film\VIDEO_TS"),
        ] {
            let mut u = Ux {
                queue: vec![input.into()],
                pending_queue: Some((0, input.into())),
                ..Default::default()
            };
            if input.ends_with(".mpls") {
                u.confirm_queue(root, 8);
                assert_eq!(u.queue.len(), 1);
                u.pending_queue = Some((0, input.into()));
            }
            u.confirm_queue(root, 7);
            assert!(u.queue.is_empty(), "{input}");
        }
    }
    #[test]
    fn complementary_reorder_or_delete_pending_duplicate() {
        for pending in 0..5 {
            for from in 0..5 {
                for to in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
                    let mut u = Ux {
                        queue: vec!["film".into(); 5],
                        pending_queue: Some((pending, "film".into())),
                        ..Default::default()
                    };
                    let mut order = vec![0, 1, 2, 3, 4];
                    let item = order.remove(from);
                    if let Some(i) = to {
                        order.insert(i, item);
                    }
                    u.edit_queue(from, to);
                    let pos = order.iter().position(|v| *v == pending);
                    assert_eq!(u.pending_queue.as_ref().map(|x| x.0), pos);
                    u.confirm_queue("film", -1);
                    assert_eq!(u.queue.len(), order.len() - usize::from(pos.is_some()));
                }
            }
        }
    }
    #[test]
    fn queue_consumes_only_confirmed_item() {
        let mut u = Ux {
            queue: vec!["A".into(), "B".into()],
            pending_queue: Some((1, "B".into())),
            ..Default::default()
        };
        u.confirm_queue("A", -1);
        assert_eq!(u.queue.len(), 2);
        u.pending_queue = Some((1, "B".into()));
        u.confirm_queue("B", -1);
        assert_eq!(u.queue, ["A"]);
        let mixed = "E:/3D/film.mkv".to_owned();
        u.queue.push(mixed.clone());
        u.pending_queue = Some((1, mixed));
        u.confirm_queue(r"E:\3D\film.mkv", -1);
        assert_eq!(u.queue, ["A"]);
        let index = r"E:\Film\BDMV\index.bdmv".to_string();
        u.queue.push(index.clone());
        u.pending_queue = Some((1, index));
        u.confirm_queue(r"E:\Film", -1);
        assert_eq!(u.queue, ["A"]);
    }
    #[test]
    fn iso_marks_do_not_collide_across_playlists() {
        let d = tempfile::tempdir().unwrap();
        let mut u = Ux::default();
        for t in [10, 11, 10] {
            u.marks =
                vec![json!({"key":"iso","path":"x.iso","title":"X","seconds":42,"playlist":t})];
            u.save(d.path()).unwrap();
        }
        let v = Ux::load(d.path());
        assert_eq!(v.marks.len(), 2);
        assert_eq!(v.markers("iso", 11), [42.0]);
        assert!(v.markers("replacement", 11).is_empty());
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
    fn interleave_xr_and_visibility_changes_then_apply_explicit_preset() {
        let d = tempfile::tempdir().unwrap();
        let m = real_player(Path::new(env!("CARGO_MANIFEST_DIR")));
        let mut a = State::new(d.path(), false);
        let mut b = State::new(d.path(), false);
        let mut c = State::new(d.path(), false);
        action(&m, &mut a, 8535).unwrap();
        action(&m, &mut b, 8531).unwrap();
        let combined = Ux::load(d.path());
        assert!(combined.xr && combined.pinned);
        action(&m, &mut c, 8534).unwrap();
        let reset = Ux::load(d.path());
        assert!(!reset.xr && !reset.pinned && !reset.large && reset.hide_ms == 450);
    }
    #[test]
    fn interleave_preferences_and_recents_without_rolling_back_other_window() {
        let d = tempfile::tempdir().unwrap();
        let mut a = Ux::load(d.path());
        let mut b = Ux::load(d.path());
        a.xr = true;
        a.large = true;
        a.save(d.path()).unwrap();
        b.shortcuts = false;
        b.recent
            .push(json!({"path":"B.mkv","title":"B","updated":1}));
        b.save(d.path()).unwrap();
        let merged = Ux::load(d.path());
        assert!(merged.xr && merged.large && !merged.shortcuts);
        a.pinned = true;
        a.save(d.path()).unwrap();
        let merged = Ux::load(d.path());
        assert!(merged.xr && merged.large && merged.pinned && !merged.shortcuts);
        assert_eq!(merged.recent.len(), 1);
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
    fn help_opens_shortcuts_and_persists_only_the_edited_binding() {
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
        let pause = m.get("pause");
        let mut expected = s.ux.keys.clone();
        expected[0] = "F2".into();
        driver(&mut m, root, json!([8504, 8560, 8744]));
        crate::help(&m, &mut s).unwrap();
        assert_eq!(Ux::load(d.path()).keys, expected);
        assert_eq!(m.get("path"), path);
        assert_eq!(m.get("pause"), pause);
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
    fn async_queue_preserves_failed_item_and_commits_on_real_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let d = tempfile::tempdir().unwrap();
        let mut m = real_player(root);
        let mut s = State::new(d.path(), false);
        let missing = d.path().join("missing.mkv").to_string_lossy().into_owned();
        let good = root
            .join("verificacion/muestras/quality-pistas-qa.mkv")
            .to_string_lossy()
            .into_owned();
        s.ux.queue = vec![missing.clone(), good.clone()];
        s.ux.autoplay = true;
        // An EOF from the old player must not supersede a manual open.
        player::open_media(&m, &mut s, &good).unwrap();
        assert!(player::loading(&s));
        assert!(
            !queue_next(&m, &mut s).unwrap(),
            "old EOF replaced user request"
        );
        player::cancel_opening(&m, &mut s).unwrap();
        assert!(queue_next(&m, &mut s).unwrap());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            m.wait(0.01);
            if player::poll_loading(&m, &mut s).is_err() {
                break;
            }
            assert!(std::time::Instant::now() < until);
        }
        assert_eq!(s.ux.queue.len(), 2);
        play_queued(&m, &mut s, 1).unwrap();
        player::cancel_opening(&m, &mut s).unwrap();
        assert_eq!(s.ux.queue.len(), 2);
        play_queued(&m, &mut s, 1).unwrap();
        while player::loading(&s) {
            m.wait(0.01);
            player::poll_loading(&m, &mut s).unwrap();
            assert!(std::time::Instant::now() < until);
        }
        wait_media(&mut m, &mut s);
        loaded(&m, &mut s).unwrap();
        assert_eq!(s.ux.queue, [missing]);
        assert_eq!(Path::new(&s.source), Path::new(&good));
    }

    #[test]
    fn seek_editor_roundtrips_all_six_digit_clock_values() {
        for n in 0..=999999 {
            let code = format!("{n:06}");
            let value = entered_time(&code);
            if n % 100 >= 60 || (n / 100) % 100 >= 60 {
                assert!(value.is_none());
            } else {
                assert_eq!(time(value.unwrap()).replace(':', ""), code);
            }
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
        assert!(next.large && !next.pinned);
        assert_eq!(next.hide_ms, 2000);
        for (id, large, pin, ms) in [
            (8531, true, true, 2000),
            (8531, true, true, 2000),
            (8535, true, true, 2000),
            (8533, true, false, 4000),
            (8534, false, false, 450),
        ] {
            action(&m, &mut s, id).unwrap();
            let saved = Ux::load(d.path());
            assert_eq!(saved.xr, id == 8535);
            assert_eq!((saved.large, saved.pinned, saved.hide_ms), (large, pin, ms));
        }
        action(&m, &mut s, 8535).unwrap();
        assert_eq!(s.ux.delay(), 2000);
        assert_eq!(Ux::load(d.path()).delay(), 2000);
        action(&m, &mut s, 8540).unwrap();
        assert_eq!(Ux::load(d.path()).delay(), 450);
        s.disc.native = true;
        s.ux.autoplay = true;
        s.ux.queue.push("never-open.mkv".into());
        assert!(!queue_next(&m, &mut s).unwrap());
        assert_eq!(s.ux.queue.len(), 1);
    }
}
