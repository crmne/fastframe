//! Themed components for egui apps, modelled on
//! [gpui-kit](https://gpui-kit.com/): the same colour names, sizes and
//! variants, drawn with egui.
//!
//! Every component reads the [`Theme`] set on the context. With none set,
//! it uses gpui-kit's default light or dark theme, following egui's own
//! appearance:
//!
//! ```
//! use fastframe_ui::{Button, Theme};
//!
//! fn ui(ui: &mut egui::Ui) {
//!     if ui.add(Button::primary("Save")).clicked() {
//!         // save
//!     }
//!     ui.add(Button::new("Cancel").small());
//! }
//!
//! fn setup(ctx: &egui::Context) {
//!     // Any gpui-kit theme file loads as is.
//!     let themes = fastframe_ui::presets::themes();
//!     let mocha = themes.into_iter().find(|t| t.name == "Catppuccin Mocha");
//!     fastframe_ui::set_theme(ctx, mocha.unwrap_or_else(Theme::dark));
//! }
//! # let ctx = egui::Context::default();
//! # setup(&ctx);
//! ```
//!
//! An app with its own palette builds a theme from fastframe's shared
//! colour names with [`Theme::from_base_colors`].

mod accordion;
mod alert;
mod avatar;
mod badge;
mod button;
mod button_group;
mod checkbox;
mod collapsible;
mod color;
mod description_list;
mod empty;
mod group_box;
mod kbd;
mod link;
mod pagination;
mod paint;
pub mod presets;
mod progress;
mod radio;
mod rating;
mod separator;
mod skeleton;
mod slider;
mod spinner;
mod stepper;
mod switch;
mod tag;
mod tailwind;
mod theme;
mod toggle;
mod tooltip;

pub use button::{Button, ButtonVariant, Rounded};
// Form controls:
pub use checkbox::Checkbox;
pub use radio::{Radio, RadioGroup};
pub use rating::Rating;
pub use slider::Slider;
pub use switch::Switch;
pub use toggle::{Toggle, ToggleGroup, ToggleVariant};
// Display:
pub use avatar::{Avatar, AvatarGroup};
pub use badge::Badge;
pub use empty::Empty;
pub use kbd::Kbd;
pub use progress::{Progress, ProgressCircle};
pub use separator::Separator;
pub use skeleton::Skeleton;
pub use spinner::Spinner;
pub use tag::{Tag, TagColor, TagVariant};
// Layout and feedback:
pub use accordion::{Accordion, AccordionItem, AccordionUi};
pub use alert::{Alert, AlertResponse, AlertVariant};
pub use button_group::{ButtonGroup, ButtonGroupResponse};
pub use collapsible::{Collapsible, CollapsibleResponse, CollapsibleTrigger};
pub use description_list::DescriptionList;
pub use group_box::{GroupBox, GroupBoxVariant};
pub use link::Link;
pub use pagination::Pagination;
pub use stepper::{Stepper, StepperItem};
pub use theme::{ButtonFills, Fill, Hues, Theme, apply, set_theme, theme};
pub use tooltip::{Tooltip, TooltipPlacement};

/// How large a component draws: its height, padding and text size.
///
/// The heights follow gpui-kit: 20, 24 and 32 points, with `Large` as tall
/// as `Medium` but with wider padding and larger text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    /// 20 points tall, 12-point text.
    XSmall,
    /// 24 points tall, 14-point text.
    Small,
    /// 32 points tall, 14-point text. The default.
    #[default]
    Medium,
    /// 32 points tall with wider padding, 16-point text.
    Large,
}

impl Size {
    /// The component's height, in points.
    #[must_use]
    pub fn height(self) -> f32 {
        match self {
            Self::XSmall => 20.0,
            Self::Small => 24.0,
            Self::Medium | Self::Large => 32.0,
        }
    }

    /// The text size, in points.
    #[must_use]
    pub fn text_size(self) -> f32 {
        match self {
            Self::XSmall => 12.0,
            Self::Small | Self::Medium => 14.0,
            Self::Large => 16.0,
        }
    }

    /// The horizontal padding of a labelled control, in points.
    #[must_use]
    pub fn padding(self) -> f32 {
        match self {
            Self::XSmall => 4.0,
            Self::Small => 8.0,
            Self::Medium => 10.0,
            Self::Large => 12.0,
        }
    }

    /// The size of an icon inside a control, in points.
    #[must_use]
    pub fn icon_size(self) -> f32 {
        match self {
            Self::XSmall => 12.0,
            Self::Small => 14.0,
            Self::Medium => 16.0,
            Self::Large => 18.0,
        }
    }
}

/// Runs one frame of `add` in a fresh context, for tests.
#[cfg(test)]
pub(crate) fn test_ui(mut add: impl FnMut(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
    output.textures_delta.clear();
}
