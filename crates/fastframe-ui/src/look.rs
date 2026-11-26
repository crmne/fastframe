//! A look: everything that makes an app look like itself, in one value set
//! once.
//!
//! A [`Look`] holds a light and a dark [`Theme`] (colours, radii, density,
//! the type scale and motion) and the style every styled component draws
//! with when neither it nor the area around it chooses one. Its accent
//! colours are a [`Palette`], an axis of their own: any look takes any
//! palette with [`Look::with_palette`]. It can also
//! replace the built-in styles a component names, so a button that asks
//! for [`button_styles::Outline`](crate::button_styles::Outline) draws the
//! look's outline button.
//!
//! ```
//! use std::sync::Arc;
//! use fastframe_ui::environment::ButtonStyleKey;
//! use fastframe_ui::{ButtonConfiguration, ButtonStyle, Look, Theme, button_styles};
//!
//! struct Square;
//!
//! impl ButtonStyle for Square {
//!     fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
//!         let theme = fastframe_ui::theme(ui.ctx());
//!         button.paint_frame(0.0, theme.secondary.background, Some(theme.border));
//!         button.paint_content(ui, theme.foreground, false);
//!     }
//! }
//!
//! fn setup(ctx: &egui::Context) {
//!     let look = Look::new("Square", Theme::light(), Theme::dark())
//!         // Every button that names no style...
//!         .style::<ButtonStyleKey>(Arc::new(Square))
//!         // ...and every one that asks for an outline.
//!         .replace::<ButtonStyleKey, button_styles::Outline>(Arc::new(Square));
//!     fastframe_ui::set_look(ctx, look);
//! }
//! # setup(&egui::Context::default());
//! ```
//!
//! A component resolves its style as: its own, else the one set around it
//! ([`UiExt`](crate::UiExt)), else the look's, else its built-in default;
//! and when that is a built-in style the look replaces, the replacement.
//! The look's styles sit at the bottom of each environment key's stack, so
//! reading them is the one lookup a component already made.
//!
//! Crates beside fastframe-ui (dock, diff, the code editor) declare their
//! style keys with [`environment::Key`] and
//! [`StyleKey`](crate::environment::StyleKey) and resolve them with the
//! same [`environment::style`], so an app adds
//! their styles to its look with the same [`Look::style`] and
//! [`Look::replace`], and fastframe-ui never depends on them.

use std::any::{Any, TypeId};
use std::sync::{Arc, OnceLock};

use egui::{Context, Id};

use crate::environment::{self, Key, StyleKey};
use crate::{Palette, Theme};

/// Everything that makes an app look like itself: its light and dark
/// themes and its components' styles. Set it once with [`set_look`].
pub struct Look {
    /// The look's name, as a switcher shows it.
    pub name: String,
    /// The theme in a light appearance.
    pub light: Theme,
    /// The theme in a dark appearance.
    pub dark: Theme,
    /// The palette the themes draw their accent in: the look's own unless
    /// [`with_palette`](Self::with_palette) chose another.
    pub palette: Palette,
    entries: Vec<Box<dyn Entry>>,
}

impl Look {
    /// A look with these themes and the built-in styles. Its palette is
    /// the themes' own, named after the look.
    #[must_use]
    pub fn new(name: impl Into<String>, light: Theme, dark: Theme) -> Self {
        let name = name.into();
        Self {
            palette: Palette::from_themes(name.clone(), &light, &dark),
            name,
            light,
            dark,
            entries: Vec::new(),
        }
    }

    /// The shadcn look, shadcn/ui's as gpui-kit ports it: its default
    /// themes, the [`Palette::neutral`] palette and every component's
    /// built-in default style. What an app gets with no look set.
    #[must_use]
    pub fn shadcn() -> Self {
        Self::new("shadcn", Theme::light(), Theme::dark()).with_palette(Palette::neutral())
    }

    /// This look in `palette`'s accent colours: its shapes, styles,
    /// neutrals and state colours kept. Applied once, here, so it costs
    /// nothing per frame.
    ///
    /// ```
    /// use fastframe_ui::{Look, Palette};
    ///
    /// # let ctx = egui::Context::default();
    /// fastframe_ui::set_look(&ctx, Look::shadcn().with_palette(Palette::rose()));
    /// assert_eq!(fastframe_ui::look(&ctx).palette.name, "Rose");
    /// ```
    #[must_use]
    pub fn with_palette(mut self, palette: Palette) -> Self {
        self.light = self.light.with_palette(&palette);
        self.dark = self.dark.with_palette(&palette);
        self.palette = palette;
        self
    }

    /// The theme for a dark (`true`) or light appearance.
    #[must_use]
    pub fn theme(&self, dark: bool) -> &Theme {
        if dark { &self.dark } else { &self.light }
    }

    /// `colors`' colours with this look's everything else: its radii,
    /// type scale, density, motion and depth, from its theme of the same
    /// appearance. For drawing a look in another theme's colours, such as
    /// one of the [`presets`](crate::presets).
    #[must_use]
    pub fn themed(&self, colors: Theme) -> Theme {
        let own = self.theme(colors.dark);
        Theme {
            radius: own.radius,
            radius_lg: own.radius_lg,
            shadow: own.shadow,
            font_size: own.font_size,
            text_styles: own.text_styles,
            motion: own.motion,
            controls: own.controls,
            elevation: own.elevation,
            metrics: own.metrics,
            ..colors
        }
    }

    /// Draws every component that reads `K` with `style` when neither it
    /// nor the area around it chooses one.
    #[must_use]
    pub fn style<K: Key>(mut self, style: K::Value) -> Self {
        self.entry::<K>().default = Some(style);
        self
    }

    /// Draws `style` wherever a component would draw the built-in style
    /// `B`: named on the component, set around it, or as its default.
    #[must_use]
    pub fn replace<K: StyleKey, B: Any>(mut self, style: K::Value) -> Self {
        let kind = TypeId::of::<B>();
        let replacements = &mut self.entry::<K>().replacements;
        replacements.retain(|(id, _)| *id != kind);
        replacements.push((kind, style));
        self
    }

    fn entry<K: Key>(&mut self) -> &mut Entries<K> {
        let found = self
            .entries
            .iter()
            .position(|entry| entry.as_any().is::<Entries<K>>());
        let index = found.unwrap_or_else(|| {
            self.entries.push(Box::new(Entries::<K> {
                default: None,
                replacements: Vec::new(),
            }));
            self.entries.len() - 1
        });
        self.entries[index]
            .as_any_mut()
            .downcast_mut::<Entries<K>>()
            .unwrap_or_else(|| unreachable!("the entry at {index} is for this key"))
    }
}

impl std::fmt::Debug for Look {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Look")
            .field("name", &self.name)
            .field("palette", &self.palette.name)
            .field("keys", &self.entries.len())
            .finish_non_exhaustive()
    }
}

/// One key's values in a look, type-erased so a look holds any crate's
/// keys.
trait Entry: Send + Sync {
    fn install(&self, ctx: &Context);
    fn clear(&self, ctx: &Context);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

struct Entries<K: Key> {
    default: Option<K::Value>,
    replacements: Vec<(TypeId, K::Value)>,
}

impl<K: Key> Entry for Entries<K> {
    fn install(&self, ctx: &Context) {
        environment::set_look_value::<K>(ctx, self.default.clone(), self.replacements.clone());
    }

    fn clear(&self, ctx: &Context) {
        environment::set_look_value::<K>(ctx, None, Vec::new());
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn look_id() -> Id {
    Id::unique("fastframe_ui::look")
}

/// Draws the whole interface in `look`: its styles for every component,
/// and its theme for egui's current appearance ([`apply`](crate::apply)).
/// Replaces the look set before.
///
/// To follow a change of appearance afterwards, apply the look's other
/// theme: `fastframe_ui::apply(ctx, look(ctx).theme(dark).clone())`.
pub fn set_look(ctx: &Context, look: Look) {
    let look = Arc::new(look);
    let previous = ctx.data_mut(|data| data.get_temp::<Arc<Look>>(look_id()));
    if let Some(previous) = previous {
        for entry in &previous.entries {
            entry.clear(ctx);
        }
    }
    for entry in &look.entries {
        entry.install(ctx);
    }
    ctx.data_mut(|data| data.insert_temp(look_id(), Arc::clone(&look)));
    let dark = ctx.global_style().visuals.dark_mode;
    crate::apply(ctx, look.theme(dark).clone());
}

/// The look set with [`set_look`], or shadcn's when none is.
#[must_use]
pub fn look(ctx: &Context) -> Arc<Look> {
    if let Some(look) = ctx.data_mut(|data| data.get_temp::<Arc<Look>>(look_id())) {
        return look;
    }
    static SHADCN: OnceLock<Arc<Look>> = OnceLock::new();
    Arc::clone(SHADCN.get_or_init(|| Arc::new(Look::shadcn())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Styled;
    use crate::{ButtonConfiguration, ButtonStyle, UiExt, button_styles};

    struct Mine;

    impl ButtonStyle for Mine {
        fn paint(&self, _: &egui::Ui, _: &ButtonConfiguration<'_>) {}
    }

    struct Theirs;

    impl ButtonStyle for Theirs {
        fn paint(&self, _: &egui::Ui, _: &ButtonConfiguration<'_>) {}
    }

    fn resolved(ctx: &Context, own: Option<&'static (dyn ButtonStyle + 'static)>) -> TypeId {
        let style =
            environment::style::<environment::ButtonStyleKey>(ctx, own, &button_styles::Standard);
        let style: &dyn ButtonStyle = &*style;
        let style: &dyn Any = style;
        style.type_id()
    }

    #[test]
    fn the_look_sits_under_the_environment_and_replaces_built_ins() {
        let ctx = Context::default();
        let standard = TypeId::of::<button_styles::Standard>();
        let ghost = TypeId::of::<button_styles::Ghost>();
        assert_eq!(resolved(&ctx, None), standard);
        set_look(
            &ctx,
            Look::shadcn()
                .style::<environment::ButtonStyleKey>(Arc::new(Mine))
                .replace::<environment::ButtonStyleKey, button_styles::Ghost>(Arc::new(Mine)),
        );
        // The look's default, then its replacement of a built-in.
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        assert_eq!(
            resolved(&ctx, Some(&button_styles::Ghost)),
            TypeId::of::<Mine>()
        );
        // A style it does not replace, and one of the app's own, stay.
        assert_eq!(
            resolved(&ctx, Some(&button_styles::Link)),
            TypeId::of::<button_styles::Link>()
        );
        assert_eq!(resolved(&ctx, Some(&Theirs)), TypeId::of::<Theirs>());
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.button_style(Theirs, |ui| {
                assert_eq!(resolved(ui.ctx(), None), TypeId::of::<Theirs>());
                ui.button_style(button_styles::Ghost, |ui| {
                    assert_eq!(resolved(ui.ctx(), None), TypeId::of::<Mine>());
                });
            });
        });
        output.textures_delta.clear();
        // Another look takes its place whole.
        set_look(&ctx, Look::shadcn());
        assert_eq!(resolved(&ctx, None), standard);
        assert_eq!(resolved(&ctx, Some(&button_styles::Ghost)), ghost);
        assert!(matches!(
            environment::style::<environment::ButtonStyleKey>(&ctx, None, &button_styles::Standard),
            Styled::Borrowed(_)
        ));
    }

    #[test]
    fn with_no_look_set_the_reader_gives_shadcns() {
        let ctx = Context::default();
        assert_eq!(look(&ctx).name, "shadcn");
        assert_eq!(look(&ctx).palette, Palette::neutral());
        set_look(&ctx, Look::new("Mine", Theme::light(), Theme::dark()));
        assert_eq!(look(&ctx).name, "Mine");
    }

    #[test]
    fn any_look_takes_any_palette_and_keeps_its_shapes() {
        for look in [Look::shadcn, Look::fastframe, Look::signal, Look::studio] {
            let own = look();
            let blue = look().with_palette(Palette::blue());
            assert_eq!(blue.palette.name, "Blue");
            assert_eq!(
                blue.light.primary.background,
                Palette::blue().light.primary.background
            );
            assert_eq!(blue.dark.ring, Palette::blue().dark.ring);
            assert_eq!(blue.light.background, own.light.background);
            assert_eq!(blue.dark.radius, own.dark.radius);
            assert_eq!(blue.dark.controls, own.dark.controls);
            // Back to its own palette, it is itself again.
            let back = look()
                .with_palette(Palette::blue())
                .with_palette(own.palette.clone());
            assert_eq!(back.light, own.light, "{}", own.name);
            assert_eq!(back.dark, own.dark, "{}", own.name);
        }
    }

    #[test]
    fn each_look_has_its_palette() {
        assert_eq!(Look::shadcn().palette, Palette::neutral());
        assert_eq!(Look::fastframe().palette.name, "Neutral, orange focus");
        assert_eq!(Look::studio().palette, Palette::cyan());
        assert_eq!(Look::signal().palette.name, "Signal");
    }
}
