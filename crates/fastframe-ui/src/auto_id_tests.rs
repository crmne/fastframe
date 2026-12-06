//! Components that take `ui.next_auto_id()` for an id of their own.
//!
//! The next automatic id is also the one the next widget allocated in the
//! same `Ui` without an id takes. A component that keeps that id for its
//! own widget and then allocates its space with an automatic id registers
//! two widgets under one id: egui merges them, a focusable one loses the
//! keyboard focus every frame to the other, and egui's own clash warning
//! stays silent while one rect holds the other. Each test here shows one
//! component without an id salt and checks no id is registered twice.

use std::sync::{Arc, Mutex};

use egui::{Id, Pos2, Rect, Response, Ui};

/// Records every widget registered under the pointer.
struct Recorder(Arc<Mutex<Vec<(Id, Rect)>>>);

impl egui::Plugin for Recorder {
    fn debug_name(&self) -> &'static str {
        "fastframe-ui widget recorder"
    }

    fn on_widget_under_pointer(&mut self, _ctx: &egui::Context, widget: &egui::WidgetRect) {
        if widget.rect != Rect::NOTHING
            && let Ok(mut seen) = self.0.lock()
        {
            seen.push((widget.id, widget.rect));
        }
    }
}

/// The ids two widgets with different rects registered in one frame of
/// `add`, with the pointer resting on each of a grid of points over the
/// widget it returns, so every widget inside it is under the pointer once.
fn shared_ids(mut add: impl FnMut(&mut Ui) -> Response) -> Vec<Id> {
    const STEPS: usize = 12;
    let ctx = egui::Context::default();
    let seen = Arc::new(Mutex::new(Vec::new()));
    ctx.add_plugin(Recorder(Arc::clone(&seen)));
    let mut area = Rect::NOTHING;
    let mut frame = |events: Vec<egui::Event>, area: &mut Rect| {
        if let Ok(mut seen) = seen.lock() {
            seen.clear();
        }
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| *area = add(ui).rect);
        output.textures_delta.clear();
        seen.lock().map(|seen| seen.clone()).unwrap_or_default()
    };
    frame(Vec::new(), &mut area);
    let mut shared = Vec::new();
    for row in 0..STEPS {
        for column in 0..STEPS {
            let t = |index: usize| (index as f32 + 0.5) / STEPS as f32;
            let at = area.lerp_inside(egui::vec2(t(column), t(row)));
            frame(vec![egui::Event::PointerMoved(at)], &mut area);
            // The frame after the move sees what is under the pointer.
            let seen = frame(Vec::new(), &mut area);
            for (id, rect) in &seen {
                if seen
                    .iter()
                    .any(|(other, other_rect)| other == id && other_rect != rect)
                    && !shared.contains(id)
                {
                    shared.push(*id);
                }
            }
        }
    }
    shared
}

#[test]
fn the_recorder_finds_an_id_shared_with_the_allocated_space() {
    // The bug a card had: its id is the one its space then takes.
    let shared = shared_ids(|ui| {
        let id = ui.next_auto_id();
        let (outer, _) = ui.allocate_exact_size(egui::vec2(100.0, 40.0), egui::Sense::hover());
        ui.interact(outer.shrink(4.0), id, egui::Sense::click())
    });
    assert_eq!(shared.len(), 1, "{shared:?}");
    // Asking for the id before a child `Ui` holds it is fine.
    let shared = shared_ids(|ui| {
        let id = ui.next_auto_id();
        let inner = egui::Frame::new().inner_margin(4.0).show(ui, |ui| {
            ui.add(crate::Button::new("Inside"));
        });
        ui.interact(inner.response.rect, id, egui::Sense::click())
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn an_alert_and_its_close_button_have_ids_of_their_own() {
    let shared = shared_ids(|ui| {
        crate::Alert::new("Saved")
            .title("Done")
            .closable()
            .show(ui)
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_button_group_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::ButtonGroup::new()
            .button(crate::Button::new("One"))
            .button(crate::Button::new("Two"))
            .show(ui)
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_group_box_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::GroupBox::new()
            .title("Group")
            .show(ui, |ui| ui.label("Inside"))
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_marker_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| ui.add(crate::Marker::new("Yesterday")));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_pagination_has_an_id_of_its_own() {
    let mut page = 3;
    let shared = shared_ids(|ui| ui.add(crate::Pagination::new(&mut page, 9)));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_speech_button_shares_its_id_only_with_its_own_button() {
    let levels = crate::SpeechLevels::new();
    let shared =
        shared_ids(|ui| ui.add(crate::SpeechButton::new(crate::SpeechStatus::Idle, &levels)));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn an_editable_text_has_an_id_of_its_own() {
    let mut text = "Draft".to_owned();
    let shared = shared_ids(|ui| crate::EditableText::new(&mut text).show(ui).response);
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_calendar_has_an_id_of_its_own() {
    let mut date = crate::Date::new(2026, 11, 30);
    let shared = shared_ids(|ui| ui.add(crate::calendar::Calendar::new(&mut date)));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_breadcrumb_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::Breadcrumb::new()
            .items(["Home", "Docs", "Components", "Breadcrumb"])
            .show(ui)
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_clipboard_button_shares_its_id_only_with_its_own_button() {
    let shared = shared_ids(|ui| ui.add(crate::Clipboard::new("secret")));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn an_otp_input_has_an_id_of_its_own() {
    let mut code = String::new();
    let shared = shared_ids(|ui| ui.add(crate::OtpInput::new(&mut code, 6)));
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_toolbar_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::Toolbar::new()
            .show(ui, |bar| {
                bar.button(crate::Button::new("Undo"));
            })
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_status_bar_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::StatusBar::new()
            .show(ui, |bar| {
                bar.left(|ui| ui.label("Ready"));
            })
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn a_bubble_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::Bubble::new()
            .text("Hello there")
            .show(ui, |_| ())
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}

#[test]
fn an_attachment_card_has_an_id_of_its_own() {
    let shared = shared_ids(|ui| {
        crate::Attachment::new("a.pdf")
            .clickable(true)
            .removable(true)
            .show(ui)
            .response
    });
    assert!(shared.is_empty(), "{shared:?}");
}
