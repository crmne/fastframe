//! The gallery window: a list of components, a theme picker, and the
//! chosen component's story.

use eframe::egui;
use fastframe_ui::presets::Family;
use fastframe_ui::{Look, Palette, Theme};

use crate::stories::{self, State, Story};

pub(crate) struct Gallery {
    /// The story shown, by index into [`stories::everything`].
    selected: usize,
    /// Showing one story alone, as the documentation embeds it.
    alone: bool,
    families: Vec<Family>,
    /// The chosen family, by index into `families`.
    family: usize,
    dark: bool,
    /// The chosen look, by index into [`LOOKS`].
    look: usize,
    /// The palettes on offer: the built-in ones, then the gallery's own.
    palettes: Vec<Palette>,
    /// The chosen palette, by index into `palettes`, or `None` for the
    /// look's own.
    palette: Option<usize>,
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
        palette: Option<&str>,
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
        let palettes = palettes();
        let palette = palette.and_then(|name| {
            palettes
                .iter()
                .position(|palette| slug(&palette.name) == slug(name))
        });
        let mut gallery = Self {
            selected: found.unwrap_or(0),
            alone: found.is_some(),
            families: fastframe_ui::presets::families(),
            family: 0,
            dark,
            look: usize::MAX,
            palettes,
            palette,
            state: State::default(),
            #[cfg(target_arch = "wasm32")]
            posted_height: 0.0,
        };
        gallery.choose_look(&cc.egui_ctx, look);
        gallery
    }

    /// The theme the gallery draws in: the chosen family's in the chosen
    /// look and palette. The default family is shadcn's own colours, so
    /// it stands for the look's own theme, already in its palette.
    fn current(&self, ctx: &egui::Context) -> Theme {
        let look = fastframe_ui::look(ctx);
        if self.family == 0 {
            return look.theme(self.dark).clone();
        }
        let theme = self
            .families
            .get(self.family)
            .and_then(|family| family.for_dark(self.dark))
            .cloned()
            .unwrap_or_else(|| Theme::for_dark(self.dark));
        let theme = if self.look == 0 {
            theme
        } else {
            look.themed(theme)
        };
        match self.palette.and_then(|index| self.palettes.get(index)) {
            Some(palette) => theme.with_palette(palette),
            None => theme,
        }
    }

    fn apply(&self, ctx: &egui::Context) {
        fastframe_ui::apply(ctx, self.current(ctx));
    }

    /// Sets look `index` on the context: its styles, then the theme.
    fn choose_look(&mut self, ctx: &egui::Context, index: usize) {
        if index == self.look {
            return;
        }
        self.look = index;
        self.set_look(ctx);
    }

    /// Sets palette `index` (`None` for the look's own) on the look.
    fn choose_palette(&mut self, ctx: &egui::Context, index: Option<usize>) {
        if index == self.palette {
            return;
        }
        self.palette = index;
        self.set_look(ctx);
    }

    /// Sets the chosen look in the chosen palette on the context, then
    /// the theme.
    fn set_look(&self, ctx: &egui::Context) {
        let look = look_named(LOOKS.get(self.look).copied().unwrap_or_default());
        let look = match self.palette.and_then(|index| self.palettes.get(index)) {
            Some(palette) => look.with_palette(palette.clone()),
            None => look,
        };
        fastframe_ui::set_look(ctx, look);
        self.apply(ctx);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("fastframe-ui")
                    .font(fastframe_fonts::Weight::SemiBold.font_id(16.0)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.dark { "Light" } else { "Dark" };
                if ui.add(fastframe_ui::Button::new(label).small()).clicked() {
                    self.dark = !self.dark;
                    self.apply(&ctx);
                }
                let mut look = self.look;
                egui::ComboBox::from_id_salt("look")
                    .selected_text(LOOKS[self.look])
                    .show_ui(ui, |ui| {
                        for (index, name) in LOOKS.iter().enumerate() {
                            ui.selectable_value(&mut look, index, *name);
                        }
                    });
                self.choose_look(&ctx, look);
                let mut palette = self.palette;
                let own = format!("{} (look's own)", fastframe_ui::look(&ctx).palette.name);
                let current = palette
                    .and_then(|index| self.palettes.get(index))
                    .map_or(own.as_str(), |palette| palette.name.as_str());
                egui::ComboBox::from_id_salt("palette")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut palette, None, &own);
                        for (index, entry) in self.palettes.iter().enumerate() {
                            ui.selectable_value(&mut palette, Some(index), &entry.name);
                        }
                    });
                self.choose_palette(&ctx, palette);
                let mut family = self.family;
                let current = self
                    .families
                    .get(family)
                    .map_or("", |family| family.name.as_str());
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (index, entry) in self.families.iter().enumerate() {
                            ui.selectable_value(&mut family, index, &entry.name);
                        }
                    });
                if family != self.family {
                    self.family = family;
                    self.apply(&ctx);
                }
            });
        });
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

/// The looks the gallery offers, as `?look=` names them: shadcn's, then
/// fastframe-ui's own candidates with the styles of the crates beside
/// fastframe-ui.
const LOOKS: [&str; 4] = ["shadcn", "Fastframe", "Signal", "Studio"];

/// The look `name` from [`LOOKS`], with the styles of the crates beside
/// fastframe-ui; shadcn's for any other name.
pub(crate) fn look_named(name: &str) -> Look {
    match name.to_ascii_lowercase().as_str() {
        "fastframe" => crate::stories::fastframe_look(),
        "signal" => crate::stories::signal_look(),
        "studio" => crate::stories::studio_look(),
        _ => Look::shadcn(),
    }
}

/// The palettes the gallery offers: the built-in ones, then neutral with
/// fastframe's orange kept for focus, the caret and text selection (the
/// Fastframe look's own), to set on any look.
pub(crate) fn palettes() -> Vec<Palette> {
    let mut palettes = Palette::built_in().to_vec();
    palettes.push(Palette::neutral().with_focus_from(&Palette::orange()));
    palettes
}

/// A name as `?palette=` spells it: lower case, words joined by dashes
/// (`neutral-orange-focus`).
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
