//! Drawing and measuring text for components.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Vec2,
    text::{LayoutJob, TextFormat},
};

use super::fonts::EMOJI_FIRST;
use super::tokens::text;

/// Emoji presentation: after a symbol, "show this as an emoji" (❤️).
const EMOJI_MARK: char = '\u{FE0F}';
/// What joins one emoji to the next in a sequence (❤️‍🔥), and a keycap (1️⃣).
const JOINER: char = '\u{200D}';
const KEYCAP: char = '\u{20E3}';

/// `text` in `font`, on one line unless `wrap` is given, with each symbol
/// marked as an emoji (❤️) taken from Twemoji. egui picks a font a
/// character at a time and the text font has a flat ❤ of its own, so the
/// mark alone would be ignored (features/0039). Laid out without a colour:
/// see [`draw`].
#[must_use]
pub fn job(text: &str, font: FontId, wrap: Option<f32>) -> LayoutJob {
    let mut job = LayoutJob::default();
    if let Some(width) = wrap {
        job.wrap.max_width = width;
    }
    // The role's font, Twemoji first.
    let mut emoji = font.clone();
    emoji.family = FontFamily::Name(EMOJI_FIRST.into());
    let emoji = TextFormat::simple(emoji, Color32::PLACEHOLDER);
    let plain = TextFormat::simple(font, Color32::PLACEHOLDER);
    let mut rest = text;
    while let Some((start, end)) = marked(rest) {
        job.append(&rest[..start], 0.0, plain.clone());
        job.append(&rest[start..end], 0.0, emoji.clone());
        rest = &rest[end..];
    }
    job.append(rest, 0.0, plain);
    job
}

/// The first marked emoji in `text` (a symbol with [`EMOJI_MARK`] after it,
/// and whatever it joins), as a byte range.
fn marked(text: &str) -> Option<(usize, usize)> {
    let mut chars = text.char_indices().peekable();
    while let Some((start, _)) = chars.next() {
        if chars.peek().is_none_or(|(_, next)| *next != EMOJI_MARK) {
            continue;
        }
        let mut end = text.len();
        let mut joined = false;
        for (at, c) in chars.by_ref() {
            match c {
                EMOJI_MARK | KEYCAP => {}
                JOINER => joined = true,
                _ if joined => joined = false,
                _ => {
                    end = at;
                    break;
                }
            }
        }
        return Some((start, end));
    }
    None
}

/// `text` laid out on one line in `font`, emoji and all ([`job`]).
fn galley(painter: &Painter, text: &str, font: FontId) -> Arc<Galley> {
    painter.layout_job(job(text, font, None))
}

/// The size `text` takes on one line in `font`.
#[must_use]
pub fn measure(ui: &egui::Ui, text: &str, font: FontId) -> Vec2 {
    galley(ui.painter(), text, font).size()
}

/// `text` as it fits on one line `width` wide in `font`: whole, or cut short
/// with "…" (for a control or a list row, never running text).
#[must_use]
pub fn fit(ui: &egui::Ui, text: &str, font: &FontId, width: f32) -> String {
    if measure(ui, text, font.clone()).x <= width {
        return text.to_owned();
    }
    // The longest start of it that fits with the "…": found by halving.
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let (mut fits, mut too_long) = (0, ends.len());
    while too_long - fits > 1 {
        let middle = fits.midpoint(too_long);
        let tried = format!("{}…", text[..ends[middle]].trim_end());
        if measure(ui, &tried, font.clone()).x <= width {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    let kept = ends.get(fits).map_or("", |&end| &text[..end]);
    format!("{}…", kept.trim_end())
}

/// Draws one line of text, in one plain colour. Text on glass gets no
/// outline or halo: it made everything busy.
/// The glass behind a label is what keeps it readable.
pub fn draw(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    // Laid out without a colour, and coloured when painted: egui keeps
    // laid-out text by its content *and* its colour, so a label that is
    // fading — a new colour every frame — would otherwise be laid out
    // again on each frame of the fade. This way measuring it and drawing it
    // in any colour all find the same one.
    let galley = galley(painter, text, font);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Draws `text` — a letter, an icon — with its *ink* centred on `centre`,
/// not its line box: a capital centred by its line box sits low, by the
/// room the line keeps for descenders ("g", "y") it doesn't have.
pub fn draw_centred_ink(painter: &Painter, centre: Pos2, text: &str, font: FontId, color: Color32) {
    let galley = galley(painter, text, font);
    let ink = if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds.center()
    } else {
        galley.rect.center()
    };
    painter.galley(centre - ink.to_vec2(), galley, color);
}

/// Draws a short label (a button's, a chip's, a switcher's) with its ink
/// centred on `centre` across, and its *capitals* centred up and down.
/// By the line box it sits low or high by the room the font keeps for
/// ascenders and descenders; by its own ink, a word with a "g" sits higher
/// than the "4K" beside it. So: across by this text's ink (the letters'
/// side room differs: "4K" is not "Low"), up and down by the height of a
/// capital, the same for every label of the font.
pub fn draw_centred_caps(
    painter: &Painter,
    centre: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = galley(painter, text, font.clone());
    let capital = painter.layout_no_wrap("H".to_owned(), font, Color32::PLACEHOLDER);
    let across = if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds.center().x
    } else {
        galley.rect.center().x
    };
    let up_down = if capital.mesh_bounds.is_positive() {
        capital.mesh_bounds.center().y
    } else {
        galley.rect.center().y
    };
    painter.galley(centre - egui::vec2(across, up_down), galley, color);
}

/// Text in the layout flow, each line in a line box of the height the
/// tokens give its size ([`text::line_height`]).
pub fn show(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> egui::Response {
    let line_height = Some(text::line_height(font.size));
    let text = text.into();
    let mut job = job(&text, font, Some(ui.available_width()));
    for section in &mut job.sections {
        section.format.color = color;
        section.format.line_height = line_height;
    }
    ui.add(egui::Label::new(job))
}

#[cfg(test)]
mod tests {
    use super::marked;

    /// A marked symbol is found with whatever it joins; an unmarked one,
    /// and an emoji with no mark, are left to the fonts' order.
    #[test]
    fn a_marked_emoji_is_found_whole() {
        assert_eq!(marked("I ❤️ it"), Some((2, 8)));
        // ❤️‍🔥: heart, mark, joiner, fire.
        assert_eq!(marked("❤️‍🔥!"), Some((0, 13)));
        assert_eq!(marked("1️⃣"), Some((0, 7)));
        assert_eq!(marked("I ❤ it 😀"), None);
    }
}
