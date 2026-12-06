//! A look: everything that makes an app look like itself, in one value set
//! once.
//!
//! A [`Look`] decides shape: one [`Shape`] for both appearances (corners,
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
//!         let theme = button.tokens();
//!         button.paint_frame(0.0, theme.secondary.background, Some(theme.border));
//!         button.paint_content(ui, theme.foreground, false);
//!     }
//! }
//!
//! fn setup(ctx: &egui::Context) {
//!     let look = Look::new("Square", Shape::default())
//!         .with_theme(Theme::green())
//!         // Every button that names no style...
//!         .style::<ButtonStyleKey>(Arc::new(Square))
//!         // ...and every one that asks for an outline.
//!         .replace(button_styles::Outline, Square);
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

use crate::environment::{self, BuiltInStyle, Holds, Key};
use crate::{Shape, Theme, Tokens};

/// Everything that makes an app look like itself: its [`Shape`], the
/// [`Theme`] it is drawn in and its components' styles. Set it once with
/// [`set_look`]; it follows the appearance by itself.
#[derive(Clone)]
pub struct Look {
    name: String,
    shape: Shape,
    theme: Theme,
    egui_visuals: bool,
    entries: Vec<Box<dyn Entry>>,
}

impl Look {
    /// A look of this shape, in the [`Theme::neutral`] theme until
    /// [`with_theme`](Self::with_theme) chooses another, with the built-in
    /// styles.
    #[must_use]
    pub fn new(name: impl Into<String>, shape: Shape) -> Self {
        Self {
            name: name.into(),
            shape,
            theme: Theme::neutral(),
            egui_visuals: false,
            entries: Vec::new(),
        }
    }

    /// The shadcn look, after shadcn/ui: the default shape, every
    /// component's built-in default style and the [`Theme::neutral`]
    /// theme.
    #[must_use]
    pub fn shadcn() -> Self {
        Self::new("shadcn", Shape::default())
    }

    /// This look under another name, as a switcher shows it.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// This look with its shape changed by `edit`.
    ///
    /// ```
    /// let look = fastframe_ui::Look::fastframe().with_shape(|shape| shape.radius = 4.0);
    /// assert_eq!(look.shape().radius, 4.0);
    /// ```
    #[must_use]
    pub fn with_shape(mut self, edit: impl FnOnce(&mut Shape)) -> Self {
        edit(&mut self.shape);
        self
    }

    /// Whether [`set_look`] also gives egui's own widgets the theme's
    /// colours, for both appearances ([`Tokens::visuals`]). Off by
    /// default: egui's [`Style`](egui::Style) stays the app's.
    #[must_use]
    pub fn egui_visuals(mut self, egui_visuals: bool) -> Self {
        self.egui_visuals = egui_visuals;
        self
    }

    /// The look's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The look's shape, in both appearances.
    #[must_use]
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// The colours it is drawn in: the look's own unless
    /// [`with_theme`](Self::with_theme) chose another.
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Whether it sets egui's visuals too ([`Look::egui_visuals`]).
    #[must_use]
    pub fn sets_egui_visuals(&self) -> bool {
        self.egui_visuals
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
    /// assert_eq!(fastframe_ui::look(&ctx).theme().name, "Rose");
    /// let dark = fastframe_ui::tokens(&ctx).dark;
    /// assert_eq!(fastframe_ui::tokens(&ctx).primary, Theme::rose().colors(dark).primary);
    /// ```
    #[must_use]
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// What components draw with in a dark (`true`) or light appearance:
    /// the theme's colours in the look's shape. [`set_look`] builds both
    /// once; [`tokens`](crate::tokens) picks one by egui's appearance.
    #[must_use]
    pub fn tokens(&self, dark: bool) -> Tokens {
        Tokens::new(self.theme.colors(dark).clone(), self.shape.clone())
    }

    /// Draws every component that reads `K` with `style` when neither it
    /// nor the area around it chooses one.
    #[must_use]
    pub fn style<K: Key>(mut self, style: K::Value) -> Self {
        self.entry::<K>().default = Some(style);
        self
    }

    /// Draws `style` wherever a component would draw the built-in style
    /// `built_in`: named on the component, set around it, or as its
    /// default. `look.replace(button_styles::Outline, MyOutline)`.
    #[must_use]
    pub fn replace<B, S>(mut self, built_in: B, style: S) -> Self
    where
        B: BuiltInStyle,
        B::Key: Holds<S>,
    {
        let _ = built_in;
        let kind = TypeId::of::<B>();
        let style = <B::Key as Holds<S>>::hold(style);
        let replacements = &mut self.entry::<B::Key>().replacements;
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

/// Draws fastframe-ui's components in `look`: its styles for every
/// component, and its theme in its shape in both appearances, built once
/// here. [`tokens`](crate::tokens) then follows egui's appearance by itself
/// (the system's, or one the app sets with [`Context::set_theme`]), so a
/// change of appearance needs nothing more. Replaces the look set before.
///
/// egui's own [`Style`](egui::Style) stays the app's unless the look asks
/// for [`Look::egui_visuals`], which gives egui's widgets the theme's
/// colours in both appearances too.
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// # let ctx = egui::Context::default();
/// ctx.set_visuals(egui::Visuals::dark());
/// let mine = ctx.global_style().visuals.clone();
/// fastframe_ui::set_look(&ctx, Look::fastframe().with_theme(Theme::rose()));
/// assert_eq!(ctx.global_style().visuals, mine);
/// assert_eq!(fastframe_ui::tokens(&ctx).primary, Theme::rose().colors(true).primary);
/// // The appearance changes, and the tokens follow.
/// ctx.set_theme(egui::Theme::Light);
/// assert_eq!(fastframe_ui::tokens(&ctx).primary, Theme::rose().colors(false).primary);
/// ```
pub fn set_look(ctx: &Context, look: Look) {
    let look = install(ctx, look);
    let light = look.tokens(false);
    let dark = look.tokens(true);
    if look.egui_visuals {
        ctx.set_visuals_of(egui::Theme::Light, light.visuals());
        ctx.set_visuals_of(egui::Theme::Dark, dark.visuals());
    }
    crate::theme::set_resolved(ctx, light, dark);
}

/// Swaps the previous look's component styles for `look`'s and remembers
/// it.
fn install(ctx: &Context, look: Look) -> Arc<Look> {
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
    look
}

/// Sets `look`, with egui's visuals, in a dark (`true`) or light
/// appearance: what a test drawing in one appearance needs.
#[cfg(test)]
pub(crate) fn set_look_in(ctx: &Context, look: Look, dark: bool) {
    set_look(ctx, look.egui_visuals(true));
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
}

/// Draws the current look in `theme`, keeping its shape and styles: the
/// same as setting the look again [`with_theme`](Look::with_theme).
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// # let ctx = egui::Context::default();
/// fastframe_ui::set_look(&ctx, Look::studio());
/// fastframe_ui::set_theme(&ctx, Theme::cyan());
/// assert_eq!(fastframe_ui::look(&ctx).name(), "Studio");
/// let dark = fastframe_ui::tokens(&ctx).dark;
/// assert_eq!(fastframe_ui::tokens(&ctx).ring, Theme::cyan().colors(dark).ring);
/// ```
pub fn set_theme(ctx: &Context, theme: Theme) {
    set_look(ctx, Look::clone(&look(ctx)).with_theme(theme));
}

/// The look set with [`set_look`], or [`Look::fastframe`] when none is.
#[must_use]
pub fn look(ctx: &Context) -> Arc<Look> {
    if let Some(look) = current(ctx) {
        return look;
    }
    set_default(ctx);
    current(ctx).unwrap_or_else(|| unreachable!("set_default sets a look"))
}

fn current(ctx: &Context) -> Option<Arc<Look>> {
    ctx.data(|data| data.get_temp::<Arc<Look>>(look_id()))
}

/// Whether a look, the default one included, is set in `ctx`.
pub(crate) fn is_set(ctx: &Context) -> bool {
    current(ctx).is_some()
}

/// Sets [`Look::fastframe`], the look an app gets when it sets none, if
/// `ctx` has no look yet: its styles, and its tokens unless some were set
/// on their own. Every reader of the look (its tokens, its styles, the
/// look itself) calls it first, so the default arrives on first use.
pub(crate) fn set_default(ctx: &Context) {
    if is_set(ctx) {
        return;
    }
    static FASTFRAME: OnceLock<Look> = OnceLock::new();
    let look = FASTFRAME.get_or_init(Look::fastframe);
    install(ctx, look.clone());
    if !crate::theme::is_resolved(ctx) {
        crate::theme::set_resolved(ctx, look.tokens(false), look.tokens(true));
    }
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
        set_look(&ctx, Look::shadcn());
        assert_eq!(resolved(&ctx, None), standard);
        set_look(
            &ctx,
            Look::shadcn()
                .style::<environment::ButtonStyleKey>(Arc::new(Mine))
                .replace(button_styles::Ghost, Mine),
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
    fn with_no_look_set_the_reader_gives_the_fastframe_look() {
        let ctx = Context::default();
        assert_eq!(look(&ctx).name(), "fastframe");
        assert_eq!(*look(&ctx).theme(), Theme::fastframe());
        assert_eq!(look(&ctx).shape(), Look::fastframe().shape());
        set_look(&ctx, Look::new("Mine", Shape::default()));
        assert_eq!(look(&ctx).name(), "Mine");
    }

    #[test]
    fn with_no_look_set_components_draw_in_the_fastframe_look() {
        // Its tokens, in either appearance, whichever is read first.
        for dark in [false, true] {
            let ctx = Context::default();
            ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            assert_eq!(*crate::tokens(&ctx), Look::fastframe().tokens(dark));
            assert_eq!(Tokens::for_dark(dark), Look::fastframe().tokens(dark));
            assert_eq!(look(&ctx).name(), "fastframe");
        }
        // Its styles, from the first one read, a component's own built-in
        // style included.
        let ctx = Context::default();
        let fastframe_outline = {
            let other = Context::default();
            set_look(&other, Look::fastframe());
            resolved(&other, Some(&button_styles::Outline))
        };
        assert_ne!(fastframe_outline, TypeId::of::<button_styles::Outline>());
        assert_eq!(
            resolved(&ctx, Some(&button_styles::Outline)),
            fastframe_outline
        );
        assert_eq!(look(&ctx).name(), "fastframe");
        // An app's look replaces it whole.
        set_look(&ctx, Look::shadcn());
        assert_eq!(
            resolved(&ctx, Some(&button_styles::Outline)),
            TypeId::of::<button_styles::Outline>()
        );
        assert_eq!(
            *crate::tokens(&ctx),
            Look::shadcn().tokens(ctx.global_style().visuals.dark_mode)
        );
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
                    assert_eq!(tokens.shape, *own.shape());
                }
            }
            // Back to its own theme, it is itself again.
            let back = look()
                .with_theme(Theme::blue())
                .with_theme(own.theme().clone());
            assert_eq!(back.tokens(false), own.tokens(false), "{}", own.name());
            assert_eq!(back.tokens(true), own.tokens(true), "{}", own.name());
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
        assert_eq!(look(&ctx).name(), "shadcn");
        assert_eq!(look(&ctx).theme().name, "Violet");
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        let dark = crate::tokens(&ctx).dark;
        assert_eq!(
            crate::tokens(&ctx).primary,
            Theme::violet().colors(dark).primary
        );
    }

    #[test]
    fn a_look_leaves_eguis_style_alone_unless_asked() {
        let ctx = Context::default();
        let mut mine = egui::Visuals::dark();
        mine.window_fill = egui::Color32::from_rgb(1, 2, 3);
        mine.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
        ctx.set_visuals_of(egui::Theme::Dark, mine.clone());
        ctx.set_theme(egui::Theme::Dark);
        let style = ctx.global_style();
        set_look(
            &ctx,
            Look::fastframe().style::<environment::ButtonStyleKey>(Arc::new(Mine)),
        );
        assert_eq!(*ctx.global_style(), *style);
        // The components still get the look: its styles, and its tokens
        // for the app's appearance.
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        assert_eq!(*crate::tokens(&ctx), Look::fastframe().tokens(true));
        // A theme set later leaves egui's visuals alone too.
        set_theme(&ctx, Theme::violet());
        assert_eq!(ctx.global_style().visuals, mine);
        assert_eq!(look(&ctx).theme().name, "Violet");
        assert_eq!(resolved(&ctx, None), TypeId::of::<Mine>());
        assert_eq!(
            crate::tokens(&ctx).primary,
            Theme::violet().colors(true).primary
        );
        // A look that asks styles egui in both appearances, and so does a
        // theme set after it.
        set_look(&ctx, Look::fastframe().egui_visuals(true));
        assert_eq!(
            ctx.global_style().visuals,
            Look::fastframe().tokens(true).visuals()
        );
        ctx.set_visuals_of(egui::Theme::Dark, mine.clone());
        set_theme(&ctx, Theme::rose());
        assert_ne!(ctx.global_style().visuals.window_fill, mine.window_fill);
        // Neither forces an appearance: the app's (or the system's) stays.
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }

    #[test]
    fn the_tokens_follow_the_appearance() {
        let ctx = Context::default();
        set_look(&ctx, Look::studio().egui_visuals(true));
        for (appearance, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            ctx.set_theme(appearance);
            assert_eq!(*crate::tokens(&ctx), Look::studio().tokens(dark));
            assert_eq!(
                ctx.global_style().visuals,
                Look::studio().tokens(dark).visuals()
            );
        }
        // Without egui's visuals, the tokens follow whatever egui's are.
        set_look(&ctx, Look::signal());
        ctx.set_visuals(egui::Visuals::light());
        assert_eq!(*crate::tokens(&ctx), Look::signal().tokens(false));
    }

    #[test]
    fn a_look_is_built_from_one_shape() {
        let look = Look::new("Mine", Shape::default())
            .named("Ours")
            .with_theme(Theme::rose())
            .with_shape(|shape| shape.radius = 3.0);
        assert_eq!(look.name(), "Ours");
        assert_eq!(look.theme().name, "Rose");
        assert!(!look.sets_egui_visuals());
        for dark in [false, true] {
            assert_eq!(look.tokens(dark).shape.radius, 3.0);
        }
    }

    #[test]
    fn each_look_has_its_theme() {
        assert_eq!(*Look::shadcn().theme(), Theme::neutral());
        assert_eq!(*Look::fastframe().theme(), Theme::fastframe());
        assert_eq!(*Look::studio().theme(), Theme::studio());
        assert_eq!(*Look::signal().theme(), Theme::signal());
    }
}
