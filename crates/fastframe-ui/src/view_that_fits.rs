//! Several layouts of one thing, of which the first that fits the width is
//! drawn: SwiftUI's `ViewThatFits`.

use std::hash::{Hash, Hasher};

use egui::{Id, InnerResponse, Layout, Rect, TextWrapMode, Ui, UiBuilder, vec2};

/// How wide a candidate may grow while it is measured: wide enough for any
/// interface, finite so layouts stay well defined.
const UNBOUNDED: f32 = 100_000.0;

/// Draws the first of several layouts that fits the width available, or
/// the last when none does: SwiftUI's `ViewThatFits`. Give the layouts in
/// order of preference, widest first: a toolbar with labels, then with
/// icons only, then with its tools behind a menu.
///
/// One closure draws every layout, told which by its index, so the layouts
/// need no boxing:
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, ViewThatFits};
///
/// ViewThatFits::new(3).show(ui, |ui, layout| {
///     ui.horizontal(|ui| match layout {
///         0 => {
///             ui.add(Button::primary("Save changes"));
///             ui.add(Button::new("Discard"));
///         }
///         1 => {
///             ui.add(Button::primary("Save"));
///             ui.add(Button::new("Discard"));
///         }
///         _ => {
///             ui.add(Button::primary("✓"));
///             ui.add(Button::new("✕"));
///         }
///     });
/// });
/// # }
/// ```
///
/// Each layout is measured at its ideal width: in an invisible sizing pass
/// ([`Ui::is_sizing_pass`]) as wide as it likes, with text unwrapped. Like
/// egui's own widgets in a sizing pass, anything that would fill the width
/// (a spacer, a right-aligned group) should take its least there; a layout
/// that still fills it has no ideal width and never fits. Widths are
/// remembered between frames, so a layout is measured once, and only the
/// ones before the first that fits are ever measured: a steady frame draws
/// one layout and measures none. They are measured again when the scale
/// changes, or when [`key`](Self::key) does: give it whatever the layouts'
/// widths depend on, such as their text.
///
/// The chosen layout is drawn top to bottom in a scope of its own, so its
/// widgets keep their state while it stays chosen.
#[must_use = "draw it with `.show(ui, |ui, layout| ...)`"]
#[derive(Debug)]
pub struct ViewThatFits {
    count: usize,
    id_salt: Option<egui::IdSalt>,
    key: u64,
}

/// What [`ViewThatFits`] remembers between frames: each layout's ideal
/// width, NaN until measured, and the key they were measured under.
#[derive(Clone, Default)]
struct Widths {
    key: u64,
    widths: Vec<f32>,
}

impl ViewThatFits {
    /// A choice among `count` layouts, numbered from 0 in order of
    /// preference. At least one is drawn.
    pub fn new(count: usize) -> Self {
        Self {
            count: count.max(1),
            id_salt: None,
            key: 0,
        }
    }

    /// Names it, for when it moves between frames or there are several in
    /// one place. Without it the id follows its place in the parent.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Measures the layouts again whenever `key` changes: pass what their
    /// widths depend on, such as their labels or a count they show.
    pub fn key(mut self, key: impl Hash) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        self.key = hasher.finish();
        self
    }

    /// Draws the first layout that fits, calling `add` with the parent's
    /// `Ui` replaced by the layout's own and the layout's index. `add` is
    /// also called, invisibly, to measure the layouts not measured yet.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        mut add: impl FnMut(&mut Ui, usize) -> R,
    ) -> InnerResponse<R> {
        let id = match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.next_auto_id(),
        };
        let key = {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            self.key.hash(&mut hasher);
            ui.pixels_per_point().to_bits().hash(&mut hasher);
            hasher.finish()
        };
        let available = ui.available_width();
        let mut chosen = self.count - 1;
        // The last layout is drawn whether it fits or not, so it is never
        // measured.
        for index in 0..self.count - 1 {
            let known = ui.data_mut(|data| {
                let widths = data.get_temp_mut_or_default::<Widths>(id);
                if widths.key != key || widths.widths.len() != self.count {
                    widths.key = key;
                    widths.widths.clear();
                    widths.widths.resize(self.count, f32::NAN);
                }
                widths.widths[index]
            });
            let width = if known.is_nan() {
                let width = measure(ui, id, index, &mut add);
                ui.data_mut(|data| {
                    data.get_temp_mut_or_default::<Widths>(id).widths[index] = width;
                });
                width
            } else {
                known
            };
            if width <= available + 0.01 {
                chosen = index;
                break;
            }
        }
        ui.scope_builder(
            UiBuilder::new()
                .id_salt((id, chosen))
                .layout(Layout::top_down(egui::Align::Min)),
            |ui| add(ui, chosen),
        )
    }
}

/// The ideal width of layout `index`, from an invisible sizing pass in
/// which it may grow as wide as it likes and text does not wrap.
fn measure<R>(ui: &mut Ui, id: Id, index: usize, add: &mut impl FnMut(&mut Ui, usize) -> R) -> f32 {
    let mut style = (**ui.style()).clone();
    style.wrap_mode = Some(TextWrapMode::Extend);
    let rect = Rect::from_min_size(ui.cursor().min, vec2(UNBOUNDED, ui.available_height()));
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt((id, "measure", index))
            .max_rect(rect)
            .layout(Layout::top_down(egui::Align::Min))
            .style(style)
            .sizing_pass()
            .invisible(),
    );
    add(&mut child, index);
    child.min_rect().width()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one frame `width` points wide and returns the layout drawn and
    /// how many layouts were measured.
    fn frame(ctx: &egui::Context, width: f32, widths: [f32; 3]) -> (usize, usize) {
        let mut drawn = None;
        let mut measured = 0;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 400.0))),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        ViewThatFits::new(3).id_salt("test").show(ui, |ui, layout| {
                            if ui.is_sizing_pass() {
                                measured += 1;
                            } else {
                                drawn = Some(layout);
                            }
                            ui.allocate_exact_size(
                                vec2(widths[layout], 10.0),
                                egui::Sense::hover(),
                            );
                        });
                    });
            },
        );
        output.textures_delta.clear();
        (drawn.unwrap_or(usize::MAX), measured)
    }

    #[test]
    fn the_first_layout_that_fits_is_drawn() {
        let ctx = egui::Context::default();
        let widths = [300.0, 200.0, 100.0];
        assert_eq!(frame(&ctx, 400.0, widths).0, 0);
        assert_eq!(frame(&ctx, 250.0, widths).0, 1);
        assert_eq!(frame(&ctx, 150.0, widths).0, 2);
        // None fits: the last.
        assert_eq!(frame(&ctx, 50.0, widths).0, 2);
    }

    #[test]
    fn widths_are_measured_once_and_only_as_far_as_needed() {
        let ctx = egui::Context::default();
        let widths = [300.0, 200.0, 100.0];
        // Wide: only the first is measured.
        assert_eq!(frame(&ctx, 400.0, widths), (0, 1));
        assert_eq!(frame(&ctx, 400.0, widths), (0, 0));
        // Narrower: the second is measured, the first remembered.
        assert_eq!(frame(&ctx, 250.0, widths), (1, 1));
        assert_eq!(frame(&ctx, 150.0, widths), (2, 0));
        assert_eq!(frame(&ctx, 400.0, widths), (0, 0));
    }

    #[test]
    fn a_new_key_measures_again() {
        let ctx = egui::Context::default();
        let run = |key: u32| {
            let mut measured = 0;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ViewThatFits::new(2)
                    .id_salt("keyed")
                    .key(key)
                    .show(ui, |ui, _| {
                        if ui.is_sizing_pass() {
                            measured += 1;
                        }
                    });
            });
            output.textures_delta.clear();
            measured
        };
        assert_eq!(run(1), 1);
        assert_eq!(run(1), 0);
        assert_eq!(run(2), 1);
    }
}
