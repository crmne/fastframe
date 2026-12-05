//! Themed components for egui apps: shared colour names, sizes and
//! variants, drawn with egui.
//!
//! How the components look comes from two choices, made apart:
//!
//! - a [`Look`] decides shape: each component's style, corners, density,
//!   the type scale, motion and depth. [`Look::fastframe`] (the default)
//!   is fastframe-ui's own, from the desktop look its apps share
//!   ([`fastframe_styles`]); [`Look::signal`] is another of its own,
//!   [`Look::shadcn`] is shadcn/ui's and [`Look::studio`] the denser,
//!   darker one.
//! - a [`Theme`] decides colour, in a light and a dark appearance. Every
//!   look has its own, and takes any other: the built-in ones
//!   ([`Theme::built_in`]) or any theme file in the JSON format
//!   [`Theme::from_json`] reads ([`presets`]).
//!
//! ```
//! use fastframe_ui::{Button, Look, Theme};
//!
//! fn ui(ui: &mut egui::Ui) {
//!     if ui.add(Button::primary("Save")).clicked() {
//!         // save
//!     }
//!     ui.add(Button::new("Cancel").small());
//! }
//!
//! fn setup(ctx: &egui::Context) {
//!     // fastframe's look in Catppuccin, a bundled theme file.
//!     let catppuccin = Theme::named("Catppuccin").unwrap_or_else(Theme::neutral);
//!     fastframe_ui::set_look(ctx, Look::fastframe().with_theme(catppuccin));
//! }
//! # let ctx = egui::Context::default();
//! # setup(&ctx);
//! ```
//!
//! Components read the result, the [`Tokens`] for the current appearance,
//! with [`tokens`]. With nothing set they draw the fastframe look in its
//! own theme, following egui's own appearance. An app with its own
//! palette builds colours from fastframe's shared colour names with
//! [`Colors::from_base`].
//!
//! Labels holding Hebrew, Arabic or other right-to-left text read in visual
//! order in an app built against the apps' egui fork: see [`bidi`].

#![warn(missing_debug_implementations)]

mod alert;
mod attachment;
mod avatar;
mod badge;
pub mod bidi;
mod breadcrumb;
mod bubble;
mod button;
mod button_group;
mod calendar;
mod carousel;
mod checkbox;
mod clipboard;
mod color;
mod color_picker;
mod combobox;
mod command;
mod contrast;
mod control;
mod date_picker;
mod derived_style;
mod description_list;
mod dialog;
mod disclosure;
mod dropdown_button;
mod empty;
pub mod environment;
pub mod fastframe_styles;
mod focus;
mod form;
mod grid_layout;
mod group_box;
mod hover_card;
mod icon;
mod image;
mod input;
mod kbd;
mod keys;
mod label;
mod link;
mod list;
mod look;
mod marker;
mod menu;
mod message;
mod message_scroller;
mod notification;
mod number_input;
mod otp_input;
mod pagination;
pub mod paint;
mod picker;
mod popover;
pub mod presets;
mod progress;
mod questionnaire;
mod rating;
mod resizable;
mod rich_text;
mod scrollable;
mod separator;
mod settings;
mod sheet;
mod shimmer;
mod sidebar;
pub mod signal_styles;
mod skeleton;
mod slider;
mod speech;
mod spinner;
mod status_bar;
mod stepper;
pub mod studio_styles;
mod table;
mod tabs;
mod tag;
mod tailwind;
mod text_view;
mod textarea;
mod theme;
mod themes;
mod time_field;
mod title_bar;
mod toggle;
mod toolbar;
mod tooltip;
mod tree;
mod virtual_list;

pub mod metrics;
// Foundations:
pub mod motion;
mod typography;
mod view_that_fits;
// Modifiers and the app shell:
mod drag;
mod editable_text;
mod modifiers;
mod split_view;

pub use button::{
    Button, ButtonColors, ButtonConfiguration, ButtonRole, ButtonStyle, Rounded, Tint,
    button_styles,
};
pub use control::{Control, ControlState};
pub use environment::UiExt;
pub use focus::keyboard_focused;
// Form controls:
pub use rating::Rating;
pub use slider::Slider;
pub use toggle::{Toggle, ToggleConfiguration, ToggleLayout, ToggleStyle, toggle_styles};
// Display:
pub use avatar::{Avatar, AvatarGroup};
pub use badge::{Badge, BadgeConfiguration, BadgeMark, BadgeStyle, badge_styles};
pub use empty::Empty;
pub use kbd::{Kbd, KeycapStyle};
pub use progress::{Progress, ProgressConfiguration, ProgressStyle, progress_styles};
pub use separator::Separator;
pub use skeleton::Skeleton;
pub use tag::{Tag, TagColor, TagColors, TagConfiguration, TagStyle, tag_styles};
// Layout and feedback:
pub use alert::{
    Alert, AlertClose, AlertConfiguration, AlertLayout, AlertResponse, AlertStyle, alert_styles,
};
pub use button_group::{ButtonGroup, ButtonGroupResponse};
pub use description_list::DescriptionList;
pub use disclosure::{
    Disclosure, DisclosureBody, DisclosureConfiguration, DisclosureGroup, DisclosureGroupUi,
    DisclosureHeader, DisclosureResponse, DisclosureStyle, disclosure_styles,
};
pub use group_box::{GroupBox, GroupBoxConfiguration, GroupBoxStyle, group_box_styles};
pub use link::Link;
pub use pagination::Pagination;
pub use stepper::{Stepper, StepperItem};
// Wave 2, menus:
pub use dropdown_button::{DropdownButton, DropdownButtonResponse};
pub use hover_card::HoverCard;
pub use menu::{
    Menu, MenuItem, MenuItemColors, MenuItemConfiguration, MenuStyle, MenuUi, Submenu, menu_styles,
};
pub use popover::{Popover, PopoverPlacement};
// Wave 2, overlays:
pub use dialog::{
    AlertDialog, AlertDialogAction, AlertDialogResponse, Dialog, DialogEntrance, DialogResponse,
};
pub use notification::{
    Notification, NotificationEvent, NotificationEventKind, NotificationId, NotificationPlacement,
    NotificationSettings, NotificationType, Notifications, NotificationsResponse,
};
pub use sheet::{Sheet, SheetPlacement, SheetResponse};
// Wave 2, inputs:
pub use clipboard::Clipboard;
pub use form::{Field, Form, FormUi};
pub use input::{
    Input, InputConfiguration, InputGroup, InputKind, InputResponse, InputState, InputStyle,
    input_styles,
};
pub use label::Label;
pub use number_input::NumberInput;
pub use otp_input::OtpInput;
pub use textarea::Textarea;
// Wave 2, selection:
pub use breadcrumb::{Breadcrumb, BreadcrumbItem, BreadcrumbResponse};
pub use combobox::Combobox;
pub use command::{
    Command, CommandDialog, CommandGroup, CommandIndex, CommandItem, CommandResponse,
};
pub use picker::{
    Picker, PickerConfiguration, PickerGroupConfiguration, PickerLayout, PickerOption,
    PickerPicture, PickerStyle, PicturePainter, picker_styles,
};
pub use tabs::{
    Tab, TabBar, TabBarConfiguration, TabBarResponse, TabBarStyle, TabConfiguration, TabMetrics,
    tab_bar_styles,
};
// Wave 2, data:
pub use list::{List, ListIndex, ListResponse, ListRow, ListSection, ListState};
pub use scrollable::{Scrollable, ScrollbarMode, wheel_notches};
pub use table::{
    Column, ColumnPreset, ColumnPresets, ColumnSort, ColumnWidths, Pick, PresetNameProblem,
    RowState, Selection, SortCycle, SortKey, StableOrder, Table, TableCell, TableDelegate,
    TableHeaderConfiguration, TablePrefetch, TableResponse, TableRowConfiguration, TableRowOverlay,
    TableRows, TableScrollbar, TableSort, TableState, TableStyle, TableViewport, sort_rows,
    table_styles,
};
pub use tree::{Tree, TreeItem, TreeResponse, TreeState};
pub use virtual_list::{VirtualList, VirtualListResponse};
// Wave 2, chrome:
pub use grid_layout::{GridArea, GridAxis, GridLayout, GridLayoutResponse};
pub use resizable::{
    ResizableAxis, ResizablePanel, ResizablePanelGroup, ResizableResponse, ResizeHandle,
};
pub use settings::{
    SettingGroupUi, SettingItem, SettingPageUi, Settings, SettingsResponse, SettingsUi,
};
pub use sidebar::{
    Sidebar, SidebarCollapsible, SidebarFold, SidebarHeader, SidebarMenuItem, SidebarResponse,
    SidebarSide, SidebarSubmenuResponse, SidebarToggleButton, SidebarUi,
};
pub use status_bar::{StatusBar, StatusBarUi};
pub use title_bar::{TitleBar, TitleBarUi};
pub use toolbar::{Toolbar, ToolbarUi};
// Wave 2, media:
pub use calendar::{CalendarLabels, Date, DateRange, Weekday, days_in_month, is_leap_year};
pub use carousel::{Carousel, CarouselIndicators};
pub use color::contrast_ratio;
pub use color_picker::ColorPicker;
pub use contrast::ContrastIssue;
pub use date_picker::{
    DatePicker, DatePickerConfiguration, DatePickerState, DatePickerStyle, DatePreset,
    date_picker_styles,
};
pub use icon::{Icon, IconWidget};
pub use image::{Image, ObjectFit};
pub use shimmer::{Shimmer, ShimmerSpread};
pub use time_field::{HourCycle, Time, TimeField, TimePrecision};
// Wave 2, chat:
pub use attachment::{
    Attachment, AttachmentGroup, AttachmentKind, AttachmentResponse, AttachmentStatus,
};
pub use bubble::{
    Bubble, BubblePosition, BubbleReactionSide, BubbleResponse, BubbleTail, BubbleVariant,
};
pub use look::{Look, look, set_look, set_theme};
pub use marker::{Marker, MarkerAlignment, MarkerChip, MarkerLoadingStyle, MarkerVariant};
pub use message::{Message, MessageAlignment, MessageResponse, MessageStatus};
pub use message_scroller::{MessageScroller, MessageScrollerResponse, MessageScrollerState};
pub use metrics::Metrics;
pub use questionnaire::{
    Questionnaire, QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireError,
    QuestionnaireEvent, QuestionnaireInput, QuestionnaireItem, QuestionnaireLabels,
    QuestionnaireNavigation, QuestionnaireResponse, QuestionnaireSchemaError,
    QuestionnaireShortcuts, QuestionnaireState, QuestionnaireStatus, QuestionnaireSubmission,
    QuestionnaireSubmissionItem, QuestionnaireValidation, QuestionnaireValidator,
};
pub use speech::{
    AudioWaveform, SpeechButton, SpeechIndicator, SpeechLevels, SpeechStatus, SpeechWaveform,
    waveform_peaks,
};
pub use text_view::{TextView, TextViewResponse};
pub use theme::{
    BarColors, BaseColors, ButtonFills, ChartColors, Colors, ControlColors, ControlSizes,
    Elevation, Fill, FocusRing, Hues, LinkColors, RowColors, ScrollbarColors, SegmentFill,
    ShadowColors, ShadowShape, Shadows, Shape, SidebarColors, Spacing, SurfaceColors, TabColors,
    Tokens, tokens,
};
pub use themes::{Theme, ThemeError};
pub use tooltip::{Tooltip, TooltipPlacement};
// Foundations:
pub use motion::{Curve, Motion, Speed};
pub use typography::{TextRole, TypeScale, TypeStyle, Weight};
pub use view_that_fits::ViewThatFits;
// Modifiers and the app shell:
pub use drag::{DragGhost, DragStyle, DropConfiguration, DropState, drag_styles};
pub use editable_text::{
    EditableText, EditableTextActivation, EditableTextConfiguration, EditableTextResponse,
    EditableTextState, EditableTextStyle, editable_text_styles,
};
pub use list::ListMove;
pub use modifiers::ResponseExt;
pub use scrollable::ScrollOutputExt;
pub use split_view::{
    Inspector, InspectorPane, SplitColumn, SplitView, SplitViewResponse, SplitViewState,
};

/// How large a component draws.
///
/// A size picks one of the look's four sets of numbers in
/// [`ControlSizes`] (its height, padding, text and icon size) and the
/// other per-size tokens in [`Metrics`]. The shadcn look's are shadcn/ui's
/// button and input sizes (`apps/v4/registry/new-york-v4/ui/button.tsx`):
/// 24, 32, 36 and 40 points tall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    /// The smallest (`xs`).
    XSmall,
    /// Small (`sm`).
    Small,
    /// The default (`default`).
    #[default]
    Medium,
    /// The largest, with wider padding (`lg`).
    Large,
}

/// One value for each [`Size`], read with `values[size]`: how a look
/// gives each size its own height, padding or row.
///
/// ```
/// use fastframe_ui::{PerSize, Size};
///
/// let heights = PerSize::new(24.0, 30.0, 34.0, 36.0);
/// assert_eq!(heights[Size::Small], 30.0);
/// assert_eq!(PerSize::all(13.0)[Size::Large], 13.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PerSize<T> {
    /// The value at [`Size::XSmall`].
    pub xsmall: T,
    /// The value at [`Size::Small`].
    pub small: T,
    /// The value at [`Size::Medium`].
    pub medium: T,
    /// The value at [`Size::Large`].
    pub large: T,
}

impl<T> PerSize<T> {
    /// These values, from the smallest size to the largest.
    #[must_use]
    pub const fn new(xsmall: T, small: T, medium: T, large: T) -> Self {
        Self {
            xsmall,
            small,
            medium,
            large,
        }
    }

    /// The values, from the smallest size to the largest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        [&self.xsmall, &self.small, &self.medium, &self.large].into_iter()
    }

    /// Each value changed by `f`.
    #[must_use]
    pub fn map<U>(self, mut f: impl FnMut(T) -> U) -> PerSize<U> {
        PerSize::new(f(self.xsmall), f(self.small), f(self.medium), f(self.large))
    }
}

impl<T: Copy> PerSize<T> {
    /// `value` at every size.
    #[must_use]
    pub const fn all(value: T) -> Self {
        Self::new(value, value, value, value)
    }
}

impl<T> IntoIterator for PerSize<T> {
    type Item = T;
    type IntoIter = std::array::IntoIter<T, 4>;

    /// The values, from the smallest size to the largest.
    fn into_iter(self) -> Self::IntoIter {
        [self.xsmall, self.small, self.medium, self.large].into_iter()
    }
}

impl<T> std::ops::Index<Size> for PerSize<T> {
    type Output = T;

    fn index(&self, size: Size) -> &T {
        match size {
            Size::XSmall => &self.xsmall,
            Size::Small => &self.small,
            Size::Medium => &self.medium,
            Size::Large => &self.large,
        }
    }
}

impl<T> std::ops::IndexMut<Size> for PerSize<T> {
    fn index_mut(&mut self, size: Size) -> &mut T {
        match size {
            Size::XSmall => &mut self.xsmall,
            Size::Small => &mut self.small,
            Size::Medium => &mut self.medium,
            Size::Large => &mut self.large,
        }
    }
}

/// The geometry checks over every look and size.
#[cfg(test)]
mod geometry_tests;

/// Rich text in the components that lay text out themselves.
#[cfg(test)]
mod rich_text_tests;

/// Components that take the next automatic id for their own.
/// They read a debug-build hook in egui, so they run only in debug builds.
#[cfg(all(test, debug_assertions))]
mod auto_id_tests;

/// Runs one frame of `add` in a fresh context, in the default look, for
/// tests.
#[cfg(test)]
pub(crate) fn test_ui(add: impl FnMut(&mut egui::Ui)) {
    run_test_ui(&egui::Context::default(), add);
}

/// Runs one frame of `add` in a fresh context in the shadcn look, for
/// tests of shadcn's sizes and colours.
#[cfg(test)]
pub(crate) fn shadcn_test_ui(add: impl FnMut(&mut egui::Ui)) {
    run_test_ui(&shadcn_context(), add);
}

#[cfg(test)]
fn run_test_ui(ctx: &egui::Context, mut add: impl FnMut(&mut egui::Ui)) {
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
    output.textures_delta.clear();
}

/// A fresh context in the shadcn look, for tests of shadcn's sizes and
/// colours.
#[cfg(test)]
pub(crate) fn shadcn_context() -> egui::Context {
    let ctx = egui::Context::default();
    set_look(&ctx, Look::shadcn());
    ctx
}
