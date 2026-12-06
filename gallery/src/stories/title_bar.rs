use eframe::egui;
use fastframe_ui::{Badge, Button, TitleBar, tokens};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Title bar",
    slug: "title-bar",
    description: "A window's themed title bar, 34 points tall: the title on the left and actions on the right. Pair it with fastframe-titlebar to drag the window and draw its buttons.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    notifications: usize,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.title_bar;

    section(ui, "Window", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(720.0);
            // docs:begin window
            TitleBar::new()
                .title("fastframe gallery")
                .leading(12.0)
                .show(ui, |bar| {
                    bar.right(|ui| {
                        ui.add(Button::ghost("Docs").small());
                        let bell = glyph(ui.ctx(), "bell");
                        Badge::new().count(state.notifications).show(ui, |ui| {
                            let button = ui.add(
                                Button::icon_only(bell)
                                    .small()
                                    .style(&fastframe_ui::button_styles::Ghost),
                            );
                            if button.clicked() {
                                state.notifications += 1;
                            }
                            button
                        });
                    });
                });
            // docs:end
        });
    });

    section(ui, "With fastframe-titlebar", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(720.0);
            ui.label(
                egui::RichText::new(
                    "fastframe-titlebar moves the window and draws its buttons; the title bar \
                     leaves their room. Here the room on the right is a stand-in for the \
                     caption buttons.",
                )
                .color(tokens(ui.ctx()).muted_foreground),
            );
            ui.add_space(8.0);
            // docs:begin titlebar
            // In an app:
            // let height = tokens(ui.ctx()).shape.metrics.title_bar.height;
            // let room = fastframe_titlebar::footprint(ui.ctx(), height);
            let (left, right) = (12.0, 108.0); // room.left, room.right
            let shown = TitleBar::new()
                .title("Untitled")
                .leading(left)
                .trailing(right)
                // .under_content(|ui, rect| fastframe_titlebar::drag(ui, rect))
                .show(ui, |bar| {
                    bar.center(|ui| {
                        ui.label("Draft");
                    });
                    bar.right(|ui| {
                        ui.add(Button::primary("Share").small());
                    });
                    bar.rect()
                });
            // fastframe_titlebar::controls(ui, &style, &labels);
            // docs:end
            let caption = egui::Rect::from_min_max(
                egui::pos2(shown.inner.right() - right, shown.inner.top()),
                shown.inner.right_bottom(),
            );
            // Stand-ins for the caption buttons: minimise, maximise, close.
            let ink = egui::Stroke::new(1.0, tokens(ui.ctx()).muted_foreground);
            let painter = ui.painter();
            for (n, x) in [-36.0_f32, 0.0, 36.0].into_iter().enumerate() {
                let c = caption.center() + egui::vec2(x, 0.0);
                let r = egui::Rect::from_center_size(c, egui::vec2(10.0, 10.0));
                match n {
                    0 => {
                        painter.hline(r.x_range(), c.y, ink);
                    }
                    1 => {
                        painter.rect_stroke(r, 0.0, ink, egui::StrokeKind::Inside);
                    }
                    _ => {
                        painter.line_segment([r.left_top(), r.right_bottom()], ink);
                        painter.line_segment([r.right_top(), r.left_bottom()], ink);
                    }
                }
            }
        });
    });

    section(ui, "Centred title", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(720.0);
            // docs:begin centred
            TitleBar::new().borderless().show(ui, |bar| {
                bar.left(|ui| {
                    ui.add(Button::ghost("Back").small());
                });
                bar.center(|ui| {
                    ui.strong("Settings");
                });
                bar.right(|ui| {
                    ui.add(Button::ghost("Done").small());
                });
            });
            // docs:end
        });
    });
}
