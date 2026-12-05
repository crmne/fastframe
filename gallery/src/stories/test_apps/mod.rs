//! Test apps: made-up full-window apps that put fastframe-ui's components
//! together as real applications do, on synthetic content, to see how they
//! sit beside each other: the padding inside panels, the gaps between
//! groups, the rhythm of toolbars and sidebars, the text of neighbouring
//! controls on one line.
//!
//! Each app is drawn with fastframe-ui's public API only, as an app would
//! draw it, and records its rows, stacks and panels in a [`Probe`]; the
//! spacing checks (`rules`) lay every app out headless in every look and
//! hold those records to the look's tokens. They are not part of
//! fastframe-ui's API and stay off the docs site.

use eframe::egui;
use fastframe_ui::tokens;

use super::Story;

mod admin;
#[cfg(test)]
mod buttons;
mod chat;
mod code;
#[cfg(test)]
mod harness;
mod mail;
mod music;
mod notes;
pub(crate) mod probe;
#[cfg(test)]
mod raster;
#[cfg(test)]
mod rules;
mod settings;
#[cfg(test)]
mod sheets;
mod tracker;

pub(crate) use probe::Probe;

/// A test app: its name, and how to draw one frame of it.
#[cfg_attr(not(test), allow(dead_code, reason = "read by the spacing checks"))]
pub(crate) struct TestApp {
    pub(crate) name: &'static str,
    pub(crate) slug: &'static str,
    /// A text the checks and contact sheets click once the app has
    /// settled, to open what the app keeps in its components' own state
    /// (a settings page, say), or `None`.
    pub(crate) click: Option<&'static str>,
    pub(crate) draw: fn(&mut egui::Ui, &mut State, &mut Probe),
}

/// Every test app, in the gallery's order, with the states the checks
/// and contact sheets also draw (a dialog, a palette, a popover open).
pub(crate) const APPS: &[TestApp] = &[
    mail::APP,
    mail::ACCOUNTS,
    settings::APP,
    settings::ACCOUNT,
    music::APP,
    music::LIBRARIES,
    tracker::APP,
    tracker::DIALOG,
    tracker::PALETTE,
    code::APP,
    chat::APP,
    chat::POPOVER,
    admin::APP,
    admin::CONFIRM,
    admin::EDIT,
    notes::APP,
    notes::RAIL,
    notes::SHARE,
];

/// The apps as gallery stories.
pub(crate) const STORIES: &[Story] = &[
    mail::STORY,
    settings::STORY,
    music::STORY,
    tracker::STORY,
    code::STORY,
    chat::STORY,
    admin::STORY,
    notes::STORY,
];

/// What the apps hold between frames.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) mail: mail::State,
    pub(crate) settings: settings::State,
    pub(crate) music: music::State,
    pub(crate) tracker: tracker::State,
    pub(crate) code: code::State,
    pub(crate) chat: chat::State,
    pub(crate) admin: admin::State,
    pub(crate) notes: notes::State,
}

/// The size of an app's window in the gallery and in the checks, in
/// points.
pub(crate) const WINDOW: egui::Vec2 = egui::vec2(1040.0, 680.0);

/// Draws `app` in a window-sized frame in the gallery, as a window of its
/// own would show it.
pub(crate) fn window(ui: &mut egui::Ui, state: &mut super::State, app: &TestApp) {
    let theme = tokens(ui.ctx());
    let width = ui.available_width().max(720.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, WINDOW.y), egui::Sense::hover());
    draw_in(ui, rect, state, app);
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, theme.border),
        egui::StrokeKind::Outside,
    );
}

/// The test app shown as the story `slug`, if it is one.
pub(crate) fn app_for(slug: &str) -> Option<&'static TestApp> {
    APPS.iter().find(|app| app.slug == slug)
}

/// Draws `app` filling `ui` as its whole window, as the documentation
/// embeds it: no margin, border or scroll bar round it. A frame smaller
/// than the app's window scrolls it instead, so nothing is squeezed.
/// Returns where it drew the app.
pub(crate) fn fill(ui: &mut egui::Ui, state: &mut super::State, app: &TestApp) -> egui::Rect {
    let available = ui.available_rect_before_wrap();
    if available.width() >= WINDOW.x && available.height() >= WINDOW.y {
        ui.allocate_rect(available, egui::Sense::hover());
        draw_in(ui, available, state, app);
        return available;
    }
    egui::ScrollArea::both()
        .auto_shrink(false)
        .show(ui, |ui| {
            let size = WINDOW.max(available.size());
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            draw_in(ui, rect, state, app);
            rect
        })
        .inner
}

/// Paints the window's background over `rect` and draws `app` in it.
fn draw_in(ui: &mut egui::Ui, rect: egui::Rect, state: &mut super::State, app: &TestApp) {
    let theme = tokens(ui.ctx());
    ui.painter().rect_filled(rect, 0.0, theme.background);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(app.slug)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    (app.draw)(&mut child, &mut state.test_apps, &mut Probe::default());
}

/// The look's content inset: its text line, how far a panel's text (a
/// composer, a pane's header) sits in from the pane's sides.
pub(crate) fn inset(ui: &egui::Ui) -> f32 {
    tokens(ui.ctx()).shape.metrics.content_inset
}

/// The look's page inset: how far a page's content (a detail pane, a
/// list of songs or issues) sits in from the pane's edges.
pub(crate) fn page_inset(ui: &egui::Ui) -> f32 {
    tokens(ui.ctx()).shape.metrics.page_inset
}

/// A panel's content inside `padding` (across, then down), recorded as
/// a panel of `role`. Everything inside is laid out top to bottom.
pub(crate) fn padded<R>(
    ui: &mut egui::Ui,
    probe: &mut Probe,
    role: &'static str,
    padding: egui::Vec2,
    add: impl FnOnce(&mut egui::Ui, &mut Probe) -> R,
) -> R {
    let outer = ui.available_rect_before_wrap();
    let inner_rect = outer.shrink2(padding);
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let result = add(&mut inner, probe);
    let content = inner.min_rect();
    probe.inset(role, outer, content);
    ui.allocate_rect(
        egui::Rect::from_min_max(outer.min, content.max + padding),
        egui::Sense::hover(),
    );
    result
}

/// One test app alone in its own window: `cargo run -p fastframe-gallery
/// -- app mail`. See the gallery's README for the flags.
#[cfg_attr(
    target_arch = "wasm32",
    allow(dead_code, reason = "the browser build opens the whole gallery")
)]
pub(crate) struct Standalone {
    app: &'static TestApp,
    state: State,
}

#[cfg_attr(
    target_arch = "wasm32",
    allow(dead_code, reason = "the browser build opens the whole gallery")
)]
impl Standalone {
    /// The app whose slug, less its `test-` prefix, is `name`.
    pub(crate) fn named(name: &str) -> Option<Self> {
        APPS.iter()
            .find(|app| app.slug.trim_start_matches("test-") == name)
            .map(|app| Self {
                app,
                state: State::default(),
            })
    }

    /// The names `named` takes.
    pub(crate) fn names() -> Vec<&'static str> {
        APPS.iter()
            .map(|app| app.slug.trim_start_matches("test-"))
            .collect()
    }
}

impl eframe::App for Standalone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame = egui::Frame::new().fill(tokens(ui.ctx()).background);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            (self.app.draw)(ui, &mut self.state, &mut Probe::default());
        });
    }
}

/// Lays `add` out left to right with every item centred on one line, as
/// a row of mixed items (an avatar, two lines of text, a time) needs.
///
/// egui centres each item of [`egui::Ui::horizontal`] on the row's height
/// so far, so an item drawn before a taller one sits high, and a
/// right-to-left part of the row takes the whole height it was offered.
/// The row takes its tallest item's height from the frame before and draws
/// a frame again when that changed. fastframe-ui has the same fix inside
/// (its toolbar, settings rows and pickers use it) but no public row that
/// centres its items, so each app writes this.
pub(crate) fn centred_row<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let id = ui.next_auto_id().with("test-app-row");
    let last: Option<f32> = ui.data(|data| data.get_temp(id));
    let width = ui.available_size_before_wrap().x;
    let shown = ui.allocate_ui_with_layout(
        egui::vec2(width, last.unwrap_or(0.0)),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            if let Some(height) = last {
                ui.set_min_height(height);
            }
            add(ui)
        },
    );
    let tallest = shown.response.rect.height();
    if last.is_none_or(|last| (last - tallest).abs() > 0.25) {
        ui.data_mut(|data| data.insert_temp(id, tallest));
        ui.ctx().request_discard("test app row height changed");
        ui.ctx().request_repaint();
    }
    shown
}

/// Stacks `add` top to bottom as one item of a row, centred on the row's
/// line: [`egui::Ui::vertical`] in a row starts at the row's top, so two
/// lines of text beside an avatar sit high. The stack takes the size it
/// took on the frame before.
pub(crate) fn centred_stack<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let id = ui.next_auto_id().with("test-app-stack");
    let last: Option<egui::Vec2> = ui.data(|data| data.get_temp(id));
    // As wide as the row has left, so text wraps only where it must; as
    // tall as the frame before, so the row centres it.
    let desired = egui::vec2(
        ui.available_size_before_wrap().x,
        last.map_or(0.0, |last| last.y),
    );
    let shown = ui.allocate_ui_with_layout(desired, egui::Layout::top_down(egui::Align::Min), add);
    let size = shown.response.rect.size();
    if last.is_none_or(|last| (last - size).length() > 0.25) {
        ui.data_mut(|data| data.insert_temp(id, size));
        ui.ctx().request_discard("test app stack size changed");
        ui.ctx().request_repaint();
    }
    shown
}

#[cfg(test)]
mod fill_tests {
    use eframe::egui;

    use super::{STORIES, WINDOW, app_for, fill};

    /// Where [`fill`] drew each test app story in a frame of `size`, drawn
    /// as the gallery draws a story alone: in a panel with no margin.
    fn drawn_in(size: egui::Vec2) -> Vec<(&'static str, egui::Rect)> {
        STORIES
            .iter()
            .map(|story| {
                let app = app_for(story.slug).expect("every test app story is a test app");
                let ctx = egui::Context::default();
                let mut state = crate::stories::State::default();
                let mut drawn = egui::Rect::NOTHING;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ui, |ui| drawn = fill(ui, &mut state, app));
                });
                output.textures_delta.clear();
                (story.slug, drawn)
            })
            .collect()
    }

    #[test]
    fn a_test_app_alone_fills_its_frame() {
        // The size of the home page's demo frame.
        let frame = egui::vec2(1104.0, 704.0);
        for (slug, drawn) in drawn_in(frame) {
            assert_eq!(
                drawn,
                egui::Rect::from_min_size(egui::Pos2::ZERO, frame),
                "{slug}"
            );
        }
    }

    #[test]
    fn a_frame_smaller_than_the_window_scrolls_the_app_unsqueezed() {
        for (slug, drawn) in drawn_in(egui::vec2(800.0, 600.0)) {
            assert_eq!(drawn.size(), WINDOW, "{slug}");
        }
    }
}
