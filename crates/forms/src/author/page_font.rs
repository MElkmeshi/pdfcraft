use super::look::redraw_field;
use super::tree::{ensure_form, form_fonts, store_form_fonts};
use super::{Document, FormError, ObjRef, Object, PdfString, fields, invalid};

/// Draw text field `name` in `font` (a font dictionary or a reference to one, as a page's
/// resources hold it) at `size` points in `color`. The font joins the form's `/DR` fonts under
/// `preferred`, or `preferred_1`, `preferred_2`… when that name holds another font, and every
/// widget's `/DA` asks for it. Returns the resource name the field uses.
pub fn set_field_font(doc: &mut Document, name: &str, font: &Object, preferred: &str, size: f64, color: [f64; 3]) -> Result<String, FormError> {
    if !size.is_finite() || size <= 0.0 || size > 300.0 {
        return invalid("the font size must be between 0 and 300 points");
    }
    if !color.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)) {
        return invalid("the text colour must be finite RGB values between 0 and 1");
    }
    let field = fields(doc).into_iter().find(|f| f.name == name).ok_or_else(|| FormError::NoSuchField(name.into()))?;
    let font_ref = match font {
        Object::Ref(r) if doc.get(*r).as_dict().is_some() => *r,
        other => match doc.resolve(other).as_dict().cloned() {
            Some(d) => doc.add(Object::Dict(d)),
            None => return invalid("the font is not a font dictionary"),
        },
    };
    let af_ref = ensure_form(doc)?;
    let mut af = doc.get(af_ref).as_dict().cloned().unwrap_or_default();
    let (dr, mut fonts) = form_fonts(doc, &af);
    let resource = free_resource(&fonts, font_ref, &resource_base(preferred));
    fonts.set(resource.as_bytes().to_vec(), Object::Ref(font_ref));
    store_form_fonts(doc, &mut af, dr, fonts);
    doc.set(af_ref, Object::Dict(af));
    let f = crate::appearance::fmt;
    let da = format!("/{resource} {} Tf {} {} {} rg", f(size), f(color[0]), f(color[1]), f(color[2]));
    let mut holders: Vec<ObjRef> = std::iter::once(field.obj).chain(field.widgets.iter().map(|w| w.obj)).collect();
    holders.sort();
    holders.dedup();
    for holder in holders {
        doc.update_dict(holder, |d| d.set(b"DA".to_vec(), PdfString::literal(da.as_bytes().to_vec())))?;
    }
    redraw_field(doc, name)?;
    Ok(resource)
}

fn resource_base(preferred: &str) -> String {
    let clean: String = preferred.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+')).collect();
    if clean.is_empty() || matches!(clean.as_str(), "Helv" | "TiRo" | "Cour" | "ZaDb") { format!("PC{clean}") } else { clean }
}

fn free_resource(fonts: &pdfcraft_cos::Dict, font: ObjRef, base: &str) -> String {
    let fits = |name: &str| fonts.get(name.as_bytes()).is_none_or(|o| o.as_ref() == Some(font));
    std::iter::once(base.to_string())
        .chain((1..=fonts.len().saturating_add(1)).map(|k| format!("{base}_{k}")))
        .find(|n| fits(n))
        .unwrap_or_else(|| format!("{base}_{}", fonts.len().saturating_add(2)))
}
