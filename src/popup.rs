//! Event-driven menus composited after video conversion, in each output eye.
use crate::{controls::Canvas, mpv::Mpv};
use cineplayer_core::{
    control_layout::{Layout, Projection, Rect},
    popup_geometry::Viewport,
};
pub const BACK: u32 = u32::MAX;
#[derive(Clone, Copy, Debug)]
pub struct Slider {
    pub first: u32,
    pub steps: u32,
    pub index: u32,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: u32,
    pub label: String,
    pub literal: bool,
    pub checked: bool,
    pub enabled: bool,
    pub emphasized: bool,
    pub children: Vec<Entry>,
    pub controls: Option<[Option<u32>; 3]>,
    pub control_labels: Option<[&'static str; 3]>,
    pub swatch: Option<[u8; 3]>,
    pub slider: Option<Slider>,
}
impl Entry {
    pub fn action(id: u32, label: String) -> Self {
        Self {
            id,
            label,
            literal: false,
            checked: false,
            enabled: true,
            emphasized: false,
            children: vec![],
            controls: None,
            control_labels: None,
            swatch: None,
            slider: None,
        }
    }
}
pub(crate) fn slider_row(id: u32, first: u32, steps: u32, index: u32) -> Entry {
    let mut entry = Entry::action(id, String::new());
    entry.slider = Some(Slider {
        first,
        steps,
        index,
    });
    entry
}
pub fn projection(m: &Mpv) -> Projection {
    match m.user_data("user-data/enigmax-projection").as_deref() {
        Some("sbs") => Projection::Sbs,
        Some("ou") => Projection::Ou,
        Some("framepack") => Projection::FramePack,
        Some("anaglyph") => Projection::Anaglyph,
        _ => Projection::Mono,
    }
}
pub(crate) fn xr_active(m: &Mpv) -> bool {
    m.user_data("user-data/enigmax-xr").as_deref() == Some("yes")
        && m.get("idle-active").as_deref() != Some("yes")
}
pub fn stereo(m: &Mpv) -> bool {
    matches!(
        projection(m),
        Projection::Sbs | Projection::Ou | Projection::FramePack | Projection::Anaglyph
    )
}
pub(crate) fn needs_eye_projection(projection: Projection) -> bool {
    matches!(
        projection,
        Projection::Sbs | Projection::Ou | Projection::FramePack
    )
}
struct Guard<'a>(&'a Mpv, bool, bool);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let _ = self.0.set("user-data/enigmax-popup-state", "");
        for id in [59, 60] {
            let _ = self.0.command(&["overlay-remove", &id.to_string()]);
        }
        if self.2 {
            // The main event loop owns the home screen and rechecks idle-active
            // before drawing it, including after a cancelled or failed popup.
            let _ = self
                .0
                .command(&["script-message-to", &self.0.name(), "idle-draw"]);
        }
        if self.1 {
            let _ = self
                .0
                .command(&["script-message-to", &self.0.name(), "controls-invalidate"]);
        }
        let _ = self
            .0
            .command(&["script-message-to", "enigmax_controls", "stereo-popup", ""]);
    }
}
struct Page {
    title: String,
    items: Vec<Entry>,
    selected: Option<usize>,
    offset: usize,
}
impl Page {
    fn navigate(&mut self, kind: &str, visible: usize) {
        let n = self.items.len();
        let limit = n.saturating_sub(visible);
        let reverse = matches!(kind, "previous" | "pageup" | "end");
        let previous = self.selected;
        if !matches!(kind, "previous" | "next") {
            self.offset = match kind {
                "home" => 0,
                "end" => limit,
                "pageup" => self.offset.saturating_sub(visible),
                _ => (self.offset + visible).min(limit),
            };
            self.selected = None;
        }
        let range = self.offset..(self.offset + visible).min(n);
        let enabled = |i: &usize| self.items[*i].enabled;
        let found = if let Some(current) = self.selected.filter(|i| *i < n) {
            (1..=n)
                .map(|d| {
                    if reverse {
                        (current + n - d) % n
                    } else {
                        (current + d) % n
                    }
                })
                .find(enabled)
        } else if reverse {
            range.rev().find(enabled)
        } else {
            range.into_iter().find(enabled)
        };
        // The last and first pages may overlap the current one. Never move
        // backwards on Page Down or forwards on Page Up.
        let found = match (kind, previous, found) {
            ("pagedown", Some(old), Some(i)) if i <= old => {
                (i..(self.offset + visible).min(n)).rev().find(enabled)
            }
            ("pageup", Some(old), Some(i)) if i >= old => (self.offset..=i).find(enabled),
            _ => found,
        };
        self.selected = found;
        if let Some(i) = found {
            self.offset = self.offset.min(i).max((i + 1).saturating_sub(visible));
        } else if kind == "previous" {
            self.offset = self.offset.saturating_sub(1);
        } else if kind == "next" {
            self.offset = (self.offset + 1).min(limit);
        }
    }

    fn new(title: String, items: Vec<Entry>) -> Self {
        let selected = items
            .iter()
            .position(|e| e.enabled && e.checked)
            .or_else(|| items.iter().position(|e| e.enabled));
        Self {
            title,
            items,
            selected,
            offset: 0,
        }
    }
}
fn dimensions(m: &Mpv) -> (i32, i32) {
    let get = |k| m.get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    (get("osd-width"), get("osd-height"))
}
struct Geometry {
    rect: Rect,
    header: i32,
    row: i32,
    visible: usize,
    font: i32,
}
impl Geometry {
    fn fit_remote(&mut self, width: i32, available: i32, count: usize) {
        self.rect.w = self.rect.w.min((width * 36 / 100).clamp(360, 820));
        self.rect.x = (width - self.rect.w) / 2;
        let room = available - self.header - 16;
        if count == 0 || room < 25 {
            return;
        }
        self.row = (room / count as i32).clamp(25, 74);
        self.visible = ((room / self.row) as usize).min(count);
        self.rect.h = self.header + self.visible as i32 * self.row + 8;
        self.rect.y = (available - self.rect.h) / 2;
        self.font = (self.row * 2 / 5).clamp(12, 26);
    }
    fn button(&self, id: u32, slot: usize) -> Rect {
        if !(7430..=7432).contains(&id) {
            return inline_button(self.rect.w, self.row, slot);
        }
        let pitch = (self.row * 3).min((self.rect.w - 20) / 3);
        Rect {
            x: (self.rect.w - pitch) / 2 + (slot as i32 - 1) * pitch + 2,
            y: 2,
            w: pitch - 4,
            h: self.row - 4,
        }
    }
}
fn geometry(
    w: i32,
    h: i32,
    count: usize,
    wide: bool,
    xr: bool,
    large: bool,
) -> Result<Geometry, String> {
    if !(160..=8192).contains(&w) || !(100..=8192).contains(&h) {
        return Err("Tamaño del menú no válido".into());
    }
    let margin = (w / 80).clamp(8, 32);
    let width = if xr && !wide {
        (w * 48 / 100).clamp(320, 1120)
    } else if wide {
        (w * 2 / 3).clamp(400, 1000)
    } else {
        (w * 2 / 5).clamp(320, 840)
    }
    .min(w - 2 * margin);
    let header = (h / 14).clamp(48, 64);
    let row = if wide {
        (h / 27).clamp(22, 38)
    } else {
        (h / 13).clamp(22, 64)
    };
    let header = if xr { (h / 15).clamp(42, 86) } else { header };
    let row = if xr {
        (h / if wide { 23 } else { 15 })
            .clamp(if wide { 26 } else { 34 }, if wide { 60 } else { 92 })
    } else {
        row
    };
    let available = if xr {
        h
    } else {
        h - Layout::transport_height(h, large)
    };
    let row = row.max(25).min((h - header - 8).max(1));
    let visible = ((available - header - 3 * margin) / row).max(1) as usize;
    let visible = visible.min(if wide { 28 } else { 12 }).min(count.max(1));
    let height = header + row * visible as i32 + 8;
    Ok(Geometry {
        rect: Rect {
            x: if xr {
                (w - width) / 2
            } else {
                w - margin - width
            },
            y: if xr {
                ((available - height) / 2).max(0)
            } else {
                (available - height - margin).max(0)
            },
            w: width,
            h: height,
        },
        header,
        row,
        visible,
        font: if xr {
            (h / if large { 36 } else { 41 }).clamp(13, 40).min(row - 6)
        } else {
            (if wide { row * 3 / 5 } else { row / 3 }).clamp(11, 24)
        },
    })
}
fn activate(pages: &mut Vec<Page>, index: usize) -> Option<u32> {
    let page = pages.last_mut()?;
    let entry = page.items.get(index)?;
    if !entry.enabled {
        return None;
    }
    page.selected = Some(index);
    if !entry.children.is_empty() {
        let child = Page::new(entry.label.clone(), entry.children.clone());
        pages.push(child);
        None
    } else {
        Some(entry.id)
    }
}
pub fn show(m: &Mpv, title: &str, entries: Vec<Entry>) -> Result<u32, String> {
    show_sized(m, title, entries, false, None, None, None)
}
mod about_card;
#[cfg(test)]
thread_local! {static HOME_CAPTURE:std::cell::Cell<Option<std::path::PathBuf>>=const{std::cell::Cell::new(None)};}
pub fn about(m: &Mpv, text: &str) -> Result<u32, String> {
    let mut entry = Entry::action(0, text.to_owned());
    entry.enabled = false;
    show_information(m, "Acerca de", vec![entry])
}
pub fn show_information(m: &Mpv, title: &str, entries: Vec<Entry>) -> Result<u32, String> {
    show_sized(m, title, entries, true, None, None, None)
}
pub fn show_anchored(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    button: cineplayer_core::control_layout::Button,
) -> Result<u32, String> {
    show_sized(m, title, entries, false, Some(button), None, None)
}
type LiveAction<'a> = Option<&'a mut dyn FnMut(u32, bool) -> Result<Vec<Entry>, String>>;
/// A focused editor: updates only after a selection, without reopening the menu.
#[cfg(test)]
pub fn show_live(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    callback: &mut dyn FnMut(u32) -> Result<Vec<Entry>, String>,
) -> Result<u32, String> {
    show_sized(
        m,
        title,
        entries,
        false,
        None,
        Some(&mut |id, _| callback(id)),
        None,
    )
}
/// Compact, event-driven adjustment panel with inline controls.
pub fn show_live_panel(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    callback: &mut dyn FnMut(u32) -> Result<Vec<Entry>, String>,
) -> Result<u32, String> {
    show_adjustment_panel(m, title, entries, &mut |id, _| callback(id))
}
/// A persistent compact panel anchored to its playback button.
/// An empty callback result commits the action and closes before returning it.
pub fn show_live_anchored(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    button: cineplayer_core::control_layout::Button,
    callback: &mut dyn FnMut(u32) -> Result<Vec<Entry>, String>,
) -> Result<u32, String> {
    show_sized(
        m,
        title,
        entries,
        true,
        Some(button),
        Some(&mut |id, _| callback(id)),
        None,
    )
}
/// The callback's second argument is true when the selection is committed.
pub fn show_adjustment_panel(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    callback: &mut dyn FnMut(u32, bool) -> Result<Vec<Entry>, String>,
) -> Result<u32, String> {
    show_sized(m, title, entries, true, None, Some(callback), None)
}
fn finish_activation(
    pages: &mut [Page],
    id: u32,
    live: &mut LiveAction<'_>,
) -> Result<Option<u32>, String> {
    update_activation(pages, id, true, live)
}
fn update_activation(
    pages: &mut [Page],
    id: u32,
    commit: bool,
    live: &mut LiveAction<'_>,
) -> Result<Option<u32>, String> {
    let Some(callback) = live.as_mut() else {
        return Ok(Some(id));
    };
    let entries = callback(id, commit)?;
    if entries.is_empty() {
        return Ok(Some(id));
    }
    let page = pages.last_mut().ok_or("Menú vacío")?;
    page.selected = entries.iter().position(|e| {
        e.enabled
            && (e.id == id
                || e.controls
                    .is_some_and(|buttons| buttons.contains(&Some(id)))
                || e.slider
                    .is_some_and(|s| id >= s.first && id <= s.first + s.steps))
    });
    page.items = entries;
    // Re-entering a child must show its latest check marks, not its initial copy.
    for index in (1..pages.len()).rev() {
        let children = pages[index].items.clone();
        let parent = &mut pages[index - 1];
        if let Some(entry) = parent.selected.and_then(|i| parent.items.get_mut(i)) {
            entry.children = children;
        }
    }
    Ok(None)
}
fn inline_button(width: i32, row: i32, slot: usize) -> Rect {
    let button = (row + 6).clamp(24, 44).min(((width - 90) / 3 - 6).max(12));
    Rect {
        x: width - 12 - (3 - slot as i32) * (button + 6),
        y: 2,
        w: button,
        h: row - 4,
    }
}
fn show_sized(
    m: &Mpv,
    title: &str,
    entries: Vec<Entry>,
    wide: bool,
    anchor: Option<cineplayer_core::control_layout::Button>,
    mut live: LiveAction<'_>,
    initial_child: Option<usize>,
) -> Result<u32, String> {
    if entries.is_empty() {
        return Ok(0);
    }
    let about_text = (wide && title == "Acerca de").then(|| entries[0].label.clone());
    let mut about_size = None;
    let source = m.get("path");
    let tracks = track_identity(m);
    let selected_subtitle = m.get("sid");
    let mut input = m.popup_client()?;
    let name = input.name();
    let xr = xr_active(m);
    let home = m.get("idle-active").as_deref() == Some("yes");
    let _guard = Guard(m, xr, home);
    if home {
        // The home buttons use a higher overlay ID than both popup planes.
        m.command(&["overlay-remove", "63"])?;
    }
    if xr {
        // Remove only the transport planes, preserving playback and subtitle placement.
        for id in ["61", "62"] {
            m.command(&["overlay-remove", id])?;
        }
    }
    m.command(&[
        "script-message-to",
        "enigmax_controls",
        "stereo-popup",
        &name,
    ])?;
    let mut pages = vec![Page::new(title.to_owned(), entries)];
    if let Some(index) = initial_child {
        if !pages[0]
            .items
            .get(index)
            .is_some_and(|e| e.enabled && !e.children.is_empty())
        {
            return Err("Página inicial de ajustes inválida".into());
        }
        activate(&mut pages, index);
    }
    let (mut w, mut h) = dimensions(m);
    let mode = if home {
        Projection::Mono
    } else {
        projection(m)
    };
    let opener = anchor.or_else(|| {
        toolbar_layout(m, w, h).and_then(|l| {
            l.hit(
                mode,
                m.get("mouse-pos/x")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(-1.0),
                m.get("mouse-pos/y")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(-1.0),
            )
        })
    });
    let mut canvas: Option<Canvas> = None;

    let theatre = m.user_data("user-data/enigmax-large-controls").as_deref() == Some("yes");
    let mut canvas_size = (0, 0, 0);
    let disc = anchor == Some(cineplayer_core::control_layout::Button::DiscMenu);
    let mut pad_hover = None;
    if disc {
        let page = &mut pages[0];
        page.selected = page
            .items
            .iter()
            .position(|e| e.enabled && e.id == 7431)
            .or_else(|| page.items.iter().position(|e| e.id == 7404));
    }
    let diagnostics = pages[0].items.get(2).is_some_and(|e| e.id == 8585);
    let mut last_update = std::time::Instant::now();
    let mut dirty = true;
    #[cfg(test)]
    let mut revision = 0u64;
    let mut mouse_down = false;
    let mut pressed = None;
    // Reserve caption space once per popup, without modifying playback or authored subtitle positions.
    let caption_edge = if !disc
        && live.is_none()
        && selected_subtitle
            .as_deref()
            .is_some_and(|s| s.parse::<u32>().is_ok())
        && m.get("sub-visibility").as_deref() != Some("no")
    {
        let number = |key: &str, default: f64| {
            m.get(key)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(default)
        };
        let bottom = number("sub-pos", 100.).min(if xr { 66. } else { 100. });
        Some((bottom - 16. * number("sub-scale", 1.).clamp(1., 3.)).clamp(34., 90.) / 100.)
    } else {
        None
    };
    let mut slider_drag: Option<usize> = None;
    let mut last_validation = std::time::Instant::now();
    #[cfg(test)]
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    loop {
        if m.shutdown_requested() {
            return Ok(0);
        }
        #[cfg(test)]
        if std::time::Instant::now() > deadline {
            return Err(format!(
                "Timeout del test de menú: {:?}; state {:?}",
                m.user_data("user-data/enigmax-popup-test-error"),
                m.user_data("user-data/enigmax-popup-state")
            ));
        }
        let view = Viewport::for_controls(w, h, mode, xr)
            .ok_or("La superficie del menú no está disponible")?;
        let depth = pages.len();
        let panel_back = wide && live.is_some() && !disc;
        let page = pages.last_mut().ok_or("Menú vacío")?;
        if diagnostics && !mouse_down && last_update.elapsed().as_secs() >= 1 {
            page.items.truncate(3);
            page.items.extend(crate::ux::metrics(m));
            page.offset = page.offset.min(page.items.len().saturating_sub(1));
            last_update = std::time::Instant::now();
            dirty = true;
        }
        let mut g = geometry(view.width, view.height, page.items.len(), wide, xr, theatre)?;
        // Adjustment panels keep the existing menu column and opener anchor;
        // only their row spacing is compact. Information windows are unchanged.
        if wide && live.is_some() {
            let existing = geometry(
                view.width,
                view.height,
                page.items.len(),
                false,
                xr,
                theatre,
            )?;
            g.rect.x = existing.rect.x;
            g.rect.w = existing.rect.w;
        }
        if !xr
            && (!wide || live.is_some())
            && let Some(button) = opener
            && let Some(layout) = toolbar_layout(m, w, h)
            && let Some((_, anchor)) = layout.regions.iter().find(|(b, _)| *b == button)
        {
            g.rect.x = anchor.x.clamp(8, (w - g.rect.w - 8).max(8));
        }
        if theatre && w >= 800 && !xr {
            let margin = (w / 12).min((w - g.rect.w) / 2);
            g.rect.x = g.rect.x.clamp(margin, w - g.rect.w - margin);
            g.font = (g.font + 3).min(g.row - 5);
        }
        if disc {
            let available = if xr {
                view.height
            } else {
                view.height - Layout::transport_height(view.height, theatre)
            };
            g.fit_remote(view.width, available, page.items.len());
        }
        if let Some(edge) = caption_edge {
            let safe = (view.height as f64 * edge) as i32;
            g.visible = g
                .visible
                .min(((safe - g.header - 8) / g.row).max(1) as usize);
            g.rect.h = g.header + g.visible as i32 * g.row + 8;
            g.rect.y = g.rect.y.min(safe - g.rect.h).max(0);
        }
        if home && wide && live.is_none() {
            g.visible = page
                .items
                .len()
                .min(((view.height - g.header - 24) / g.row).max(1) as usize);
            g.rect.h = g.header + g.visible as i32 * g.row + 8;
            g.rect.x = (view.width - g.rect.w) / 2;
            g.rect.y = ((view.height - g.rect.h) / 2).max(0);
        }
        if let Some(text) = about_text.as_deref() {
            g.rect.w = g.rect.w.min((g.font * 40).max(400));
            g.font = g.font.min((g.rect.w / 23).max(13));
            g.row = (g.font * 2).max(24).min(g.row + 10);

            let size = (g.rect.w, g.font);
            if about_size != Some(size) {
                page.items = about_card::rows(text, g.rect.w, g.font)?;
                about_size = Some(size);
                dirty = true;
            }
            let bottom = if home || xr {
                view.height
            } else {
                view.height - Layout::transport_height(view.height, theatre)
            };
            let limit = caption_edge.map_or(bottom, |edge| {
                bottom.min((view.height as f64 * edge) as i32)
            });
            let room = (limit - g.header - 20).max(1);
            // Keep the entire card visible whenever the type still fits.
            g.row = g
                .row
                .min((room / page.items.len() as i32).max(g.font + 6))
                .min((view.height - g.header - 8).max(1));
            g.visible = page.items.len().min((room / g.row).max(1) as usize);
            g.rect.h = g.header + g.row * g.visible as i32 + 8;
            g.rect.x = (view.width - g.rect.w) / 2;
            g.rect.y = ((limit - g.rect.h) / 2).max(0);
        }
        let back_width = (g.rect.w / 4).clamp(58, 144);
        if let Some(selected) = page.selected
            && (selected < page.offset || selected >= page.offset + g.visible)
        {
            page.offset = selected.saturating_sub(g.visible / 2);
        }
        page.offset = page.offset.min(page.items.len().saturating_sub(g.visible));
        if dirty {
            if canvas_size != (g.rect.w, g.rect.h, g.font) {
                canvas = Some(Canvas::with_font(g.rect.w, g.rect.h, g.font)?);
                canvas_size = (g.rect.w, g.rect.h, g.font);
            }
            let c = canvas.as_mut().ok_or("Falta el lienzo del menú")?;
            c.rounded(
                Rect {
                    x: 0,
                    y: 0,
                    w: g.rect.w,
                    h: g.rect.h,
                },
                8,
                [33, 20, 11, 255],
            );
            let can_back = depth > 1 || panel_back;
            if can_back {
                c.rounded(
                    Rect {
                        x: 7,
                        y: 5,
                        w: back_width - 14,
                        h: g.header - 10,
                    },
                    6,
                    crate::controls::FOCUS,
                );
                c.centered(
                    Rect {
                        x: 9,
                        y: 5,
                        w: back_width - 18,
                        h: g.header - 10,
                    },
                    &crate::i18n::tr("‹  Volver"),
                );
            }
            let left = if can_back {
                back_width + 8
            } else if about_text.is_some() {
                28
            } else {
                14
            };
            c.menu_label(
                left,
                2,
                g.rect.w - 44 - left,
                g.header - 7,
                page.title.split('\t').next().unwrap_or_default(),
            );
            c.rounded(
                Rect {
                    x: g.rect.w - 36,
                    y: 5,
                    w: 30,
                    h: (g.header - 10).max(18),
                },
                5,
                [88, 55, 37, 255],
            );
            c.centered(
                Rect {
                    x: g.rect.w - 36,
                    y: 5,
                    w: 30,
                    h: g.header - 10,
                },
                "×",
            );
            c.rect(
                Rect {
                    x: 8,
                    y: g.header - 3,
                    w: g.rect.w - 16,
                    h: 1,
                },
                65,
            );
            for (index, item) in page
                .items
                .iter()
                .enumerate()
                .skip(page.offset)
                .take(g.visible)
            {
                let y = g.header + (index - page.offset) as i32 * g.row;
                if about_text.is_some() {
                    about_card::paint(c, item, g.rect.w, y, g.row);
                    continue;
                }
                if let Some(slider) = item.slider {
                    let x = 25;
                    let width = g.rect.w - 50;
                    let cy = y + g.row / 2;
                    c.rect(
                        Rect {
                            x,
                            y: cy - 2,
                            w: width,
                            h: 4,
                        },
                        105,
                    );
                    c.rect(
                        Rect {
                            x: x + width / 2,
                            y: cy - 8,
                            w: 2,
                            h: 16,
                        },
                        170,
                    );
                    let knob = x
                        + (width as f64 * slider.index as f64 / slider.steps.max(1) as f64).round()
                            as i32;
                    c.rounded(
                        Rect {
                            x: knob - 6,
                            y: cy - 11,
                            w: 13,
                            h: 22,
                        },
                        5,
                        crate::controls::ICE,
                    );
                    continue;
                }
                if (item.emphasized || item.checked) && page.selected != Some(index) {
                    c.rounded(
                        Rect {
                            x: 5,
                            y,
                            w: g.rect.w - 10,
                            h: g.row - 2,
                        },
                        5,
                        [98, 56, 19, 255],
                    );
                    c.color_rect(
                        Rect {
                            x: 5,
                            y: y + 4,
                            w: 3,
                            h: g.row - 10,
                        },
                        crate::controls::ICE,
                    );
                }
                if item.id == 1231 {
                    c.rounded(
                        Rect {
                            x: 5,
                            y,
                            w: g.rect.w - 10,
                            h: g.row - 2,
                        },
                        5,
                        [121, 71, 22, 255],
                    );
                }
                let pad = (7430..=7432).contains(&item.id);
                if page.selected == Some(index) && item.enabled && !pad {
                    c.rounded(
                        Rect {
                            x: 5,
                            y,
                            w: g.rect.w - 10,
                            h: g.row - 2,
                        },
                        5,
                        crate::controls::FOCUS,
                    );
                }
                let display = if item.literal {
                    std::borrow::Cow::Borrowed(item.label.as_str())
                } else {
                    crate::i18n::tr(&item.label)
                };
                let mut lines = display.split('\n');
                let label = lines
                    .next()
                    .unwrap_or_default()
                    .split('\t')
                    .next()
                    .unwrap_or_default();
                let second = lines.next();
                let icon = matches!(item.id, 1020 | 1221 | 1230 | 1210 | 1222)
                    && g.rect.w >= 340
                    && g.row >= 24
                    && item.swatch.is_none();
                if icon {
                    let cy = y + g.row / 2;
                    let mono = [245; 4];
                    match item.id {
                        1210 => {
                            c.outline(
                                Rect {
                                    x: 31,
                                    y: cy - 8,
                                    w: 22,
                                    h: 14,
                                },
                                mono,
                            );
                            c.rect(
                                Rect {
                                    x: 37,
                                    y: cy + 8,
                                    w: 10,
                                    h: 2,
                                },
                                235,
                            );
                        }
                        1222 => {
                            for dy in [-9, 1] {
                                c.outline(
                                    Rect {
                                        x: 31,
                                        y: cy + dy,
                                        w: 22,
                                        h: 8,
                                    },
                                    mono,
                                );
                            }
                        }
                        1221 => c.centered(
                            Rect {
                                x: 31,
                                y,
                                w: 26,
                                h: g.row,
                            },
                            "↕",
                        ),
                        id => {
                            for (x, color) in [(31, [66, 65, 245, 255]), (44, [247, 196, 45, 255])]
                            {
                                let r = Rect {
                                    x,
                                    y: cy - 6,
                                    w: 10,
                                    h: 12,
                                };
                                if id == 1230 {
                                    c.rounded(r, 3, color);
                                } else {
                                    c.outline(r, mono);
                                }
                            }
                        }
                    }
                }
                let track_row = second.is_some()
                    && item.controls.is_none()
                    && item.children.is_empty()
                    && !icon
                    && item.swatch.is_none();
                let text_x = if track_row {
                    16
                } else if item.swatch.is_some() || icon {
                    62
                } else {
                    28
                };
                let text_end = if item.controls.is_some() {
                    inline_button(g.rect.w, g.row, 0).x - 8
                } else if track_row {
                    g.rect.w - 42
                } else {
                    g.rect.w - 30
                };
                if !pad {
                    c.literal_menu_label(
                        text_x,
                        y,
                        (text_end - text_x).max(1),
                        if second.is_some() {
                            g.row / 2
                        } else {
                            g.row - 1
                        },
                        &label.chars().take(160).collect::<String>(),
                    );
                    if let Some(second) = second {
                        c.literal_secondary_text(
                            text_x,
                            y + g.row / 2,
                            (text_end - text_x - 2).max(1),
                            g.row / 2,
                            &second.chars().take(96).collect::<String>(),
                        );
                    }
                }
                if item.checked {
                    if page.selected == Some(index) {
                        c.color_rect(
                            Rect {
                                x: 5,
                                y: y + 4,
                                w: 3,
                                h: g.row - 10,
                            },
                            crate::controls::ICE,
                        );
                    }
                    c.centered(
                        Rect {
                            x: if track_row { g.rect.w - 34 } else { 9 },
                            y,
                            w: 18,
                            h: g.row - 1,
                        },
                        "✓",
                    );
                }
                if let Some([red, green, blue]) = item.swatch {
                    c.rounded(
                        Rect {
                            x: 32,
                            y: y + 5,
                            w: 22,
                            h: (g.row - 10).max(8),
                        },
                        3,
                        [blue, green, red, 255],
                    );
                }
                if let Some(buttons) = item.controls {
                    for (slot, action) in buttons.iter().enumerate() {
                        if item
                            .control_labels
                            .is_some_and(|labels| labels[slot].is_empty())
                        {
                            continue;
                        }
                        let mut rect = g.button(item.id, slot);
                        rect.y += y;
                        c.rounded(
                            rect,
                            4,
                            if action.is_some() {
                                if pad
                                    && (pad_hover == *action
                                        || (pad_hover.is_none()
                                            && page.selected == Some(index)
                                            && slot == 1))
                                {
                                    [178, 100, 24, 255]
                                } else if item.id == 7431 && slot == 1 {
                                    [149, 91, 36, 255]
                                } else {
                                    [88, 58, 32, 255]
                                }
                            } else {
                                [50, 39, 26, 255]
                            },
                        );
                        c.centered(
                            rect,
                            &crate::i18n::tr(item.control_labels.unwrap_or(["−", "+", "↺"])[slot]),
                        );
                    }
                }
                if !item.children.is_empty() {
                    c.centered(
                        Rect {
                            x: g.rect.w - 30,
                            y,
                            w: 24,
                            h: g.row - 1,
                        },
                        "›",
                    );
                }
            }
            if page.items.len() > g.visible {
                let track = g.row * g.visible as i32;
                let thumb = (track * g.visible as i32 / page.items.len() as i32).max(6);
                let top =
                    (track - thumb) * page.offset as i32 / (page.items.len() - g.visible) as i32;
                c.color_rect(
                    Rect {
                        x: g.rect.w - 5,
                        y: g.header + top,
                        w: 3,
                        h: thumb,
                    },
                    crate::controls::ICE,
                );
            }
            let source = c.pixels();
            for (i, plane) in view.project(g.rect, source).iter().enumerate() {
                m.command_named(
                    "overlay-add",
                    &[
                        ("id", (59 + i).to_string()),
                        ("x", plane.x.to_string()),
                        ("y", plane.y.to_string()),
                        ("file", format!("&{}", plane.pixels.as_ptr() as usize)),
                        ("offset", "0".into()),
                        ("fmt", "bgra".into()),
                        ("w", plane.width.to_string()),
                        ("h", plane.height.to_string()),
                        ("stride", (plane.width * 4).to_string()),
                    ],
                )?;
            }
            dirty = false;
            #[cfg(test)]
            {
                if home && let Some(file) = HOME_CAPTURE.take() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    Canvas::capture_home(m, &file);
                }
                revision += 1;
                m.set("user-data/enigmax-popup-state",&serde_json::json!({"revision":revision,"client":name,"w":w,"h":h,"logical_w":view.width,"logical_h":view.height,"mode":mode.code(),"x":g.rect.x,"y":g.rect.y,"width":g.rect.w,"height":g.rect.h,"header":g.header,"row":g.row,"visible":g.visible,"offset":page.offset,"depth":depth,"selected":page.selected,"ids":page.items.iter().map(|e|e.id).collect::<Vec<_>>(),"labels":page.items.iter().map(|e|&e.label).collect::<Vec<_>>(),"enabled":page.items.iter().map(|e|e.enabled).collect::<Vec<_>>(),"checked":page.items.iter().map(|e|e.checked).collect::<Vec<_>>(),"controls":page.items.iter().map(|e|e.controls).collect::<Vec<_>>(),"sliders":page.items.iter().map(|e|e.slider.map(|s|[s.first,s.steps,s.index])).collect::<Vec<_>>()}).to_string())?;
            }
        }
        let args = match input.next() {
            Ok(v) => v,
            Err(_) => return Ok(0),
        };
        let event = args
            .as_ref()
            .filter(|a| a.first().map(String::as_str) == Some("popup-input"));
        let kind = event
            .and_then(|a| a.get(1))
            .map(String::as_str)
            .unwrap_or_default();
        // Validate after waiting, before dispatch. A track can disappear while
        // the input client sleeps. Hover alone must not parse all tracks per pixel.
        let passive = kind.is_empty() || (kind == "move" && slider_drag.is_none());
        if !passive || last_validation.elapsed() >= std::time::Duration::from_millis(200) {
            if m.get("path") != source
                || (!disc
                    && (track_identity(m) != tracks
                        || (live.is_some() && m.get("sid") != selected_subtitle)))
            {
                return Ok(0);
            }
            last_validation = std::time::Instant::now();
        }
        let Some(args) = event else {
            continue;
        };
        if disc && matches!(kind, "disc-state" | "resize") {
            let active = crate::disc_menu::menu_active(m);
            if pages[0].items.first().is_some_and(|e| e.enabled != active) {
                pages[0].items = crate::disc_menu::entries_for(m, active);
                pages[0].selected = pages[0]
                    .items
                    .iter()
                    .position(|e| e.id == if active { 7431 } else { 7404 });
                pad_hover = None;
                mouse_down = false;
                dirty = true;
            }
            if kind == "disc-state" {
                continue;
            }
        }
        if !matches!(kind, "move" | "up") {
            pressed = None;
            mouse_down = false;
            slider_drag = None;
        }
        if kind == "move" {
            crate::controls::Controls::cursor(
                m,
                &m.user_data("user-data/enigmax-cursor").unwrap_or_default(),
            )?;
        }
        if live.is_some()
            && pages
                .last()
                .is_some_and(|p| p.items.iter().any(|e| e.id == 8700))
            && let Some(n) = kind
                .strip_prefix("digit")
                .and_then(|n| n.parse::<u32>().ok())
                .filter(|n| *n < 10)
        {
            finish_activation(&mut pages, 8750 + n, &mut live)?;
            if let Some(p) = pages.last_mut() {
                p.selected = p.items.iter().position(|e| e.id == 8700 && e.enabled);
            }
            dirty = true;
            continue;
        }
        if kind == "close" {
            return Ok(0);
        }
        if kind == "back" {
            if pages.len() > 1 {
                pages.pop();
                dirty = true;
            } else {
                return Ok(if panel_back { BACK } else { 0 });
            }
            continue;
        }
        if disc
            && matches!(kind, "left" | "right" | "enter")
            && let Some(entry) = pages
                .last()
                .and_then(|p| p.selected.and_then(|i| p.items.get(i)))
            && (7430..=7432).contains(&entry.id)
            && let Some(buttons) = entry.controls
        {
            let slot = match kind {
                "left" => 0,
                "right" => 2,
                _ => 1,
            };
            let action = if kind == "enter" {
                pad_hover
                    .filter(|id| buttons.contains(&Some(*id)))
                    .or(buttons[1])
                    .or(buttons[2])
            } else {
                buttons[slot]
            };
            if let Some(id) = action {
                if let Some(done) = finish_activation(&mut pages, id, &mut live)? {
                    return Ok(done);
                }
                pad_hover = Some(id);
                dirty = true;
            }
            continue;
        }
        if matches!(kind, "left" | "right")
            && live.is_some()
            && let Some(slider) = pages
                .last()
                .and_then(|p| p.selected.and_then(|i| p.items[i].slider))
        {
            let index = if kind == "left" {
                slider.index.saturating_sub(1)
            } else {
                (slider.index + 1).min(slider.steps)
            };
            if index != slider.index {
                finish_activation(&mut pages, slider.first + index, &mut live)?;
                dirty = true;
            }
            continue;
        }
        if matches!(kind, "left" | "right")
            && live.is_some()
            && let Some(buttons) = pages
                .last()
                .and_then(|p| p.selected.and_then(|i| p.items.get(i)))
                .and_then(|e| e.controls)
        {
            if let Some(id) = buttons[usize::from(kind == "right")] {
                finish_activation(&mut pages, id, &mut live)?;
                dirty = true;
            }
            continue;
        }
        if kind == "left" {
            if pages.len() > 1 {
                pages.pop();
                dirty = true;
            } else {
                return Ok(if panel_back { BACK } else { 0 });
            }
            continue;
        }
        let page = pages.last_mut().ok_or("Menú vacío")?;
        if matches!(kind, "enter" | "right") {
            if kind == "right"
                && page
                    .selected
                    .and_then(|i| page.items.get(i))
                    .is_none_or(|item| item.children.is_empty())
            {
                continue;
            }
            if live.is_some()
                && page
                    .selected
                    .and_then(|i| page.items.get(i))
                    .is_some_and(|e| e.controls.is_some() || e.slider.is_some())
            {
                continue;
            }
            if let Some(index) = page.selected
                && let Some(id) = activate(&mut pages, index)
                && let Some(id) = finish_activation(&mut pages, id, &mut live)?
            {
                return Ok(id);
            }
            dirty = true;
            continue;
        }
        if matches!(
            kind,
            "previous" | "next" | "home" | "end" | "pageup" | "pagedown"
        ) {
            pad_hover = None;
            page.navigate(kind, g.visible);
            dirty = true;
            continue;
        }
        let payload = args.get(2).map(String::as_str).unwrap_or_default();
        let fallback;
        let body = if payload.is_empty() && matches!(kind, "wheelup" | "wheeldown") {
            fallback = format!("{w}|{h}|-1|-1");
            &fallback
        } else {
            payload
        };
        let Some((new_view, values)) = pointer_payload(body, mode) else {
            if kind == "up" {
                mouse_down = false;
                pressed = None;
                slider_drag = None;
            }
            continue;
        };
        if (w, h) != (new_view.width, new_view.height) {
            w = new_view.width;
            h = new_view.height;
            pressed = None;
            slider_drag = None;
            mouse_down = false;
            dirty = true;
            continue;
        }
        let point = view.panel_point(g.rect, values[2], values[3]);
        let index = point.and_then(|(x, y)| {
            if !g.rect.contains(x, y) || y < (g.rect.y + g.header) as f64 {
                return None;
            }
            let index =
                page.offset + ((y - g.rect.y as f64 - g.header as f64) / g.row as f64) as usize;
            (index < page.items.len() && index < page.offset + g.visible).then_some(index)
        });
        if live.is_some()
            && matches!(kind, "double" | "wheelup" | "wheeldown")
            && let Some(i) = index
            && let Some(slider) = page.items[i].slider
        {
            let id = match kind {
                "double" => i
                    .checked_sub(1)
                    .and_then(|j| page.items[j].controls)
                    .and_then(|c| c[2]),
                "wheelup" => {
                    (slider.index < slider.steps).then_some(slider.first + slider.index + 1)
                }
                _ => slider.index.checked_sub(1).map(|v| slider.first + v),
            };
            if let Some(id) = id {
                finish_activation(&mut pages, id, &mut live)?;
                dirty = true;
            }
            slider_drag = None;
            mouse_down = false;
            continue;
        }
        if matches!(kind, "wheelup" | "wheeldown") {
            page.offset = if kind == "wheelup" {
                page.offset.saturating_sub(1)
            } else {
                (page.offset + 1).min(page.items.len().saturating_sub(g.visible))
            };
            if page
                .selected
                .is_some_and(|n| n < page.offset || n >= page.offset + g.visible)
            {
                page.selected = None;
            }
            dirty = true;
            continue;
        }
        if kind == "down" && index.is_some_and(|i| page.items[i].slider.is_some()) {
            slider_drag = index;
            mouse_down = true;
        }
        if matches!(kind, "down" | "move" | "up")
            && let Some(i) = slider_drag
            && let Some(slider) = page.items.get(i).and_then(|e| e.slider)
        {
            let mut value = slider.index;
            if let Some((x, _)) = point {
                let fraction =
                    ((x - (g.rect.x + 25) as f64) / (g.rect.w - 50).max(1) as f64).clamp(0.0, 1.0);
                value = (fraction * slider.steps as f64).round() as u32;
            }
            if kind == "up" || value != slider.index {
                update_activation(&mut pages, slider.first + value, kind == "up", &mut live)?;
                dirty = true;
            }
            if kind == "up" {
                slider_drag = None;
                mouse_down = false;
            }
            continue;
        }
        if disc && kind == "move" {
            let hovered = index.and_then(|i| {
                let item = &page.items[i];
                let (x, y) = point?;
                let buttons = item.controls?;
                buttons.into_iter().enumerate().find_map(|(slot, id)| {
                    let r = g.button(item.id, slot);
                    r.contains(
                        x - g.rect.x as f64,
                        y - (g.rect.y + g.header + (i - page.offset) as i32 * g.row) as f64,
                    )
                    .then_some(id)
                    .flatten()
                })
            });
            if pad_hover != hovered {
                pad_hover = hovered;
                dirty = true;
            }
        }
        if kind == "move" {
            let focus = index.filter(|i| page.items[*i].enabled);
            if page.selected != focus {
                page.selected = focus;
                dirty = true;
            }
        }
        if matches!(kind, "down" | "up") {
            let inside = point.is_some_and(|(x, y)| g.rect.contains(x, y));
            let back = inside
                && point.is_some_and(|(x, y)| {
                    y < (g.rect.y + g.header) as f64 && x < (g.rect.x + back_width) as f64
                });
            let toolbar = if !inside && !xr {
                toolbar_layout(m, w, h).and_then(|l| l.hit(mode, values[2], values[3]))
            } else {
                None
            };
            let row = index.map(|i| {
                let item = &page.items[i];
                let slot = item.controls.and_then(|_| {
                    let (x, y) = point?;
                    (0..3).find(|slot| {
                        g.button(item.id, *slot).contains(
                            x - g.rect.x as f64,
                            y - (g.rect.y + g.header + (i - page.offset) as i32 * g.row) as f64,
                        )
                    })
                });
                (i, item.id, item.enabled, slot)
            });
            let target = (depth, g.rect, page.offset, inside, back, row, toolbar);
            if kind == "down" {
                pressed = Some(target);
                mouse_down = true;
                continue;
            }
            if !mouse_down || pressed.take() != Some(target) {
                mouse_down = false;
                continue;
            }
            mouse_down = false;
            if let Some(index) = index {
                let inline = pages
                    .last()
                    .and_then(|p| p.items.get(index))
                    .filter(|e| e.enabled)
                    .and_then(|e| e.controls);
                let chosen = if let Some(buttons) = inline {
                    pages.last_mut().unwrap().selected = Some(index);
                    point
                        .and_then(|(x, y)| {
                            buttons.iter().enumerate().find_map(|(slot, id)| {
                                let mut r = g.button(pages.last().unwrap().items[index].id, slot);
                                r.x += g.rect.x;
                                r.y += g.rect.y
                                    + g.header
                                    + (index - pages.last().unwrap().offset) as i32 * g.row;
                                r.contains(x, y).then_some(*id).flatten()
                            })
                        })
                        .or_else(|| {
                            if live.is_none() {
                                activate(&mut pages, index)
                            } else {
                                None
                            }
                        })
                } else {
                    activate(&mut pages, index)
                };
                if let Some(id) = chosen
                    && let Some(id) = finish_activation(&mut pages, id, &mut live)?
                {
                    return Ok(id);
                }
                dirty = true;
            } else if let Some((x, y)) = point {
                if g.rect.contains(x, y)
                    && y < (g.rect.y + g.header) as f64
                    && x < (g.rect.x + back_width) as f64
                    && (pages.len() > 1 || panel_back)
                {
                    if pages.len() > 1 {
                        pages.pop();
                        dirty = true;
                    } else {
                        return Ok(BACK);
                    }
                } else {
                    if !xr
                        && !g.rect.contains(x, y)
                        && let Some(hit) =
                            toolbar_layout(m, w, h).and_then(|l| l.hit(mode, values[2], values[3]))
                        && Some(hit) != opener
                        && !(live.is_some()
                            && hit == cineplayer_core::control_layout::Button::Subtitles)
                        && hit != cineplayer_core::control_layout::Button::Stereo
                    {
                        m.command(&[
                            "script-message-to",
                            &m.name(),
                            "controls-input",
                            "down",
                            body,
                        ])?;
                        m.command(&["script-message-to", &m.name(), "controls-input", "up", body])?;
                    }
                    return Ok(0);
                }
            } else {
                return Ok(0);
            }
        }
    }
}
fn pointer_payload(body: &str, mode: Projection) -> Option<(Viewport, [f64; 4])> {
    let mut fields = body.split('|');
    let mut values = [0.; 4];
    for v in &mut values {
        *v = fields
            .next()?
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())?;
    }
    let view = Viewport::new(values[0] as i32, values[1] as i32, mode)?;
    Some((view, values))
}
fn toolbar_layout(m: &Mpv, w: i32, h: i32) -> Option<Layout> {
    let mut layout = Layout::presentation(
        w,
        h,
        m.user_data("user-data/enigmax-disc-session").as_deref() == Some("yes"),
        m.user_data("user-data/enigmax-large-controls").as_deref() == Some("yes"),
        xr_active(m),
        projection(m),
    )?;
    layout.authored_captions = layout.xr.is_some()
        && matches!(
            m.get("current-tracks/sub/codec").as_deref(),
            Some("ass" | "ssa")
        );
    Some(layout)
}
fn track_identity(m: &Mpv) -> Vec<(String, u64)> {
    m.get("track-list")
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| {
            v.as_array().map(|rows| {
                rows.iter()
                    .filter_map(|r| Some((r["type"].as_str()?.to_owned(), r["id"].as_u64()?)))
                    .collect()
            })
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_keys_are_monotonic_even_when_pages_overlap() {
        for n in 1..=35 {
            for visible in 1..=14 {
                let mut p = Page::new(
                    String::new(),
                    (0..n)
                        .map(|id| {
                            let mut e = Entry::action(id, "".into());
                            e.enabled = id % 4 != 2;
                            e
                        })
                        .collect(),
                );
                for old in 0..p.items.len() {
                    if !p.items[old].enabled {
                        continue;
                    }
                    for key in ["pageup", "pagedown"] {
                        p.selected = Some(old);
                        p.offset = old
                            .saturating_sub(visible / 2)
                            .min(p.items.len().saturating_sub(visible));
                        p.navigate(key, visible);
                        if let Some(new) = p.selected {
                            assert!(p.items[new].enabled);
                            assert!(if key == "pageup" {
                                new <= old
                            } else {
                                new >= old
                            });
                            assert!((p.offset..p.offset + visible).contains(&new));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn malformed_pointer_events_cannot_address_a_row() {
        for bad in [
            "",
            "|",
            "640|360|1",
            "640|360|NaN|2",
            "640|360|1|inf",
            "-640|360|0|0",
            "640|999999|0|3",
        ] {
            assert!(pointer_payload(bad, Projection::Mono).is_none());
        }
        assert!(pointer_payload("640|360|-1|-1|0|1", Projection::Sbs).is_some());
    }
    #[test]
    fn read_only_pages_move_by_line_and_page_without_selecting() {
        let mut p = Page::new(
            String::new(),
            (0..40)
                .map(|id| {
                    let mut e = Entry::action(id, "".into());
                    e.enabled = false;
                    e
                })
                .collect(),
        );
        for (key, offset) in [
            ("next", 1),
            ("next", 2),
            ("previous", 1),
            ("pagedown", 7),
            ("end", 34),
            ("next", 34),
            ("pageup", 28),
            ("home", 0),
            ("previous", 0),
        ] {
            p.navigate(key, 6);
            assert_eq!((p.selected, p.offset), (None, offset));
        }
    }
    #[test]
    fn keyboard_after_scroll_stays_in_visible_enabled_rows() {
        let mut p = Page::new(
            String::new(),
            (0..260)
                .map(|id| {
                    let mut e = Entry::action(id, "".into());
                    e.enabled = id % 3 != 0;
                    e
                })
                .collect(),
        );
        for offset in 0..=254 {
            for key in ["previous", "next"] {
                p.offset = offset;
                p.selected = None;
                p.navigate(key, 6);
                let found = p.selected.unwrap();
                assert!(p.items[found].enabled && (offset..offset + 6).contains(&found));
                assert_eq!(p.offset, offset);
            }
        }
    }

    #[test]
    fn menu_bounds_and_targets_across_screens_and_projections() {
        let mut cases = 0;
        for (w, h) in [
            (160, 100),
            (240, 135),
            (320, 180),
            (480, 270),
            (640, 360),
            (800, 600),
            (961, 541),
            (1080, 1920),
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (1920, 2160),
            (1920, 2205),
            (2560, 1440),
            (3440, 1440),
            (3840, 1080),
            (3840, 2160),
            (7680, 4320),
            (8192, 8192),
        ] {
            for mode in [
                Projection::Mono,
                Projection::Anaglyph,
                Projection::Sbs,
                Projection::Ou,
                Projection::FramePack,
            ] {
                for xr in [false, true] {
                    let view = Viewport::for_controls(w, h, mode, xr).unwrap();
                    for large in [false, true] {
                        for wide in [false, true] {
                            for count in [1, 2, 5, 12, 25, 100, 1000] {
                                let g = geometry(view.width, view.height, count, wide, xr, large)
                                    .unwrap();
                                let r = g.rect;
                                assert!(
                                    r.x >= 0
                                        && r.y >= 0
                                        && r.x + r.w <= view.width
                                        && r.y + r.h <= view.height,
                                    "{w}x{h} {mode:?} {r:?}"
                                );
                                assert!(
                                    g.visible >= 1
                                        && g.visible <= count
                                        && g.header + g.visible as i32 * g.row <= r.h
                                );
                                assert!(inline_button(r.w, g.row, 0).x >= 40);
                                for i in [0, g.visible - 1] {
                                    let x = r.x + r.w / 2;
                                    let y = r.y + g.header + i as i32 * g.row + g.row / 2;
                                    for eye in view.eyes() {
                                        let px = eye.x as f64
                                            + (x as f64 * eye.w as f64 / view.width as f64).round();
                                        let py = eye.y as f64
                                            + (y as f64 * eye.h as f64 / view.height as f64)
                                                .round();
                                        let (u, v) = view.point(px, py).unwrap();
                                        assert!(r.contains(u, v));
                                        assert_eq!((v as i32 - r.y - g.header) / g.row, i as i32);
                                    }
                                }
                                cases += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 5320);
    }
    #[test]
    fn visual_large_language_panel_keeps_last_checked_item_above_transport() {
        for h in (256..2161).step_by(13) {
            for w in [365, 823, 1381, 2049, 3801] {
                for large in [false, true] {
                    let top = Layout::with_preferences(w, h, true, large)
                        .unwrap()
                        .panel_top();
                    let panel = geometry(w, h, 147, false, false, large).unwrap();
                    assert!(panel.rect.y + panel.rect.h <= top);
                    assert!(panel.rect.x + panel.rect.w <= w);
                }
            }
        }
        let mut rows: Vec<_> = (0..147)
            .map(|id| Entry::action(id, format!("Item {id}")))
            .collect();
        rows[0].enabled = false;
        rows[0].checked = true;
        rows[146].checked = true;
        assert_eq!(Page::new(String::new(), rows).selected, Some(146));
    }
    #[test]
    fn remote_keyboard_and_pointer_grid_agree_in_short_windows() {
        let entries = crate::disc_menu::remote_entries(true);
        let mut tested = 0;
        for w in [160, 241, 319, 479, 641, 801, 1365, 1919, 3840, 8192] {
            for h in [100, 147, 217, 301, 359, 449, 721, 1079, 2160] {
                for xr in [false, true] {
                    for large in [false, true] {
                        let mut g = geometry(w, h, entries.len(), true, xr, large).unwrap();
                        let available = if xr {
                            h
                        } else {
                            h - Layout::transport_height(h, large)
                        };
                        g.fit_remote(w, available, entries.len());
                        assert!(
                            (g.rect.x * 2 + g.rect.w - w).abs() <= 1
                                && g.rect.y >= 0
                                && g.rect.y + g.rect.h <= h
                        );
                        for e in &entries[..3] {
                            for (slot, id) in e.controls.unwrap().into_iter().enumerate() {
                                if id.is_none() {
                                    continue;
                                }
                                let r = g.button(e.id, slot);
                                assert!(
                                    r.w > 0
                                        && r.h > 0
                                        && r.x >= 0
                                        && r.x + r.w <= g.rect.w
                                        && r.y + r.h <= g.row
                                );
                                let x = (r.x + r.w / 2) as f64;
                                let y = (r.y + r.h / 2) as f64;
                                assert_eq!(
                                    (0..3)
                                        .filter(|i| g.button(e.id, *i).contains(x, y))
                                        .collect::<Vec<_>>(),
                                    [slot]
                                );
                                tested += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(tested, 2520);
    }
    #[test]
    fn visual_remote_hit_targets_are_disjoint_at_odd_sizes() {
        let mut cases = 0;
        for width in (161..=4097).step_by(67) {
            for height in [101, 205, 313, 535, 719, 1081, 2205] {
                for xr in [false, true] {
                    let mut g = geometry(width, height, 5, true, xr, true).unwrap();
                    g.fit_remote(width, height, 5);
                    assert!(g.rect.y >= 0 && g.rect.y + g.rect.h <= height);
                    let keys = [0, 1, 2].map(|i| g.button(7431, i));
                    assert!(keys[0].x > 0 && keys[2].x + keys[2].w < g.rect.w);
                    for pair in keys.windows(2) {
                        assert!(pair[0].x + pair[0].w < pair[1].x);
                    }
                    for id in [7430, 7431, 7432] {
                        let k = g.button(id, 1);
                        assert!((k.x * 2 + k.w - g.rect.w).abs() <= 1 && k.y + k.h <= g.row);
                    }
                    cases += 1;
                }
            }
        }
        println!("{cases} remote layouts");
    }
    #[test]
    #[ignore = "Uses a generated chapter fixture and a real GPU window"]
    fn visual_resize_open_ou_menu_preserves_checked_row_and_focus() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dest = std::path::PathBuf::from(std::env::var_os("ENIGMAX_VISUAL_DIR").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        m.option("geometry", "1113x625").unwrap();
        m.init().unwrap();
        let mut controls = Controls::default();
        wait_message(&mut m, "controls-ready");
        controls.ready();
        let mut state = State::new(temp.path(), true);
        state.prefs.layout = StereoLayout::HalfOu;
        state.prefs.output = Output::Original;
        player::load(
            &m,
            &mut state,
            dest.join("vertical.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(12);
        while m.wait(0.02).id != 8 {
            assert!(Instant::now() < deadline);
        }
        state.pending_load = false;
        state.display_title = "Horizonte".into();
        player::apply(&m, &mut state).unwrap();
        state.ux.xr = true;
        state.ux.configure(&m).unwrap();
        controls.sync(&m, &state).unwrap();
        assert_eq!(projection(&m), Projection::Ou);
        m.set("user-data/enigmax-resize-output", dest.to_str().unwrap())
            .unwrap();
        m.command(&[
            "load-script",
            root.join("verificacion/tests/resize_visual.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        wait_message(&mut m, "resize-ready");
        let mut parent = Entry::action(700, "Config".into());
        parent.children = (0..179)
            .map(|i| {
                let mut item = Entry::action(10000 + i, format!("Track {}\nE-AC-3 · 5.1", i + 1));
                item.checked = i == 114;
                item
            })
            .collect();
        let before = m.get("time-pos");
        let result = show(&m, "Audio", vec![parent]).unwrap();
        println!(
            "resize result {result}: {:?}",
            m.user_data("user-data/enigmax-resize-trace")
        );
        assert_eq!(result, 10115);
        assert_eq!(m.get("time-pos"), before);
        assert_eq!(m.get("pause").as_deref(), Some("yes"));
        assert_eq!(
            m.user_data("user-data/enigmax-popup-state").as_deref(),
            Some("")
        );
    }
    #[test]
    #[ignore = "Uses a generated chapter fixture and a real GPU window"]
    fn visual_paused_xr_replaces_then_restores_the_same_transport() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dest = std::path::PathBuf::from(std::env::var_os("ENIGMAX_VISUAL_DIR").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        m.option("geometry", "1113x625").unwrap();
        m.init().unwrap();
        let mut controls = Controls::default();
        wait_message(&mut m, "controls-ready");
        controls.ready();
        let mut state = State::new(temp.path(), true);
        state.prefs.layout = StereoLayout::FullSbs;
        state.prefs.output = Output::Original;
        player::load(
            &m,
            &mut state,
            dest.join("chapters.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(12);
        while m.wait(0.02).id != 8 {
            assert!(Instant::now() < deadline);
        }
        state.pending_load = false;
        state.display_title = "Horizonte".into();
        player::apply(&m, &mut state).unwrap();
        m.command(&[
            "load-script",
            root.join("verificacion/tests/stereo_popup.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        wait_message(&mut m, "popup-qa-ready");
        assert_eq!(crate::chapter_entries(&m).len(), 39);
        let snap = |name: &str| {
            std::thread::sleep(Duration::from_millis(170));
            m.command(&[
                "screenshot-to-file",
                dest.join(format!("{name}.png")).to_str().unwrap(),
                "window",
            ])
            .unwrap();
        };
        let (w, h) = dimensions(&m);
        let body = |t: &str| format!("{w}|{h}|-1|-1|{t}|60|45|1|0");
        controls.sync(&m, &state).unwrap();
        for (t, name) in [
            ("0.100", "first"),
            ("0.350", "second"),
            ("0.351", "stable"),
            ("0.100", "reverse"),
        ] {
            controls.draw(&m, &body(t)).unwrap();
            snap(name);
        }

        for (eye, output) in [
            (0, Output::Original),
            (1, Output::Original),
            (0, Output::Left),
            (0, Output::Anaglyph),
        ] {
            state.prefs.output = output;
            player::apply(&m, &mut state).unwrap();
            state.ux.xr = true;
            state.ux.configure(&m).unwrap();
            controls.sync(&m, &state).unwrap();
            let label = format!("{}-{eye}", projection(&m).code());
            let frame = body("0.350");
            controls.draw(&m, &frame).unwrap();
            std::thread::sleep(Duration::from_millis(160));
            m.command(&[
                "screenshot-to-file",
                dest.join(format!("{label}-before.png")).to_str().unwrap(),
                "window",
            ])
            .unwrap();
            let prior = m.get("time-pos");
            m.set("user-data/enigmax-popup-test",&serde_json::json!({"sequence":[9701,9702],"capture":dest.join(format!("{label}-menu.png")),"eye":eye,"delay":0.18}).to_string()).unwrap();
            let mut parent = Entry::action(9701, "Idioma".into());
            parent.children = (0..60)
                .map(|i| {
                    let mut e =
                        Entry::action(9702 + i, format!("Track {}\nDTS-HD MA · 7.1", i + 1));
                    e.checked = i == 4;
                    e
                })
                .collect();
            assert_eq!(show(&m, "Audio", vec![parent]).unwrap(), 9702);
            wait_message(&mut m, "controls-invalidate");
            controls.invalidate_panel();
            controls.draw(&m, &frame).unwrap();
            std::thread::sleep(Duration::from_millis(160));
            m.command(&[
                "screenshot-to-file",
                dest.join(format!("{label}-after.png")).to_str().unwrap(),
                "window",
            ])
            .unwrap();
            assert_eq!(m.get("time-pos"), prior);
            assert_eq!(m.get("pause").as_deref(), Some("yes"));
        }
    }
    #[test]
    fn persistent_panel_exit_is_committed_before_the_caller_changes_session() {
        let mut pages = vec![Page::new(
            "Disc".into(),
            vec![Entry::action(7405, "Direct".into())],
        )];
        let mut callback = |id, _| {
            assert_eq!(id, 7405);
            Ok(vec![])
        };
        assert_eq!(
            finish_activation(&mut pages, 7405, &mut Some(&mut callback)).unwrap(),
            Some(7405)
        );
        assert_eq!(pages[0].items.len(), 1);
    }
    #[test]
    fn live_child_check_marks_survive_back_and_reentry() {
        let mut group = Entry::action(100, "Grupo".into());
        group.children = vec![
            Entry::action(1, "Uno".into()),
            Entry::action(2, "Dos".into()),
        ];
        let mut pages = vec![Page::new(
            "Ajustes".into(),
            vec![Entry::action(99, "Otro".into()), group],
        )];
        assert_eq!(activate(&mut pages, 1), None);
        let mut callback = |id, _| {
            let mut entries = vec![
                Entry::action(1, "Uno".into()),
                Entry::action(2, "Dos".into()),
            ];
            entries[1].checked = id == 2;
            Ok(entries)
        };
        assert_eq!(
            finish_activation(&mut pages, 2, &mut Some(&mut callback)).unwrap(),
            None
        );
        pages.pop();
        assert_eq!(pages[0].selected, Some(1));
        activate(&mut pages, 1);
        assert!(pages[1].items[1].checked);
        assert!(!pages[1].items[0].checked);
    }
    use crate::{
        configure,
        controls::Controls,
        mpv::ClientMessage,
        player::{self, State},
        windows::Menu,
    };
    use cineplayer_core::{
        control_layout::{Button, depth_shift},
        stereo::{Layout as StereoLayout, Output},
    };
    use std::{
        ffi::CStr,
        path::Path,
        time::{Duration, Instant},
    };
    fn wait_message(m: &mut Mpv, wanted: &str) {
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            let event = m.wait(0.02);
            if event.id == 16 && !event.data.is_null() {
                let msg = unsafe { &*event.data.cast::<ClientMessage>() };
                if msg.count > 0
                    && !msg.args.is_null()
                    && unsafe { CStr::from_ptr(*msg.args) }.to_bytes() == wanted.as_bytes()
                {
                    return;
                }
            }
            assert!(Instant::now() < until, "Message timeout: {wanted}");
        }
    }
    #[test]
    #[ignore = "Captures the idle GPU window to ENIGMAX_VISUAL_DIR"]
    fn home_recents_and_about_restore_the_idle_screen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dest = std::path::PathBuf::from(std::env::var_os("ENIGMAX_VISUAL_DIR").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let driver = temp.path().join("home.lua");
        std::fs::write(
            &driver,
            r#"
local mp=require 'mp'
local json=require 'mp.utils'
local busy=false
mp.observe_property('user-data/enigmax-popup-state','native',function(_,v)
 if not v or v=='' or busy then return end
 local s=json.parse_json(v)
 busy=true
 mp.set_property('user-data/home-count',tostring(#s.labels))
 mp.add_timeout(.25,function()

   mp.commandv('script-message-to',s.client,'popup-input','close')
   busy=false
 end)
end)
mp.commandv('script-message','home-ready')
"#,
        )
        .unwrap();
        for size in ["640x360", "960x540", "1280x720"] {
            let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
            configure(&m, true, root).unwrap();
            m.option("geometry", size).unwrap();
            m.init().unwrap();
            wait_message(&mut m, "controls-ready");
            m.command(&["load-script", driver.to_str().unwrap()])
                .unwrap();
            wait_message(&mut m, "home-ready");
            let mut controls = Controls::default();
            let rows:Vec<_>=(0..16).map(|id|serde_json::json!({"path":temp.path().join(format!("test{id}.mkv")),"title":format!("Cine · Película {id}")})).collect();
            std::fs::create_dir_all(temp.path().join("config")).unwrap();
            std::fs::write(
                temp.path().join("config/experience.json"),
                serde_json::json!({"version":1,"recent":rows}).to_string(),
            )
            .unwrap();
            let mut state = State::new(temp.path(), true);
            controls.ready();
            assert_eq!(m.get("idle-active").as_deref(), Some("yes"));
            let capture = |name: &str| dest.join(format!("{size}-{name}.bgra"));
            for step in ["before", "recent", "about", "after"] {
                let file = capture(step);
                if matches!(step, "before" | "after") {
                    controls.idle_draw(&m, &state).unwrap();
                    std::thread::sleep(Duration::from_millis(150));
                    Canvas::capture_home(&m, &file);
                } else {
                    HOME_CAPTURE.set(Some(file.clone()));
                    if step == "recent" {
                        crate::ux::action(&m, &mut state, 8501).unwrap();
                        assert_eq!(m.user_data("user-data/home-count").as_deref(), Some("18"));
                    } else {
                        assert_eq!(
                            about(
                                &m,
                                &crate::about_text(
                                    &m.get("mpv-version").unwrap(),
                                    &m.get("ffmpeg-version").unwrap()
                                )
                            )
                            .unwrap(),
                            0
                        );
                    }
                    wait_message(&mut m, "idle-draw");
                    controls.idle_draw(&m, &state).unwrap();
                }
                assert!(file.is_file());
            }
            let start = std::fs::read(capture("before")).unwrap();
            assert!(start == std::fs::read(capture("after")).unwrap());
            let blue = |bytes: &[u8]| {
                bytes[8..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[0] > 145 && p[2] < 65 && (71..137).contains(&p[1]))
                    .count()
            };
            assert!(blue(&start) > 500);
            for panel in ["recent", "about"] {
                let data = std::fs::read(capture(panel)).unwrap();
                assert_eq!(blue(&data), 0, "Home button overlaps {panel}");
                assert!(
                    data[8..]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[2] > 180)
                        .count()
                        > 150
                );
            }
        }
    }
    #[test]
    #[ignore = "Uses a generated OU fixture and a real GPU window"]
    fn about_ou_scrolls_to_contact_and_closes_without_resuming() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dest = std::path::PathBuf::from(std::env::var_os("ENIGMAX_VISUAL_DIR").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.option("pause", "yes").unwrap();
        m.option("geometry", "1113x625").unwrap();
        m.init().unwrap();
        wait_message(&mut m, "controls-ready");
        let mut state = State::new(temp.path(), true);
        state.prefs.layout = StereoLayout::HalfOu;
        state.prefs.output = Output::Original;
        player::load(
            &m,
            &mut state,
            dest.join("vertical.mkv").to_str().unwrap(),
            None,
        )
        .unwrap();
        let until = Instant::now() + Duration::from_secs(12);
        while m.wait(0.02).id != 8 {
            assert!(Instant::now() < until);
        }
        state.pending_load = false;
        player::apply(&m, &mut state).unwrap();
        state.ux.xr = true;
        state.ux.configure(&m).unwrap();
        let mut controls = Controls::default();
        controls.ready();
        controls.sync(&m, &state).unwrap();
        assert_eq!(projection(&m), Projection::Ou);
        let script = temp.path().join("about.lua");
        std::fs::write(
            &script,
            r#"
local mp=require 'mp'
local json=require 'mp.utils'
local done=false
mp.observe_property('user-data/enigmax-popup-state','native',function(_,v)
 if not v or v=='' or done then return end
 local s=json.parse_json(v)
 if s.offset+s.visible<#s.labels then
  mp.commandv('script-message-to',s.client,'popup-input','end')
  return
 end
 done=true
 mp.set_property('user-data/about-end',s.labels[#s.labels])
 mp.add_timeout(0.25,function()
   mp.commandv('screenshot-to-file',mp.get_property_native('user-data/about-output'),'window')
   mp.commandv('script-message-to',s.client,'popup-input','back')
 end)
end)
mp.commandv('script-message','about-ready')
"#,
        )
        .unwrap();
        m.set(
            "user-data/about-output",
            dest.join("about-ou.png").to_str().unwrap(),
        )
        .unwrap();
        m.command(&["load-script", script.to_str().unwrap()])
            .unwrap();
        wait_message(&mut m, "about-ready");
        let before = m.get("time-pos");
        assert_eq!(
            about(
                &m,
                &crate::about_text(
                    &m.get("mpv-version").unwrap(),
                    &m.get("ffmpeg-version").unwrap()
                )
            )
            .unwrap(),
            0
        );
        assert!(
            m.user_data("user-data/about-end")
                .unwrap()
                .ends_with("gmail.com")
        );
        assert_eq!(before, m.get("time-pos"));
        assert_eq!(m.get("pause").as_deref(), Some("yes"));
        assert_eq!(
            m.user_data("user-data/enigmax-popup-state").as_deref(),
            Some("")
        );
    }
    #[test]
    fn xr_pages_replace_transport_at_the_center_of_each_eye() {
        for w in [640, 960, 1920, 3840] {
            let h = w * 9 / 16;
            for large in [false, true] {
                for wide in [false, true] {
                    for n in [1, 4, 12, 100] {
                        let g = geometry(w, h, n, wide, true, large).unwrap();
                        assert!((2 * g.rect.x + g.rect.w - w).abs() <= 1);
                        assert!((2 * g.rect.y + g.rect.h - h).abs() <= 1);
                    }
                }
            }
        }
    }
    #[test]
    fn context_menu_routes_only_packed_outputs_to_eye_projection() {
        for (mode, expected) in [
            (Projection::Mono, false),
            (Projection::Anaglyph, false),
            (Projection::Sbs, true),
            (Projection::Ou, true),
            (Projection::FramePack, true),
        ] {
            assert_eq!(needs_eye_projection(mode), expected);
        }
    }
    #[test]
    fn subtitle_position_percentages_apply_close_on_escape_and_mark_the_actual_value() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        wait_message(&mut m, "controls-ready");
        m.command(&[
            "load-script",
            root.join("verificacion/tests/stereo_popup.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        wait_message(&mut m, "popup-qa-ready");
        m.set("user-data/enigmax-toolbar-popup", "yes").unwrap();
        let mut s = State::new(temp.path(), true);
        for (file, codec) in [
            ("quality-pistas-qa.mkv", "subrip"),
            ("quality-depth-qa-pgs.mkv", "hdmv_pgs_subtitle"),
        ] {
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
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                if m.wait(0.02).id == 8 {
                    break;
                }
                assert!(Instant::now() < until);
            }
            s.pending_load = false;
            let tracks: serde_json::Value =
                serde_json::from_str(&m.get("track-list").unwrap()).unwrap();
            let sid = tracks
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["codec"] == codec)
                .unwrap()["id"]
                .as_u64()
                .unwrap();
            m.set("sid", &sid.to_string()).unwrap();
            while m.get("current-tracks/sub/codec").as_deref() != Some(codec) {
                m.wait(0.02);
                assert!(Instant::now() < until);
            }
            player::apply(&m, &mut s).unwrap();
            for mode in ["mono", "sbs", "ou", "framepack", "anaglyph"] {
                m.set("user-data/enigmax-projection", mode).unwrap();
                for (i, position) in player::SUB_POSITIONS.iter().enumerate() {
                    let id = player::SUB_POSITION_FIRST + i as u32;
                    let mut sequence = vec![serde_json::json!(7140)];
                    let mut current =
                        m.get("sub-pos").unwrap().parse::<f64>().unwrap().round() as i32;
                    while current != *position {
                        current += if current < *position { 5 } else { -5 };
                        sequence.push(serde_json::json!(
                            player::SUB_POSITION_FIRST + ((current - 50) / 5) as u32
                        ));
                    }
                    sequence.push(serde_json::json!("@escape"));
                    m.set("user-data/enigmax-popup-test",&serde_json::json!({"sequence":sequence,"delay":0.02,"eye":1,"target":id,"file":file}).to_string()).unwrap();
                    let before = (m.get("vf"), m.get("af"), m.get("current-vo"));
                    crate::choose_track(&m, &mut s, true).unwrap();
                    assert_eq!(s.prefs.sub_pos, *position, "{file}/{mode}/{position}");
                    assert_eq!(
                        m.get("sub-pos").unwrap().parse::<f64>().unwrap(),
                        *position as f64
                    );
                    assert_eq!((m.get("vf"), m.get("af"), m.get("current-vo")), before);
                    let entries = crate::playback_features::subtitle_position_menu(&m)
                        .unwrap()
                        .entries()
                        .unwrap();
                    assert_eq!(
                        entries
                            .iter()
                            .filter(|e| e.checked)
                            .map(|e| e.id)
                            .collect::<Vec<_>>(),
                        vec![id]
                    );
                }
            }
            println!("{codec}: 65 position selections in five projections passed");
        }
    }

    #[test]
    fn wrong_input_format_can_be_corrected_again_from_the_3d_button() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp = tempfile::tempdir().unwrap();
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        wait_message(&mut m, "controls-ready");
        let mut state = State::new(temp.path(), true);
        player::load(
            &m,
            &mut state,
            root.join("verificacion/muestras/ass3d-fullsbs.mkv")
                .to_str()
                .unwrap(),
            None,
        )
        .unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if m.wait(0.02).id == 8 {
                break;
            }
            assert!(Instant::now() < until);
        }
        state.pending_load = false;
        state.prefs.layout = StereoLayout::Mono;
        m.command(&[
            "load-script",
            root.join("verificacion/tests/stereo_popup.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        wait_message(&mut m, "popup-qa-ready");
        for (id, expected) in [
            (1002, StereoLayout::FullSbs),
            (1001, StereoLayout::Mono),
            (1002, StereoLayout::FullSbs),
        ] {
            m.set(
                "user-data/enigmax-popup-test",
                &serde_json::json!({"sequence":[1232,id,1210],"eye":0}).to_string(),
            )
            .unwrap();
            player::choose_view(&m, &mut state).unwrap();
            assert_eq!(state.prefs.layout, expected);
            assert_eq!(state.prefs.output, Output::Left);
            assert_eq!(
                m.user_data("user-data/enigmax-toolbar-popup").as_deref(),
                Some("no")
            );
        }
    }
    #[test]
    fn real_stereo_popups_select_from_each_eye_navigate_and_toggle_closed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        configure(&m, true, root).unwrap();
        m.init().unwrap();
        let mut controls = Controls::default();
        wait_message(&mut m, "controls-ready");
        controls.ready();
        let mut state = State::new(root, true);
        let dest = root.join("verificacion/0.2.14/popup-tests");
        std::fs::create_dir_all(&dest).unwrap();
        for (case, layout, file) in [
            ("hsbs", StereoLayout::HalfSbs, "ass3d-hsbs.mkv"),
            ("fullsbs", StereoLayout::FullSbs, "ass3d-fullsbs.mkv"),
            ("hou", StereoLayout::HalfOu, "ass3d-hou.mkv"),
            ("ou", StereoLayout::FullOu, "ass3d-fullou.mkv"),
        ] {
            state.prefs.layout = layout;
            state.prefs.output = Output::Original;
            m.command(&[
                "loadfile",
                root.join("verificacion/muestras")
                    .join(file)
                    .to_str()
                    .unwrap(),
            ])
            .unwrap();
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                let id = m.wait(0.02).id;
                if id == 8 {
                    break;
                }
                assert!(Instant::now() < until);
            }
            state.source = root
                .join("verificacion/muestras")
                .join(file)
                .to_str()
                .unwrap()
                .into();
            state.applied = None;
            player::apply(&m, &mut state).unwrap();
            controls.sync(&m, &state).unwrap();
            assert!(
                stereo(&m),
                "Projection was not published: {:?}; source {:?}",
                m.get("user-data/enigmax-projection"),
                state.input_layout(&m)
            );
            let until = Instant::now() + Duration::from_secs(3);
            while dimensions(&m).0 < 160 {
                m.wait(0.02);
                assert!(Instant::now() < until);
            }
            if case == "hsbs" {
                m.command(&[
                    "load-script",
                    root.join("verificacion/tests/stereo_popup.lua")
                        .to_str()
                        .unwrap(),
                ])
                .unwrap();
                wait_message(&mut m, "popup-qa-ready");
            }
            for eye in [0, 1] {
                m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[702],"eye":eye,"capture":dest.join(format!("{case}-{eye}.png"))}).to_string()).unwrap();
                let menu = Menu::new().unwrap();
                menu.item(701, "Primera pista\nAAC · 2 canales", true)
                    .unwrap();
                menu.item(702, "Segunda pista\nFLAC · 6 canales", false)
                    .unwrap();
                assert_eq!(menu.show(&m).unwrap(), 702, "{case}, eye {eye}");
                assert_eq!(
                    m.user_data("user-data/enigmax-popup-state").as_deref(),
                    Some("")
                );
            }
            m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[703,704],"eye":1,"capture":dest.join(format!("{case}-submenu.png"))}).to_string()).unwrap();
            let root_menu = Menu::new().unwrap();
            let child = Menu::new().unwrap();
            child.item(704, "Formato elegido", false).unwrap();
            root_menu.submenu("Más opciones", child).unwrap();
            // Win32 assigns no command ID to submenu rows; use the sentinel returned by GetMenuItemID.
            m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[u32::MAX,704],"eye":1,"capture":dest.join(format!("{case}-submenu.png"))}).to_string()).unwrap();
            assert_eq!(root_menu.show(&m).unwrap(), 704);
            let (w, h) = dimensions(&m);
            let l = Layout::new(w, h).unwrap();
            let r = l
                .regions
                .iter()
                .find(|(b, _)| *b == Button::Stereo)
                .unwrap()
                .1;
            let mode = projection(&m);
            let second = true;
            let x = (r.x + r.w / 2) as f64;
            let y = (h - l.panel + r.y + r.h / 2) as f64;
            let (x, y) = if mode == Projection::Sbs {
                let span = w - w / 2;
                (
                    (w / 2) as f64
                        + x * span as f64 / w as f64
                        + depth_shift(w, span, second) as f64,
                    y,
                )
            } else {
                (
                    x + depth_shift(w, w, second) as f64,
                    (h / 2) as f64 + y / 2.0,
                )
            };
            let body = format!("{w}|{h}|{x}|{y}|0|30|50|1|0|0");
            m.set("user-data/enigmax-popup-test",&serde_json::json!({"close_button":body,"capture":dest.join(format!("{case}-toggle.png"))}).to_string()).unwrap();
            assert_eq!(
                show(
                    &m,
                    "Vídeo 3D",
                    vec![
                        Entry::action(1020, "3D original".into()),
                        Entry::action(1210, "Reproducir en 2D".into())
                    ]
                )
                .unwrap(),
                0,
                "{case} toggle"
            );
            state.ux.xr = true;
            state.ux.configure(&m).unwrap();
            controls.sync(&m, &state).unwrap();
            let l = toolbar_layout(&m, w, h).unwrap();
            let view = l.xr.unwrap();
            let r = l
                .regions
                .iter()
                .find(|(b, _)| *b == Button::Stereo)
                .unwrap()
                .1;
            for (eye, e) in view.eyes().iter().enumerate() {
                m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[u32::MAX,704],"eye":eye,"capture":dest.join(format!("{case}-xr-{eye}.png"))}).to_string()).unwrap();
                let parent = Menu::new().unwrap();
                let child = Menu::new().unwrap();
                child.item(704, "Formato elegido", false).unwrap();
                parent.submenu("Más opciones", child).unwrap();
                assert_eq!(parent.show(&m).unwrap(), 704);
                let x = e.x + (l.panel_left() + r.x + r.w / 2) * e.w / view.width;
                let y = e.y + (l.panel_top() + r.y + r.h / 2) * e.h / l.height;
                let body = format!("{w}|{h}|{x}|{y}|0|30|50|1|0|0");
                m.set(
                    "user-data/enigmax-popup-test",
                    &serde_json::json!({"close_button":body}).to_string(),
                )
                .unwrap();
                assert_eq!(
                    show(
                        &m,
                        "Vídeo 3D",
                        vec![Entry::action(1020, "3D original".into())]
                    )
                    .unwrap(),
                    0
                );
            }
            state.ux.xr = false;
            state.ux.configure(&m).unwrap();
            controls.sync(&m, &state).unwrap();
            println!("{case}: standard and XR, both eyes, nested menu, second 3D button press OK");
        }
        let original = state.prefs.output;
        for (out, expected) in [
            (Output::Left, Projection::Mono),
            (Output::Anaglyph, Projection::Anaglyph),
        ] {
            state.prefs.output = out;
            player::apply(&m, &mut state).unwrap();
            state.ux.xr = true;
            state.ux.configure(&m).unwrap();
            controls.sync(&m, &state).unwrap();
            assert_eq!(projection(&m), expected);
            let (w, h) = dimensions(&m);
            assert_eq!(
                toolbar_layout(&m, w, h).unwrap().xr.unwrap().eyes().len(),
                1
            );
            m.set("user-data/enigmax-toolbar-popup", "no").unwrap();
            m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[u32::MAX,704],"eye":0,"capture":dest.join(format!("{expected:?}-xr-single.png"))}).to_string()).unwrap();
            let parent = Menu::new().unwrap();
            let child = Menu::new().unwrap();
            child.item(704, "Formato elegido", false).unwrap();
            parent.submenu("Más opciones", child).unwrap();
            assert_eq!(parent.show(&m).unwrap(), 704);
            state.ux.xr = false;
            state.ux.configure(&m).unwrap();
            controls.sync(&m, &state).unwrap();
            assert!(toolbar_layout(&m, w, h).unwrap().xr.is_none());
            println!("{expected:?}: single XR popup, submenu and return to standard OK");
        }
        state.prefs.output = original;
        player::apply(&m, &mut state).unwrap();
        controls.sync(&m, &state).unwrap();
        let menu = Menu::new().unwrap();
        for id in 800..840 {
            menu.item(id, &format!("Capítulo {}", id - 799), false)
                .unwrap();
        }
        m.set(
            "user-data/enigmax-popup-test",
            &serde_json::json!({"plan":[839],"eye":1,"capture":dest.join("scroll.png")})
                .to_string(),
        )
        .unwrap();
        assert_eq!(menu.show(&m).unwrap(), 839);
        m.set("user-data/enigmax-popup-test",&serde_json::json!({"sequence":[1230,1231,1210],"eye":0,"capture":dest.join("view-back-2d.png")}).to_string()).unwrap();
        player::choose_view(&m, &mut state).unwrap();
        assert_eq!(state.prefs.output, Output::Left);
        assert_eq!(
            m.user_data("user-data/enigmax-toolbar-popup").as_deref(),
            Some("no")
        );
        controls.sync(&m, &state).unwrap();
        m.set("user-data/enigmax-popup-test",&serde_json::json!({"sequence":[1230,1201],"eye":0,"capture":dest.join("view-green-magenta.png")}).to_string()).unwrap();
        player::choose_view(&m, &mut state).unwrap();
        assert_eq!(state.prefs.output, Output::Anaglyph);
        assert_eq!(
            state.prefs.glasses,
            cineplayer_core::stereo::Glasses::GreenMagenta
        );
        controls.sync(&m, &state).unwrap();
        assert_eq!(
            m.user_data("user-data/enigmax-glasses").as_deref(),
            Some("1")
        );
        m.set(
            "user-data/enigmax-popup-test",
            &serde_json::json!({"sequence":[1233,"Algoritmo anaglifo",1042],"eye":0}).to_string(),
        )
        .unwrap();
        player::choose_view(&m, &mut state).unwrap();
        assert_eq!(
            state.prefs.algorithm,
            cineplayer_core::stereo::Algorithm::Mono
        );
        println!("Scroll, glasses, Back, full 3D options, 2D and reopening from 2D: OK");
        m.command(&[
            "loadfile",
            root.join("verificacion/muestras/pistas-qa.mkv")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            if m.wait(0.02).id == 8 {
                break;
            }
            assert!(Instant::now() < until);
        }
        state.prefs.layout = StereoLayout::HalfSbs;
        state.prefs.output = Output::Original;
        state.applied = None;
        player::apply(&m, &mut state).unwrap();
        controls.sync(&m, &state).unwrap();
        m.set("pause", "no").unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while m
            .get("audio-pts")
            .and_then(|s| s.parse::<f64>().ok())
            .is_none_or(|p| p < 0.1)
        {
            m.wait(0.02);
            assert!(Instant::now() < until);
        }
        let before = m.get("audio-pts").unwrap().parse::<f64>().unwrap();
        m.set("user-data/enigmax-popup-test",&serde_json::json!({"plan":[702],"eye":1,"delay":1.2,"capture":dest.join("live-audio.png")}).to_string()).unwrap();
        let menu = Menu::new().unwrap();
        menu.item(702, "Pista de audio", true).unwrap();
        assert_eq!(menu.show(&m).unwrap(), 702);
        let after = m.get("audio-pts").unwrap().parse::<f64>().unwrap();
        assert!(
            after - before > 0.5,
            "Audio stopped while menu was open: {before} -> {after}"
        );
        assert_eq!(m.get("pause").as_deref(), Some("no"));
        println!(
            "Audio continues during stereo popup: {:.3} s advanced",
            after - before
        );
    }
}
