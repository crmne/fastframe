//! Controls: every component that takes a [`Size`] is exactly the look's
//! control height in every style, centres its label's capitals on its
//! middle, pads both sides alike and spaces its icons by the look's gap.

use egui::{Rect, Ui};

use super::{Failures, Frame, LOOKS, SIZES, draw, near};
use crate::{
    Button, ButtonGroup, Combobox, DatePicker, DropdownButton, Input, NumberInput, OtpInput,
    Picker, Size, Tab, TabBar, Tag, Time, TimeField, Toggle, button_styles, picker_styles,
    tab_bar_styles, toggle_styles,
};

/// What a control's height must be.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "the reasons are for whoever reads the table")]
enum Height {
    /// The look's control height for its size.
    Control,
    /// Its own, for the reason given.
    Own(&'static str),
}

/// How a control's content sits across it.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "the reasons are for whoever reads the table")]
enum Across {
    /// Its label is centred: as much room left of it as right.
    Centred,
    /// Its label, then an icon at the end: as much room before the label
    /// as after the icon.
    LabelThenIcon,
    /// Not checked, for the reason given.
    Unchecked(&'static str),
}

/// Which check an exception lifts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Height,
    Centre,
}

/// A check a control in one look is meant to fail, and why.
struct Exception {
    control: &'static str,
    look: &'static str,
    check: Check,
    reason: &'static str,
}

/// The intended exceptions: one line each, with the reason.
const EXCEPTIONS: &[Exception] = &[
    Exception {
        control: "TabBar",
        look: "fastframe",
        check: Check::Height,
        reason: "its standard tabs are a page's navigation strip, the line under the labels",
    },
    Exception {
        control: "TabBar",
        look: "Signal",
        check: Check::Height,
        reason: "its standard tabs are a page's navigation strip, the line under the labels",
    },
    Exception {
        control: "TabBar",
        look: "Studio",
        check: Check::Height,
        reason: "its standard tabs are a page's navigation strip, the line under the labels",
    },
];

/// Whether `check` is lifted for `control` in `look`; the reason is in
/// the table.
fn excepted(control: &str, look: &str, check: Check) -> bool {
    EXCEPTIONS.iter().any(|exception| {
        exception.control == control
            && exception.look == look
            && exception.check == check
            && !exception.reason.is_empty()
    })
}

/// The controls Signal draws as keys: a face standing on a lip.
const SIGNAL_KEYS: &[&str] = &[
    "Button",
    "Button primary",
    "Button compact",
    "Button icon",
    "Button image",
    "Button trailing icon",
    "DropdownButton",
    "DropdownButton primary",
    "DropdownButton split",
    "DropdownButton split primary",
    "ButtonGroup",
    "Toggle button",
    "Toggle button icon",
    "Picker menu",
];

/// How far above the control's middle Signal's keys centre their label and
/// icon: on the key's face, which stands on a lip (`signal_styles::lip`),
/// so the label sits where the key's visible top and bottom say its middle
/// is. The one intended difference in a row of controls.
fn key_lift(look: &str, control: &str, size: Size) -> f32 {
    if look == "Signal" && SIGNAL_KEYS.contains(&control) {
        crate::signal_styles::lip(size) / 2.0
    } else {
        0.0
    }
}

/// One row of the table.
pub(super) struct Control {
    pub(super) name: &'static str,
    /// Draws the control at a size and returns its rect.
    pub(super) show: fn(&mut Ui, Size) -> Rect,
    /// A text it paints whose capitals sit on its middle.
    label: Option<&'static str>,
    height: Height,
    across: Across,
}

const fn control(
    name: &'static str,
    show: fn(&mut Ui, Size) -> Rect,
    label: &'static str,
) -> Control {
    Control {
        name,
        show,
        label: Some(label),
        height: Height::Control,
        across: Across::Centred,
    }
}

impl Control {
    const fn across(mut self, across: Across) -> Self {
        self.across = across;
        self
    }

    const fn height(mut self, height: Height) -> Self {
        self.height = height;
        self
    }
}

fn caret_menu(menu: &mut crate::MenuUi<'_>) {
    menu.item("One");
}

fn button(style: &'static (dyn crate::ButtonStyle + 'static)) -> Button<'static> {
    Button::new("Save").style(style)
}

/// Every control, in every style it has.
pub(super) fn controls() -> Vec<Control> {
    use Across::{LabelThenIcon, Unchecked};
    vec![
        control(
            "Button",
            |ui, s| ui.add(Button::new("Save").size(s)).rect,
            "Save",
        ),
        control(
            "Button primary",
            |ui, s| ui.add(Button::primary("Save").size(s)).rect,
            "Save",
        ),
        control(
            "Button outline",
            |ui, s| ui.add(button(&button_styles::Outline).size(s)).rect,
            "Save",
        ),
        control(
            "Button ghost",
            |ui, s| ui.add(button(&button_styles::Ghost).size(s)).rect,
            "Save",
        ),
        control(
            "Button link",
            |ui, s| ui.add(button(&button_styles::Link).size(s)).rect,
            "Save",
        ),
        control(
            "Button plain",
            |ui, s| ui.add(button(&button_styles::Plain).size(s)).rect,
            "Save",
        ),
        control(
            "Button compact",
            |ui, s| ui.add(Button::new("Save").compact().size(s)).rect,
            "Save",
        ),
        control(
            "DropdownButton",
            |ui, s| {
                DropdownButton::new(Button::new("Open").size(s))
                    .show(ui, caret_menu)
                    .response
                    .rect
            },
            "Open",
        )
        .across(LabelThenIcon),
        control(
            "DropdownButton ghost",
            |ui, s| {
                DropdownButton::new(button(&button_styles::Ghost).size(s))
                    .show(ui, caret_menu)
                    .response
                    .rect
            },
            "Save",
        )
        .across(LabelThenIcon),
        control(
            "DropdownButton plain",
            |ui, s| {
                DropdownButton::new(button(&button_styles::Plain).size(s))
                    .show(ui, caret_menu)
                    .response
                    .rect
            },
            "Save",
        )
        .across(Unchecked("a plain button has no padding")),
        control(
            "DropdownButton primary",
            |ui, s| {
                DropdownButton::new(Button::primary("Open").size(s))
                    .show(ui, caret_menu)
                    .response
                    .rect
            },
            "Open",
        )
        .across(LabelThenIcon),
        control(
            "DropdownButton split",
            |ui, s| {
                let shown = DropdownButton::split(Button::new("Open").size(s)).show(ui, caret_menu);
                shown.response.rect.union(shown.caret.rect)
            },
            "Open",
        )
        .across(Unchecked(
            "split by a line, its caret is a square of its own",
        )),
        control(
            "DropdownButton split ghost",
            |ui, s| {
                let shown = DropdownButton::split(button(&button_styles::Ghost).size(s))
                    .show(ui, caret_menu);
                shown.response.rect.union(shown.caret.rect)
            },
            "Save",
        )
        .across(LabelThenIcon),
        control(
            "DropdownButton split primary",
            |ui, s| {
                let shown =
                    DropdownButton::split(Button::primary("Open").size(s)).show(ui, caret_menu);
                shown.response.rect.union(shown.caret.rect)
            },
            "Open",
        )
        .across(Unchecked(
            "split by a line, its caret is a square of its own",
        )),
        control(
            "ButtonGroup",
            |ui, s| {
                ui.add(
                    ButtonGroup::new()
                        .size(s)
                        .button(Button::new("Left"))
                        .button(Button::new("Right")),
                )
                .rect
            },
            "Left",
        )
        .across(Unchecked("two labels")),
        control(
            "Toggle button",
            |ui, s| {
                let mut on = false;
                ui.add(
                    Toggle::new(&mut on, "Bold")
                        .style(&toggle_styles::Button)
                        .size(s),
                )
                .rect
            },
            "Bold",
        ),
        control(
            "Toggle outline button",
            |ui, s| {
                let mut on = true;
                ui.add(
                    Toggle::new(&mut on, "Bold")
                        .style(&toggle_styles::OutlineButton)
                        .size(s),
                )
                .rect
            },
            "Bold",
        ),
        control(
            "Picker segmented",
            |ui, s| {
                let mut value = 0;
                ui.add(
                    Picker::new("segmented", &mut value)
                        .items([(0, "Day"), (1, "Week")])
                        .style(&picker_styles::Segmented)
                        .size(s),
                )
                .rect
            },
            "Week",
        )
        .across(Unchecked("two segments")),
        control(
            "Picker menu",
            |ui, s| {
                let mut value = 0;
                ui.add(
                    Picker::new("menu", &mut value)
                        .items([(0, "Day"), (1, "Week")])
                        .style(&picker_styles::Menu)
                        .size(s),
                )
                .rect
            },
            "Day",
        )
        .across(Unchecked(
            "a field: its text starts at its padding, its chevron sits at the end",
        )),
        control(
            "Input",
            |ui, s| {
                let mut text = String::new();
                Input::new(&mut text)
                    .placeholder("Name")
                    .width(160.0)
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Name",
        )
        .across(Unchecked("a field's text starts at its padding")),
        control(
            "NumberInput",
            |ui, s| {
                let mut value = 12_u32;
                ui.add(NumberInput::new(&mut value).width(120.0).size(s))
                    .rect
            },
            "12",
        )
        .across(Unchecked("a field's text starts at its padding")),
        control(
            "Combobox",
            |ui, s| {
                let mut value: Option<u8> = None;
                ui.add(
                    Combobox::new("combobox", &mut value)
                        .placeholder("Pick one")
                        .items([(1, "One")])
                        .width(160.0)
                        .size(s),
                )
                .rect
            },
            "Pick one",
        )
        .across(Unchecked("a field's text starts at its padding")),
        control(
            "DatePicker",
            |ui, s| {
                let mut date = None;
                ui.add(
                    DatePicker::new(&mut date)
                        .placeholder("Pick a date")
                        .width(180.0)
                        .size(s),
                )
                .rect
            },
            "Pick a date",
        )
        .across(Unchecked("a field's text starts at its padding")),
        control(
            "TimeField",
            |ui, s| {
                let mut time = Time::new(7, 30, 0).unwrap_or_else(|| unreachable!("a valid time"));
                ui.add(TimeField::new(&mut time).size(s)).rect
            },
            "30",
        )
        .across(Unchecked("a field's text starts at its padding")),
        control(
            "OtpInput",
            |ui, s| {
                let mut code = "12".to_owned();
                ui.add(OtpInput::new(&mut code, 4).size(s)).rect
            },
            "1",
        )
        .across(Unchecked("its cells centre their digits")),
        control(
            "TabBar",
            |ui, s| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("One"))
                    .tab(Tab::new("Two"))
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Two",
        )
        .across(Unchecked("several tabs")),
        control(
            "TabBar outline",
            |ui, s| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("One"))
                    .tab(Tab::new("Two"))
                    .style(&tab_bar_styles::Outline)
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Two",
        )
        .across(Unchecked("several tabs")),
        control(
            "TabBar pill",
            |ui, s| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("One"))
                    .tab(Tab::new("Two"))
                    .style(&tab_bar_styles::Pill)
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Two",
        )
        .across(Unchecked("several tabs")),
        control(
            "TabBar segmented",
            |ui, s| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("One"))
                    .tab(Tab::new("Two"))
                    .style(&tab_bar_styles::Segmented)
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Two",
        )
        .across(Unchecked("several tabs")),
        control(
            "TabBar underline",
            |ui, s| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("One"))
                    .tab(Tab::new("Two"))
                    .style(&tab_bar_styles::Underline)
                    .size(s)
                    .show(ui)
                    .response
                    .rect
            },
            "Two",
        )
        .height(Height::Own(
            "a page's navigation strip, with room under its labels for the line",
        ))
        .across(Unchecked("several tabs")),
        control(
            "Tag",
            |ui, s| ui.add(Tag::new("Draft").size(s)).rect,
            "Draft",
        )
        .height(Height::Own(
            "a tag sits in a line of text, smaller than a control",
        )),
    ]
}

/// Whether two paddings around a label agree to within a pixel at 1x:
/// a label is a fractional number of points wide and egui puts it on a
/// whole pixel, so the fraction lands on one side.
fn within_a_pixel(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

/// The icon boxes of the marks painted inside `area`: each mark's ink,
/// grown to a square of `icon` points about its middle, as the glyphs are
/// drawn centred in their boxes.
fn icon_boxes(frame: &Frame, area: Rect, icon: f32) -> Vec<Rect> {
    frame
        .marks_in(area)
        .into_iter()
        // Not a key's face or lip: only what fits an icon's box.
        .filter(|ink| ink.width() <= icon + 1.0 && ink.height() <= icon + 1.0)
        .map(|ink| Rect::from_center_size(ink.center(), egui::Vec2::splat(icon)))
        .collect()
}

#[test]
fn every_control_is_the_looks_height_with_its_label_centred() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        let controls_sizes = look.shape().controls;
        for size in SIZES {
            for control in controls() {
                let (rect, frame) = draw(&look, 1.0, |ui| (control.show)(ui, size));
                let what = || format!("{} in {look_name} at {size:?}", control.name);
                let expected = controls_sizes.heights[size];
                checks += 1;
                if matches!(control.height, Height::Control)
                    && !excepted(control.name, look_name, Check::Height)
                {
                    failures.check(near(rect.height(), expected), || {
                        format!(
                            "{}: {} tall, the look's control is {expected}",
                            what(),
                            rect.height()
                        )
                    });
                }
                let Some(label) = control.label else { continue };
                let Some(text) = frame.text(label) else {
                    failures.check(false, || format!("{}: no text {label:?} painted", what()));
                    continue;
                };
                let centre = frame.cap_centre(text);
                let middle = rect.center().y - key_lift(look_name, control.name, size);
                checks += 1;
                failures.check(
                    near(centre, middle) || excepted(control.name, look_name, Check::Centre),
                    || {
                        format!(
                            "{}: capitals centred at {centre:.2}, the control's middle is {middle:.2} ({:+.2})",
                            what(),
                            centre - middle
                        )
                    },
                );
                let text_rect = frame.text_rect(text);
                match control.across {
                    Across::Centred => {
                        let (left, right) = (
                            text_rect.left() - rect.left(),
                            rect.right() - text_rect.right(),
                        );
                        checks += 1;
                        failures.check(within_a_pixel(left, right), || {
                            format!("{}: {left:.2} before its label, {right:.2} after", what())
                        });
                    }
                    Across::LabelThenIcon => {
                        let icon = controls_sizes.icon_sizes[size];
                        let area =
                            Rect::from_x_y_ranges(text_rect.right()..=rect.right(), rect.y_range());
                        let Some(icon_box) = icon_boxes(&frame, area, icon)
                            .into_iter()
                            .max_by(|a, b| a.right().total_cmp(&b.right()))
                        else {
                            failures
                                .check(false, || format!("{}: no icon after its label", what()));
                            continue;
                        };
                        let (left, right) = (
                            text_rect.left() - rect.left(),
                            rect.right() - icon_box.right(),
                        );
                        checks += 1;
                        failures.check(within_a_pixel(left, right), || {
                            format!(
                                "{}: {left:.2} before its label, {right:.2} after its icon",
                                what()
                            )
                        });
                    }
                    Across::Unchecked(_) => {}
                }
            }
        }
    }
    eprintln!("controls: {checks} checks");
    failures.finish("control");
}

/// An icon that paints exactly its box, so a test reads the box back.
fn marker(painter: &egui::Painter, rect: Rect, color: egui::Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ],
        color,
        egui::Stroke::NONE,
    ));
}

/// An image icon: a mesh exactly its box.
fn image() -> egui::Image<'static> {
    egui::Image::from_texture(egui::load::SizedTexture::new(
        egui::TextureId::default(),
        egui::vec2(16.0, 16.0),
    ))
}

/// Where the gap between an icon and a label is measured.
#[derive(Clone, Copy)]
enum Gap {
    /// The icon, then the label.
    IconLabel,
    /// The label, then the icon (a chevron).
    LabelIcon,
}

/// One control with an icon and a label.
pub(super) struct WithIcon {
    pub(super) name: &'static str,
    pub(super) show: fn(&mut Ui, Size) -> Rect,
    gap: Gap,
}

const fn with_icon(name: &'static str, gap: Gap, show: fn(&mut Ui, Size) -> Rect) -> WithIcon {
    WithIcon { name, show, gap }
}

fn split(button: Button<'static>, ui: &mut Ui) -> Rect {
    let shown = DropdownButton::split(button).show(ui, caret_menu);
    shown.response.rect.union(shown.caret.rect)
}

/// Every control that puts an icon beside a label.
pub(super) fn with_icons() -> Vec<WithIcon> {
    use Gap::{IconLabel, LabelIcon};
    vec![
        with_icon("Button icon", IconLabel, |ui, s| {
            ui.add(Button::new("Save").glyph(marker, false).size(s))
                .rect
        }),
        with_icon("Button image", IconLabel, |ui, s| {
            ui.add(Button::new("Save").icon(image()).size(s)).rect
        }),
        with_icon("Button trailing icon", LabelIcon, |ui, s| {
            ui.add(Button::new("Save").glyph(marker, true).size(s)).rect
        }),
        with_icon("Button ghost icon", IconLabel, |ui, s| {
            ui.add(button(&button_styles::Ghost).glyph(marker, false).size(s))
                .rect
        }),
        with_icon("DropdownButton", LabelIcon, |ui, s| {
            DropdownButton::new(Button::new("Save").size(s))
                .show(ui, caret_menu)
                .response
                .rect
        }),
        with_icon("DropdownButton ghost", LabelIcon, |ui, s| {
            DropdownButton::new(button(&button_styles::Ghost).size(s))
                .show(ui, caret_menu)
                .response
                .rect
        }),
        with_icon("DropdownButton plain", LabelIcon, |ui, s| {
            DropdownButton::new(button(&button_styles::Plain).size(s))
                .show(ui, caret_menu)
                .response
                .rect
        }),
        with_icon("DropdownButton primary", LabelIcon, |ui, s| {
            DropdownButton::new(Button::primary("Save").size(s))
                .show(ui, caret_menu)
                .response
                .rect
        }),
        with_icon("DropdownButton split ghost", LabelIcon, |ui, s| {
            split(button(&button_styles::Ghost).size(s), ui)
        }),
        with_icon("DropdownButton split plain", LabelIcon, |ui, s| {
            split(button(&button_styles::Plain).size(s), ui)
        }),
        with_icon("Toggle button icon", IconLabel, |ui, s| {
            let mut on = false;
            ui.add(
                Toggle::new(&mut on, "Save")
                    .icon(image())
                    .style(&toggle_styles::Button)
                    .size(s),
            )
            .rect
        }),
        with_icon("Picker segmented icon", IconLabel, |ui, s| {
            let mut value = 0;
            ui.add(
                Picker::new("icons", &mut value)
                    .entry(crate::PickerOption::new(0, "Save").icon(image()))
                    .style(&picker_styles::Segmented)
                    .size(s),
            )
            .rect
        }),
    ]
}

#[test]
fn icons_sit_the_looks_gap_from_their_labels() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        let controls = look.shape().controls;
        for size in SIZES {
            let (gap, icon) = (controls.gaps[size], controls.icon_sizes[size]);
            for control in with_icons() {
                let (rect, frame) = draw(&look, 1.0, |ui| (control.show)(ui, size));
                let what = || format!("{} in {look_name} at {size:?}", control.name);
                let Some(text) = frame.text("Save") else {
                    failures.check(false, || format!("{}: no label", what()));
                    continue;
                };
                let label = frame.text_rect(text);
                let Some(icon_box) = icon_boxes(&frame, rect, icon).into_iter().next() else {
                    failures.check(false, || format!("{}: no icon", what()));
                    continue;
                };
                let measured = match control.gap {
                    Gap::IconLabel => label.left() - icon_box.right(),
                    Gap::LabelIcon => icon_box.left() - label.right(),
                };
                checks += 1;
                // The label's ink lands on a whole pixel: within one.
                failures.check((measured - gap).abs() < 1.0, || {
                    format!(
                        "{}: {measured:.2} between icon and label, the look's gap is {gap}",
                        what()
                    )
                });
                let middle = rect.center().y - key_lift(look_name, control.name, size);
                checks += 1;
                failures.check(near(icon_box.center().y, middle), || {
                    format!(
                        "{}: icon centred at {:.2}, the control's middle is {middle:.2}",
                        what(),
                        icon_box.center().y,
                    )
                });
            }
        }
    }
    eprintln!("icons: {checks} checks");
    failures.finish("icon gap");
}

#[test]
fn icon_only_buttons_are_square() {
    let mut failures = Failures::default();
    let styles: [(&str, &'static (dyn crate::ButtonStyle + 'static)); 5] = [
        ("standard", &button_styles::Standard),
        ("outline", &button_styles::Outline),
        ("ghost", &button_styles::Ghost),
        ("link", &button_styles::Link),
        ("plain", &button_styles::Plain),
    ];
    for (look_name, look) in LOOKS {
        let look = look();
        for size in SIZES {
            let height = look.shape().controls.heights[size];
            for (style_name, style) in styles {
                let (rect, _) = draw(&look, 1.0, |ui| {
                    ui.add(Button::icon_only(image()).style(style).size(size))
                        .rect
                });
                failures.check(rect.width() == height && rect.height() == height, || {
                    format!(
                        "Button::icon_only {style_name} in {look_name} at {size:?}: {} by {}, not {height} square",
                        rect.width(),
                        rect.height()
                    )
                });
            }
            for (style_name, style) in [
                (
                    "button",
                    &toggle_styles::Button as &'static (dyn crate::ToggleStyle + 'static),
                ),
                ("outline button", &toggle_styles::OutlineButton),
            ] {
                let (rect, _) = draw(&look, 1.0, |ui| {
                    let mut on = false;
                    ui.add(
                        Toggle::icon_only(&mut on, image(), "Bold")
                            .style(style)
                            .size(size),
                    )
                    .rect
                });
                failures.check(rect.width() == height && rect.height() == height, || {
                    format!(
                        "Toggle::icon_only {style_name} in {look_name} at {size:?}: {} by {}, not {height} square",
                        rect.width(),
                        rect.height()
                    )
                });
            }
        }
    }
    failures.finish("square icon button");
}

/// One control of a mixed row: its name and the text it shows.
type RowControl = (&'static str, &'static str, fn(&mut Ui, Size) -> Rect);

/// A row people build: a button, a dropdown button, a field, a picker and
/// a toggle button, side by side.
fn mixed_row() -> Vec<RowControl> {
    vec![
        ("Button", "Save", |ui, s| {
            ui.add(Button::new("Save").size(s)).rect
        }),
        ("DropdownButton", "Open", |ui, s| {
            DropdownButton::new(Button::new("Open").size(s))
                .show(ui, caret_menu)
                .response
                .rect
        }),
        ("DropdownButton split ghost", "Next", |ui, s| {
            split(Button::new("Next").style(&button_styles::Ghost).size(s), ui)
        }),
        ("Input", "Search", |ui, s| {
            let mut text = String::new();
            Input::new(&mut text)
                .placeholder("Search")
                .width(90.0)
                .size(s)
                .show(ui)
                .response
                .rect
        }),
        ("Picker menu", "Day", |ui, s| {
            let mut value = 0;
            ui.add(
                Picker::new("row-menu", &mut value)
                    .items([(0, "Day"), (1, "Week")])
                    .style(&picker_styles::Menu)
                    .size(s),
            )
            .rect
        }),
        ("Picker segmented", "List", |ui, s| {
            let mut value = 0;
            ui.add(
                Picker::new("row-segments", &mut value)
                    .items([(0, "List"), (1, "Grid")])
                    .style(&picker_styles::Segmented)
                    .size(s),
            )
            .rect
        }),
        ("Toggle outline button", "Bold", |ui, s| {
            let mut on = false;
            ui.add(
                Toggle::new(&mut on, "Bold")
                    .style(&toggle_styles::OutlineButton)
                    .size(s),
            )
            .rect
        }),
        ("NumberInput", "12", |ui, s| {
            let mut value = 12_u32;
            ui.add(NumberInput::new(&mut value).width(70.0).size(s))
                .rect
        }),
        ("Combobox", "Pick", |ui, s| {
            let mut value: Option<u8> = None;
            ui.add(
                Combobox::new("row-combobox", &mut value)
                    .placeholder("Pick")
                    .items([(1, "One")])
                    .width(90.0)
                    .size(s),
            )
            .rect
        }),
    ]
}

#[test]
fn controls_side_by_side_line_up() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        for size in SIZES {
            for ppp in [1.0, 2.0] {
                let (rects, frame) = draw(&look, ppp, |ui| {
                    ui.horizontal(|ui| {
                        mixed_row()
                            .into_iter()
                            .map(|(_, _, show)| show(ui, size))
                            .collect::<Vec<_>>()
                    })
                    .inner
                });
                let row = mixed_row();
                let first = rects[0];
                let mut baselines = Vec::new();
                for ((name, label, _), rect) in row.iter().zip(&rects) {
                    let what = || format!("{name} in a row in {look_name} at {size:?}, {ppp}x");
                    checks += 1;
                    failures.check(
                        near(rect.top(), first.top()) && near(rect.bottom(), first.bottom()),
                        || {
                            format!(
                                "{}: spans {:.1}..{:.1}, the row's button {:.1}..{:.1}",
                                what(),
                                rect.top(),
                                rect.bottom(),
                                first.top(),
                                first.bottom()
                            )
                        },
                    );
                    let Some(text) = frame.text(label) else {
                        failures.check(false, || format!("{}: no text {label:?}", what()));
                        continue;
                    };
                    let centre = frame.cap_centre(text) + key_lift(look_name, name, size);
                    baselines.push((*name, centre));
                }
                let (_, reference) = baselines[0];
                for (name, centre) in &baselines {
                    checks += 1;
                    failures.check(near(*centre, reference), || {
                        format!(
                            "{name} in a row in {look_name} at {size:?}, {ppp}x: capitals at {centre:.2}, the button's at {reference:.2}"
                        )
                    });
                }
            }
        }
    }
    eprintln!("rows of controls: {checks} checks");
    failures.finish("row alignment");
}

/// An underlined tab bar's line sits under its labels as shadcn's does,
/// about ten points below their baseline, in every look, the bar as tall
/// as the look's control: a taller bar leaves the line adrift from the
/// tab it marks.
#[test]
fn an_underline_sits_close_under_its_tabs_labels() {
    let mut failures = Failures::default();
    let mut gaps = Vec::new();
    for (look_name, look) in LOOKS {
        let look = look();
        for ppp in [1.0, 2.0] {
            let (bar, frame) = draw(&look, ppp, |ui| {
                let mut selected = 0;
                TabBar::new("tabs", &mut selected)
                    .tab(Tab::new("Issues"))
                    .tab(Tab::new("Milestones"))
                    .style(&tab_bar_styles::Underline)
                    .size(Size::Medium)
                    .show(ui)
                    .response
                    .rect
            });
            let what = format!("{look_name}, {ppp}x");
            let Some(text) = frame.text("Issues") else {
                failures.check(false, || format!("{what}: no label"));
                continue;
            };
            let row = &text.galley.rows[0];
            let baseline = (text.pos.y * ppp).round() / ppp + row.pos.y + row.glyphs[0].pos.y;
            // The line: the two-point bar under the chosen tab.
            let line = frame.shapes.iter().find_map(|shape| match shape {
                egui::Shape::Rect(rect)
                    if rect.fill.a() == 255
                        && (rect.rect.height() - 2.0).abs() < 0.01
                        && rect.rect.top() > baseline
                        && bar.contains_rect(rect.rect) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            });
            let Some(line) = line else {
                failures.check(false, || format!("{what}: no line under the label"));
                continue;
            };
            let gap = line.top() - baseline;
            gaps.push(format!("{what}: {gap:.2}"));
            // Within half a pixel either way of ten to eleven points: where
            // egui puts the label's pixel row moves it by half a point at 2x.
            failures.check((9.0..=12.0).contains(&gap), || {
                format!("{what}: the line is {gap:.2} points under the baseline")
            });
            // shadcn's own table sets its height; every other look's bar is
            // exactly its control height, on whole points.
            if look_name != "shadcn" {
                let control = look.shape().controls.heights[Size::Medium];
                failures.check(bar.height() == control, || {
                    format!(
                        "{what}: the bar is {} points tall, a control {control}",
                        bar.height()
                    )
                });
            }
        }
    }
    eprintln!("underline gaps: {gaps:?}");
    failures.finish("underline gap");
}
