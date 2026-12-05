//! Values a part of the window hands down to every component inside it,
//! as SwiftUI's environment does: a button style, a control size.
//!
//! ```
//! # fn ui(ui: &mut egui::Ui) {
//! use fastframe_ui::{Button, Size, UiExt, button_styles};
//!
//! ui.control_size(Size::Small, |ui| {
//!     ui.button_style(button_styles::Ghost, |ui| {
//!         ui.add(Button::new("Cut"));
//!         ui.add(Button::new("Copy"));
//!     });
//! });
//! # }
//! ```
//!
//! A value is set for the closure that `ui.button_style(...)` and its
//! siblings run, and gone once it returns. In immediate mode everything
//! drawn inside it is drawn while it runs, popups and menus included, so a
//! stack held on the context follows the nesting exactly. Reading a value
//! is one lookup in egui's memory, a few nanoseconds per component.

use std::any::{Any, TypeId};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Context, Id, Ui};

use crate::Size;
use crate::button::ButtonStyle;

/// One kind of value in the environment. A component that hands a value
/// down declares a key for it next to its own code, with a [`UiExt`]
/// method that calls [`with`] and a reader that calls [`get`].
///
/// Crates that add components, such as `fastframe-ui-diff`, declare their
/// keys the same way, with an extension trait of their own for the
/// setter.
pub trait Key: 'static {
    /// What the key holds, such as `Arc<dyn MyStyle>`.
    type Value: Clone + Send + Sync + 'static;
    /// A name no other key uses: prefix it with your crate's name.
    const NAME: &'static str;
}

/// Declares a component's style key: a [`Key`] holding `Arc<dyn Trait>`
/// and its [`StyleKey`].
macro_rules! style_key {
    ($(#[$meta:meta])* $key:ident, $style:path, $name:literal) => {
        $(#[$meta])*
        #[derive(Debug)]
        pub struct $key;

        impl $crate::environment::Key for $key {
            type Value = ::std::sync::Arc<dyn $style>;
            const NAME: &'static str = $name;
        }

        impl $crate::environment::StyleKey for $key {
            type Style = dyn $style;

            fn type_of(style: &Self::Style) -> ::std::any::TypeId {
                let style: &dyn ::std::any::Any = style;
                style.type_id()
            }
        }

        impl<S: $style> $crate::environment::Holds<S> for $key {
            fn hold(style: S) -> ::std::sync::Arc<dyn $style> {
                ::std::sync::Arc::new(style)
            }
        }
    };
}
pub(crate) use style_key;

/// Names the key each built-in style is drawn through, so
/// [`Look::replace`](crate::Look::replace) can find it.
macro_rules! built_in {
    ($key:ident: $($style:path),+ $(,)?) => {
        $(impl BuiltInStyle for $style {
            type Key = $key;
        })+
    };
}

style_key!(
    /// The key of the [`ButtonStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    ButtonStyleKey,
    ButtonStyle,
    "fastframe-ui-env-button-style"
);

pub use crate::alert::AlertStyleKey;
pub use crate::badge::BadgeStyleKey;
pub use crate::date_picker::DatePickerStyleKey;
pub use crate::disclosure::DisclosureStyleKey;
pub use crate::drag::DragStyleKey;
pub use crate::editable_text::EditableTextStyleKey;
pub use crate::group_box::GroupBoxStyleKey;
pub use crate::input::InputStyleKey;
pub use crate::menu::MenuStyleKey;
pub use crate::picker::PickerStyleKey;
pub use crate::progress::ProgressStyleKey;
pub use crate::table::TableStyleKey;
pub use crate::tabs::TabBarStyleKey;
pub use crate::tag::TagStyleKey;
pub use crate::toggle::ToggleStyleKey;

struct ControlSizeKey;

impl Key for ControlSizeKey {
    type Value = Size;
    const NAME: &'static str = "fastframe-ui-env-control-size";
}

/// The key of the colour the surface being drawn on is filled with, which
/// a component cutting itself out of what is behind it paints its ring in:
/// an avatar group's avatars, a badge on a corner. Bars, sidebars and
/// floating surfaces that fill themselves set it for what they hold; an
/// app that fills a panel of its own sets it with [`with`] (`with::<BackdropKey, _>(ui,
/// color, |ui| ...)`). Read it with [`backdrop`].
#[derive(Debug)]
pub struct BackdropKey;

impl Key for BackdropKey {
    type Value = egui::Color32;
    const NAME: &'static str = "fastframe-ui-env-backdrop";
}

/// What the context keeps for one key: the values set around the point
/// being drawn, innermost last, and what the [`Look`](crate::Look) gives.
#[derive(Clone)]
struct Slot<V> {
    stack: Vec<V>,
    /// The look's value for the key: what a component takes when nothing
    /// around it sets one.
    look: Option<V>,
    /// The look's replacements for built-in styles, by the built-in
    /// style's type.
    replacements: Vec<(TypeId, V)>,
    /// Whether `look` and `replacements` are the current look's: false
    /// until a look sets them or the slot is first read, which sets the
    /// fastframe look first if the context has none.
    settled: bool,
}

impl<V> Default for Slot<V> {
    fn default() -> Self {
        Self {
            stack: Vec::new(),
            look: None,
            replacements: Vec::new(),
            settled: false,
        }
    }
}

/// Sets the fastframe look when the context has none yet, and marks
/// `K`'s slot as holding the look's values: what [`get`] and [`style`]
/// do once per key and context, the first time a slot is read.
fn settle<K: Key>(ctx: &Context) {
    crate::look::set_default(ctx);
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Slot<K::Value>>(slot_id::<K>())
            .settled = true;
    });
}

fn slot_id<K: Key>() -> Id {
    Id::unique(K::NAME)
}

/// Sets `value` for everything `add_contents` draws.
pub fn with<K: Key, R>(ui: &mut Ui, value: K::Value, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let id = slot_id::<K>();
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Slot<K::Value>>(id)
            .stack
            .push(value);
    });
    let inner = add_contents(ui);
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Slot<K::Value>>(id)
            .stack
            .pop();
    });
    inner
}

/// The value set around this point, else the [`Look`](crate::Look)'s, if
/// either has one.
pub fn get<K: Key>(ctx: &Context) -> Option<K::Value> {
    // Peeks at the slot in place: `get_temp` would clone all of it.
    let peek = |data: &mut egui::util::IdTypeMap| {
        let slot = data.get_temp_mut_or_default::<Slot<K::Value>>(slot_id::<K>());
        slot.settled
            .then(|| slot.stack.last().or(slot.look.as_ref()).cloned())
    };
    if let Some(value) = ctx.data_mut(peek) {
        return value;
    }
    settle::<K>(ctx);
    ctx.data_mut(peek).flatten()
}

/// A key whose value is a style, so a [`Look`](crate::Look) can replace
/// the built-in styles it holds as well as give a default.
///
/// Every component's style key is one; a crate beside fastframe-ui
/// declares its own the same way:
///
/// ```
/// use std::any::{Any, TypeId};
/// use std::sync::Arc;
/// use fastframe_ui::environment::{BuiltInStyle, Holds, Key, StyleKey};
///
/// pub trait MeterStyle: Send + Sync + Any {}
///
/// pub struct MeterStyleKey;
///
/// impl Key for MeterStyleKey {
///     type Value = Arc<dyn MeterStyle>;
///     const NAME: &'static str = "my-crate-env-meter-style";
/// }
///
/// impl StyleKey for MeterStyleKey {
///     type Style = dyn MeterStyle;
///
///     fn type_of(style: &Self::Style) -> TypeId {
///         let style: &dyn Any = style;
///         style.type_id()
///     }
/// }
///
/// // Every meter style is one the key holds...
/// impl<S: MeterStyle> Holds<S> for MeterStyleKey {
///     fn hold(style: S) -> Arc<dyn MeterStyle> {
///         Arc::new(style)
///     }
/// }
///
/// // ...and a built-in a look can replace says which key draws it.
/// pub struct Gauge;
///
/// impl MeterStyle for Gauge {}
///
/// impl BuiltInStyle for Gauge {
///     type Key = MeterStyleKey;
/// }
/// ```
pub trait StyleKey: Key<Value = Arc<Self::Style>> {
    /// The style trait, as a trait object: `dyn ButtonStyle`.
    type Style: ?Sized + Send + Sync + 'static;

    /// The type of the style behind `style`, which a look's replacement
    /// is keyed by.
    fn type_of(style: &Self::Style) -> TypeId;
}

/// A [`StyleKey`] that holds a style of type `S`: every style key holds
/// every type that implements its trait, so
/// [`Look::replace`](crate::Look::replace) takes the style itself.
pub trait Holds<S>: StyleKey {
    /// Shares `style` as the key's value.
    fn hold(style: S) -> Arc<Self::Style>;
}

/// A built-in style a [`Look`](crate::Look) can replace, such as
/// [`button_styles::Outline`](crate::button_styles::Outline), with the key
/// it is drawn through, so
/// `look.replace(button_styles::Outline, MyOutline)` needs no key named.
pub trait BuiltInStyle: Any {
    /// The key a component reads this style through.
    type Key: StyleKey;
}

built_in!(AlertStyleKey: crate::alert_styles::Banner, crate::alert_styles::Callout, crate::alert_styles::Standard);
built_in!(BadgeStyleKey: crate::badge_styles::Standard);
built_in!(ButtonStyleKey: crate::button_styles::Ghost, crate::button_styles::Link, crate::button_styles::Outline, crate::button_styles::Pill, crate::button_styles::Plain, crate::button_styles::Standard);
built_in!(DatePickerStyleKey: crate::date_picker_styles::Field, crate::date_picker_styles::Graphical);
built_in!(DisclosureStyleKey: crate::disclosure_styles::Accordion, crate::disclosure_styles::Row);
built_in!(DragStyleKey: crate::drag_styles::Outline, crate::drag_styles::Row, crate::drag_styles::Standard);
built_in!(EditableTextStyleKey: crate::editable_text_styles::Field, crate::editable_text_styles::Underline);
built_in!(GroupBoxStyleKey: crate::group_box_styles::Fill, crate::group_box_styles::Outline, crate::group_box_styles::Plain);
built_in!(InputStyleKey: crate::input_styles::Bordered, crate::input_styles::Inline, crate::input_styles::Plain);
built_in!(MenuStyleKey: crate::menu_styles::Standard);
built_in!(PickerStyleKey: crate::picker_styles::Cards, crate::picker_styles::Menu, crate::picker_styles::PictureCards, crate::picker_styles::Radio, crate::picker_styles::Segmented, crate::picker_styles::Tiles);
built_in!(ProgressStyleKey: crate::progress_styles::Automatic, crate::progress_styles::Bars, crate::progress_styles::Circular, crate::progress_styles::Dots, crate::progress_styles::Linear, crate::progress_styles::Orbit, crate::progress_styles::Ring);
built_in!(TableStyleKey: crate::table_styles::Standard);
built_in!(TagStyleKey: crate::tag_styles::Filled, crate::tag_styles::Outline);
built_in!(TabBarStyleKey: crate::tab_bar_styles::Standard, crate::tab_bar_styles::Outline, crate::tab_bar_styles::Pill, crate::tab_bar_styles::Segmented, crate::tab_bar_styles::Underline);
built_in!(ToggleStyleKey: crate::toggle_styles::Button, crate::toggle_styles::Checkbox, crate::toggle_styles::OutlineButton, crate::toggle_styles::Switch);

/// The style a component draws with, borrowed (its own, or a built-in) or
/// shared (from the environment or the look). Derefs to the style.
#[derive(Debug)]
pub enum Styled<'a, S: ?Sized + 'static> {
    /// A style the component holds a reference to.
    Borrowed(&'a S),
    /// A style set around the component or by the look.
    Shared(Arc<S>),
}

impl<S: ?Sized + 'static> Clone for Styled<'_, S> {
    fn clone(&self) -> Self {
        match self {
            Self::Borrowed(style) => Self::Borrowed(style),
            Self::Shared(style) => Self::Shared(Arc::clone(style)),
        }
    }
}

impl<S: ?Sized + 'static> std::ops::Deref for Styled<'_, S> {
    type Target = S;

    fn deref(&self) -> &S {
        match self {
            Self::Borrowed(style) => style,
            Self::Shared(style) => style,
        }
    }
}

/// The style a component draws with: `own`, else the one set around this
/// point, else the [`Look`](crate::Look)'s, else `default`; and when that
/// is a built-in style the look replaces, the look's replacement.
///
/// One lookup in egui's memory, as [`get`] is, with nothing allocated.
pub fn style<'a, K: StyleKey>(
    ctx: &Context,
    own: Option<&'a K::Style>,
    default: &'a K::Style,
) -> Styled<'a, K::Style> {
    // A component's own style needs no lookup until some look replaces
    // built-in styles, once the context has a look.
    if let Some(style) = own
        && !REPLACING.load(Ordering::Relaxed)
        && crate::look::is_set(ctx)
    {
        return Styled::Borrowed(style);
    }
    let resolve = |data: &mut egui::util::IdTypeMap| {
        let slot = data.get_temp_mut_or_default::<Slot<K::Value>>(slot_id::<K>());
        if !slot.settled {
            return None;
        }
        let chosen = match (own, slot.stack.last()) {
            (Some(style), _) => Styled::Borrowed(style),
            (None, Some(style)) => Styled::Shared(Arc::clone(style)),
            (None, None) => match &slot.look {
                // The look's own default is never replaced again.
                Some(style) => return Some(Styled::Shared(Arc::clone(style))),
                None => Styled::Borrowed(default),
            },
        };
        if slot.replacements.is_empty() {
            return Some(chosen);
        }
        let kind = K::type_of(&chosen);
        Some(match slot.replacements.iter().find(|(id, _)| *id == kind) {
            Some((_, style)) => Styled::Shared(Arc::clone(style)),
            None => chosen,
        })
    };
    if let Some(style) = ctx.data_mut(resolve) {
        return style;
    }
    settle::<K>(ctx);
    ctx.data_mut(resolve)
        .unwrap_or_else(|| unreachable!("settle marks the slot settled"))
}

/// Whether any look in this process has replaced a built-in style, so a
/// component with a style of its own must check for a replacement.
static REPLACING: AtomicBool = AtomicBool::new(false);

/// Sets the look's value for `K`, or clears it with `None`, with its
/// replacements, for [`set_look`](crate::set_look).
pub(crate) fn set_look_value<K: Key>(
    ctx: &Context,
    value: Option<K::Value>,
    replacements: Vec<(TypeId, K::Value)>,
) {
    if !replacements.is_empty() {
        REPLACING.store(true, Ordering::Relaxed);
    }
    ctx.data_mut(|data| {
        let slot = data.get_temp_mut_or_default::<Slot<K::Value>>(slot_id::<K>());
        slot.look = value;
        slot.replacements = replacements;
        slot.settled = true;
    });
}

/// The control size set around this point, if any, as
/// [`UiExt::control_size`] sets it.
pub fn control_size(ctx: &Context) -> Option<Size> {
    get::<ControlSizeKey>(ctx)
}

/// The colour of the surface being drawn on, as [`BackdropKey`] sets it:
/// the theme's background where nothing fills its own.
pub fn backdrop(ctx: &Context) -> egui::Color32 {
    get::<BackdropKey>(ctx).unwrap_or_else(|| crate::tokens(ctx).background)
}

/// Sets environment values for everything a closure draws.
pub trait UiExt {
    /// Draws every [`Button`](crate::Button) inside `add_contents` that
    /// does not choose a style of its own with `style`, like SwiftUI's
    /// `.buttonStyle(_:)`.
    fn button_style<R>(
        &mut self,
        style: impl ButtonStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Gives every control inside `add_contents` that does not choose a
    /// size of its own this size, like SwiftUI's `.controlSize(_:)`.
    fn control_size<R>(&mut self, size: Size, add_contents: impl FnOnce(&mut Ui) -> R) -> R;

    /// Draws every [`Toggle`](crate::Toggle) inside `add_contents` that
    /// does not choose a style of its own with `style`, like SwiftUI's
    /// `.toggleStyle(_:)`.
    fn toggle_style<R>(
        &mut self,
        style: impl crate::ToggleStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Disclosure`](crate::Disclosure) and
    /// [`DisclosureGroup`](crate::DisclosureGroup) inside `add_contents`
    /// that does not choose a style of its own with `style`, like
    /// SwiftUI's `.disclosureGroupStyle(_:)`.
    fn disclosure_style<R>(
        &mut self,
        style: impl crate::DisclosureStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Progress`](crate::Progress) inside `add_contents`
    /// that does not choose a style of its own with `style`, like
    /// SwiftUI's `.progressViewStyle(_:)`.
    fn progress_style<R>(
        &mut self,
        style: impl crate::ProgressStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`DatePicker`](crate::DatePicker) inside
    /// `add_contents` that does not choose a style of its own with
    /// `style`, like SwiftUI's `.datePickerStyle(_:)`.
    fn date_picker_style<R>(
        &mut self,
        style: impl crate::DatePickerStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws the frame of every text field inside `add_contents` that does
    /// not choose a style of its own: [`Input`](crate::Input),
    /// [`Textarea`](crate::Textarea), [`InputGroup`](crate::InputGroup),
    /// [`NumberInput`](crate::NumberInput) and
    /// [`OtpInput`](crate::OtpInput), like SwiftUI's `.textFieldStyle(_:)`.
    fn input_style<R>(
        &mut self,
        style: impl crate::InputStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Alert`](crate::Alert) inside `add_contents` that does
    /// not choose a style of its own with `style`.
    fn alert_style<R>(
        &mut self,
        style: impl crate::AlertStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`GroupBox`](crate::GroupBox) inside `add_contents`
    /// that does not choose a style of its own with `style`, like SwiftUI's
    /// `.groupBoxStyle(_:)`. A [`Settings`](crate::Settings) view's groups
    /// take it too.
    fn group_box_style<R>(
        &mut self,
        style: impl crate::GroupBoxStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Table`](crate::Table) inside `add_contents` that
    /// does not choose a style of its own with `style`.
    fn table_style<R>(
        &mut self,
        style: impl crate::TableStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`TabBar`](crate::TabBar) inside `add_contents` that
    /// does not choose a style of its own with `style`, like SwiftUI's
    /// `.tabViewStyle(_:)`.
    fn tab_bar_style<R>(
        &mut self,
        style: impl crate::TabBarStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Tag`](crate::Tag) inside `add_contents` that does not
    /// choose a style of its own with `style`.
    fn tag_style<R>(
        &mut self,
        style: impl crate::TagStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Badge`](crate::Badge) inside `add_contents` that does
    /// not choose a style of its own with `style`.
    fn badge_style<R>(
        &mut self,
        style: impl crate::BadgeStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Menu`](crate::Menu) opened inside `add_contents` that
    /// does not choose a style of its own with `style`, like SwiftUI's
    /// `.menuStyle(_:)`.
    fn menu_style<R>(
        &mut self,
        style: impl crate::MenuStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`Picker`](crate::Picker) inside `add_contents` that
    /// does not choose a style of its own with `style`, like SwiftUI's
    /// `.pickerStyle(_:)`.
    fn picker_style<R>(
        &mut self,
        style: impl crate::PickerStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws the text inside `add_contents` in `role`, like SwiftUI's
    /// `.font(_:)`: every [`Label`](crate::Label) that does not choose a
    /// role or size of its own, and egui's own labels, buttons and text
    /// fields, which take the role's font.
    fn text_style<R>(
        &mut self,
        role: crate::TextRole,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every drag ghost and drop target inside `add_contents` with
    /// `style`.
    fn drag_style<R>(
        &mut self,
        style: impl crate::DragStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;

    /// Draws every [`EditableText`](crate::EditableText) inside
    /// `add_contents` that does not choose a style of its own with `style`.
    fn editable_text_style<R>(
        &mut self,
        style: impl crate::EditableTextStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;
}

impl UiExt for Ui {
    fn button_style<R>(
        &mut self,
        style: impl ButtonStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<ButtonStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn control_size<R>(&mut self, size: Size, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        with::<ControlSizeKey, R>(self, size, add_contents)
    }

    fn toggle_style<R>(
        &mut self,
        style: impl crate::ToggleStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::toggle::with_style(self, Arc::new(style), add_contents)
    }

    fn disclosure_style<R>(
        &mut self,
        style: impl crate::DisclosureStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::disclosure::with_style(self, Arc::new(style), add_contents)
    }

    fn progress_style<R>(
        &mut self,
        style: impl crate::ProgressStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::progress::with_style(self, Arc::new(style), add_contents)
    }

    fn date_picker_style<R>(
        &mut self,
        style: impl crate::DatePickerStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::date_picker::with_style(self, Arc::new(style), add_contents)
    }

    fn input_style<R>(
        &mut self,
        style: impl crate::InputStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::input::InputStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn alert_style<R>(
        &mut self,
        style: impl crate::AlertStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::alert::AlertStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn group_box_style<R>(
        &mut self,
        style: impl crate::GroupBoxStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::group_box::GroupBoxStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn table_style<R>(
        &mut self,
        style: impl crate::TableStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::table::TableStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn tab_bar_style<R>(
        &mut self,
        style: impl crate::TabBarStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::tabs::TabBarStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn tag_style<R>(
        &mut self,
        style: impl crate::TagStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::tag::TagStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn badge_style<R>(
        &mut self,
        style: impl crate::BadgeStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::badge::BadgeStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn menu_style<R>(
        &mut self,
        style: impl crate::MenuStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        with::<crate::menu::MenuStyleKey, R>(self, Arc::new(style), add_contents)
    }

    fn picker_style<R>(
        &mut self,
        style: impl crate::PickerStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::picker::with_style(self, Arc::new(style), add_contents)
    }

    fn text_style<R>(
        &mut self,
        role: crate::TextRole,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::typography::with_text_role(self, role, add_contents)
    }

    fn drag_style<R>(
        &mut self,
        style: impl crate::DragStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::drag::with_style(self, Arc::new(style), add_contents)
    }

    fn editable_text_style<R>(
        &mut self,
        style: impl crate::EditableTextStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        crate::editable_text::with_style(self, Arc::new(style), add_contents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_lasts_as_long_as_its_closure_and_nests() {
        crate::test_ui(|ui| {
            assert_eq!(control_size(ui.ctx()), None);
            ui.control_size(Size::Small, |ui| {
                assert_eq!(control_size(ui.ctx()), Some(Size::Small));
                ui.control_size(Size::Large, |ui| {
                    assert_eq!(control_size(ui.ctx()), Some(Size::Large));
                });
                assert_eq!(control_size(ui.ctx()), Some(Size::Small));
            });
            assert_eq!(control_size(ui.ctx()), None);
        });
    }

    /// Bars, sidebars and floating surfaces hand down the colour they
    /// fill themselves with, so an avatar group's rings and a badge's
    /// cut-out match what is behind them; elsewhere it is the page's.
    #[test]
    fn surfaces_hand_down_the_colour_they_fill() {
        let ctx = egui::Context::default();
        let theme = crate::tokens(&ctx);
        let seen = std::cell::RefCell::new(Vec::<(&str, egui::Color32)>::new());
        let note = |name: &'static str, ui: &Ui| seen.borrow_mut().push((name, backdrop(ui.ctx())));
        for _ in 0..3 {
            seen.borrow_mut().clear();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                note("page", ui);
                crate::StatusBar::new().show(ui, |bar| bar.left(|ui| note("status bar", ui)));
                crate::Toolbar::new()
                    .attached()
                    .show(ui, |bar| note("attached toolbar", bar.ui()));
                crate::Sidebar::new("sidebar").show(ui, |nav| note("sidebar", nav.ui()));
                let trigger = ui.button("Share");
                crate::Popover::new()
                    .default_open(true)
                    .show(&trigger, |ui| note("popover", ui));
                crate::Dialog::new("dialog").show(ui.ctx(), &mut true, |ui| note("dialog", ui));
                note("page after", ui);
            });
            output.textures_delta.clear();
        }
        let seen = seen.into_inner();
        let colour = |name: &str| {
            seen.iter()
                .find(|(seen, _)| *seen == name)
                .map(|(_, colour)| *colour)
                .unwrap_or_else(|| panic!("{name} was drawn"))
        };
        assert_eq!(colour("page"), theme.background);
        assert_eq!(colour("status bar"), theme.bars.status);
        assert_eq!(colour("attached toolbar"), theme.table.background);
        assert_eq!(colour("sidebar"), theme.sidebar.background);
        assert_eq!(colour("popover"), theme.popover);
        assert_eq!(colour("dialog"), theme.popover);
        assert_eq!(colour("page after"), theme.background);
    }
}
