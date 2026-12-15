//! Convert to Form Field from the Edit text page menu.
use egui::{Modifiers, PointerButton};
use egui_kittest::{Harness, kittest::Queryable};
use pdfcraft_ui_egui::PdfCraftApp;

fn fixture() -> Vec<u8> {
    let content = "BT /F1 14 Tf 20 250 Td (Customer name:) Tj ET BT /F1 14 Tf 0 0 0.6 rg 140 250 Td (John Smith) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>".into(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

fn click(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2, button: PointerButton) {
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
}

#[test]
fn convert_to_form_field_from_an_open_paragraph() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = PdfCraftApp::new(&cc.egui_ctx);
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "invoice.pdf", None, fixture()).unwrap();
        app
    });
    h.run_steps(4);
    h.state_mut().execute(&egui::Context::default(), "edit.edit_text");
    h.run_steps(4);
    let at = {
        let app = h.state();
        let info = &app.session.get(app.views[0].id).unwrap().info.pages[0];
        let v = info.user_to_view(170.0, 254.0);
        app.views[0].page_xform(0).unwrap().norm_to_screen(v[0] / info.width, v[1] / info.height)
    };
    click(&mut h, at, PointerButton::Primary);
    click(&mut h, at, PointerButton::Secondary);
    h.get_by_label("Convert to Form Field").click();
    h.run_steps(4);
    let app = h.state();
    let doc = app.session.get(app.views[0].id).unwrap();
    assert!(doc.form.iter().any(|f| f.name == "customer_name"));
}

#[test]
fn convert_to_form_field_from_the_edit_panel_takes_the_value_at_the_cursor() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = PdfCraftApp::new(&cc.egui_ctx);
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "invoice.pdf", None, fixture()).unwrap();
        app
    });
    h.run_steps(4);
    h.state_mut().execute(&egui::Context::default(), "edit.edit_text");
    h.run_steps(4);
    let at = {
        let app = h.state();
        let info = &app.session.get(app.views[0].id).unwrap().info.pages[0];
        let v = info.user_to_view(170.0, 254.0);
        app.views[0].page_xform(0).unwrap().norm_to_screen(v[0] / info.width, v[1] / info.height)
    };
    click(&mut h, at, PointerButton::Primary);
    h.get_by_label("Convert to form field").click();
    h.run_steps(4);
    let app = h.state();
    let doc = app.session.get(app.views[0].id).unwrap();
    assert!(doc.form.iter().any(|f| f.name == "customer_name"));
}

#[test]
fn convert_to_form_field_turns_the_printed_value_into_a_field_in_its_font() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = PdfCraftApp::new(&cc.egui_ctx);
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "invoice.pdf", None, fixture()).unwrap();
        app
    });
    h.run_steps(4);
    h.state_mut().execute(&egui::Context::default(), "edit.edit_text");
    h.run_steps(4);
    let at = {
        let app = h.state();
        let info = &app.session.get(app.views[0].id).unwrap().info.pages[0];
        let v = info.user_to_view(170.0, 254.0);
        app.views[0].page_xform(0).unwrap().norm_to_screen(v[0] / info.width, v[1] / info.height)
    };
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(2);
    h.get_by_label("Convert to Form Field").click();
    h.run_steps(4);
    let app = h.state();
    let doc = app.session.get(app.views[0].id).unwrap();
    let field = doc.form.iter().find(|f| f.name == "customer_name").expect("the label names the new field");
    assert_eq!(field.value, ["John Smith"]);
    assert!(field.da.starts_with("/F1 14 Tf"), "the field keeps the printed font and size: {}", field.da);
    assert!(doc.text_lines(0).iter().all(|l| !l.text.contains("John")), "the printed value is gone");
    assert!(doc.text_lines(0).iter().any(|l| l.text.contains("Customer name:")), "the label stays");
}
