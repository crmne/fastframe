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

use std::sync::Arc;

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

struct ButtonStyleKey;

impl Key for ButtonStyleKey {
    type Value = Arc<dyn ButtonStyle>;
    const NAME: &'static str = "fastframe-ui-env-button-style";
}

struct ControlSizeKey;

impl Key for ControlSizeKey {
    type Value = Size;
    const NAME: &'static str = "fastframe-ui-env-control-size";
}

/// Sets `value` for everything `add_contents` draws.
pub fn with<K: Key, R>(ui: &mut Ui, value: K::Value, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::unique(K::NAME);
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<K::Value>>(id)
            .push(value);
    });
    let inner = add_contents(ui);
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<K::Value>>(id).pop();
    });
    inner
}

/// The value set around this point, if any.
pub fn get<K: Key>(ctx: &Context) -> Option<K::Value> {
    // Peeks at the stack in place: `get_temp` would clone all of it.
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<K::Value>>(Id::unique(K::NAME))
            .last()
            .cloned()
    })
}

/// The button style set around this point, if any.
pub(crate) fn button_style(ctx: &Context) -> Option<Arc<dyn ButtonStyle>> {
    get::<ButtonStyleKey>(ctx)
}

/// The control size set around this point, if any, as
/// [`UiExt::control_size`] sets it.
pub fn control_size(ctx: &Context) -> Option<Size> {
    get::<ControlSizeKey>(ctx)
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
}
