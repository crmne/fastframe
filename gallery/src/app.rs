//! The gallery window: a list of components, a theme picker, and the
//! chosen component's story.

use eframe::egui;
use fastframe_ui::{Look, Theme};

use crate::stories::{self, State, Story};

pub(crate) struct Gallery {
    /// The story shown, by index into [`stories::everything`].
    selected: usize,
    /// Showing one story alone, as the documentation embeds it.
    alone: bool,
    dark: bool,
    /// The chosen look, by index into [`LOOKS`].
    look: usize,
    /// The themes on offer: every built-in theme, then the bundled
    /// presets.
    themes: Vec<Theme>,
    /// The chosen theme, by index into `themes`, or `None` for the look's
    /// own.
    theme: Option<usize>,
    state: State,
    /// The story height last sent to the embedding page.
    #[cfg(target_arch = "wasm32")]
    posted_height: f32,
}

impl Gallery {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        story: Option<&str>,
        dark: Option<bool>,
        look: Option<&str>,
        theme: Option<&str>,
    ) -> Self {
        // Inter, as the apps draw with. The browser has no installed fonts to
        // fall back on, so the web build skips looking for them.
        let setup = fastframe_fonts::FontSetup::default()
            .system_fallbacks(cfg!(not(target_arch = "wasm32")));
        let fonts = setup.definitions();
        cc.egui_ctx.set_fonts(fonts);
        let found = story.and_then(|slug| {
            stories::everything()
                .iter()
                .position(|story| story.slug == slug)
        });
        let dark = dark.unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
        let look = look
            .and_then(|name| {
                LOOKS
                    .iter()
                    .position(|look| look.eq_ignore_ascii_case(name))
            })
            .unwrap_or(0);
        let themes: Vec<Theme> = Theme::built_in()
            .into_iter()
            .chain(fastframe_ui::presets::themes().iter().cloned())
            .collect();
        let theme = theme.and_then(|name| {
            themes
                .iter()
                .position(|theme| slug(&theme.name) == slug(name))
        });
        let gallery = Self {
            selected: found.unwrap_or(0),
            alone: found.is_some(),
            dark,
            look,
            themes,
            theme,
            state: State::default(),
            #[cfg(target_arch = "wasm32")]
            posted_height: 0.0,
        };
        gallery.set_look(&cc.egui_ctx);
        gallery
    }

    /// Draws the current look in the chosen appearance.
    fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(appearance(self.dark));
    }

    /// Sets the chosen look in the chosen theme on the context.
    fn set_look(&self, ctx: &egui::Context) {
        let theme = self.theme.and_then(|index| self.themes.get(index)).cloned();
        fastframe_ui::set_look(ctx, look_named(LOOKS[self.look], theme));
        self.apply(ctx);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("fastframe-ui")
                    .font(fastframe_fonts::Weight::SemiBold.font_id(16.0)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.appearance_button(ui);
                self.look_pickers(ui, None);
            });
        });
    }

    /// The top bar on a phone: the story picker and the appearance on one
    /// row, the look and the theme on the next, each row the screen's width.
    fn narrow_top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.appearance_button(ui);
                let width = ui.available_width();
                self.story_picker(ui, width);
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.look_pickers(ui, Some(half));
            });
        });
    }

    /// Light or Dark, for the other appearance.
    fn appearance_button(&mut self, ui: &mut egui::Ui) {
        let label = if self.dark { "Light" } else { "Dark" };
        if ui.add(fastframe_ui::Button::new(label).small()).clicked() {
            self.dark = !self.dark;
            self.apply(ui.ctx());
        }
    }

    /// The theme picker, then the look picker, laid right to left; each
    /// `width` wide when given.
    fn look_pickers(&mut self, ui: &mut egui::Ui, width: Option<f32>) {
        let ctx = ui.ctx().clone();

        let mut theme = self.theme;
        let own = format!("Look's own ({})", fastframe_ui::look(&ctx).theme().name);
        ui.add(sized(
            width,
            fastframe_ui::Picker::new("theme", &mut theme)
                .small()
                .item(None, own)
                .items(
                    self.themes
                        .iter()
                        .enumerate()
                        .map(|(index, entry)| (Some(index), entry.name.as_str())),
                ),
        ));
        let mut look = self.look;
        ui.add(sized(
            width,
            fastframe_ui::Picker::new("look", &mut look)
                .small()
                .items(LOOKS.iter().copied().enumerate()),
        ));
        if (look, theme) != (self.look, self.theme) {
            self.look = look;
            self.theme = theme;
            self.set_look(&ctx);
        }
    }

    /// Every story in one picker, grouped as the sidebar lists them.
    fn story_picker(&mut self, ui: &mut egui::Ui, width: f32) {
        let mut index = 0;
        let mut entries = |stories: &[Story]| {
            stories
                .iter()
                .map(|story| {
                    let option = fastframe_ui::PickerOption::new(index, story.name);
                    index += 1;
                    option
                })
                .collect::<Vec<_>>()
        };
        let mut picker = fastframe_ui::Picker::new("story", &mut self.selected)
            .small()
            .width(width)
            .menu_max_height(ui.ctx().content_rect().height() * 0.7)
            .group("Components", entries(stories::ALL))
            .group("Test apps", entries(stories::test_apps::STORIES));
        for (app, specimens) in stories::specimens::APPS {
            if !specimens.is_empty() {
                picker = picker.group(format!("From {app}"), entries(specimens));
            }
        }
        ui.add(picker);
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let all = stories::everything();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut index = 0;
            let entry = |ui: &mut egui::Ui, index: usize, name: &str, selected: &mut usize| {
                let button = fastframe_ui::Button::ghost(name)
                    .selected(index == *selected)
                    .min_width(ui.available_width());
                if ui.add(button).clicked() {
                    *selected = index;
                }
            };
            for story in stories::ALL {
                entry(ui, index, story.name, &mut self.selected);
                index += 1;
            }
            ui.add_space(12.0);
            ui.label(egui::RichText::new("Test apps").small().weak());
            for story in stories::test_apps::STORIES {
                entry(ui, index, story.name, &mut self.selected);
                index += 1;
            }
            for (app, specimens) in stories::specimens::APPS {
                if specimens.is_empty() {
                    continue;
                }
                ui.add_space(12.0);
                ui.label(egui::RichText::new(format!("From {app}")).small().weak());
                for story in *specimens {
                    entry(ui, index, story.name, &mut self.selected);
                    index += 1;
                }
            }
            debug_assert_eq!(index, all.len());
        });
    }
}

/// `picker` at `width`, or at its own width when `None`.
fn sized<T: PartialEq + Clone>(
    width: Option<f32>,
    picker: fastframe_ui::Picker<'_, T>,
) -> fastframe_ui::Picker<'_, T> {
    match width {
        Some(width) => picker.width(width),
        None => picker,
    }
}

/// Below this width, in points, the gallery lays out for a phone.
const NARROW: f32 = 640.0;

/// The looks the gallery offers, as `?look=` names them, with the styles
/// of the crates beside fastframe-ui: fastframe's, the default, first.
pub(crate) const LOOKS: [&str; 4] = ["fastframe", "Signal", "shadcn", "Studio"];

/// egui's appearance for a dark (`true`) or light one.
pub(crate) fn appearance(dark: bool) -> egui::Theme {
    if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    }
}

/// The look `name` from [`LOOKS`] (fastframe's for any other name), with the
/// styles of the crates beside fastframe-ui, in `theme` or its own.
pub(crate) fn look_named(name: &str, theme: Option<Theme>) -> Look {
    let look = match name.to_ascii_lowercase().as_str() {
        "signal" => crate::stories::signal_look(),
        "shadcn" => Look::shadcn(),
        "studio" => crate::stories::studio_look(),
        _ => {
            // On fastframe.dev the fastframe look's own theme is the site's
            // greys, so the frames sit in the page. The other looks keep
            // their own colours, which is what they show.
            #[cfg(target_arch = "wasm32")]
            let theme = theme.or_else(|| Some(crate::site_theme::theme()));
            return with_theme(crate::stories::fastframe_look(), theme);
        }
    };
    with_theme(look, theme)
}

/// `look` drawn in `theme`, or in its own when `None`, with egui's own
/// widgets in the same colours.
fn with_theme(look: Look, theme: Option<Theme>) -> Look {
    // The gallery gives egui's own widgets the theme's colours too.
    let look = look.egui_visuals(true);
    match theme {
        Some(theme) => look.with_theme(theme),
        None => look,
    }
}

/// A name as `?theme=` spells it: lower case, words joined by dashes
/// (`signal-orange`).
pub(crate) fn slug(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// Draws a story and returns the height of everything it drew. Alone, as
/// the documentation embeds it, the page already shows the name and
/// description, so the story leaves them out.
fn show_story(ui: &mut egui::Ui, story: &Story, state: &mut State, alone: bool) -> f32 {
    let output = egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            if alone {
                ui.add_space(4.0);
            } else {
                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new(story.name)
                        .font(fastframe_fonts::Weight::SemiBold.font_id(24.0)),
                );
                ui.label(story.description);
                ui.add_space(12.0);
            }
            (story.show)(ui, state);
            ui.add_space(if alone { 4.0 } else { 24.0 });
        });
    output.content_size.y
}

/// Tells the documentation page embedding this story how tall it is, so
/// the page sizes its frame to fit. Only sends a height that changed.
#[cfg(target_arch = "wasm32")]
fn post_height(last: &mut f32, height: f32) {
    let height = height.ceil();
    if (height - *last).abs() < 1.0 {
        return;
    }
    *last = height;
    let parent = web_sys::window().and_then(|window| window.parent().ok().flatten());
    if let Some(parent) = parent {
        let _ = parent.post_message(
            &eframe::wasm_bindgen::JsValue::from_f64(f64::from(height)),
            "*",
        );
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let story = stories::everything()[self.selected];
        if self.alone
            && let Some(app) = stories::test_apps::app_for(story.slug)
        {
            // A test app is a whole window: it fills the page's frame, with
            // no margin or scroll bar round it.
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| stories::test_apps::fill(ui, &mut self.state, app));
            return;
        }
        if self.alone {
            let frame =
                egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(16, 8));
            let height = egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| show_story(ui, story, &mut self.state, true))
                .inner;
            #[cfg(target_arch = "wasm32")]
            post_height(&mut self.posted_height, height + 16.0);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = height;
            return;
        }
        if ui.ctx().content_rect().width() < NARROW {
            // A phone: the stories are a picker over the page rather than
            // a list beside it, so the story keeps the whole width.
            egui::Panel::top("top").show(ui, |ui| {
                ui.add_space(6.0);
                self.narrow_top_bar(ui);
                ui.add_space(6.0);
            });
            let story = stories::everything()[self.selected];
            egui::CentralPanel::default()
                .show(ui, |ui| show_story(ui, story, &mut self.state, false));
            return;
        }
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar(ui);
            ui.add_space(6.0);
        });
        egui::Panel::left("components")
            .resizable(false)
            .exact_size(200.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.sidebar(ui);
            });
        let story = stories::everything()[self.selected];
        egui::CentralPanel::default().show(ui, |ui| show_story(ui, story, &mut self.state, false));
    }
}
