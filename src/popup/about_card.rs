use super::{Canvas, Entry, Rect};

pub(super) fn rows(text: &str, width: i32, font: i32) -> Result<Vec<Entry>, String> {
    let ruler = Canvas::with_font(1, 1, font)?;
    let mut rows = Vec::new();
    for (field, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
        let mut rest = line;
        let space = width - 56;
        while !rest.is_empty() {
            let mut end = rest.len();
            if ruler.text_width(rest) > space {
                let mut word = 0;
                for (i, ch) in rest.char_indices() {
                    if ch.is_whitespace() {
                        word = i;
                    }
                    if i > 0 && ruler.text_width(&rest[..i + ch.len_utf8()]) > space {
                        end = if word > i / 2 { word } else { i };
                        break;
                    }
                }
            }
            if field == 6
                && let Some(at) = rest.find("? ")
                && at + 1 < end
            {
                end = at + 1;
            }
            let mut row = Entry::action(field as u32, rest[..end].to_owned());
            row.enabled = false;
            row.emphasized = rest.len() == line.len();
            rows.push(row);
            rest = &rest[end..];
        }
    }
    if rows.is_empty() {
        return Err("Acerca de".into());
    }
    Ok(rows)
}

pub(super) fn paint(c: &mut Canvas, item: &Entry, width: i32, y: i32, h: i32) {
    let field = item.id;
    let label = Rect {
        x: 28,
        y,
        w: width - 56,
        h,
    };
    if item.emphasized && matches!(field, 4 | 6) {
        c.color_rect(
            Rect {
                x: 28,
                y,
                w: width - 56,
                h: 1,
            },
            [66, 47, 32, 255],
        );
    }
    let text = item.label.trim();
    match field {
        0 => {
            let v = cineplayer_core::APP_VERSION;
            let chip = c.text_width(v) + 24;
            if let Some(name) = text.strip_suffix(v)
                && label.w > c.text_width(name) + chip + 18
            {
                c.headline(
                    Rect {
                        w: label.w - chip - 12,
                        ..label
                    },
                    name.trim_end(),
                );
                let pill = Rect {
                    x: width - 28 - chip,
                    y: y + h / 8,
                    w: chip,
                    h: h - h / 4,
                };
                c.rounded(pill, 6, [82, 52, 29, 255]);
                c.centered(pill, v);
            } else {
                c.headline(label, text);
            }
        }
        3 | 7 => c.ice_text(label, text),
        2 | 4 | 5 => c.literal_secondary_text(label.x, y, label.w, h, text),
        _ => c.text_clipped(label.x, y, label.w, h, text),
    }
}

#[test]
fn every_translation_survives_reflow_and_gdi_rasterization() {
    for lang in 0..crate::i18n::LANGUAGES.len() {
        let dir = tempfile::tempdir().unwrap();
        crate::i18n::save(dir.path(), lang).unwrap();
        let text = crate::about_text("mpv v0.41.0", "ffmpeg 8.1");
        for (width, font) in [(144, 15), (319, 22), (400, 15), (641, 18), (1000, 40)] {
            let rows = rows(&text, width, font).unwrap();
            let mut c = Canvas::with_font(width, 60, font).unwrap();
            for (id, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
                let mut actual = String::new();
                for row in rows.iter().filter(|e| e.id == id as u32) {
                    assert!(c.text_width(&row.label) <= width - 56, "{}", row.label);
                    actual.push_str(&row.label);
                    paint(&mut c, row, width, 0, 60);
                    assert!(c.pixels().iter().any(|b| *b != 0));
                }
                assert_eq!(actual, line);
            }
            assert_eq!(rows.last().unwrap().id, 7);
        }
    }
}
