//! Bounded screen-space UI, drawn only while visible. No video readback.
use crate::{mpv::Mpv, player::State};
use cineplayer_core::{
    control_layout::{self, Button, Layout, Projection, Rect},
    stereo::{Glasses, Output},
};
use std::{ffi::c_void, ptr};
type Handle = *mut c_void;
#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(dc: Handle, text: *const u16, count: i32, rect: *mut [i32; 4], flags: u32) -> i32;
}
#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
}
#[repr(C)]
struct BitmapInfo {
    header: BitmapHeader,
    colors: [u32; 1],
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn DeleteDC(dc: Handle) -> i32;
    fn CreateDIBSection(
        dc: Handle,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: Handle,
        offset: u32,
    ) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        precision: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GdiFlush() -> i32;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, count: i32, size: *mut [i32; 2]) -> i32;
}
pub(crate) struct Canvas {
    dc: Handle,
    bitmap: Handle,
    old_bitmap: Handle,
    font: Handle,
    old_font: Handle,
    small_fonts: [std::cell::Cell<Handle>; 64],
    bits: *mut u8,
    width: i32,
    height: i32,
}
pub(crate) const ICE: [u8; 4] = [255, 213, 135, 255];
pub(crate) const FOCUS: [u8; 4] = [104, 69, 32, 255];
enum LineStyle {
    Label,
    Menu,
    Title,
}
impl Canvas {
    pub(crate) fn text_width(&self, text: &str) -> i32 {
        let data = text.encode_utf16().collect::<Vec<_>>();
        let mut size = [0; 2];
        unsafe {
            GetTextExtentPoint32W(self.dc, data.as_ptr(), data.len() as i32, &mut size);
        }
        size[0]
    }
    #[cfg(test)]
    pub(crate) fn capture_home(m: &Mpv, file: &std::path::Path) {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn PrintWindow(window: Handle, dc: Handle, flags: u32) -> i32;
        }
        let window = m.get("window-id").unwrap().parse::<usize>().unwrap();
        let width = m.get("osd-width").unwrap().parse().unwrap();
        let height = m.get("osd-height").unwrap().parse().unwrap();
        let mut canvas = Self::with_font(width, height, 14).unwrap();
        assert_ne!(unsafe { PrintWindow(window as Handle, canvas.dc, 3) }, 0);
        let mut buffer = Vec::new();
        buffer.extend(width.to_le_bytes());
        buffer.extend(height.to_le_bytes());
        buffer.extend_from_slice(canvas.pixels());
        std::fs::write(file, buffer).unwrap();
    }
    pub(crate) fn headline(&self, area: Rect, text: &str) {
        let face: Vec<_> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
        let font = unsafe {
            CreateFontW(
                -(area.h * 2 / 3).clamp(14, 36),
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                face.as_ptr(),
            )
        };
        if font.is_null() {
            self.ice_text(area, text);
            return;
        }
        let old = unsafe { SelectObject(self.dc, font) };
        self.draw_line(area, text, 0, LineStyle::Label);
        unsafe {
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    pub(crate) fn ice_text(&self, area: Rect, text: &str) {
        let old = unsafe { SetTextColor(self.dc, 0x00ffda95) };
        self.draw_line(area, text, 0, LineStyle::Label);
        unsafe {
            SetTextColor(self.dc, old);
        }
    }
    pub(crate) fn secondary_text(&self, x: i32, y: i32, w: i32, h: i32, text: &str) {
        self.literal_secondary_text(x, y, w, h, &crate::i18n::tr(text));
    }
    pub(crate) fn literal_secondary_text(&self, x: i32, y: i32, w: i32, h: i32, text: &str) {
        let old = unsafe { SetTextColor(self.dc, 0x00efd2b1) };
        self.literal_text_clipped(x, y, w, h, text);
        unsafe {
            SetTextColor(self.dc, old);
        }
    }

    fn new(w: i32, h: i32) -> Result<Self, String> {
        Self::with_font(w, h, (h * 22 / 100).clamp(14, 36).min((w / 30).max(12)))
    }
    pub(crate) fn with_font(w: i32, h: i32, font_size: i32) -> Result<Self, String> {
        let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        if dc.is_null() {
            return Err("No se pudo crear el contexto de controles".into());
        }
        let info = BitmapInfo {
            header: BitmapHeader {
                size: 40,
                width: w,
                height: -h,
                planes: 1,
                bits: 32,
                compression: 0,
                image_size: 0,
                xppm: 0,
                yppm: 0,
                used: 0,
                important: 0,
            },
            colors: [0],
        };
        let mut bits = ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(dc, &info, 0, &mut bits, ptr::null_mut(), 0) };
        if bitmap.is_null() || bits.is_null() {
            unsafe { DeleteDC(dc) };
            return Err("No se pudo crear el panel de controles".into());
        }
        let face = "Segoe UI".encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let font = unsafe {
            CreateFontW(
                -font_size,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                face.as_ptr(),
            )
        };
        if font.is_null() {
            unsafe {
                DeleteObject(bitmap);
                DeleteDC(dc)
            };
            return Err("No se pudo cargar la fuente de controles".into());
        }
        let old_bitmap = unsafe { SelectObject(dc, bitmap) };
        let old_font = unsafe { SelectObject(dc, font) };
        unsafe {
            SetBkMode(dc, 1);
            SetTextColor(dc, 0x00eeeeee)
        };
        Ok(Self {
            dc,
            bitmap,
            old_bitmap,
            font,
            old_font,
            small_fonts: std::array::from_fn(|_| std::cell::Cell::new(ptr::null_mut())),
            bits: bits.cast(),
            width: w,
            height: h,
        })
    }
    pub(crate) fn pixels(&mut self) -> &[u8] {
        unsafe {
            GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(
                self.bits,
                self.width as usize * self.height as usize * 4,
            );
            // GDI text clears alpha. Restore only painted pixels, retaining the
            // genuinely transparent margin outside the floating shelf.
            for p in pixels.as_chunks_mut::<4>().0 {
                if p[3] == 0 && p[..3] != [0, 0, 0] {
                    p[3] = 255;
                }
            }
            pixels
        }
    }
    fn clear(&mut self, layout: &Layout) {
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(
                self.bits,
                self.width as usize * self.height as usize * 4,
            )
        };
        pixels.fill(0);
        let shelf = if layout.xr.is_some() {
            layout.shelf
        } else {
            Rect {
                y: layout.panel / 24,
                h: layout.panel - layout.panel / 12,
                ..layout.shelf
            }
        };
        self.rounded(shelf, (layout.panel / 8).max(6), [35, 22, 12, 241]);
    }
    pub(crate) fn rounded(&mut self, r: Rect, radius: i32, color: [u8; 4]) {
        let radius = radius.min(r.h / 2).min(r.w / 2).max(0);
        for dy in 0..r.h {
            let edge = if dy < radius {
                radius - dy - 1
            } else if dy >= r.h - radius {
                dy - (r.h - radius)
            } else {
                0
            };
            let cut = if edge > 0 {
                radius - ((radius * radius - edge * edge) as f64).sqrt() as i32
            } else {
                0
            };
            self.color_rect(
                Rect {
                    x: r.x + cut,
                    y: r.y + dy,
                    w: r.w - 2 * cut,
                    h: 1,
                },
                color,
            );
        }
    }
    pub(crate) fn outline(&mut self, r: Rect, color: [u8; 4]) {
        for x in [r.x, r.x + r.w - 2] {
            self.color_rect(Rect { x, w: 2, ..r }, color);
        }
        for y in [r.y, r.y + r.h - 2] {
            self.color_rect(Rect { y, h: 2, ..r }, color);
        }
    }
    pub(crate) fn rect(&mut self, r: Rect, value: u8) {
        self.color_rect(r, [value, value, value, 255]);
    }
    pub(crate) fn color_rect(&mut self, r: Rect, color: [u8; 4]) {
        let w = self.width;
        let h = self.height;
        let p = unsafe { std::slice::from_raw_parts_mut(self.bits, w as usize * h as usize * 4) };
        for y in r.y.max(0)..(r.y + r.h).min(h) {
            for x in r.x.max(0)..(r.x + r.w).min(w) {
                let i = (y * w + x) as usize * 4;
                p[i..i + 4].copy_from_slice(&color);
            }
        }
    }
    pub(crate) fn text(&self, x: i32, y: i32, text: &str) {
        let s = crate::i18n::tr(text).encode_utf16().collect::<Vec<_>>();
        unsafe { TextOutW(self.dc, x, y, s.as_ptr(), s.len() as i32) };
    }
    pub(crate) fn centered(&self, r: Rect, text: &str) {
        self.draw_line(r, text, 1, LineStyle::Label);
    }
    pub(crate) fn text_clipped(&self, x: i32, y: i32, w: i32, h: i32, text: &str) {
        self.literal_text_clipped(x, y, w, h, &crate::i18n::tr(text));
    }
    fn literal_text_clipped(&self, x: i32, y: i32, w: i32, h: i32, text: &str) {
        self.draw_line(Rect { x, y, w, h }, text, 0, LineStyle::Label);
    }
    pub(crate) fn menu_label(&self, x: i32, y: i32, w: i32, h: i32, text: &str) -> bool {
        self.literal_menu_label(x, y, w, h, &crate::i18n::tr(text))
    }
    pub(crate) fn literal_menu_label(&self, x: i32, y: i32, w: i32, h: i32, text: &str) -> bool {
        self.draw_line(Rect { x, y, w, h }, text, 0, LineStyle::Menu)
    }
    fn draw_line(&self, area: Rect, text: &str, alignment: u32, style: LineStyle) -> bool {
        if area.w <= 0 || area.h <= 0 || text.is_empty() {
            return false;
        }
        let s = text.encode_utf16().collect::<Vec<_>>();
        let mut r = [
            area.x,
            area.y,
            (area.x + area.w).min(self.width),
            (area.y + area.h).min(self.height),
        ];
        let old = self.fit_font(
            &s,
            r[2] - r[0],
            r[3] - r[1],
            matches!(style, LineStyle::Title),
        );
        let mut flags = alignment | 0x4 | 0x20 | 0x800 | 0x8000;
        let mut wrapped = false;
        // Only measure a second line for menu labels that already needed a smaller font.
        if matches!(style, LineStyle::Menu) && !old.is_null() && r[3] - r[1] >= 22 {
            let mut size = [0; 2];
            unsafe {
                GetTextExtentPoint32W(self.dc, s.as_ptr(), s.len() as i32, &mut size);
            }
            if size[0] > r[2] - r[0] {
                let mut bounds = r;
                let word_break = 0x10 | 0x800;
                let height = unsafe {
                    DrawTextW(
                        self.dc,
                        s.as_ptr(),
                        s.len() as i32,
                        &mut bounds,
                        word_break | 0x400,
                    )
                };
                if height > 0 && height <= r[3] - r[1] && bounds[2] <= r[2] {
                    r[1] += (r[3] - r[1] - height) / 2;
                    flags = word_break;
                    wrapped = true;
                }
            }
        }
        unsafe {
            DrawTextW(self.dc, s.as_ptr(), s.len() as i32, &mut r, flags);
            if !old.is_null() {
                SelectObject(self.dc, old);
            }
        }
        wrapped
    }
    fn fit_font(&self, text: &[u16], width: i32, height: i32, title: bool) -> Handle {
        let mut size = [0; 2];
        if unsafe { GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut size) }
            == 0
            || (size[0] <= width && size[1] <= height)
        {
            return ptr::null_mut();
        }
        // Positive GDI font heights include descenders and internal leading.
        // Keep movie titles legible. DT_END_ELLIPSIS handles the remainder.
        let minimum = if title {
            (size[1] * 4 / 5).clamp(14, 63)
        } else {
            11
        };
        let target = (size[1] as i64 * width as i64 / size[0].max(1) as i64)
            .clamp(minimum as i64, 63)
            .min(height.max(1) as i64) as usize;
        let slot = &self.small_fonts[target];
        let mut font = slot.get();
        if font.is_null() {
            let face: Vec<_> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
            font = unsafe {
                CreateFontW(
                    target as i32,
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    4,
                    0,
                    face.as_ptr(),
                )
            };
            slot.set(font);
        }
        if font.is_null() {
            ptr::null_mut()
        } else {
            unsafe { SelectObject(self.dc, font) }
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdiFlush();
            SelectObject(self.dc, self.old_bitmap);
            SelectObject(self.dc, self.old_font);
            DeleteObject(self.bitmap);
            DeleteObject(self.font);
            for slot in &self.small_fonts {
                if !slot.get().is_null() {
                    DeleteObject(slot.get());
                }
            }
            DeleteDC(self.dc);
        }
    }
}
#[derive(Clone, Copy)]
struct Frame {
    w: i32,
    h: i32,
    x: f64,
    y: f64,
    time: f64,
    duration: f64,
    volume: f64,
    paused: bool,
    muted: bool,
    volume_feedback: i32,
}
impl Frame {
    fn parse(s: &str) -> Option<Self> {
        if s.len() > 512 {
            return None;
        }
        let mut a = [0.0; 10];
        let mut count = 0;
        for (i, field) in s.split('|').enumerate() {
            *a.get_mut(i)? = field.parse::<f64>().ok().filter(|v| v.is_finite())?;
            count += 1;
        }
        if count < 9
            || ![-1., 0., 1., 2., 3.].contains(&a[9])
            || ![0., 1.].contains(&a[7])
            || ![0., 1.].contains(&a[8])
        {
            return None;
        }
        let (w, h) = (a[0] as i32, a[1] as i32);
        if a[0] != f64::from(w) || a[1] != f64::from(h) || !Layout::valid_dimensions(w, h) {
            return None;
        }
        if !(-1.0..=w as f64).contains(&a[2])
            || !(-1.0..=h as f64).contains(&a[3])
            || !(0.0..=1e8).contains(&a[4])
            || !(0.0..=1e8).contains(&a[5])
            || !(0.0..=100.0).contains(&a[6])
        {
            return None;
        }
        Some(Self {
            w,
            h,
            x: a[2],
            y: a[3],
            time: a[4],
            duration: a[5],
            volume: a[6],
            paused: a[7] != 0.0,
            muted: a[8] != 0.0,
            volume_feedback: a[9] as i32,
        })
    }
}
pub enum Input {
    None,
    DiscMenu,
    Menu,
    Parallax,
    Options,
    Audio,
    Subtitles,
    Chapters,
    ChapterStep(i32),
    AdjustParallax(i32),
    Info,
    Swap,
}
#[derive(Default)]
pub struct Controls {
    canvas: Option<Canvas>,
    mode: Projection,
    glasses: Glasses,
    ready: bool,
    config: String,
    last: String,
    drag: Option<Button>,
    press_size: Option<(i32, i32)>,
    drag_second_eye: bool,
    fraction: Option<f64>,
    rendered: bool,
    title: String,
    startup_key: String,
    timeline: Option<(u64, i32, u64)>,
    chapters: Vec<f64>,
    chapter_names: Vec<String>,
    tracks_dirty: bool,
    heading: Option<(i32, i32, i32, Projection, usize)>,
    clearance: Option<(i32, i32, i32, Projection)>,
    languages: [String; 2],
    swapped: bool,
    stereo_label: &'static str,
    convergence: i32,
    marks: Vec<f64>,
    packed: bool,
    remaining: bool,
    drag_origin: Option<(f64, f64)>,
    disc: bool,
    dvd: bool,
    large: bool,
    xr: bool,
    authored_captions: bool,
}
impl Controls {
    fn upload_pair(m: &Mpv, first: usize, planes: &[control_layout::Plane]) -> Result<(), String> {
        let count = planes.len();
        for (i, p) in planes.iter().enumerate() {
            m.command_named(
                "overlay-add",
                &[
                    ("id", (first + i).to_string()),
                    ("x", p.x.to_string()),
                    ("y", p.y.to_string()),
                    ("file", format!("&{}", p.pixels.as_ptr() as usize)),
                    ("offset", "0".into()),
                    ("fmt", "bgra".into()),
                    ("w", p.width.to_string()),
                    ("h", p.height.to_string()),
                    ("stride", (p.width * 4).to_string()),
                ],
            )?;
        }
        if count < 2 {
            m.command(&["overlay-remove", &(first + 1).to_string()])?;
        }
        Ok(())
    }
    fn clear_heading(&mut self, m: &Mpv) -> Result<(), String> {
        if self.heading.is_some() {
            for id in ["57", "58"] {
                m.command(&["overlay-remove", id])?;
            }
            self.heading = None;
        }
        Ok(())
    }
    fn chapter_at(&self, time: f64) -> usize {
        self.chapters.partition_point(|start| *start <= time)
    }
    fn status(&self, chapter: usize) -> String {
        let mode = if self.mode == Projection::Anaglyph {
            std::borrow::Cow::Owned(format!(
                "{} · {}",
                crate::i18n::tr("Anaglifo"),
                crate::i18n::tr(self.stereo_label)
            ))
        } else {
            crate::i18n::tr(self.stereo_label)
        };
        if chapter == 0 {
            mode.into_owned()
        } else {
            format!("{} · {} {:02}", mode, crate::i18n::tr("Capítulo"), chapter)
        }
    }
    pub fn invalidate_panel(&mut self) {
        self.last.clear();
    }
    // Cache the heading between chapter boundaries, including while paused.
    fn draw_heading(&mut self, m: &Mpv, l: &Layout, f: &Frame) -> Result<(), String> {
        if l.xr.is_some() || f.w < 640 || f.h < 340 || self.title.is_empty() {
            return self.clear_heading(m);
        }
        let chapter = self.chapter_at(f.time);
        let key = (f.w, f.h, l.panel, self.mode, chapter);
        if self.heading == Some(key) && !self.last.is_empty() {
            return Ok(());
        }
        let Some(view) = cineplayer_core::popup_geometry::Viewport::new(f.w, f.h, self.mode) else {
            return self.clear_heading(m);
        };
        let pad = (l.panel / 7).max(8);
        let font = (l.panel / 4).clamp(14, 38);
        let status = self.status(chapter);
        let line = font * 3 / 2;
        let h = line * 2 + pad;
        let mut c = Canvas::with_font(f.w * 3 / 4, h, font)?;
        let name: Vec<u16> = self.title.encode_utf16().collect();
        let mut size = [0; 2];
        let ok =
            unsafe { GetTextExtentPoint32W(c.dc, name.as_ptr(), name.len() as i32, &mut size) };
        let detail: Vec<u16> = status.encode_utf16().collect();
        let mut detail_size = [0; 2];
        let measured = unsafe {
            GetTextExtentPoint32W(c.dc, detail.as_ptr(), detail.len() as i32, &mut detail_size)
        };
        let w = if ok != 0 && measured != 0 {
            (size[0].max(detail_size[0]) + 3 * pad).min(c.width)
        } else {
            c.width
        };
        c.rounded(Rect { x: 0, y: 0, w, h }, pad, [32, 18, 8, 214]);
        c.secondary_text(pad, pad / 2, w - 2 * pad, font, &status);
        c.draw_line(
            Rect {
                x: pad,
                y: pad / 2 + font,
                w: w - 2 * pad,
                h: 2 * font,
            },
            &self.title,
            0,
            LineStyle::Title,
        );
        let rect = Rect {
            x: l.shelf.x.max(pad),
            y: pad,
            w: c.width,
            h,
        };
        let planes = view.project(rect, c.pixels());
        self.heading = Some(key);
        Self::upload_pair(m, 57, &planes)
    }

    fn cancel_gesture(&mut self) {
        self.drag = None;
        self.drag_origin = None;
        self.press_size = None;
        self.fraction = None;
    }
    fn check_size(&mut self, f: &Frame) {
        if self.press_size.is_some_and(|size| size != (f.w, f.h)) {
            self.cancel_gesture();
        }
    }
    pub fn chapters_changed(&mut self) {
        self.cancel_gesture();
        self.timeline = None;
    }
    pub fn tracks_changed(&mut self) {
        self.tracks_dirty = true;
        self.clearance = None;
    }
    fn refresh_languages(&mut self, m: &Mpv) {
        if !self.tracks_dirty {
            return;
        }
        self.tracks_dirty = false;
        let mut next = [String::new(), String::new()];
        if let Some(rows) = m
            .get("track-list")
            .and_then(|v| serde_json::from_str::<Vec<serde_json::Value>>(&v).ok())
        {
            for row in rows.iter().filter(|v| v["selected"] == true) {
                let index = match row["type"].as_str() {
                    Some("audio") => 0,
                    Some("sub") => 1,
                    _ => continue,
                };
                next[index] = cineplayer_core::track_info::short_language(row);
            }
        }
        if self.languages != next {
            self.languages = next;
            self.last.clear();
        }
    }
    fn seek_hint(&self, seconds: f64, duration: f64) -> String {
        let mut hint = format!(
            "{}     −{}",
            time(seconds),
            time((duration - seconds).max(0.))
        );
        if let Some(i) = self
            .chapters
            .partition_point(|t| *t <= seconds)
            .checked_sub(1)
            && let Some(name) = self.chapter_names.get(i).filter(|n| !n.is_empty())
        {
            hint.push_str("   ·   ");
            hint.push_str(name);
        }
        hint
    }

    /// A sparse strip covering both eye cursors uses mpv's highest bitmap ID.
    /// Its height (SBS) or width (OU) is cursor-sized; no video readback.
    pub fn cursor(m: &Mpv, body: &str) -> Result<(), String> {
        let values: Option<Vec<f64>> = body.split('|').map(|v| v.parse().ok()).collect();
        let Some(v) = values.filter(|v| {
            matches!(v.len(), 8 | 12)
                && v.iter()
                    .all(|n| n.is_finite() && *n >= 0.0 && *n <= 32768.0)
        }) else {
            // ID 63 belongs to the welcome screen while idle.
            if m.get("idle-active").as_deref() != Some("yes") {
                m.command(&["overlay-remove", "63"])?;
            }
            return Ok(());
        };
        let rects: Vec<[i32; 6]> = v
            .chunks_exact(v.len() / 2)
            .map(|r| {
                let w = (r[2] as i32).clamp(6, 48);
                let h = (r[3] as i32).clamp(6, 48);
                [
                    r[0] as i32,
                    r[1] as i32,
                    w,
                    h,
                    r.get(4).map_or(w, |n| (*n as i32).clamp(1, w)),
                    r.get(5).map_or(h, |n| (*n as i32).clamp(1, h)),
                ]
            })
            .collect();
        let x = rects.iter().map(|r| r[0]).min().unwrap();
        let y = rects.iter().map(|r| r[1]).min().unwrap();
        let w = rects.iter().map(|r| r[0] + r[4]).max().unwrap() - x;
        let h = rects.iter().map(|r| r[1] + r[5]).max().unwrap() - y;
        if w as usize * h as usize > 2 * 1024 * 1024 {
            return Ok(());
        }
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for r in rects {
            for cy in 0..r[5] {
                for cx in 0..r[4] {
                    let u = cx as f64 / r[2] as f64;
                    let v = cy as f64 / r[3] as f64;
                    if u <= v * 0.75 && (v <= 0.7 || u <= 0.22) {
                        let border = cx == 0
                            || cy == r[3] - 1
                            || u > v * 0.75 - 0.1
                            || (v > 0.65 && u > 0.13);
                        let shade = if border { 0 } else { 255 };
                        let i = (((r[1] - y + cy) * w + r[0] - x + cx) * 4) as usize;
                        pixels[i..i + 4].copy_from_slice(&[shade, shade, shade, 255]);
                    }
                }
            }
        }
        m.command_named(
            "overlay-add",
            &[
                ("id", "63".into()),
                ("x", x.to_string()),
                ("y", y.to_string()),
                ("file", format!("&{}", pixels.as_ptr() as usize)),
                ("offset", "0".into()),
                ("fmt", "bgra".into()),
                ("w", w.to_string()),
                ("h", h.to_string()),
                ("stride", (w * 4).to_string()),
            ],
        )
    }
    pub fn idle_draw(&mut self, m: &Mpv, s: &State) -> Result<(), String> {
        if m.get("idle-active").as_deref() != Some("yes") {
            return Ok(());
        }
        let w = m
            .get("osd-width")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(640)
            .clamp(160, 8192);
        let h = m
            .get("osd-height")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(360)
            .clamp(100, 8192);
        let rows = crate::ux::home_geometry(w, h);
        let first = rows.first().ok_or("Tamaño de inicio no válido")?.1;
        let bottom = rows.last().unwrap().1;
        let mut c = Canvas::with_font(
            first.w,
            bottom.y + bottom.h - first.y,
            (h / 28).clamp(12, 28),
        )?;
        unsafe { std::slice::from_raw_parts_mut(c.bits, (c.width * c.height * 4) as usize) }
            .fill(0);
        for (id, mut r) in rows {
            r.x -= first.x;
            r.y -= first.y;
            c.rounded(
                r,
                8,
                if id == 1 {
                    [196, 103, 23, 255]
                } else {
                    [44, 27, 13, 226]
                },
            );
            if id == 8502
                && h >= 320
                && let Some(path) = s.last_path()
                && let Some(name) = s.ux.latest_title(&path)
            {
                let label = if let Some((at, total)) = s.ux.progress(&s.dir, &path) {
                    c.color_rect(
                        Rect {
                            x: r.x + 8,
                            y: r.y + r.h - 5,
                            w: ((r.w - 16) as f64 * (at / total).clamp(0., 1.)) as i32,
                            h: 3,
                        },
                        ICE,
                    );
                    format!("▶  {name}   ·   {} / {}", time(at), time(total))
                } else {
                    format!("{} · {}", crate::i18n::tr("Continuar último vídeo"), name)
                };
                c.centered(r, &label);
                continue;
            }
            c.centered(
                r,
                &crate::i18n::tr(match id {
                    1 => "Abrir vídeo…",
                    8502 => "Continuar último vídeo",
                    _ => "Abrir recientes",
                }),
            );
        }
        self.upload(m, 63, first.x, first.y, &mut c)?;
        m.command(&["overlay-remove", "64"])
    }
    pub fn idle_hit(&self, m: &Mpv, x: f64, y: f64) -> Option<u32> {
        if m.get("idle-active").as_deref() != Some("yes") {
            return None;
        }
        let w = m.get("osd-width")?.parse().ok()?;
        let h = m.get("osd-height")?.parse().ok()?;
        crate::ux::home_geometry(w, h)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(id, _)| id)
    }
    fn upload(&self, m: &Mpv, id: u32, x: i32, y: i32, c: &mut Canvas) -> Result<(), String> {
        let (w, h) = (c.width, c.height);
        let pixels = c.pixels();
        m.command_named(
            "overlay-add",
            &[
                ("id", id.to_string()),
                ("x", x.to_string()),
                ("y", y.to_string()),
                ("file", format!("&{}", pixels.as_ptr() as usize)),
                ("offset", "0".into()),
                ("fmt", "bgra".into()),
                ("w", w.to_string()),
                ("h", h.to_string()),
                ("stride", (w * 4).to_string()),
            ],
        )
    }
    pub fn startup_hit(&self, m: &Mpv, x: i32, y: i32) -> Option<bool> {
        let w = m.get("osd-width")?.parse().ok()?;
        let h = m.get("osd-height")?.parse().ok()?;
        let view = cineplayer_core::popup_geometry::Viewport::new(w, h, self.mode)?;
        let layout = cineplayer_core::startup::Layout::new(w, h)?;
        let (x, y) = view.panel_point(layout.panel, x as f64, y as f64)?;
        layout.hit(x, y)
    }
    pub fn startup_draw(&mut self, m: &Mpv, s: &State) -> Result<(), String> {
        if !s.startup_choice {
            if !self.startup_key.is_empty() {
                m.command(&["overlay-remove", "63"])?;
                m.command(&["overlay-remove", "64"])?;
                self.startup_key.clear();
            }
            return Ok(());
        }
        if !s.startup_ready(m) {
            return Ok(());
        }
        let w = m
            .get("osd-width")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let h = m
            .get("osd-height")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let Some(l) = cineplayer_core::startup::Layout::new(w, h) else {
            return Ok(());
        };
        let key = format!(
            "{w}/{h}/{:?}/{}/{}",
            self.mode, s.generation, s.display_title
        );
        if self.startup_key == key {
            return Ok(());
        }
        let mut c = Canvas::with_font(l.panel.w, l.panel.h, (l.buttons[0].h / 3).clamp(12, 22))?;
        unsafe { std::slice::from_raw_parts_mut(c.bits, (c.width * c.height * 4) as usize) }
            .fill(0);
        c.rounded(
            Rect {
                x: 0,
                y: 0,
                w: l.panel.w,
                h: l.panel.h,
            },
            12,
            [35, 20, 10, 224],
        );
        let local = |r: Rect| Rect {
            x: r.x - l.panel.x,
            y: r.y - l.panel.y,
            ..r
        };
        let title = local(l.title);
        c.draw_line(title, &s.display_title, 1, LineStyle::Title);
        for (i, r) in l.buttons.iter().enumerate() {
            let r = local(*r);
            c.rounded(
                r,
                8,
                if i == 0 {
                    [153, 85, 24, 255]
                } else {
                    [62, 42, 26, 255]
                },
            );
            c.centered(
                r,
                &crate::i18n::tr(if i == 0 {
                    "Continuar reproducción"
                } else {
                    "Empezar de nuevo"
                }),
            );
        }
        let view = cineplayer_core::popup_geometry::Viewport::new(w, h, self.mode)
            .ok_or("Superficie de inicio no válida")?;
        let (cw, ch) = (c.width, c.height);
        let source = c.pixels();
        let ana = if self.mode == Projection::Anaglyph {
            Some(control_layout::anaglyph_hud(source, cw, ch, self.glasses))
        } else {
            None
        };
        let planes = view.project(l.panel, ana.as_deref().unwrap_or(source));
        for (i, p) in planes.iter().enumerate() {
            m.command_named(
                "overlay-add",
                &[
                    ("id", (63 + i).to_string()),
                    ("x", p.x.to_string()),
                    ("y", p.y.to_string()),
                    ("file", format!("&{}", p.pixels.as_ptr() as usize)),
                    ("offset", "0".into()),
                    ("fmt", "bgra".into()),
                    ("w", p.width.to_string()),
                    ("h", p.height.to_string()),
                    ("stride", (p.width * 4).to_string()),
                ],
            )?;
        }
        if planes.len() < 2 {
            m.command(&["overlay-remove", "64"])?;
        }
        self.startup_key = key;
        Ok(())
    }
    pub fn rendered(&self) -> bool {
        self.rendered
    }
    pub fn ready(&mut self) {
        self.ready = true;
        self.config.clear();
    }
    pub fn sync(&mut self, m: &Mpv, s: &State) -> Result<(), String> {
        let authored = s.ux.xr && s.features.authored_captions();
        if self.large != s.ux.large || self.xr != s.ux.xr || self.authored_captions != authored {
            self.authored_captions = authored;
            self.xr = s.ux.xr;
            self.clearance = None;
            self.cancel_gesture();
            self.large = s.ux.large;
            self.canvas = None;
            self.last.clear();
        }
        let disc = s.disc.worker && s.disc.native;
        self.dvd = s.disc.dvd_session;
        if self.disc != disc {
            self.disc = disc;
            self.cancel_gesture();
            self.last.clear();
        }
        let title: std::borrow::Cow<'_, str> = if s.features.status.starts_with("Esperando datos") {
            std::borrow::Cow::Owned(format!(
                "{} · {}",
                s.display_title,
                crate::i18n::tr("Esperando datos del archivo")
            ))
        } else {
            std::borrow::Cow::Borrowed(&s.display_title)
        };
        if self.title != title {
            m.set("user-data/enigmax-title", &s.display_title)?;
            self.title = title.into_owned();
            self.last.clear();
        }
        if s.pending_load
            || self.timeline.is_some_and(|(generation, title, _)| {
                generation != s.generation || title != s.title
            })
        {
            self.cancel_gesture();
        }
        if !self.ready || s.pending_load {
            return Ok(());
        }
        let layout = s.effective(m);
        let timeline = (s.generation, s.title, s.ux.mark_revision);
        if !s.source.is_empty() && self.timeline != Some(timeline) {
            self.timeline = Some(timeline);
            self.tracks_changed();
            (self.chapters, self.chapter_names) = crate::chapter_entries(m)
                .into_iter()
                .map(|(_, t, name)| (t, name))
                .unzip();
            self.marks = s
                .current_key()
                .map(|key| s.ux.markers(key, s.title))
                .unwrap_or_default();
            self.last.clear();
        }
        if self.packed != layout.packed() {
            self.packed = layout.packed();
            self.last.clear();
        }
        self.mode = if !layout.packed() {
            Projection::Mono
        } else {
            match s.prefs.output {
                Output::Anaglyph => Projection::Anaglyph,
                Output::Original => {
                    if s.prefs.delivery == cineplayer_core::stereo::Delivery::FramePack {
                        Projection::FramePack
                    } else if s.prefs.delivery != cineplayer_core::stereo::Delivery::Native
                        || layout.horizontal()
                    {
                        Projection::Sbs
                    } else {
                        Projection::Ou
                    }
                }
                _ => Projection::Mono,
            }
        };
        let label = match self.mode {
            Projection::Anaglyph => s.prefs.glasses.label(),
            Projection::FramePack => "Frame Packing",
            Projection::Sbs
                if s.prefs.delivery == cineplayer_core::stereo::Delivery::Anamorphic =>
            {
                "SBS Anamórfico"
            }
            Projection::Sbs if s.prefs.delivery == cineplayer_core::stereo::Delivery::FullSbs => {
                "Full SBS"
            }
            Projection::Sbs | Projection::Ou => layout.label(),
            Projection::Mono => "2D",
        };
        let conv = (s.parallax * 1000.).round() as i32;
        if (self.swapped, self.stereo_label, self.convergence) != (s.prefs.swap, label, conv) {
            self.swapped = s.prefs.swap;
            self.stereo_label = label;
            self.convergence = conv;
            self.last.clear();
        }
        self.glasses = s.prefs.glasses;
        let config = format!(
            "{}:{}:{}:{authored}",
            self.mode.code(),
            self.glasses as u8,
            crate::i18n::current()
        );
        if self.config != config {
            m.command(&[
                "script-message-to",
                "enigmax_controls",
                "configure",
                self.mode.code(),
                if authored { "yes" } else { "no" },
            ])?;
            self.config = config;
            m.set("user-data/enigmax-projection", self.mode.code())?;
            m.set(
                "user-data/enigmax-glasses",
                &(self.glasses as u8).to_string(),
            )?;
            self.cancel_gesture();
            self.last.clear();
        }

        self.startup_draw(m, s)
    }
    pub fn hide(&mut self, m: &Mpv) -> Result<(), String> {
        self.rendered = false;
        self.clearance = None;
        crate::subtitle_clearance::controls(m, None)?;
        self.clear_heading(m)?;
        for id in [61, 62] {
            m.command(&["overlay-remove", &id.to_string()])?;
        }
        self.last.clear();
        self.cancel_gesture();
        Ok(())
    }
    fn adapt(&self, l: &mut Layout) {
        l.authored_captions = self.authored_captions;
        if self.timeline.is_none() {
            return;
        }
        l.regions.retain(|(b, _)| match b {
            Button::Chapters | Button::NextChapter | Button::PreviousChapter => {
                !self.chapters.is_empty()
            }
            Button::Parallax => self.packed && self.mode != Projection::Mono,
            Button::Stereo | Button::Swap => self.packed,
            _ => true,
        });
        l.center_rows();
    }
    pub fn draw(&mut self, m: &Mpv, body: &str) -> Result<(), String> {
        let f = Frame::parse(body).ok_or("Estado de controles no válido")?;
        self.check_size(&f);
        let mut l = Layout::presentation(f.w, f.h, self.disc, self.large, self.xr, self.mode)
            .ok_or("Tamaño de controles no válido")?;
        self.adapt(&mut l);
        let key = (l.width, l.height, l.panel, self.mode);
        if self.clearance != Some(key) {
            crate::subtitle_clearance::controls(m, Some((&l, self.mode)))?;
            self.clearance = Some(key);
        }
        self.refresh_languages(m);
        let hover = l.hit(self.mode, f.x, f.y);
        let progress = self
            .fraction
            .filter(|_| self.drag == Some(Button::Seek))
            .unwrap_or_else(|| {
                if f.duration > 0.0 {
                    f.time / f.duration
                } else {
                    0.0
                }
            })
            .clamp(0.0, 1.0);
        let shown = self
            .fraction
            .filter(|_| self.drag == Some(Button::Seek))
            .map(|p| p * f.duration)
            .unwrap_or(f.time);
        let volume = self
            .fraction
            .filter(|_| self.drag == Some(Button::Volume))
            .unwrap_or(f.volume / 100.0);
        let seek_width = l
            .regions
            .iter()
            .find(|(b, _)| *b == Button::Seek)
            .map_or(1, |(_, r)| r.w);
        let preview = if hover == Some(Button::Seek) && self.drag.is_none() && f.duration > 0.0 {
            l.fraction(Button::Seek, self.mode, f.x, f.y)
                .map(|p| (p * f.duration) as u64)
        } else {
            None
        };
        let key = format!(
            "{}x{}/{:?}/{:?}/{:?}/{}/{}/{}/{}/{}/{}/{} /{preview:?}/{}",
            f.w,
            f.h,
            self.mode,
            self.glasses,
            hover,
            (progress * seek_width as f64) as i32,
            shown as u64,
            f.duration as u64,
            (volume * 1000.0) as u32,
            f.paused,
            f.muted,
            f.volume_feedback,
            self.chapter_at(f.time)
        );
        if key == self.last {
            return Ok(());
        }
        if self
            .canvas
            .as_ref()
            .is_none_or(|c| c.width != l.width || c.height != l.panel)
        {
            self.canvas = Some(if l.xr.is_some() {
                Canvas::with_font(l.width, l.panel, (l.size / 2).max(10))?
            } else {
                Canvas::new(l.width, l.panel)?
            });
        }
        let hint = if let Some(sec) = preview {
            self.seek_hint(sec as f64, f.duration)
        } else if self.drag == Some(Button::Seek) {
            self.seek_hint(shown, f.duration)
        } else {
            String::new()
        };
        self.draw_heading(m, &l, &f)?;
        let mut is_title = hint.is_empty() && f.volume_feedback == 0;
        let mut caption = if !hint.is_empty() {
            std::borrow::Cow::Owned(hint)
        } else if self.heading.is_some() {
            std::borrow::Cow::Borrowed("")
        } else if self.title.is_empty() || l.shelf.w < 360 {
            std::borrow::Cow::Borrowed(self.title.as_str())
        } else {
            std::borrow::Cow::Owned(format!(
                "{}  ·  {}",
                self.status(self.chapter_at(f.time)),
                self.title
            ))
        };
        let c = self.canvas.as_mut().ok_or("No hay lienzo de controles")?;
        c.clear(&l);
        let mut texts: Vec<(i32, i32, String)> = Vec::new();
        for (button, r) in &l.regions {
            let bright = if hover == Some(*button) { 255 } else { 238 };
            if hover == Some(*button)
                && !matches!(button, Button::Seek | Button::Volume | Button::DiscMenu)
            {
                c.rounded(*r, (l.size / 6).max(4), FOCUS);
            }
            let cy = r.y + r.h / 2;
            match button {
                Button::Seek => {
                    c.rect(
                        Rect {
                            x: r.x,
                            y: cy - 2,
                            w: r.w,
                            h: 4,
                        },
                        65,
                    );
                    if f.duration > 0.
                        && let Some(cache) = m
                            .get("demuxer-cache-duration")
                            .and_then(|v| v.parse::<f64>().ok())
                            .filter(|c| c.is_finite() && *c > 0.)
                    {
                        let from = (f.time / f.duration).clamp(0., 1.);
                        let to = ((f.time + cache) / f.duration).clamp(from, 1.);
                        c.color_rect(
                            Rect {
                                x: r.x + (from * r.w as f64) as i32,
                                y: cy - 2,
                                w: ((to - from) * r.w as f64) as i32,
                                h: 4,
                            },
                            [164, 127, 83, 255],
                        );
                    }
                    let filled = (progress * r.w as f64) as i32;
                    c.color_rect(
                        Rect {
                            x: r.x,
                            y: cy - 2,
                            w: filled,
                            h: 4,
                        },
                        [255, 183, 65, 255],
                    );
                    if f.duration > 0.0 {
                        for (values, color, h) in [
                            (&self.chapters, [218, 214, 209, 255], 8),
                            (&self.marks, [59, 186, 255, 255], 12),
                        ] {
                            let mut last = -10;
                            for t in values.iter().filter(|t| **t > 0.0 && **t < f.duration) {
                                let x = r.x + (*t / f.duration * r.w as f64) as i32;
                                if (x - last).abs() >= 3 {
                                    c.color_rect(
                                        Rect {
                                            x,
                                            y: cy - h / 2,
                                            w: 2,
                                            h,
                                        },
                                        color,
                                    );
                                    last = x;
                                }
                            }
                        }
                    }
                    let d = if hover == Some(*button) { 8 } else { 6 };
                    c.rounded(
                        Rect {
                            x: r.x + filled - d,
                            y: cy - d,
                            w: d * 2,
                            h: d * 2,
                        },
                        d,
                        [255; 4],
                    );
                }
                Button::Volume => {
                    let filled = (r.w as f64 * volume.clamp(0., 1.)) as i32;
                    let line = Rect {
                        x: r.x,
                        y: cy - 2,
                        w: r.w,
                        h: 4,
                    };
                    c.rect(line, 86);
                    c.color_rect(Rect { w: filled, ..line }, ICE);
                    c.rounded(
                        Rect {
                            x: r.x + filled - 5,
                            y: cy - 5,
                            w: 10,
                            h: 10,
                        },
                        5,
                        [255; 4],
                    );
                }
                Button::Play => {
                    let cx = r.x + r.w / 2;
                    let radius = r.h.min(r.w) / 2;
                    c.rounded(
                        Rect {
                            x: cx - radius,
                            y: cy - radius,
                            w: 2 * radius,
                            h: 2 * radius,
                        },
                        radius,
                        if hover == Some(*button) {
                            [255; 4]
                        } else {
                            ICE
                        },
                    );
                    let d = (radius / 2).max(3);
                    if f.paused {
                        for dy in -d..=d {
                            c.rect(
                                Rect {
                                    x: cx - d / 2,
                                    y: cy + dy,
                                    w: (d - dy.abs()) * 3 / 2 + 1,
                                    h: 1,
                                },
                                22,
                            );
                        }
                    } else {
                        for dx in [-d / 2 - 1, 1] {
                            c.rect(
                                Rect {
                                    x: cx + dx,
                                    y: cy - d,
                                    w: (d / 2).max(2),
                                    h: 2 * d,
                                },
                                22,
                            );
                        }
                    }
                }
                Button::PreviousChapter | Button::NextChapter => {
                    let d = (r.h / 4).max(3);
                    let cx = r.x + r.w / 2;
                    let right = *button == Button::NextChapter;
                    let tip = if right { cx + d / 2 } else { cx - d / 2 };
                    let base = if right { cx - d / 2 } else { cx + d / 2 };
                    for dy in -d..=d {
                        let length = (d - dy.abs()).max(1);
                        c.rect(
                            Rect {
                                x: if right { base } else { tip + d - length },
                                y: cy + dy,
                                w: length,
                                h: 1,
                            },
                            bright,
                        );
                    }
                    c.rect(
                        Rect {
                            x: if right { cx + d } else { cx - d - 2 },
                            y: cy - d,
                            w: 2,
                            h: 2 * d,
                        },
                        bright,
                    );
                }
                Button::Chapters => {
                    let x = r.x + r.w / 4;
                    for dy in [-r.h / 5, 0, r.h / 5] {
                        c.rect(
                            Rect {
                                x,
                                y: cy + dy,
                                w: r.w / 2,
                                h: 2,
                            },
                            bright,
                        );
                    }
                }
                Button::Back | Button::Forward => c.centered(
                    *r,
                    if *button == Button::Back {
                        "−10"
                    } else {
                        "+10"
                    },
                ),
                Button::DiscMenu => {
                    let border = (r.h / 26).max(1);
                    let radius = (r.h / 4).max(3);
                    c.rounded(*r, radius, ICE);
                    c.rounded(
                        Rect {
                            x: r.x + border,
                            y: r.y + border,
                            w: r.w - 2 * border,
                            h: r.h - 2 * border,
                        },
                        radius - border,
                        if hover == Some(*button) {
                            [191, 106, 16, 255]
                        } else {
                            [122, 66, 21, 255]
                        },
                    );
                    c.centered(*r, if self.dvd { "DVD" } else { "BD" });
                }
                Button::Stereo => c.centered(
                    *r,
                    match self.mode {
                        Projection::Mono => "2D",
                        Projection::Sbs if self.stereo_label == "SBS Anamórfico" => "SBS↕",
                        Projection::Sbs => "SBS",
                        Projection::Ou => "OU",
                        Projection::FramePack => "FP",
                        Projection::Anaglyph => "3D",
                    },
                ),
                Button::Parallax => {
                    for dx in [r.w / 4, 3 * r.w / 4] {
                        c.rect(
                            Rect {
                                x: r.x + dx,
                                y: cy - r.h / 4,
                                w: 2,
                                h: r.h / 2,
                            },
                            bright,
                        );
                    }
                    c.rect(
                        Rect {
                            x: r.x + r.w / 4,
                            y: cy - 1,
                            w: r.w / 2,
                            h: 2,
                        },
                        bright,
                    );
                    c.rounded(
                        Rect {
                            x: r.x + r.w / 2 - 3,
                            y: cy - 4,
                            w: 6,
                            h: 8,
                        },
                        3,
                        [255, 201, 96, 255],
                    );
                }
                Button::Info if l.xr.is_some() => c.centered(*r, "ⓘ"),
                Button::Info => texts.push((r.x + r.w / 4, cy - l.panel / 10, "ⓘ".into())),
                Button::Swap => {
                    if self.swapped {
                        c.rounded(*r, 6, [126, 99, 16, 255]);
                    }
                    c.centered(*r, if self.swapped { "R/L" } else { "⇄" });
                }
                Button::Audio | Button::Subtitles => {
                    let audio = *button == Button::Audio;
                    let code = &self.languages[usize::from(!audio)];
                    let icon = r.w >= l.size * 3 || r.w < l.size * 2 || !code.is_empty();
                    let base = crate::i18n::tr(if audio { "Audio" } else { "Subs" });
                    let label = if code.is_empty() {
                        base.into_owned()
                    } else if icon {
                        code.clone()
                    } else {
                        format!("{base} {code}")
                    };
                    if icon {
                        let cx = r.x + l.size / 2;
                        let d = (r.h / 4).max(4);
                        if audio {
                            for j in -2_i32..=2 {
                                let h = match j.abs() {
                                    0 => d + 2,
                                    1 => d * 2 / 3,
                                    _ => d / 3,
                                };
                                c.rounded(
                                    Rect {
                                        x: cx + j * (d / 2).max(3) - 1,
                                        y: cy - h,
                                        w: 2,
                                        h: 2 * h,
                                    },
                                    1,
                                    [bright; 4],
                                );
                            }
                        } else {
                            c.outline(
                                Rect {
                                    x: cx - d - 2,
                                    y: cy - d,
                                    w: 2 * d + 4,
                                    h: 2 * d,
                                },
                                [245; 4],
                            );
                            for dy in [-2, 2] {
                                c.rect(
                                    Rect {
                                        x: cx - d + 2,
                                        y: cy + dy,
                                        w: 2 * d - 4,
                                        h: 1,
                                    },
                                    bright,
                                );
                            }
                        }
                    }
                    if r.w >= l.size * 2 {
                        let dx = if icon { l.size } else { 0 };
                        c.centered(
                            Rect {
                                x: r.x + dx,
                                w: r.w - dx,
                                ..*r
                            },
                            &label,
                        );
                    }
                }
                Button::Options if l.xr.is_some() => c.centered(*r, "⋯"),
                Button::Options => texts.push((r.x + r.w / 5, cy - l.panel / 10, "⋯".into())),
                Button::Mute => {
                    let x = r.x + r.w / 3;
                    c.rect(
                        Rect {
                            x,
                            y: cy - 4,
                            w: 6,
                            h: 9,
                        },
                        bright,
                    );
                    for dx in 0..7 {
                        c.rect(
                            Rect {
                                x: x + 6 + dx,
                                y: cy - 4 - dx / 2,
                                w: 1,
                                h: 9 + dx,
                            },
                            bright,
                        );
                    }
                    if f.muted {
                        texts.push((
                            r.x + r.w * 2 / 3,
                            cy - if l.xr.is_some() {
                                l.size / 4
                            } else {
                                l.panel / 10
                            },
                            "×".into(),
                        ));
                    }
                }
                Button::Fullscreen => {
                    let x = r.x + r.w / 4;
                    let w = r.w / 2;
                    let h = r.h / 2;
                    let y = cy - h / 2;
                    for (dx, dy) in [(0, 0), (w - 5, 0), (0, h - 2), (w - 5, h - 2)] {
                        c.rect(
                            Rect {
                                x: x + dx,
                                y: y + dy,
                                w: 6,
                                h: 2,
                            },
                            bright,
                        );
                    }
                    for (dx, dy) in [(0, 0), (w - 2, 0), (0, h - 6), (w - 2, h - 6)] {
                        c.rect(
                            Rect {
                                x: x + dx,
                                y: y + dy,
                                w: 2,
                                h: 6,
                            },
                            bright,
                        );
                    }
                }
            }
        }
        if l.xr.is_some() {
            let r = l.regions[0].1;
            let t = Rect {
                x: l.shelf.x + l.size / 5,
                y: r.y - l.size / 4,
                w: l.size * 13 / 5,
                h: l.size,
            };
            c.centered(t, &time(shown));
            let end = if self.remaining {
                format!("−{}", time((f.duration - shown).max(0.)))
            } else {
                time(f.duration)
            };
            c.centered(
                Rect {
                    x: r.x + r.w + l.size / 5,
                    ..t
                },
                &end,
            );
        } else if l.width >= 600 {
            let seek = l
                .regions
                .iter()
                .find(|(b, _)| *b == Button::Seek)
                .unwrap()
                .1;
            let y = seek.y + seek.h / 2 - l.panel / 10;
            texts.push((l.shelf.x + (l.panel / 7), y, time(shown)));
            texts.push((
                seek.x + seek.w + l.size / 3,
                y,
                if self.remaining {
                    format!("−{}", time((f.duration - shown).max(0.0)))
                } else {
                    time(f.duration)
                },
            ));
        }
        if let Some(
            button @ (Button::Audio
            | Button::DiscMenu
            | Button::Subtitles
            | Button::PreviousChapter
            | Button::Chapters
            | Button::NextChapter
            | Button::Info
            | Button::Swap
            | Button::Parallax),
        ) = hover
            && f.volume_feedback == 0
        {
            is_title = false;
            caption = crate::i18n::tr(match button {
                Button::Info => "Información de audio y vídeo",
                Button::DiscMenu => "Menú del disco",
                Button::Parallax => "Paralaje / Convergencia",
                Button::Swap => "Intercambiar ojos izquierdo / derecho",
                Button::Audio => "Pista de audio",
                Button::Subtitles => "Subtítulos",
                Button::PreviousChapter => "Capítulo anterior",
                Button::NextChapter => "Capítulo siguiente",
                _ => "Ir a un capítulo",
            });
        }
        match hover {
            Some(Button::Mute | Button::Volume) => {
                caption = format!("{} · {:.0} %", crate::i18n::tr("Volumen"), volume * 100.).into()
            }
            Some(Button::Stereo) => caption = crate::i18n::tr(self.stereo_label),
            Some(Button::Parallax) => {
                caption = format!(
                    "{} · {:+.1} %",
                    crate::i18n::tr("Paralaje"),
                    self.convergence as f32 / 10.
                )
                .into()
            }
            Some(Button::Audio | Button::Subtitles) => {
                let code = &self.languages[usize::from(hover == Some(Button::Subtitles))];
                if !code.is_empty() {
                    caption = format!("{caption} · {code}").into();
                }
            }
            _ => {}
        }
        if f.volume_feedback != 0 {
            let label = match f.volume_feedback {
                2 => "Sonido silenciado".to_owned(),
                3 => format!("Sonido activado · {:.0} %", f.volume),
                1 => format!("{} ↑ {:.0} %", crate::i18n::tr("Volumen"), f.volume),
                _ => format!("{} ↓ {:.0} %", crate::i18n::tr("Volumen"), f.volume),
            };
            caption = std::borrow::Cow::Owned(crate::i18n::tr(&label).into_owned());
        }
        let (area, align) = if l.xr.is_some() {
            (
                Rect {
                    x: l.shelf.x + l.size,
                    y: 2,
                    w: l.shelf.w - 2 * l.size,
                    h: l.size * 3 / 4,
                },
                1,
            )
        } else {
            (
                Rect {
                    x: l.shelf.x + l.panel / 7,
                    y: l.panel / 18,
                    w: l.shelf.w - l.panel * 2 / 7,
                    h: l.panel * 24 / 100,
                },
                0,
            )
        };
        c.draw_line(
            area,
            &caption,
            align,
            if is_title {
                LineStyle::Title
            } else {
                LineStyle::Label
            },
        );
        for (x, y, text) in texts {
            c.text(x, y, &text);
        }
        let planes = control_layout::project(c.pixels(), &l, self.mode, self.glasses);
        Self::upload_pair(m, 61, &planes)?;
        self.last = key;
        self.rendered = true;
        Ok(())
    }
    fn drag_value(&self, l: &Layout, b: Button, f: &Frame, precise: bool) -> Option<f64> {
        let raw = l.drag_fraction(b, self.mode, self.drag_second_eye, f.x)?;
        if b == Button::Seek
            && precise
            && let Some((origin, y)) = self.drag_origin
        {
            let distance = (y - f.y).max(0.0) / l.panel as f64;
            if distance > 0.5 {
                return Some(
                    (origin + (raw - origin) / (1.0 + (distance - 0.5) * 4.0)).clamp(0.0, 1.0),
                );
            }
        }
        Some(raw)
    }
    pub fn input(&mut self, m: &Mpv, kind: &str, body: &str) -> Result<Input, String> {
        // Cancellation must also work during minimize, before valid dimensions return.
        if kind == "cancel" {
            self.cancel_gesture();
            return Ok(Input::None);
        }
        let Some(f) = Frame::parse(body) else {
            self.cancel_gesture();
            return Err("Entrada de controles no válida".into());
        };
        self.check_size(&f);
        let mut l = Layout::presentation(f.w, f.h, self.disc, self.large, self.xr, self.mode)
            .ok_or("Tamaño de controles no válido")?;
        self.adapt(&mut l);
        match kind {
            "down" => {
                self.cancel_gesture();
                self.press_size = Some((f.w, f.h));
                let hit = l.hit(self.mode, f.x, f.y);
                if hit.is_none()
                    && l.width >= 600
                    && let Some((x, y)) = l.point(self.mode, f.x, f.y)
                    && l.regions.iter().any(|(b, r)| {
                        *b == Button::Seek
                            && x >= f64::from(r.x + r.w)
                            && y >= f64::from(r.y - 4)
                            && y < f64::from(r.y + r.h + 4)
                    })
                {
                    self.remaining = !self.remaining;
                    self.last.clear();
                }
                self.drag = hit;
                self.drag_second_eye = if let Some(view) = &l.xr {
                    view.eyes().get(1).is_some_and(|eye| eye.contains(f.x, f.y))
                } else {
                    match self.mode {
                        Projection::Ou => f.y >= (l.height / 2) as f64,
                        Projection::FramePack => f.y >= l.framepack_panels()[1].y as f64,
                        _ => f.x >= (l.width / 2) as f64,
                    }
                };
                if let Some(b @ (Button::Seek | Button::Volume)) = hit {
                    self.fraction = l.fraction(b, self.mode, f.x, f.y);
                    self.drag_origin = self.fraction.map(|p| (p, f.y));
                }
            }
            "move" => {
                if let Some(b @ (Button::Seek | Button::Volume)) = self.drag {
                    self.fraction = self.drag_value(&l, b, &f, true);
                }
            }
            "up" => {
                self.press_size = None;
                let pressed = self.drag.take();
                let hit = l.hit(self.mode, f.x, f.y);
                // Release can arrive before the last throttled mouse_move.
                let fraction = pressed
                    .filter(|b| matches!(b, Button::Seek | Button::Volume))
                    .and_then(|b| {
                        self.drag_value(
                            &l,
                            b,
                            &f,
                            self.fraction != self.drag_origin.map(|(p, _)| p),
                        )
                    })
                    .or(self.fraction.take());
                match pressed {
                    Some(Button::Seek) if f.duration > 0.0 => {
                        if let Some(p) = fraction {
                            m.seek(p * f.duration, true)?;
                        }
                    }
                    Some(Button::Volume) => {
                        if let Some(p) = fraction {
                            m.command_async(&["set", "volume", &(p * 100.0).to_string()], 2)?;
                        }
                    }
                    Some(b) if Some(b) == hit => match b {
                        Button::Play => m.command_async(&["cycle", "pause"], 2)?,
                        Button::DiscMenu => return Ok(Input::DiscMenu),
                        Button::PreviousChapter => return Ok(Input::ChapterStep(-1)),
                        Button::Chapters => return Ok(Input::Chapters),
                        Button::NextChapter => return Ok(Input::ChapterStep(1)),
                        Button::Back => m.seek(-10.0, false)?,
                        Button::Forward => m.seek(10.0, false)?,
                        Button::Mute => m.command_async(&["cycle", "mute"], 2)?,
                        Button::Fullscreen => m.command_async(&["cycle", "fullscreen"], 2)?,
                        Button::Parallax => return Ok(Input::Parallax),
                        Button::Stereo => return Ok(Input::Menu),
                        Button::Info => return Ok(Input::Info),
                        Button::Swap => return Ok(Input::Swap),
                        Button::Options => return Ok(Input::Options),
                        Button::Audio => return Ok(Input::Audio),
                        Button::Subtitles => return Ok(Input::Subtitles),
                        _ => {}
                    },
                    _ => {}
                }
            }
            "wheelup" | "wheeldown" if l.hit(self.mode, f.x, f.y) == Some(Button::Parallax) => {
                return Ok(Input::AdjustParallax(if kind == "wheelup" {
                    1
                } else {
                    -1
                }));
            }
            "wheelup" => m.command_async(&["add", "volume", "5"], 2)?,
            "wheeldown" => m.command_async(&["add", "volume", "-5"], 2)?,
            _ => return Err("Acción de controles desconocida".into()),
        }
        self.last.clear();
        self.draw(m, body)?;
        Ok(Input::None)
    }
}
fn time(t: f64) -> String {
    let n = t.max(0.0) as u64;
    if n >= 3600 {
        format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
    } else {
        format!("{}:{:02}", n / 60, n % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_gestures_do_not_cross_resizes_and_media_generations() {
        let temp = tempfile::tempdir().unwrap();
        let mut s = State::new(temp.path(), true);
        let m = Mpv::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("vo", "null"),
            ("ao", "null"),
            ("config", "no"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        m.command(&[
            "load-script",
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/enigmax_controls.lua")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let mut c = Controls::default();
        c.ready();
        s.source = "source1.mkv".into();
        s.generation = 1;
        c.sync(&m, &s).unwrap();
        let press = |w| {
            let l = Layout::new(w, 540).unwrap();
            let r = l
                .regions
                .iter()
                .find(|(b, _)| *b == Button::Seek)
                .unwrap()
                .1;
            format!(
                "{w}|540|{}|{}|40|120|62|0|0",
                r.x + r.w / 3,
                l.panel_top() + r.y + r.h / 2
            )
        };
        c.input(&m, "down", &press(960)).unwrap();
        assert_eq!(c.drag, Some(Button::Seek));
        c.input(&m, "move", &press(1380)).unwrap();
        let resized = c.drag;
        c.input(&m, "down", &press(960)).unwrap();
        s.generation += 1;
        s.source = "source2.mkv".into();
        c.sync(&m, &s).unwrap();
        assert_eq!((resized, c.drag, c.fraction), (None, None, None));
    }
    #[test]
    fn bd_visible_pixels_and_cancelled_clicks_follow_the_same_session() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut s = State::new(dir.path(), true);
        s.disc.worker = true;
        let mut c = Controls::default();
        for (w, h) in [(680, 380), (961, 541), (1920, 1080), (3840, 2160)] {
            for xr in [false, true] {
                for large in [false, true] {
                    s.ux.xr = xr;
                    s.ux.large = large;
                    s.disc.native = true;
                    c.sync(&m, &s).unwrap();
                    let l = Layout::presentation(w, h, true, large, xr, Projection::Mono).unwrap();
                    let r = l
                        .regions
                        .iter()
                        .find(|(b, _)| *b == Button::DiscMenu)
                        .unwrap()
                        .1;
                    let at = |x, y| format!("{w}|{h}|{x}|{y}|60|7200|65|0|0");
                    let click = at(
                        l.panel_left() + r.x + r.w / 2,
                        l.panel_top() + r.y + r.h / 2,
                    );
                    let absent = at(-1, -1);
                    for (hover, body) in [(false, &absent), (true, &click)] {
                        c.draw(&m, body).unwrap();
                        let pixels = c.canvas.as_mut().unwrap().pixels();
                        let mut outline = 0;
                        let mut text = 0;
                        for y in r.y..r.y + r.h {
                            for x in r.x..r.x + r.w {
                                let i = ((y * l.width + x) * 4) as usize;
                                let rgb = &pixels[i..i + 3];
                                outline += usize::from(rgb == &ICE[..3]);
                                text += usize::from(rgb.iter().all(|n| *n > 190));
                            }
                        }
                        assert!(
                            outline > r.w as usize && text > 3,
                            "{w} {xr} {large} {outline} {text}"
                        );
                        if !large && let Some(dest) = std::env::var_os("ENIGMAX_BD_AUDIT") {
                            std::fs::write(
                                std::path::PathBuf::from(dest)
                                    .join(format!("{w}-{xr}-{hover}-{}-{}.bgra", l.width, l.panel)),
                                pixels,
                            )
                            .unwrap();
                        }
                    }
                    c.input(&m, "down", &click).unwrap();
                    assert!(matches!(
                        c.input(&m, "up", &click).unwrap(),
                        Input::DiscMenu
                    ));
                    c.input(&m, "down", &click).unwrap();
                    assert!(matches!(c.input(&m, "up", &absent).unwrap(), Input::None));
                    c.input(&m, "down", &click).unwrap();
                    s.disc.native = false;
                    c.sync(&m, &s).unwrap();
                    s.disc.native = true;
                    c.sync(&m, &s).unwrap();
                    assert!(matches!(c.input(&m, "up", &click).unwrap(), Input::None));
                    c.input(&m, "down", &click).unwrap();
                    c.input(&m, "cancel", "").unwrap();
                    assert!(
                        matches!(c.input(&m, "up", &click).unwrap(), Input::None),
                        "stale press"
                    );
                }
            }
        }
    }
    #[test]
    fn malformed_transport_fields_never_reach_the_renderer() {
        let base = ["1920", "1080", "-1", "-1", "0", "30", "50", "0", "0", "0"];
        for i in 0..base.len() {
            for v in ["NaN", "-inf", "1e500", "", "🟦", "1\0"] {
                let mut row = base;
                row[i] = v;
                assert!(Frame::parse(&row.join("|")).is_none());
            }
        }
        for i in [0, 1, 7, 8] {
            let mut row = base;
            row[i] = if i < 2 { "1920.5" } else { "-5" };
            assert!(Frame::parse(&row.join("|")).is_none(), "{i}");
        }
        assert!(Frame::parse(&base[..9].join("|")).is_some());
        assert!(Frame::parse(&base.join("|")).is_some());
    }
    #[test]
    fn visual_chapter_status_uses_current_language_and_no_future_chapters() {
        let folder = tempfile::tempdir().unwrap();
        let wanted = [
            "Chapter",
            "Capítulo",
            "Capítol",
            "Kapitulua",
            "Capítulo",
            "Capítulo",
            "Chapitre",
            "Kapitel",
            "Capitolo",
        ];
        let c = Controls {
            chapters: vec![0.1, 0.2, 0.5],
            mode: Projection::Sbs,
            stereo_label: "Full SBS",
            ..Default::default()
        };
        for (index, word) in wanted.into_iter().enumerate() {
            crate::i18n::save(folder.path(), index).unwrap();
            crate::i18n::load(folder.path());
            assert_eq!(c.status(c.chapter_at(0.09)), "Full SBS");
            assert_eq!(c.status(c.chapter_at(0.2)), format!("Full SBS · {word} 02"));
            assert_eq!(
                c.status(c.chapter_at(0.11)),
                format!("Full SBS · {word} 01")
            );
        }
    }
    #[test]
    fn long_menu_label_wraps_without_drawing_into_adjacent_rows() {
        let mut canvas = Canvas::with_font(320, 96, 16).unwrap();
        assert!(canvas.menu_label(
            28,
            24,
            202,
            32,
            "Automatisch (HDR bei Unterstützung durch Windows und Bildschirm)"
        ));
        let pixels = canvas.pixels();
        for (y, row) in pixels.as_chunks::<{ 320 * 4 }>().0.iter().enumerate() {
            if !(24..56).contains(&y) {
                assert!(row.iter().all(|v| *v == 0));
            } else {
                assert!(row[..28 * 4].iter().chain(&row[230 * 4..]).all(|v| *v == 0));
            }
        }
        assert!(pixels[24 * 1280..40 * 1280].iter().any(|v| *v != 0));
        assert!(pixels[40 * 1280..56 * 1280].iter().any(|v| *v != 0));
    }
    #[test]
    fn disc_controls_follow_the_session_and_dispatch_the_shared_hit_region() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::tempdir().unwrap();
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        let mut state = State::new(dir.path(), true);
        let mut c = Controls::default();
        for (worker, native, visible) in [
            (false, false, false),
            (true, false, false),
            (true, true, true),
            (false, true, false),
            (false, false, false),
        ] {
            state.disc.worker = worker;
            state.disc.native = native;
            c.sync(&m, &state).unwrap();
            assert_eq!(c.disc, visible);
            if visible {
                let l = Layout::with_disc(960, 540, true).unwrap();
                let r = l
                    .regions
                    .iter()
                    .find(|(b, _)| *b == Button::DiscMenu)
                    .unwrap()
                    .1;
                let body = format!(
                    "960|540|{}|{}|0|0|50|0|0",
                    r.x + r.w / 2,
                    540 - l.panel + r.y + r.h / 2
                );
                assert!(matches!(c.input(&m, "down", &body).unwrap(), Input::None));
                assert!(matches!(c.input(&m, "up", &body).unwrap(), Input::DiscMenu));
            }
        }
    }
    #[test]
    fn xr_rendered_shelves_match_and_keep_the_lower_margin_clear() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        for (w, h, mode) in [
            (1920, 1080, Projection::Mono),
            (1920, 1080, Projection::Anaglyph),
            (3840, 1080, Projection::Sbs),
            (1920, 1080, Projection::Sbs),
            (1920, 2160, Projection::Ou),
            (1920, 2205, Projection::FramePack),
        ] {
            for large in [false, true] {
                let mut c = Controls {
                    mode,
                    large,
                    xr: true,
                    packed: true,
                    title: "Enigmax CinePlayer · XR".into(),
                    ..Default::default()
                };
                c.draw(&m, &format!("{w}|{h}|-1|-1|6489|6674|60|0|0"))
                    .unwrap();
                let l = Layout::presentation(w, h, false, large, true, mode).unwrap();
                let planes = control_layout::project(
                    c.canvas.as_mut().unwrap().pixels(),
                    &l,
                    mode,
                    Glasses::RedCyan,
                );
                if matches!(mode, Projection::Mono | Projection::Anaglyph) {
                    assert_eq!(planes.len(), 1);
                    for button in [
                        Button::Volume,
                        Button::Seek,
                        Button::Audio,
                        Button::Subtitles,
                        Button::Options,
                    ] {
                        let r = l.regions.iter().find(|(b, _)| *b == button).unwrap().1;
                        let body = format!(
                            "{w}|{h}|{}|{}|6489|6674|60|0|0",
                            l.panel_left() + r.x + r.w / 2,
                            l.panel_top() + r.y + r.h / 2
                        );
                        c.input(&m, "down", &body).unwrap();
                        assert_eq!(c.drag, Some(button));
                        assert!(!c.drag_second_eye);
                        if matches!(button, Button::Volume | Button::Seek) {
                            assert!((c.fraction.unwrap() - 0.5).abs() < 0.01);
                            let motion = format!(
                                "{w}|{h}|{}|{}|6489|6674|60|0|0",
                                l.panel_left() + r.x + 3 * r.w / 4,
                                l.panel_top() + r.y + r.h / 2
                            );
                            c.input(&m, "move", &motion).unwrap();
                            assert!((c.fraction.unwrap() - 0.75).abs() < 0.01);
                        } else {
                            let result = c.input(&m, "up", &body).unwrap();
                            assert!(matches!(
                                (button, result),
                                (Button::Audio, Input::Audio)
                                    | (Button::Subtitles, Input::Subtitles)
                                    | (Button::Options, Input::Options)
                            ));
                        }
                    }
                } else {
                    assert_eq!(planes.len(), 2);
                    assert_eq!(planes[0].pixels, planes[1].pixels);
                }
                let eye = &planes[0];
                if w == 3840 {
                    assert_eq!(eye.width, 1056);
                    assert_eq!(eye.x, 432);
                    assert_eq!(eye.y + eye.height / 2, 842);
                }
                assert!(eye.pixels.iter().any(|b| *b != 0));
                assert!(
                    eye.pixels[eye.pixels.len() - eye.width as usize * 4..]
                        .iter()
                        .all(|b| *b == 0)
                );
                if w == 3840
                    && let Some(path) = std::env::var_os("ENIGMAX_XR_TEST_DIR")
                {
                    std::fs::write(
                        std::path::PathBuf::from(path).join(format!("eye-{large}.bgra")),
                        &eye.pixels,
                    )
                    .unwrap();
                }
            }
        }
    }
    #[test]
    fn title_repainting_matches_a_fresh_canvas_and_each_eye_projection() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (key, value) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(key, value).unwrap();
        }
        m.init().unwrap();
        for (width, height) in [(1920, 1080), (3840, 1080), (1919, 1079), (1280, 720)] {
            let mut controls = Controls::default();
            for title in [
                "A VERY LONG PREVIOUS TITLE THAT MUST DISAPPEAR",
                "NEW TITLE",
                "",
                "NEW TITLE",
            ] {
                controls.title = title.into();
                controls.last.clear();
                let body = format!("{width}|{height}|-1|-1|1|60|50|1|0");
                controls.draw(&m, &body).unwrap();
                let actual = controls.canvas.as_mut().unwrap().pixels().to_vec();
                let mut fresh = Controls {
                    title: title.into(),
                    ..Default::default()
                };
                fresh.draw(&m, &body).unwrap();
                let expected = fresh.canvas.as_mut().unwrap().pixels().to_vec();
                assert_eq!(actual, expected, "Stale title at {width}x{height}: {title}");
                let layout = Layout::new(width, height).unwrap();
                for mode in [
                    Projection::Mono,
                    Projection::Sbs,
                    Projection::Ou,
                    Projection::FramePack,
                    Projection::Anaglyph,
                ] {
                    let planes = control_layout::project(&actual, &layout, mode, Glasses::RedCyan);
                    assert_eq!(
                        planes.len(),
                        if matches!(mode, Projection::Mono | Projection::Anaglyph) {
                            1
                        } else {
                            2
                        }
                    );
                    if width % 2 == 0 && mode == Projection::Sbs {
                        assert_eq!(planes[0].pixels, planes[1].pixels, "Eye mismatch");
                    }
                }
            }
        }
    }
    #[test]
    fn information_and_swap_buttons_work_from_each_output_eye() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        let l = Layout::new(1920, 1080).unwrap();
        let pixels = vec![0; (l.width * l.panel * 4) as usize];
        for mode in [
            Projection::Mono,
            Projection::Sbs,
            Projection::Ou,
            Projection::FramePack,
        ] {
            let mut c = Controls {
                mode,
                ..Default::default()
            };
            let planes = control_layout::project(&pixels, &l, mode, Glasses::RedCyan);
            for plane in planes {
                for button in [Button::Info, Button::Swap, Button::Parallax] {
                    let r = l.regions.iter().find(|(b, _)| *b == button).unwrap().1;
                    let x = plane.x as f64
                        + (r.x as f64 + r.w as f64 / 2.0) * plane.width as f64 / l.width as f64;
                    let y = plane.y as f64
                        + (r.y as f64 + r.h as f64 / 2.0) * plane.height as f64 / l.panel as f64;
                    let body = format!("1920|1080|{x}|{y}|0|30|50|1|0");
                    if button == Button::Parallax {
                        assert!(matches!(
                            c.input(&m, "wheelup", &body).unwrap(),
                            Input::AdjustParallax(1)
                        ));
                        assert!(matches!(
                            c.input(&m, "wheeldown", &body).unwrap(),
                            Input::AdjustParallax(-1)
                        ));
                        continue;
                    }
                    c.input(&m, "down", &body).unwrap();
                    let result = c.input(&m, "up", &body).unwrap();
                    assert!(
                        matches!(
                            (button, result),
                            (Button::Info, Input::Info) | (Button::Swap, Input::Swap)
                        ),
                        "Wrong button in {mode:?}"
                    );
                }
            }
        }
    }
    use crate::mpv::ClientMessage;
    use std::{
        ffi::CStr,
        path::Path,
        time::{Duration, Instant},
    };
    #[test]
    fn ten_second_buttons_seek_from_each_eye_in_sbs_ou_and_framepack() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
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
            root.join("verificacion/muestras/pistas-qa.mkv")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        fn position(m: &mut Mpv, target: f64) {
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                let event = m.wait(0.02);
                let (id, cookie) = (event.id, event.userdata);
                if id == 5 && cookie & (1_u64 << 63) != 0 {
                    m.seek_reply(cookie).unwrap();
                }
                if m.get("time-pos")
                    .and_then(|s| s.parse::<f64>().ok())
                    .is_some_and(|p| (p - target).abs() < 0.1)
                {
                    return;
                }
                assert!(Instant::now() < until, "Did not reach {target}");
            }
        }
        position(&mut m, 0.0);
        let l = Layout::new(1920, 1080).unwrap();
        let pixels = vec![255; (l.width * l.panel * 4) as usize];
        for mode in [Projection::Sbs, Projection::Ou, Projection::FramePack] {
            let mut c = Controls {
                mode,
                ..Default::default()
            };
            for plane in control_layout::project(&pixels, &l, mode, Glasses::RedCyan) {
                m.command(&["seek", "15", "absolute+exact"]).unwrap();
                position(&mut m, 15.0);
                for (button, target) in [(Button::Back, 5.0), (Button::Forward, 15.0)] {
                    let r = l.regions.iter().find(|(b, _)| *b == button).unwrap().1;
                    let x = plane.x as f64
                        + (r.x as f64 + r.w as f64 / 2.0) * plane.width as f64 / l.width as f64;
                    let y = plane.y as f64
                        + (r.y as f64 + r.h as f64 / 2.0) * plane.height as f64 / l.panel as f64;
                    let body = format!("1920|1080|{x}|{y}|15|30|50|1|0");
                    c.input(&m, "down", &body).unwrap();
                    c.input(&m, "up", &body).unwrap();
                    position(&mut m, target);
                }
            }
        }
    }
    #[test]
    fn slider_release_uses_final_coordinate_outside_panel_in_each_sbs_eye() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        let mut c = Controls {
            mode: Projection::Sbs,
            ..Default::default()
        };
        let l = Layout::new(1920, 1080).unwrap();
        let r = l
            .regions
            .iter()
            .find(|(b, _)| *b == Button::Volume)
            .unwrap()
            .1;
        for second in [false, true] {
            m.set("volume", "25").unwrap();
            let offset = if second { 960.0 } else { 0.0 };
            let x = |f: f64| {
                offset
                    + (r.x as f64 + f * r.w as f64) / 2.0
                    + control_layout::depth_shift(1920, 960, second) as f64
            };
            let body = |x: f64, y: f64| format!("1920|1080|{x}|{y}|0|120|50|1|0");
            let y = (1080 - l.panel + r.y + r.h / 2) as f64;
            c.input(&m, "down", &body(x(0.1), y)).unwrap();
            // Deliberately no mouse_move: fast release outside the panel.
            c.input(&m, "up", &body(x(0.83), 400.0)).unwrap();
            let until = Instant::now() + Duration::from_secs(2);
            while m
                .get("volume")
                .and_then(|v| v.parse::<f64>().ok())
                .is_none_or(|v| (v - 83.0).abs() > 0.1)
            {
                std::thread::sleep(Duration::from_millis(10));
                assert!(Instant::now() < until);
            }
        }
    }
    #[test]
    fn seek_release_is_precise_in_each_sbs_eye_without_last_move_event() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (k, v) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
            ("pause", "yes"),
        ] {
            m.option(k, v).unwrap();
        }
        m.init().unwrap();
        m.command(&[
            "loadfile",
            root.join("verificacion/muestras/pistas-qa.mkv")
                .to_str()
                .unwrap(),
        ])
        .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while m.get("seekable").as_deref() != Some("yes") {
            m.wait(0.05);
            assert!(Instant::now() < until);
        }
        let mut c = Controls {
            mode: Projection::Sbs,
            ..Default::default()
        };
        let l = Layout::new(1920, 1080).unwrap();
        let r = l
            .regions
            .iter()
            .find(|(b, _)| *b == Button::Seek)
            .unwrap()
            .1;
        for (second, target) in [(false, 0.73), (true, 0.31)] {
            let offset = if second { 960.0 } else { 0.0 };
            let x = |f: f64| {
                offset
                    + (r.x as f64 + f * r.w as f64) / 2.0
                    + control_layout::depth_shift(1920, 960, second) as f64
            };
            let body = |x: f64, y: f64| format!("1920|1080|{x}|{y}|0|30|50|1|0");
            c.input(
                &m,
                "down",
                &body(x(0.1), (1080 - l.panel + r.y + r.h / 2) as f64),
            )
            .unwrap();
            c.input(&m, "up", &body(x(target), 300.0)).unwrap();
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                let event = m.wait(0.05);
                let (id, cookie) = (event.id, event.userdata);
                if id == 5 && cookie & (1 << 63) != 0 {
                    m.seek_reply(cookie).unwrap();
                }
                if m.get("time-pos")
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| (v - target * 30.0).abs() < 0.05)
                {
                    break;
                }
                assert!(Instant::now() < until, "No alcanza el punto SBS {target}");
            }
        }
    }
    #[test]
    fn lua_hidden_first_click_popup_lifecycle_and_idle() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut m = Mpv::new(&root.join("libmpv-2.dll")).unwrap();
        for (key, value) in [
            ("config", "no"),
            ("vo", "null"),
            ("ao", "null"),
            ("idle", "yes"),
            ("load-scripts", "no"),
            ("terminal", "no"),
        ] {
            m.option(key, value).unwrap();
        }
        m.option(
            "script-opts",
            &format!(
                "enigmax-test-client={},enigmax-test-source={}",
                m.name(),
                root.join("assets/enigmax_controls.lua")
                    .to_string_lossy()
                    .replace('\\', "/")
            ),
        )
        .unwrap();
        m.option(
            "scripts",
            root.join("verificacion/tests/menu_controls.lua")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        m.init().unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let event = m.wait(0.05);
            if event.id == 16 && !event.data.is_null() {
                let message = unsafe { &*event.data.cast::<ClientMessage>() };
                if message.count == 2 && !message.args.is_null() {
                    let args = unsafe { std::slice::from_raw_parts(message.args, 2) };
                    if !args[0].is_null() && !args[1].is_null() {
                        let key = unsafe { CStr::from_ptr(args[0]) }.to_string_lossy();
                        let result = unsafe { CStr::from_ptr(args[1]) }.to_string_lossy();
                        if key == "menu-controls-test" {
                            assert_eq!(result, "ok");
                            break;
                        }
                    }
                }
            }
            assert!(
                Instant::now() < until,
                "No se recibió el resultado de las pruebas Lua"
            );
        }
    }
}

#[test]
fn chapter_hint_tracks_exact_boundaries_without_future_titles() {
    let c = Controls {
        chapters: vec![10., 40.],
        chapter_names: vec!["Intro".into(), "Final".into()],
        ..Default::default()
    };
    assert!(!c.seek_hint(9., 100.).contains("Intro"));
    assert!(c.seek_hint(39.9, 100.).ends_with("Intro"));
    assert!(c.seek_hint(40., 100.).ends_with("Final"));
}
