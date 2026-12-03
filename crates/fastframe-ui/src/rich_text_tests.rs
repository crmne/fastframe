//! Rich text in the components that paint a caller's text themselves: a
//! `RichText`'s colour and weight reach the screen, and plain text draws
//! as it always did, in the component's own colour and font.
//!
//! Each family draws its components headless twice, once with plain text
//! and once with a green semibold `RichText`, and reads the texts the
//! frame painted.

use egui::epaint::TextShape;
use egui::{Color32, FontFamily, RichText, Ui, WidgetText};

use crate::geometry_tests::{self, Frame};
use crate::{Look, Tokens};

/// The weight the rich text asks for: a family registered as the
/// fastframe fonts register theirs, and that no component uses itself.
const HEAVY: &str = "inter-heavy";

/// The colour the rich text asks for.
const GREEN: Color32 = Color32::from_rgb(0, 200, 0);

fn rich(text: &str) -> WidgetText {
    RichText::new(text)
        .color(GREEN)
        .family(FontFamily::Name(HEAVY.into()))
        .into()
}

/// Draws `add` in the shadcn look with a heavy family registered.
fn draw(mut add: impl FnMut(&mut Ui)) -> Frame {
    let mut registered = false;
    geometry_tests::draw(&Look::shadcn(), 1.0, |ui| {
        if !registered {
            let mut fonts = egui::FontDefinitions::default();
            let regular = fonts.families[&FontFamily::Proportional].clone();
            fonts
                .families
                .insert(FontFamily::Name(HEAVY.into()), regular);
            ui.ctx().set_fonts(fonts);
            registered = true;
        }
        add(ui);
    })
    .1
}

/// The colour each section of `text` reaches the screen in.
fn painted(text: &TextShape) -> Vec<Color32> {
    text.galley
        .job
        .sections
        .iter()
        .map(|section| match text.override_text_color {
            Some(color) => color,
            None if section.format.color == Color32::PLACEHOLDER => text.fallback_color,
            None => section.format.color,
        })
        .collect()
}

fn find<'f>(frame: &'f Frame, needle: &str, name: &str) -> &'f TextShape {
    frame
        .text(needle)
        .unwrap_or_else(|| panic!("{name}: no text reads {needle:?}"))
}

/// One component: its name, how to draw it with a text, and the colour its
/// plain text draws in (`None` for a text field's hint, which egui paints
/// in its own hint colour).
type Case = (
    &'static str,
    fn(&mut Ui, WidgetText),
    Option<fn(&Tokens) -> Color32>,
);

/// Draws every case with plain and with rich text and checks both.
fn check(cases: &[Case]) {
    for (name, add, plain_color) in cases {
        let frame = draw(|ui| add(ui, "Plain words".into()));
        let theme = crate::tokens(&frame.ctx);
        let text = find(&frame, "Plain words", name);
        let sections = &text.galley.job.sections;
        assert_eq!(sections.len(), 1, "{name}: plain text is one section");
        assert_ne!(
            sections[0].format.font_id.family,
            FontFamily::Name(HEAVY.into()),
            "{name}: plain text keeps the component's font"
        );
        if let Some(plain_color) = plain_color {
            assert_eq!(
                painted(text),
                vec![plain_color(&theme)],
                "{name}: plain text keeps the component's colour"
            );
        }

        let frame = draw(|ui| add(ui, rich("Rich words")));
        let text = find(&frame, "Rich words", name);
        assert!(
            painted(text).iter().all(|color| *color == GREEN),
            "{name}: the rich text's colour is painted, not {:?}",
            painted(text)
        );
        assert!(
            text.galley
                .job
                .sections
                .iter()
                .all(|section| { section.format.font_id.family == FontFamily::Name(HEAVY.into()) }),
            "{name}: the rich text's weight is kept"
        );
    }
}

#[test]
fn list_rows_and_headings() {
    check(&[
        (
            "command row",
            |ui, text| {
                crate::Command::new("palette")
                    .searchable(false)
                    .item(crate::CommandItem::new(text))
                    .show(ui);
            },
            Some(|theme| theme.foreground),
        ),
        (
            "command heading",
            |ui, text| {
                crate::Command::new("palette")
                    .searchable(false)
                    .group(crate::CommandGroup::new(text).item(crate::CommandItem::new("Open")))
                    .show(ui);
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "menu picker trigger",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("picker", &mut value)
                        .style(&crate::picker_styles::Menu)
                        .item(1, text),
                );
            },
            Some(|theme| theme.foreground),
        ),
        (
            "menu picker placeholder",
            |ui, text| {
                let mut value = 0;
                ui.add(
                    crate::Picker::new("picker", &mut value)
                        .style(&crate::picker_styles::Menu)
                        .item(1, "One")
                        .placeholder(text),
                );
            },
            Some(|theme| theme.muted_foreground),
        ),
    ]);
}

#[test]
fn picker_options() {
    check(&[
        (
            "radio label",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("radio", &mut value)
                        .style(&crate::picker_styles::Radio)
                        .item(1, text),
                );
            },
            Some(|theme| theme.foreground),
        ),
        (
            "radio description",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("radio", &mut value)
                        .style(&crate::picker_styles::Radio)
                        .entry(crate::PickerOption::new(1, "One").description(text)),
                );
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "segment",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("segments", &mut value)
                        .style(&crate::picker_styles::Segmented)
                        .item(1, text)
                        .item(2, "Two"),
                );
            },
            Some(|theme| theme.foreground),
        ),
        (
            "tile",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("tiles", &mut value)
                        .style(&crate::picker_styles::Tiles)
                        .item(1, text),
                );
            },
            Some(|theme| theme.foreground),
        ),
        (
            "card",
            |ui, text| {
                let mut value = 1;
                ui.add(
                    crate::Picker::new("cards", &mut value)
                        .style(&crate::picker_styles::Cards)
                        .item(1, text),
                );
            },
            Some(|theme| theme.foreground),
        ),
    ]);
}

#[test]
fn field_hints_and_values() {
    check(&[
        (
            "input placeholder",
            |ui, text| {
                let mut value = String::new();
                ui.add(crate::Input::new(&mut value).placeholder(text));
            },
            None,
        ),
        (
            "combobox placeholder",
            |ui, text| {
                let mut value: Option<u8> = None;
                ui.add(
                    crate::Combobox::new("combo", &mut value)
                        .item(1, "One")
                        .placeholder(text),
                );
            },
            None,
        ),
        (
            "command placeholder",
            |ui, text| {
                crate::Command::new("palette")
                    .placeholder(text)
                    .item(crate::CommandItem::new("Open"))
                    .show(ui);
            },
            None,
        ),
        (
            "date picker placeholder",
            |ui, text| {
                let mut date = None;
                ui.add(crate::DatePicker::new(&mut date).placeholder(text));
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "colour picker placeholder",
            |ui, text| {
                let mut color = None;
                ui.add(
                    crate::ColorPicker::optional(&mut color)
                        .field()
                        .placeholder(text),
                );
            },
            Some(|theme| theme.muted_foreground),
        ),
    ]);
}

#[test]
fn messages_and_attachments() {
    check(&[
        (
            "message author",
            |ui, text| {
                crate::Message::new()
                    .author(text)
                    .show(ui, |ui| ui.label("Hello"));
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "message footer",
            |ui, text| {
                crate::Message::new()
                    .footer(text)
                    .show(ui, |ui| ui.label("Hello"));
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "bubble time",
            |ui, text| {
                ui.add(crate::Bubble::new().text("Hello").timestamp(text));
            },
            Some(|theme| crate::bubble::look(theme, crate::BubbleVariant::Filled).meta),
        ),
        (
            "bubble reaction",
            |ui, text| {
                ui.add(crate::Bubble::new().text("Hello").reaction(text));
            },
            Some(|theme| theme.foreground),
        ),
        (
            "attachment name",
            |ui, text| {
                crate::Attachment::new(text).show(ui);
            },
            Some(|theme| theme.foreground),
        ),
        (
            "attachment description",
            |ui, text| {
                crate::Attachment::new("notes.txt")
                    .description(text)
                    .show(ui);
            },
            Some(|theme| theme.muted_foreground),
        ),
    ]);
}

#[test]
fn trails_rules_and_sections() {
    check(&[
        (
            "breadcrumb level",
            |ui, text| {
                crate::Breadcrumb::new()
                    .item(crate::BreadcrumbItem::new(text))
                    .item("Here")
                    .show(ui);
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "current breadcrumb",
            |ui, text| {
                crate::Breadcrumb::new()
                    .item("Home")
                    .item(crate::BreadcrumbItem::new(text))
                    .show(ui);
            },
            Some(|theme| theme.foreground),
        ),
        (
            "separator label",
            |ui, text| {
                ui.add(crate::Separator::horizontal().label(text));
            },
            Some(|theme| theme.muted_foreground),
        ),
        (
            "list section",
            |ui, text| {
                let mut state = crate::ListState::default();
                crate::List::sectioned(&mut state, vec![crate::ListSection::new(text, 1)]).show(
                    ui,
                    |ui, _| {
                        ui.label("Row");
                    },
                );
            },
            Some(|theme| theme.muted_foreground),
        ),
    ]);
}
