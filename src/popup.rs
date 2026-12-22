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
struct Guard<'a>(&'a Mpv);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let _ = self.0.set("user-data/enigmax-popup-state", "");
        for id in [59, 60] {
            let _ = self.0.command(&["overlay-remove", &id.to_string()]);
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
    fn new(title: String, items: Vec<Entry>) -> Self {
        let selected = items.iter().position(|e| e.enabled);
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
fn geometry(
    w: i32,
    h: i32,
    count: usize,
    wide: bool,
    xr: bool,
    large: bool,
) -> Result<Geometry, String> {
    let l = Layout::presentation(w, h, false, large, xr, Projection::Sbs)
        .ok_or("Tamaño del menú no válido")?;
    let margin = (w / 80).clamp(8, 32);
    let width = if xr && !wide {
        (w * 42 / 100).clamp(280, 1040)
    } else if wide {
        (w * 2 / 3).clamp(400, 1000)
    } else {
        (w / 3).clamp(240, 720)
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
    let available = l.panel_top();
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
                (h - l.panel - height - margin).max(0)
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
    let button = (row + 6).clamp(24, 44);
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
    let source = m.get("path");
    let tracks = track_identity(m);
    let selected_subtitle = m.get("sid");
    let mut input = m.popup_client()?;
    let name = input.name();
    let _guard = Guard(m);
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
    let mode = projection(m);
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
    let xr = xr_active(m);
    let theatre = m.user_data("user-data/enigmax-large-controls").as_deref() == Some("yes");
    let mut canvas_size = (0, 0);
    let diagnostics = pages[0].items.get(2).is_some_and(|e| e.id == 8585);
    let mut last_update = std::time::Instant::now();
    let mut dirty = true;
    #[cfg(test)]
    let mut revision = 0u64;
    let mut mouse_down = false;
    let mut slider_drag: Option<usize> = None;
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
        let panel_back = wide && live.is_some();
        let page = pages.last_mut().ok_or("Menú vacío")?;
        if diagnostics && !mouse_down && last_update.elapsed().as_secs() >= 1 {
            page.items.truncate(3);
            page.items.extend(crate::ux::metrics(m));
            page.offset = page.offset.min(page.items.len().saturating_sub(1));
            last_update = std::time::Instant::now();
            dirty = true;
        }
        let mut g = geometry(
            view.width,
            view.height,
            page.items.len(),
            wide,
            xr,
            xr && theatre,
        )?;
        // Adjustment panels keep the existing menu column and opener anchor;
        // only their row spacing is compact. Information windows are unchanged.
        if wide && live.is_some() {
            let existing = geometry(
                view.width,
                view.height,
                page.items.len(),
                false,
                xr,
                xr && theatre,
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
        let back_width = (g.rect.w / 4).clamp(58, 144);
        page.offset = page.offset.min(page.items.len().saturating_sub(g.visible));
        if dirty {
            if canvas_size != (g.rect.w, g.rect.h) {
                canvas = Some(Canvas::with_font(g.rect.w, g.rect.h, g.font)?);
                canvas_size = (g.rect.w, g.rect.h);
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
                [39, 23, 10, 255],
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
                    [115, 64, 21, 255],
                );
                c.text_clipped(
                    19,
                    (g.header - g.font) / 2,
                    back_width - 25,
                    g.header,
                    "‹  Volver",
                );
            }
            c.text_clipped(
                if can_back { back_width + 8 } else { 14 },
                8,
                g.rect.w - 60 - if can_back { back_width } else { 0 },
                g.header - 8,
                &format!(
                    "{}{}",
                    "",
                    page.title.split('\t').next().unwrap_or_default()
                ),
            );
            c.rounded(
                Rect {
                    x: g.rect.w - 36,
                    y: 5,
                    w: 30,
                    h: (g.header - 10).max(18),
                },
                5,
                [59, 45, 107, 255],
            );
            c.text(g.rect.w - 26, 8, "×");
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
                        [255, 186, 79, 255],
                    );
                    continue;
                }
                if item.emphasized {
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
                    c.rect(
                        Rect {
                            x: 8,
                            y: y + 4,
                            w: 3,
                            h: g.row - 10,
                        },
                        180,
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
                if page.selected == Some(index) && item.enabled {
                    c.rounded(
                        Rect {
                            x: 5,
                            y,
                            w: g.rect.w - 10,
                            h: g.row - 2,
                        },
                        5,
                        [151, 81, 23, 255],
                    );
                }
                let mut lines = item.label.split('\n');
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
                        1221 => c.text_clipped(31, cy - g.font / 2, 26, g.row, "↕"),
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
                let text_x = if item.swatch.is_some() || icon {
                    62
                } else {
                    28
                };
                let text_end = if item.controls.is_some() {
                    inline_button(g.rect.w, g.row, 0).x - 8
                } else {
                    g.rect.w - 30
                };
                c.text_clipped(
                    text_x,
                    y + if second.is_some() {
                        if xr { 1 } else { 5 }
                    } else {
                        (g.row - g.font) / 2
                    },
                    (text_end - text_x).max(1),
                    if second.is_some() {
                        g.row / 2
                    } else {
                        g.row - (g.row - g.font) / 2
                    },
                    &label.chars().take(160).collect::<String>(),
                );
                if let Some(second) = second {
                    c.text_clipped(
                        text_x,
                        y + g.row / 2,
                        g.rect.w - text_x - 32,
                        g.row / 2,
                        &second.chars().take(96).collect::<String>(),
                    );
                }
                if item.checked {
                    c.text(8, y + 5, "✓");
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
                        let mut rect = inline_button(g.rect.w, g.row, slot);
                        rect.y += y;
                        c.rounded(
                            rect,
                            4,
                            if action.is_some() {
                                [66, 60, 52, 255]
                            } else {
                                [40, 38, 34, 255]
                            },
                        );
                        c.text_clipped(
                            rect.x + 7,
                            rect.y + (rect.h - g.font) / 2,
                            rect.w - 10,
                            rect.h,
                            item.control_labels.unwrap_or(["−", "+", "↺"])[slot],
                        );
                    }
                }
                if !item.children.is_empty() {
                    c.text(g.rect.w - 23, y + 5, "›");
                }
            }
            if page.items.len() > g.visible {
                c.text(g.rect.w / 2 - 10, g.rect.h - g.font, "⋮");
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
                revision += 1;
                m.set("user-data/enigmax-popup-state",&serde_json::json!({"revision":revision,"client":name,"w":w,"h":h,"logical_w":view.width,"logical_h":view.height,"mode":mode.code(),"x":g.rect.x,"y":g.rect.y,"width":g.rect.w,"height":g.rect.h,"header":g.header,"row":g.row,"visible":g.visible,"offset":page.offset,"depth":depth,"selected":page.selected,"ids":page.items.iter().map(|e|e.id).collect::<Vec<_>>(),"labels":page.items.iter().map(|e|&e.label).collect::<Vec<_>>(),"enabled":page.items.iter().map(|e|e.enabled).collect::<Vec<_>>(),"checked":page.items.iter().map(|e|e.checked).collect::<Vec<_>>(),"controls":page.items.iter().map(|e|e.controls).collect::<Vec<_>>(),"sliders":page.items.iter().map(|e|e.slider.map(|s|[s.first,s.steps,s.index])).collect::<Vec<_>>()}).to_string())?;
            }
        }
        if m.get("path") != source
            || track_identity(m) != tracks
            || (live.is_some() && m.get("sid") != selected_subtitle)
        {
            return Ok(0);
        }
        let Some(args) = (match input.next() {
            Ok(v) => v,
            Err(_) => return Ok(0),
        }) else {
            continue;
        };
        if args.first().map(String::as_str) != Some("popup-input") {
            continue;
        }
        let kind = args.get(1).map(String::as_str).unwrap_or_default();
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
        if matches!(kind, "previous" | "next") {
            let reverse = kind == "previous";
            let n = page.items.len();
            let mut index = page.selected.unwrap_or(if reverse { 0 } else { n - 1 });
            for _ in 0..n {
                index = if reverse {
                    (index + n - 1) % n
                } else {
                    (index + 1) % n
                };
                if page.items[index].enabled {
                    break;
                }
            }
            page.selected = Some(index);
            page.offset = page.offset.min(index);
            if index >= page.offset + g.visible {
                page.offset = index + 1 - g.visible;
            }
            dirty = true;
            continue;
        }
        // A wheel event without pointer coordinates scrolls the list only.
        let origin;
        let body = if let Some(value) = args.get(2).filter(|v| !v.is_empty()) {
            value.as_str()
        } else if matches!(kind, "wheelup" | "wheeldown") {
            origin = format!("{w}|{h}|-1|-1");
            &origin
        } else {
            continue;
        };
        let values = body
            .split('|')
            .take(4)
            .map(|s| s.parse::<f64>().ok().filter(|n| n.is_finite()))
            .collect::<Option<Vec<_>>>();
        let Some(values) = values.filter(|a| a.len() == 4) else {
            continue;
        };
        let Some(new_view) = Viewport::new(values[0] as i32, values[1] as i32, mode) else {
            continue;
        };
        if (w, h) != (new_view.width, new_view.height) {
            w = new_view.width;
            h = new_view.height;
            if kind == "down" {
                mouse_down = true;
            }
            dirty = true;
            continue;
        }
        let point = view.point(values[2], values[3]);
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
        if kind == "move" && page.selected != index {
            page.selected = index;
            dirty = true;
        }
        if kind == "down" {
            mouse_down = true;
        }
        if kind == "up" && mouse_down {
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
                                let mut r = inline_button(g.rect.w, g.row, slot);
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
                    if !g.rect.contains(x, y)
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
fn toolbar_layout(m: &Mpv, w: i32, h: i32) -> Option<Layout> {
    Layout::presentation(
        w,
        h,
        m.user_data("user-data/enigmax-disc-session").as_deref() == Some("yes"),
        m.user_data("user-data/enigmax-large-controls").as_deref() == Some("yes"),
        xr_active(m),
        projection(m),
    )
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
    fn xr_pages_stay_centered_and_clear_of_transport() {
        for w in [640, 960, 1920, 3840] {
            let h = w * 9 / 16;
            for large in [false, true] {
                let l = Layout::presentation(w, h, true, large, true, Projection::Sbs).unwrap();
                for wide in [false, true] {
                    for n in [1, 4, 12, 100] {
                        let g = geometry(w, h, n, wide, true, large).unwrap();
                        assert!((2 * g.rect.x + g.rect.w - w).abs() <= 1);
                        assert!(g.rect.y + g.rect.h <= l.panel_top());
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
