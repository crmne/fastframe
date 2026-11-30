//! A look: everything that makes an app look like itself, in one value set
//! once.
//!
//! A [`Look`] decides shape: a light and a dark [`Shape`] (corners,
//! density, the type scale, motion and depth) and the style every styled
//! component draws with when neither it nor the area around it chooses
//! one. Colour is a [`Theme`]'s: every look comes with its own and takes
//! any other with [`Look::with_theme`], or later with [`set_theme`]. A
//! look can also replace the built-in styles a component names, so a
//! button that asks for
//! [`button_styles::Outline`](crate::button_styles::Outline) draws the
//! look's outline button.
//!
//! ```
//! use std::sync::Arc;
//! use fastframe_ui::environment::ButtonStyleKey;
//! use fastframe_ui::{ButtonConfiguration, ButtonStyle, Look, Shape, Theme, button_styles};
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
//!     let look = Look::new("Square", Shape::default(), Shape::default())
//!         .with_theme(Theme::green())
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
use crate::{Shape, Theme, Tokens};

/// Everything that makes an app look like itself: its shape in light and
/// dark, the [`Theme`] it is drawn in and its components' styles. Set it
/// once with [`set_look`].
#[derive(Clone)]
pub struct Look {
    /// The look's name, as a switcher shows it.
    pub name: String,
    /// The shape in a light appearance.
    pub light: Shape,
    /// The shape in a dark appearance.
    pub dark: Shape,
    /// The colours it is drawn in: the look's own unless
    /// [`with_theme`](Self::with_theme) chose another.
    pub theme: Theme,
    entries: Vec<Box<dyn Entry>>,
}

impl Look {
    /// A look of these shapes, in the [`Theme::neutral`] theme until
    /// [`with_theme`](Self::with_theme) chooses another, with the built-in
    /// styles.
    #[must_use]
    pub fn new(name: impl Into<String>, light: Shape, dark: Shape) -> Self {
        Self {
            name: name.into(),
            light,
            dark,
            theme: Theme::neutral(),
            entries: Vec::new(),
        }
    }

    /// The shadcn look, shadcn/ui's as gpui-kit ports it: gpui-kit's shape,
    /// every component's built-in default style and the
    /// [`Theme::neutral`] theme. What an app gets with no look set.
    #[must_use]
    pub fn shadcn() -> Self {
        Self::new("shadcn", Shape::default(), Shape::default())
    }

    /// This look drawn in `theme`: its shapes and styles kept, its colours
    /// all `theme`'s. Resolved once, when the look is set, so it costs
    /// nothing per frame.
    ///
    /// ```
    /// use fastframe_ui::{Look, Theme};
    ///
    /// # let ctx = egui::Context::default();
    /// fastframe_ui::set_look(&ctx, Look::shadcn().with_theme(Theme::rose()));
    /// assert_eq!(fastframe_ui::look(&ctx).theme.name, "Rose");
    /// let dark = fastframe_ui::theme(&ctx).dark;
    /// assert_eq!(fastframe_ui::theme(&ctx).primary, Theme::rose().colors(dark).primary);
    /// ```
    #[must_use]
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// The shape for a dark (`true`) or light appearance.
    #[must_use]
    pub fn shape(&self, dark: bool) -> &Shape {
        if dark { &self.dark } else { &self.light }
    }

    /// What components draw with in a dark (`true`) or light appearance:
    /// the theme's colours in the look's shape. Built when the look or
    /// theme is set or the appearance changes, never per frame.
    #[must_use]
    pub fn tokens(&self, dark: bool) -> Tokens {
        Tokens::new(self.theme.colors(dark).clone(), self.shape(dark).clone())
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
            .field("theme", &self.theme.name)
            .field("keys", &self.entries.len())
            .finish_non_exhaustive()
    }
}

/// One key's values in a look, type-erased so a look holds any crate's
/// keys.
trait Entry: Send + Sync {
    fn boxed_clone(&self) -> Box<dyn Entry>;
    fn install(&self, ctx: &Context);
    fn clear(&self, ctx: &Context);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

struct Entries<K: Key> {
    default: Option<K::Value>,
    replacements: Vec<(TypeId, K::Value)>,
}

impl Clone for Box<dyn Entry> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

impl<K: Key> Entry for Entries<K> {
    fn boxed_clone(&self) -> Box<dyn Entry> {
        Box::new(Self {
            default: self.default.clone(),
            replacements: self.replacements.clone(),
        })
    }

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
/// and its theme in its shape for egui's current appearance
/// ([`apply`](crate::apply)). Replaces the look set before.
///
/// To follow a change of appearance afterwards, apply the look's other
/// tokens: `fastframe_ui::apply(ctx, fastframe_ui::look(ctx).tokens(dark))`.
/// An app that styles egui itself sets its look with
/// [`set_look_keeping_visuals`] instead.
pub fn set_look(ctx: &Context, look: Look) {
    let look = install(ctx, look, false);
    let dark = ctx.global_style().visuals.dark_mode;
    crate::apply(ctx, look.tokens(dark));
}

/// Draws fastframe-ui's components in `look`, leaving egui's own
/// [`Style`](egui::Style), visuals and appearance as the app set them: the
/// look's styles for every component, and its tokens for the appearance
/// egui is in ([`set_tokens`](crate::set_tokens)). Replaces the look set
/// before. For an app that builds egui's style itself (its own radii,
/// shadows and text rendering) and draws fastframe-ui's components beside
/// egui's.
///
/// [`set_theme`] afterwards leaves egui's visuals alone too. To follow a
/// change of appearance, set the look's other tokens:
/// `fastframe_ui::set_tokens(ctx, fastframe_ui::look(ctx).tokens(dark))`.
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// # let ctx = egui::Context::default();
/// ctx.set_visuals(egui::Visuals::dark());
/// let mine = ctx.global_style().visuals.clone();
/// fastframe_ui::set_look_keeping_visuals(&ctx, Look::fastframe().with_theme(Theme::rose()));
/// assert_eq!(ctx.global_style().visuals, mine);
/// assert_eq!(fastframe_ui::theme(&ctx).primary, Theme::rose().colors(true).primary);
/// ```
pub fn set_look_keeping_visuals(ctx: &Context, look: Look) {
    let look = install(ctx, look, true);
    let dark = ctx.global_style().visuals.dark_mode;
    crate::set_tokens(ctx, look.tokens(dark));
}

/// Swaps the previous look's component styles for `look`'s and remembers
/// it, and whether it was set keeping egui's visuals.
fn install(ctx: &Context, look: Look, keeping_visuals: bool) -> Arc<Look> {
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
    ctx.data_mut(|data| {
        data.insert_temp(look_id(), Arc::clone(&look));
        data.insert_temp(keeps_visuals_id(), keeping_visuals);
    });
    look
}

fn keeps_visuals_id() -> Id {
    Id::unique("fastframe_ui::look::keeps_visuals")
}

/// Draws the current look in `theme`, keeping its shape and styles: the
/// same as setting the look again [`with_theme`](Look::with_theme), with
/// [`set_look`], or with [`set_look_keeping_visuals`] when that is how it
/// was set.
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// # let ctx = egui::Context::default();
/// fastframe_ui::set_look(&ctx, Look::studio());
/// fastframe_ui::set_theme(&ctx, Theme::cyan());
/// assert_eq!(fastframe_ui::look(&ctx).name, "Studio");
/// let dark = fastframe_ui::theme(&ctx).dark;
/// assert_eq!(fastframe_ui::theme(&ctx).ring, Theme::cyan().colors(dark).ring);
/// ```
pub fn set_theme(ctx: &Context, theme: Theme) {
    let look = Look::clone(&look(ctx)).with_theme(theme);
    let keeping_visuals = ctx.data(|data| data.get_temp::<bool>(keeps_visuals_id()));
    if keeping_visuals == Some(true) {
        set_look_keeping_visuals(ctx, look);
    } else {
        set_look(ctx, look);
    }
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
        assert_eq!(look(&ctx).theme, Theme::neutral());
        assert_eq!(
            *crate::theme(&ctx),
            Tokens::for_dark(ctx.global_style().visuals.dark_mode)
        );
        set_look(&ctx, Look::new("Mine", Shape::default(), Shape::default()));
        assert_eq!(look(&ctx).name, "Mine");
    }

    #[test]
    fn any_look_takes_any_theme_and_keeps_its_shapes() {
        for look in [Look::shadcn, Look::fastframe, Look::signal, Look::studio] {
            let own = look();
            for theme in [Theme::blue(), Theme::named("Catppuccin").expect("bundled")] {
                let themed = look().with_theme(theme.clone());
                for dark in [false, true] {
                    let tokens = themed.tokens(dark);
                    assert_eq!(tokens.colors, *theme.colors(dark));
                    assert_eq!(tokens.shape, *own.shape(dark));
                }
            }
            // Back to its own theme, it is itself again.
            let back = look()
                .with_theme(Theme::blue())
                .with_theme(own.theme.clone());
            assert_eq!(back.tokens(false), own.tokens(false), "{}", own.name);
            assert_eq!(back.tokens(true), own.tokens(true), "{}", own.name);
        }
    }

    #[test]
    fn setting_a_theme_keeps_the_look_and_its_styles() {
        let ctx = Context::default();
        set_look(
            &ctx,
            Look::shadcn().style::<environment::ButtonStyleKey>(Arc::new(Mine)),
        );
        set_theme(&ctx, Theme::violet());
        assert_eq!(look(&ctx).name, "shadcn");
        assert_eq!(look(&ctx).theme.name, "Violet");
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        let dark = crate::theme(&ctx).dark;
        assert_eq!(
            crate::theme(&ctx).primary,
            Theme::violet().colors(dark).primary
        );
    }

    #[test]
    fn a_look_set_keeping_visuals_leaves_eguis_style_alone() {
        let ctx = Context::default();
        let mut mine = egui::Visuals::dark();
        mine.window_fill = egui::Color32::from_rgb(1, 2, 3);
        mine.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
        ctx.set_visuals_of(egui::Theme::Dark, mine.clone());
        ctx.set_theme(egui::Theme::Dark);
        let style = ctx.global_style();
        set_look_keeping_visuals(
            &ctx,
            Look::fastframe().style::<environment::ButtonStyleKey>(Arc::new(Mine)),
        );
        assert_eq!(*ctx.global_style(), *style);
        // The components still get the look: its styles, and its tokens
        // for the app's appearance.
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        assert_eq!(*crate::theme(&ctx), Look::fastframe().tokens(true));
        // A theme set later leaves egui's visuals alone too.
        set_theme(&ctx, Theme::violet());
        assert_eq!(ctx.global_style().visuals, mine);
        assert_eq!(look(&ctx).theme.name, "Violet");
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        assert_eq!(
            crate::theme(&ctx).primary,
            Theme::violet().colors(true).primary
        );
        // set_look still styles egui, and so does a theme set after it.
        set_look(&ctx, Look::fastframe());
        assert_ne!(ctx.global_style().visuals.window_fill, mine.window_fill);
        ctx.set_visuals_of(egui::Theme::Dark, mine.clone());
        set_theme(&ctx, Theme::rose());
        assert_ne!(ctx.global_style().visuals.window_fill, mine.window_fill);
    }

    #[test]
    fn each_look_has_its_theme() {
        assert_eq!(Look::shadcn().theme, Theme::neutral());
        assert_eq!(Look::fastframe().theme, Theme::fastframe());
        assert_eq!(Look::studio().theme, Theme::studio());
        assert_eq!(Look::signal().theme, Theme::signal());
    }
}
