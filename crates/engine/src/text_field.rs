//! Convert to form field: the value printed in a run of page text becomes a text field holding the
//! same words, in the same font, size and colour where a field can draw with that font, and the
//! printed value is removed, as one undo step. A label in the same run ("Reference: INV-42") stays
//! printed where it is and names the field.

use pdfcraft_cos::{Document, Object};
use pdfcraft_edit::TextLine;
use pdfcraft_forms::{FieldProps, FieldValue, LookPatch, NewField};

use crate::{Edit, EditError};

const FIELD_PAD: f64 = 2.0;
const MAX_NAME_CHARS: usize = 40;
const MAX_LABEL_WORDS: usize = 4;

/// What converting words `from_word`… of text line `line` makes.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFieldPlan {
    pub name: Option<String>,
    pub value: String,
    pub label: String,
    pub rect: [f64; 4],
    pub size: f64,
    pub color: [f64; 3],
    pub font_resource: String,
    pub base_font: String,
    pub font: Option<Object>,
}

impl TextFieldPlan {
    /// Whether the field draws in the run's own font, rather than Helvetica standing in.
    pub fn keeps_font(&self) -> bool {
        self.font.is_some()
    }
}

/// The value a press at `at` (user space) on `page` would convert: its text line and the word the
/// value starts at. A label ending in a colon before the pressed word stays printed; a press on
/// the label itself converts what follows it.
pub fn target_at(doc: &Document, page: usize, at: [f64; 2]) -> Option<(usize, usize)> {
    let lines = pdfcraft_edit::text_lines(doc, page).ok()?;
    let (index, line) = lines.iter().enumerate().find(|(_, l)| contains(l.rect, at, 1.0))?;
    let words = words(line);
    if words.is_empty() || !line.upright() {
        return None;
    }
    let pressed = match word_boxes(line, &words) {
        Some(boxes) => boxes.iter().position(|r| at[0] <= r[2] + 1.0).unwrap_or(words.len() - 1),
        None => words.len() - 1,
    };
    value_start(&words, pressed).map(|from| (index, from))
}

/// The value the text cursor at byte `caret` of paragraph `block`'s editor text (`TextBlock::editor_text`) on
/// `page` is in: its text line and first word, as [`target_at`] reads a press there.
pub fn target_at_caret(doc: &Document, page: usize, block: usize, caret: usize) -> Option<(usize, usize)> {
    let blocks = pdfcraft_edit::text_blocks(doc, page).ok()?;
    let b = blocks.get(block)?;
    let (range, line) = b.spans.iter().find(|(r, _)| r.start <= caret && caret <= r.end)?;
    let lines = pdfcraft_edit::text_lines(doc, page).ok()?;
    let l = lines.get(*line)?;
    if !l.upright() {
        return None;
    }
    let words = words(l);
    let before = b.editor_text.get(range.start..caret.min(range.end))?;
    let started = before.split_whitespace().count();
    let pressed = if before.ends_with(char::is_whitespace) || started == 0 { started } else { started - 1 };
    value_start(&words, pressed.min(words.len().checked_sub(1)?)).map(|from| (*line, from))
}

/// Where the value starts when word `pressed` of `words` is chosen: after the last label (a word ending in a colon)
/// up to it, or at the first word when there is none; `None` when the label ends the run.
fn value_start(words: &[&str], pressed: usize) -> Option<usize> {
    match words.iter().take(pressed + 1).rposition(|w| w.ends_with(':')) {
        Some(colon) if colon + 1 < words.len() => Some(colon + 1),
        Some(_) => None,
        None => Some(0),
    }
}

/// The text line and first word of `value` on `page`: a run whose words end with exactly those
/// words. `Err` says why there is no single one.
pub fn find_value(doc: &Document, page: usize, value: &str) -> Result<(usize, usize), String> {
    let want: Vec<&str> = value.split_whitespace().collect();
    if want.is_empty() {
        return Err("the value to find is empty".into());
    }
    let lines = pdfcraft_edit::text_lines(doc, page).map_err(|e| e.to_string())?;
    let mut hits = lines.iter().enumerate().filter_map(|(i, l)| {
        let w = words(l);
        (w.len() >= want.len() && w[w.len() - want.len()..] == want[..]).then(|| (i, w.len() - want.len()))
    });
    match (hits.next(), hits.next()) {
        (Some(hit), None) => Ok(hit),
        (None, _) => Err("no run of text on that page ends with that value".into()),
        (Some(_), Some(_)) => Err("that value is printed more than once on the page; give line and from_word instead".into()),
    }
}

/// The plan for converting words `from_word`… of text line `line` (from [`pdfcraft_edit::text_lines`]).
pub fn plan(doc: &Document, page: usize, line: usize, from_word: usize, name: Option<&str>) -> Result<TextFieldPlan, EditError> {
    let lines = pdfcraft_edit::text_lines(doc, page)?;
    let l = lines.get(line).ok_or_else(|| invalid("that text no longer exists; select it again"))?;
    if !l.upright() {
        return Err(invalid("turned text can't become a form field yet"));
    }
    let words = words(l);
    if from_word >= words.len() {
        return Err(invalid("there is no value after the label to put in a field"));
    }
    let rect = if from_word == 0 {
        l.rect
    } else {
        let boxes = word_boxes(l, &words).ok_or_else(|| invalid("the value's words can't be told apart from the label's in this text"))?;
        boxes[from_word..].iter().copied().reduce(union).unwrap_or(l.rect)
    };
    let rect = [rect[0], rect[1], room_right(doc, page, &lines, line, rect), rect[3]];
    let value = words[from_word..].join(" ");
    let label = words[..from_word].join(" ");
    let font_resource = l.font.trim_start_matches('/').to_string();
    let font = page_font(doc, page, &font_resource).filter(|f| pdfcraft_forms::field_font_draws(doc, f, &value));
    let existing: Vec<String> = pdfcraft_forms::fields(doc).into_iter().map(|f| f.name).collect();
    let name = match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => Some(n.to_string()),
        None => (if from_word > 0 { slug(&label) } else { label_left_of(&lines, line) }).map(|base| unique(&base, &existing)),
    };
    Ok(TextFieldPlan {
        name,
        value,
        label,
        rect: field_rect(rect, l.size, l.origin_baseline()),
        size: l.size,
        color: l.color,
        font_resource,
        base_font: l.base_font.clone(),
        font,
    })
}

/// How far right the value at `rect` on text line `line` can grow when a longer value is typed: up to the next text
/// beside it on that line, or else the page's right margin, taken as wide as the line's left margin; never narrower
/// than the printed value.
fn room_right(doc: &Document, page: usize, lines: &[TextLine], line: usize, rect: [f64; 4]) -> f64 {
    let crop = pdfcraft_organize::page_boxes(doc).ok().and_then(|b| b.get(page).map(|b| b[1]));
    let Some(crop) = crop else { return rect[2] };
    let margin = (rect[0].min(lines[line].rect[0]) - crop[0]).max(18.0);
    let beside = lines
        .iter()
        .enumerate()
        .filter(|(i, o)| *i != line && o.rect[1] < rect[3] && o.rect[3] > rect[1] && o.rect[0] >= rect[2])
        .map(|(_, o)| o.rect[0] - 6.0)
        .fold(crop[2] - margin, f64::min);
    beside.max(rect[2])
}

/// [`Edit::TextToField`]: take the value out of the printed line, then add the field over where it
/// was, drawn in its font and holding its words, each step by `run`.
pub(crate) fn convert(
    doc: &mut Document,
    page: usize,
    line: usize,
    from_word: usize,
    name: Option<&str>,
    mut run: impl FnMut(&mut Document, &Edit) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let plan = plan(doc, page, line, from_word, name)?;
    run(doc, &Edit::EditTextLine { page, line, text: plan.label.clone() })?;
    let field = pdfcraft_forms::add_field(doc, page, plan.rect, &NewField::Text { multiline: false }, plan.name.as_deref())?;
    let look = LookPatch { border: Some(None), fill: Some(None), width: Some(0.0), text: Some(plan.color), ..Default::default() };
    let props =
        FieldProps { appearance: Some(look), font_size: Some(plan.size), default_value: Some(Some(plan.value.clone())), ..Default::default() };
    pdfcraft_forms::set_props(doc, &field, &props)?;
    if let Some(font) = &plan.font {
        pdfcraft_forms::set_field_font(doc, &field, font, &plan.font_resource, plan.size, plan.color)?;
    }
    run(doc, &Edit::SetFieldValue { name: field, value: FieldValue::Text(plan.value) })
}

/// The box of each of `words` on line `l`: its ink boxes as they are, or joined where less than a
/// fifth of the font size apart (a writer that draws each glyph on its own leaves one box per
/// glyph), or one box per character that isn't a space.
fn word_boxes(l: &TextLine, words: &[&str]) -> Option<Vec<[f64; 4]>> {
    if l.ink.len() == words.len() {
        return Some(l.ink.clone());
    }
    let mut joined: Vec<[f64; 4]> = Vec::new();
    for b in &l.ink {
        match joined.last_mut() {
            Some(last) if b[0] - last[2] < 0.2 * l.size => *last = union(*last, *b),
            _ => joined.push(*b),
        }
    }
    if joined.len() == words.len() {
        return Some(joined);
    }
    if l.ink.len() != words.iter().map(|w| w.chars().count()).sum::<usize>() {
        return None;
    }
    let mut glyphs = l.ink.iter();
    words.iter().map(|w| glyphs.by_ref().take(w.chars().count()).copied().reduce(union)).collect()
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn words(l: &TextLine) -> Vec<&str> {
    l.text.split_whitespace().collect()
}

fn contains(r: [f64; 4], p: [f64; 2], slack: f64) -> bool {
    r[0] - slack <= p[0] && p[0] <= r[2] + slack && r[1] - slack <= p[1] && p[1] <= r[3] + slack
}

fn invalid(m: &str) -> EditError {
    EditError::Edit(pdfcraft_edit::EditError::Invalid(m.into()))
}

fn page_font(doc: &Document, page: usize, resource: &str) -> Option<Object> {
    let p = pdfcraft_model::pages(doc).into_iter().nth(page)?;
    let res = doc.resolve(p.dict.get(b"Resources")?);
    let fonts = doc.resolve(res.as_dict()?.get(b"Font")?);
    fonts.as_dict()?.get(resource.as_bytes()).cloned()
}

/// The box of a borderless single-line field that draws its text at `size` on `baseline`, over
/// the value's printed box: a field centres Helvetica's ascent (0.718) and descent (0.207) in its
/// height, whatever its font, so the box is placed to land that baseline where the value was.
fn field_rect([x0, y0, x1, y1]: [f64; 4], size: f64, baseline: f64) -> [f64; 4] {
    let height = (y1 - y0).max(0.925 * size) + 2.0 * FIELD_PAD;
    let bottom = baseline - ((height - 0.925 * size) / 2.0 + 0.207 * size);
    [x0 - FIELD_PAD, bottom, x1 + FIELD_PAD + 1.0, bottom + height]
}

/// The name of the label printed just left of text line `line` on its baseline, if there is one.
fn label_left_of(lines: &[TextLine], line: usize) -> Option<String> {
    let me = lines.get(line)?;
    let mid = (me.rect[1] + me.rect[3]) / 2.0;
    lines
        .iter()
        .enumerate()
        .filter(|(i, o)| *i != line && o.rect[1] <= mid && mid <= o.rect[3] && o.rect[2] <= me.rect[0] + 1.0)
        .max_by(|a, b| a.1.rect[2].total_cmp(&b.1.rect[2]))
        .and_then(|(_, o)| slug(&o.text))
}

fn slug(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let tail = words[words.len().saturating_sub(MAX_LABEL_WORDS)..].join(" ");
    let mut out = String::new();
    for c in tail.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let cut: String = out.chars().take(MAX_NAME_CHARS).collect();
    let name = cut.trim_matches('_').to_string();
    (!name.is_empty()).then_some(name)
}

fn unique(base: &str, existing: &[String]) -> String {
    let taken = |n: &str| existing.iter().any(|e| e == n || e.starts_with(&format!("{n}.")));
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base}_{k}")).find(|n| !taken(n)).unwrap_or_else(|| base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use std::sync::Arc;

    fn pdf(content: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".into(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".into(),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
        out
    }

    #[test]
    fn a_value_after_its_label_becomes_a_field_in_its_font_and_the_label_stays() {
        let mut s = Session::new();
        let id = s.open("label.pdf", None, Arc::new(pdf("BT /F1 12 Tf 0 0 1 rg 20 250 Td (Reference: INV-42) Tj ET")), None).unwrap();
        let (line, from_word) = s.get(id).unwrap().find_text_value(0, "INV-42").unwrap();
        let printed = s.get(id).unwrap().text_lines(0)[line].rect;
        s.apply(id, Edit::TextToField { page: 0, line, from_word, name: None }).unwrap();
        let doc = s.get(id).unwrap();
        let field = doc.form.iter().find(|f| f.name == "reference").expect("the label names the field");
        assert_eq!(field.value, ["INV-42"]);
        assert!(field.da.starts_with("/F1 12 Tf"), "the field draws in the page's own font: {}", field.da);
        let text: Vec<String> = doc.text_lines(0).iter().map(|l| l.text.trim().to_string()).collect();
        assert_eq!(text, ["Reference:"], "the label stays printed and the value is gone");
        let widget = field.widgets[0].rect;
        assert!(widget[0] > printed[0] && widget[2] >= printed[2], "the field covers where the value was, not the label");
    }

    #[test]
    fn the_cursor_anywhere_in_a_labelled_value_takes_the_words_after_the_label() {
        let mut s = Session::new();
        let id = s.open("label.pdf", None, Arc::new(pdf("BT /F1 12 Tf 20 250 Td (Reference: INV-42) Tj ET")), None).unwrap();
        let doc = s.get(id).unwrap();
        let text = doc.text_blocks(0)[0].editor_text.clone();
        let in_value = text.find("INV").unwrap() + 2;
        let in_label = 3;
        let (line, from) = doc.text_field_target_at_caret(0, 0, in_value).unwrap();
        assert_eq!(doc.text_lines(0)[line].text.split_whitespace().nth(from), Some("INV-42"));
        assert_eq!(doc.text_field_target_at_caret(0, 0, in_label), Some((line, from)), "the label's own words lead to its value");
    }

    #[test]
    fn a_field_has_room_to_the_right_for_a_longer_value_but_stops_before_text_beside_it() {
        let mut s = Session::new();
        let id = s
            .open(
                "room.pdf",
                None,
                Arc::new(pdf("BT /F1 12 Tf 20 250 Td (Name: Al) Tj ET BT /F1 12 Tf 20 200 Td (City: Rome) Tj 200 0 Td (Zip: 1) Tj ET")),
                None,
            )
            .unwrap();
        let doc = s.get(id).unwrap();
        let find = |v: &str| doc.find_text_value(0, v).unwrap();
        let (l, w) = find("Al");
        let alone = doc.text_field_plan(0, l, w, None).unwrap();
        let printed = doc.text_lines(0)[l].rect;
        assert!(alone.rect[2] > printed[2] + 100.0, "room to type a longer name: {:?}", alone.rect);
        let (l, w) = find("Rome");
        let city = doc.text_field_plan(0, l, w, None).unwrap();
        let zip = doc.text_lines(0).iter().find(|t| t.text.starts_with("Zip")).unwrap().rect;
        assert!(city.rect[2] < zip[0], "stops before the next label: {:?} {:?}", city.rect, zip);
    }

    #[test]
    fn a_label_becomes_a_field_name() {
        assert_eq!(slug("Customer Name:").as_deref(), Some("customer_name"));
        assert_eq!(slug(" : "), None);
        assert_eq!(unique("name", &["name".into(), "name_2".into()]), "name_3");
    }
}
