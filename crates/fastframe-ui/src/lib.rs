//! Themed components for egui apps, modelled on
//! [gpui-kit](https://gpui-kit.com/): the same colour names, sizes and
//! variants, drawn with egui.
//!
//! How the components look comes from two choices, made apart:
//!
//! - a [`Look`] decides shape: each component's style, corners, density,
//!   the type scale, motion and depth. [`Look::shadcn`] (the default) is
//!   shadcn/ui's as gpui-kit draws it; [`Look::fastframe`] is
//!   fastframe-ui's own, from the desktop look its apps share
//!   ([`fastframe_styles`]); [`Look::signal`] and [`Look::studio`] are two
//!   more.
//! - a [`Theme`] decides colour, in a light and a dark appearance. Every
//!   look has its own, and takes any other: the built-in ones
//!   ([`Theme::built_in`]) or any gpui-kit theme file
//!   ([`presets`], [`Theme::from_file`]).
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
//!     // fastframe's look in Catppuccin, a gpui-kit theme file.
//!     let catppuccin = Theme::named("Catppuccin").unwrap_or_else(Theme::neutral);
//!     fastframe_ui::set_look(ctx, Look::fastframe().with_theme(catppuccin));
//! }
//! # let ctx = egui::Context::default();
//! # setup(&ctx);
//! ```
//!
//! Components read the result, the [`Tokens`] for the current appearance,
//! with [`theme`]. With nothing set they draw the shadcn look in the
//! Neutral theme, following egui's own appearance. An app with its own
//! palette builds colours from fastframe's shared colour names with
//! [`Colors::from_base_colors`].
//!
//! Labels holding Hebrew, Arabic or other right-to-left text read in visual
//! order in an app built against the apps' egui fork: see [`bidi`].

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
    Button, ButtonColors, ButtonConfiguration, ButtonRole, ButtonState, ButtonStyle, Rounded, Tint,
    button_styles,
};
pub use control::{Control, ControlState};
pub use environment::UiExt;
pub use focus::keyboard_focused;
// Form controls:
pub use rating::Rating;
pub use slider::Slider;
pub use toggle::{
    Toggle, ToggleConfiguration, ToggleLayout, ToggleState, ToggleStyle, toggle_styles,
};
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
    DisclosureHeader, DisclosureResponse, DisclosureState, DisclosureStyle, disclosure_styles,
};
pub use group_box::{GroupBox, GroupBoxConfiguration, GroupBoxStyle, group_box_styles};
pub use link::Link;
pub use pagination::Pagination;
pub use stepper::{Stepper, StepperItem};
// Wave 2, menus:
pub use dropdown_button::{DropdownButton, DropdownButtonResponse};
pub use hover_card::HoverCard;
pub use menu::{
    Menu, MenuItem, MenuItemConfiguration, MenuItemState, MenuStyle, MenuUi, Submenu, menu_styles,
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
    PickerPicture, PickerState, PickerStyle, PicturePainter, picker_styles,
};
pub use tabs::{
    Tab, TabBar, TabBarConfiguration, TabBarResponse, TabBarStyle, TabConfiguration, TabItemState,
    TabMetrics, tab_bar_styles,
};
// Wave 2, data:
pub use list::{List, ListIndex, ListResponse, ListRow, ListSection, ListState};
pub use scrollable::{Scrollable, ScrollbarMode, wheel_notches};
pub use table::{
    Column, ColumnPreset, ColumnPresets, ColumnSort, PresetNameProblem, Selection, SortKey,
    StableOrder, Table, TableCell, TableDelegate, TableResponse, TableRows, TableSort, TableState,
    sort_rows,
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
pub use title_bar::{TITLE_BAR_HEIGHT, TitleBar, TitleBarUi};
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
pub use look::{Look, look, set_look, set_look_keeping_visuals, set_theme};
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
    ButtonFills, Colors, ControlSizes, Elevation, Fill, FocusRing, Hues, SegmentFill, Shape,
    Spacing, Tokens, apply, set_tokens, theme,
};
pub use themes::Theme;
pub use tooltip::{Tooltip, TooltipPlacement};
// Foundations:
pub use motion::{Curve, Motion, Speed};
pub use typography::{TextRole, TextStyle, TextStyles, Weight};
pub use view_that_fits::ViewThatFits;
// Modifiers and the app shell:
pub use drag::{DragGhost, DragStyle, DropConfiguration, DropState, drag_styles};
pub use editable_text::{
    EditableText, EditableTextActivation, EditableTextConfiguration, EditableTextResponse,
    EditableTextState, EditableTextStyle, editable_text_styles,
};
pub use list::ListMove;
pub use modifiers::ResponseExt;
pub use scrollable::{LOAD_MORE_DISTANCE, ScrollOutputExt};
pub use split_view::{
    Inspector, InspectorPane, SplitColumn, SplitView, SplitViewResponse, SplitViewState,
};

/// How large a component draws: its height, padding and text size.
///
/// The values here are the shadcn look's, shadcn/ui's button and input
/// sizes (`apps/v4/registry/new-york-v4/ui/button.tsx`): 24, 32, 36 and
/// 40 points tall. Other looks set their own in
/// [`ControlSizes`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    /// 24 points tall, 12-point text (`xs`).
    XSmall,
    /// 32 points tall, 14-point text (`sm`).
    Small,
    /// 36 points tall, 14-point text (`default`). The default.
    #[default]
    Medium,
    /// 40 points tall with wider padding, 14-point text (`lg`).
    Large,
}

impl Size {
    /// The component's height, in points.
    #[must_use]
    pub fn height(self) -> f32 {
        match self {
            Self::XSmall => 24.0,
            Self::Small => 32.0,
            Self::Medium => 36.0,
            Self::Large => 40.0,
        }
    }

    /// The text size, in points.
    #[must_use]
    pub fn text_size(self) -> f32 {
        match self {
            Self::XSmall => 12.0,
            Self::Small | Self::Medium | Self::Large => 14.0,
        }
    }

    /// The horizontal padding of a labelled control, in points.
    #[must_use]
    pub fn padding(self) -> f32 {
        match self {
            Self::XSmall => 8.0,
            Self::Small => 12.0,
            Self::Medium => 16.0,
            Self::Large => 24.0,
        }
    }

    /// The size of an icon inside a control, in points.
    #[must_use]
    pub fn icon_size(self) -> f32 {
        match self {
            Self::XSmall => 12.0,
            Self::Small | Self::Medium | Self::Large => 16.0,
        }
    }
}

/// The geometry checks over every look and size.
#[cfg(test)]
mod geometry_tests;

/// Components that take the next automatic id for their own.
/// They read a debug-build hook in egui, so they run only in debug builds.
#[cfg(all(test, debug_assertions))]
mod auto_id_tests;

/// Runs one frame of `add` in a fresh context, for tests.
#[cfg(test)]
pub(crate) fn test_ui(mut add: impl FnMut(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
    output.textures_delta.clear();
}
