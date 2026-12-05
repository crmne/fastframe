//! The colours, radii and sizes every component reads: a theme's
//! [`Colors`] and a look's [`Shape`], resolved together into [`Tokens`].
//!
//! [`Colors`] use the theme file format's colour names and resolve a theme
//! file in one fixed way: a colour the file sets is used as is, and a colour
//! it leaves out is derived from the ones it sets (a hover from its base, a
//! button tint from its status colour), so theme files load unchanged
//! and a file that sets only a few colours still gives every component a
//! full palette.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, OnceLock};

use egui::{Color32, Context, Id};

use crate::PerSize;
use crate::color::{self, blend, darken, lighten, with_opacity};
use crate::{Motion, TypeScale};

/// A filled surface's colours at rest, under the pointer and pressed, and
/// the colour drawn on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fill {
    /// The resting background.
    pub background: Color32,
    /// The background under the pointer.
    pub hover: Color32,
    /// The background while pressed.
    pub active: Color32,
    /// Text and icons drawn on the background.
    pub foreground: Color32,
}

impl Fill {
    /// The background while selected, or while its button's menu is open:
    /// the fill held down, darker in a light appearance (`dark` false) and
    /// lighter in a dark one. A fill already at that end, such as ink in
    /// a light theme, turns the other way so the state still shows, as
    /// does one whose text would stop reading.
    ///
    /// ```
    /// use fastframe_ui::Theme;
    ///
    /// let danger = Theme::fastframe().light.danger;
    /// let held = danger.selected(false);
    /// assert_ne!(held, danger.background);
    /// assert!(fastframe_ui::contrast_ratio(danger.foreground, held) >= 4.5);
    /// ```
    #[must_use]
    pub fn selected(&self, dark: bool) -> Color32 {
        color::held(self.background, dark, self.foreground)
    }
}

/// The fills of each button variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonFills {
    /// The default (outlined) button.
    pub default: Fill,
    /// The primary button.
    pub primary: Fill,
    /// The secondary button.
    pub secondary: Fill,
    /// The danger button: a tint of [`Colors::danger`].
    pub danger: Fill,
    /// The success button: a tint of [`Colors::success`].
    pub success: Fill,
    /// The warning button: a tint of [`Colors::warning`].
    pub warning: Fill,
    /// The info button: a tint of [`Colors::info`].
    pub info: Fill,
}

/// The eight base hues, at full strength and their light variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hues {
    /// Red.
    pub red: Color32,
    /// Light red.
    pub red_light: Color32,
    /// Green.
    pub green: Color32,
    /// Light green.
    pub green_light: Color32,
    /// Blue.
    pub blue: Color32,
    /// Light blue.
    pub blue_light: Color32,
    /// Yellow.
    pub yellow: Color32,
    /// Light yellow.
    pub yellow_light: Color32,
    /// Magenta.
    pub magenta: Color32,
    /// Light magenta.
    pub magenta_light: Color32,
    /// Cyan.
    pub cyan: Color32,
    /// Light cyan.
    pub cyan_light: Color32,
}

/// An app's palette in the colour names every fastframe app's palette
/// understands (fastframe-theme's `BASE_COLORS`), for
/// [`Colors::from_base`]. Two are named here for what they fill rather
/// than as a palette file names them: [`popover`](Self::popover) is a
/// palette's `overlay`, and [`scrim`](Self::scrim) its `shadow`. Start
/// from [`neutral`](Self::neutral) to set only some of them.
///
/// ```
/// use egui::Color32;
/// use fastframe_ui::{BaseColors, Colors};
///
/// let green = Color32::from_rgb(0x1d, 0xb9, 0x54);
/// let colors = Colors::from_base(
///     "Spotifast",
///     true,
///     &BaseColors {
///         window: Color32::from_rgb(0x12, 0x12, 0x12),
///         accent: green,
///         on_accent: Color32::BLACK,
///         ..BaseColors::neutral(true)
///     },
/// );
/// assert_eq!(colors.primary.background, green);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseColors {
    /// The window's background: also lists, popovers and the title bar.
    pub window: Color32,
    /// A panel beside the content: the sidebar, group boxes, tab bars and
    /// the status bar.
    pub panel: Color32,
    /// A quiet raised surface: secondary buttons, muted fills, skeletons.
    pub surface: Color32,
    /// [`surface`](Self::surface) under the pointer: also the accent a
    /// hovered row takes.
    pub surface_hover: Color32,
    /// [`surface`](Self::surface) while pressed, and a switch's track.
    pub surface_active: Color32,
    /// Borders and a field's edge.
    pub outline: Color32,
    /// Text.
    pub text: Color32,
    /// Secondary, muted text.
    pub secondary: Color32,
    /// The accent: the primary colour, the focus ring, links and the
    /// selection.
    pub accent: Color32,
    /// [`accent`](Self::accent) under the pointer.
    pub accent_hover: Color32,
    /// Text and icons on the accent.
    pub on_accent: Color32,
    /// The danger colour.
    pub danger: Color32,
    /// The warning colour.
    pub warning: Color32,
    /// The raised surface menus, popovers and dialogs sit on: the
    /// [`popover`](Colors::popover) colour. fastframe-theme's palettes
    /// call it `overlay`.
    pub popover: Color32,
    /// The wash that dims the page under a dialog or sheet: the
    /// [`overlay`](Colors::overlay) colour. fastframe-theme's palettes
    /// call it `shadow`; the shadows themselves take
    /// [`Colors::shadows`].
    pub scrim: Color32,
}

impl BaseColors {
    /// The Neutral theme's colours under these names, in a dark (`true`)
    /// or light appearance.
    #[must_use]
    pub fn neutral(dark: bool) -> Self {
        let theme = crate::Theme::neutral();
        let colors = theme.colors(dark);
        Self {
            window: colors.background,
            panel: colors.sidebar.background,
            surface: colors.secondary.background,
            surface_hover: colors.secondary.hover,
            surface_active: colors.secondary.active,
            outline: colors.border,
            text: colors.foreground,
            secondary: colors.muted_foreground,
            accent: colors.primary.background,
            accent_hover: colors.primary.hover,
            on_accent: colors.primary.foreground,
            danger: colors.danger.background,
            warning: colors.warning.background,
            popover: colors.popover,
            scrim: colors.overlay,
        }
    }
}

/// One appearance of a [`Theme`](crate::Theme): every colour components
/// read, by the theme file format's names. A theme file's light or dark
/// theme loads into one ([`Colors::from_json`]).
///
/// Fields are public so an app can adjust colours after loading them.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    /// The appearance's name, such as `Neutral Dark` or `Catppuccin Mocha`.
    pub name: String,
    /// Whether these are dark colours.
    pub dark: bool,

    /// The window background.
    pub background: Color32,
    /// Text on the background.
    pub foreground: Color32,
    /// Borders and separators.
    pub border: Color32,
    /// Borders of inputs and outlined buttons.
    pub input: Color32,
    /// The focus ring.
    pub ring: Color32,
    /// The text caret.
    pub caret: Color32,
    /// The scrim behind dialogs and sheets.
    pub overlay: Color32,
    /// Selected text.
    pub selection: Color32,
    /// Quiet surfaces, such as a disabled field or a code span.
    pub muted: Color32,
    /// Secondary text: hints, captions and placeholders.
    pub muted_foreground: Color32,
    /// A hovered or highlighted row or item.
    pub accent: Color32,
    /// Text on [`Colors::accent`].
    pub accent_foreground: Color32,
    /// Popovers, menus and tooltips.
    pub popover: Color32,
    /// Text in popovers.
    pub popover_foreground: Color32,

    /// The primary colour: emphasised buttons, the checked state.
    pub primary: Fill,
    /// The secondary colour: quiet buttons and badges.
    pub secondary: Fill,
    /// Destructive and error states.
    pub danger: Fill,
    /// Success states.
    pub success: Fill,
    /// Warning states.
    pub warning: Fill,
    /// Informational states.
    pub info: Fill,
    /// Button fills by variant.
    pub button: ButtonFills,

    /// Links at rest, under the pointer and pressed.
    pub link: LinkColors,

    /// Accordion panels.
    pub accordion: Color32,
    /// Group boxes.
    pub group_box: SurfaceColors,
    /// Description list label cells.
    pub description_list_label: SurfaceColors,

    /// Lists' rows.
    pub list: RowColors,
    /// Tables' rows, header and footer. A theme that sets no table
    /// colours gets its list's.
    pub table: RowColors,
    /// Progress bars, skeletons, sliders and switches.
    pub controls: ControlColors,
    /// Tabs and the bars behind them.
    pub tab: TabColors,
    /// The sidebar.
    pub sidebar: SidebarColors,
    /// The title bar, status bar and toolbars.
    pub bars: BarColors,
    /// Scrollbars.
    pub scrollbar: ScrollbarColors,
    /// The window's own border, where the app draws one.
    pub window_border: Color32,
    /// Charts.
    pub chart: ChartColors,

    /// The base hues the status colours and charts derive from.
    pub hues: Hues,

    /// How dark each surface's shadow is, in this appearance; the look's
    /// [`Elevation`] says how far each casts it.
    pub shadows: ShadowColors,
}

/// A link's colours: at rest, under the pointer and pressed. A theme
/// file sets them as `link.foreground`, `link.hover.foreground` and
/// `link.active.foreground`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkColors {
    /// At rest.
    pub rest: Color32,
    /// Under the pointer.
    pub hover: Color32,
    /// While pressed.
    pub active: Color32,
}

/// A surface and the text on it: a group box, a description list's
/// labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceColors {
    /// The surface.
    pub background: Color32,
    /// Text on it.
    pub foreground: Color32,
}

/// The colours of a list's or a table's rows. A theme file sets them
/// under `list.*` and `table.*` (`table.head.background`,
/// `list.active.border`); a list draws no footer or row lines, and a
/// table no matched text, so those are for a component that does.
///
/// One struct for both, so an app that wants its lists to look like its
/// tables writes `colors.list.background = colors.table.background`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowColors {
    /// Behind the rows.
    pub background: Color32,
    /// A hovered row.
    pub hover: Color32,
    /// The selected row.
    pub active: Color32,
    /// The selected row's border.
    pub active_border: Color32,
    /// Even rows, for striping.
    pub even: Color32,
    /// The header.
    pub head: Color32,
    /// Text in the header.
    pub head_foreground: Color32,
    /// The footer.
    pub foot: Color32,
    /// Text in the footer.
    pub foot_foreground: Color32,
    /// The lines between rows.
    pub row_border: Color32,
    /// Matched text in a filtered list.
    pub highlight_foreground: Color32,
}

/// The colours of the small controls that draw a level or a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlColors {
    /// The filled part of a progress bar.
    pub progress_bar: Color32,
    /// Skeleton placeholders.
    pub skeleton: Color32,
    /// The filled part of a slider.
    pub slider_bar: Color32,
    /// A slider's thumb.
    pub slider_thumb: Color32,
    /// A switch's track when off.
    pub switch: Color32,
    /// A switch's thumb.
    pub switch_thumb: Color32,
}

/// Tabs and the bars behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabColors {
    /// A tab.
    pub background: Color32,
    /// The selected tab.
    pub active: Color32,
    /// A tab's label.
    pub foreground: Color32,
    /// The selected tab's label.
    pub active_foreground: Color32,
    /// The bar behind tabs.
    pub bar: Color32,
    /// The bar behind segmented tabs.
    pub bar_segmented: Color32,
}

/// The sidebar's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarColors {
    /// The sidebar.
    pub background: Color32,
    /// Its text.
    pub foreground: Color32,
    /// Its border.
    pub border: Color32,
    /// A hovered or selected item.
    pub accent: Color32,
    /// Text on [`accent`](Self::accent).
    pub accent_foreground: Color32,
    /// Primary items.
    pub primary: Color32,
    /// Text on [`primary`](Self::primary).
    pub primary_foreground: Color32,
}

/// The window's bars: its title bar, status bar and toolbars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarColors {
    /// The title bar.
    pub title: Color32,
    /// The title bar's bottom border.
    pub title_border: Color32,
    /// The status bar.
    pub status: Color32,
    /// The status bar's top border.
    pub status_border: Color32,
    /// The fill of a [`Toolbar`](crate::Toolbar) across a pane, so a
    /// pane's header reads as a region of its own: transparent unless the
    /// theme sets `toolbar.background`, as Studio's do.
    pub toolbar: Color32,
}

/// A scrollbar's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollbarColors {
    /// The track.
    pub track: Color32,
    /// The thumb.
    pub thumb: Color32,
    /// The thumb under the pointer.
    pub thumb_hover: Color32,
}

/// A chart's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartColors {
    /// The series colours, in order.
    pub series: [Color32; 5],
    /// Rising values.
    pub bullish: Color32,
    /// Falling values.
    pub bearish: Color32,
    /// Grid lines.
    pub grid: Color32,
}

/// The colour of each surface's shadow, in one appearance. A theme file
/// sets them as `shadow.raised`, `shadow.popover`, `shadow.dialog` and
/// so on; a popup surface it leaves out takes `shadow.popover`, the
/// command palette `shadow.dialog`, and one with neither takes the default
/// shadow for that surface ([`ShadowColors::DEFAULT`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowColors {
    /// A control raised off its surface.
    pub raised: Color32,
    /// A popover.
    pub popover: Color32,
    /// A tooltip.
    pub tooltip: Color32,
    /// A menu or a picker's list.
    pub menu: Color32,
    /// A notification.
    pub notification: Color32,
    /// A date picker's calendar.
    pub date_picker: Color32,
    /// A colour picker's panel.
    pub color_picker: Color32,
    /// A dialog or sheet.
    pub dialog: Color32,
    /// The command palette.
    pub command: Color32,
}

impl ShadowColors {
    /// The default look's: the same in light and dark.
    pub const DEFAULT: Self = Self {
        raised: Color32::from_black_alpha(26),
        popover: Color32::from_black_alpha(26),
        tooltip: Color32::from_black_alpha(26),
        menu: Color32::from_black_alpha(24),
        notification: Color32::from_black_alpha(26),
        date_picker: Color32::from_black_alpha(30),
        color_picker: Color32::from_black_alpha(30),
        dialog: Color32::from_black_alpha(32),
        command: Color32::from_black_alpha(40),
    };
}

impl ShadowColors {
    /// Every popup in `popover`'s colour and the command palette in
    /// `dialog`'s, as a theme file that sets only those reads.
    #[must_use]
    pub const fn uniform(raised: Color32, popover: Color32, dialog: Color32) -> Self {
        Self {
            raised,
            popover,
            tooltip: popover,
            menu: popover,
            notification: popover,
            date_picker: popover,
            color_picker: popover,
            dialog,
            command: dialog,
        }
    }
}

impl Default for ShadowColors {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A look's shape in one appearance: corners, depth, type, density and
/// motion, everything but colour. A [`Look`](crate::Look) holds one for
/// light and one for dark; [`Shape::default`] is shadcn's.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Corner radius of buttons, inputs and other small elements (6).
    pub radius: f32,
    /// Corner radius of dialogs, notifications and other large elements (8).
    pub radius_lg: f32,
    /// The type scale: each [`TextRole`](crate::TextRole)'s size, weight
    /// and line height. Its body size is the look's base font size
    /// ([`Shape::font_size`]); build one for another base with
    /// [`TypeScale::for_base_size`].
    pub type_scale: TypeScale,
    /// The motion tokens: transition durations and the default curve.
    pub motion: Motion,
    /// How far each surface stands off the window: its shadow's offset,
    /// blur and spread ([`Elevation`]). [`Elevation::default`] by default;
    /// [`Elevation::NONE`] draws a flat look.
    pub elevation: Elevation,
    /// How tall each control [`Size`](crate::Size) is, how wide its
    /// padding and how large its text and icons: the look's density.
    pub controls: ControlSizes,
    /// The geometry of the components without a style of their own: row
    /// heights, surface padding, corners ([`Metrics`](crate::Metrics)).
    pub metrics: crate::Metrics,
    /// The room between items: inside a section, between sections, in a
    /// form ([`Spacing`]).
    pub spacing: Spacing,
    /// The keyboard focus ring round a control ([`FocusRing`]), which
    /// [`paint::focus_ring`](crate::paint::focus_ring) draws.
    pub focus_ring: FocusRing,
    /// How a segmented control or [`Picker`](crate::Picker) marks its
    /// chosen segment ([`SegmentFill`]).
    pub segment_fill: SegmentFill,
    /// How a [`Kbd`](crate::Kbd) and a menu row's keycap draw
    /// ([`KeycapStyle`](crate::KeycapStyle)).
    pub keycap: crate::KeycapStyle,
}

/// How a segmented control marks its chosen segment, in the shadcn and
/// fastframe looks' styles (Studio and Signal light theirs their own way).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentFill {
    /// A raised surface, as on a macOS segmented control. The default.
    #[default]
    Raised,
    /// A wash of the theme's primary colour, flat on the track.
    Accent,
}

impl SegmentFill {
    /// The wash [`SegmentFill::Accent`] fills the chosen segment with: the
    /// primary colour at 20% in dark themes and 12% in light ones.
    #[must_use]
    pub fn accent_wash(theme: &Tokens) -> Color32 {
        crate::color::with_opacity(
            theme.primary.background,
            if theme.dark { 0.2 } else { 0.12 },
        )
    }
}

/// A look's keyboard focus ring: a line of the theme's
/// [`ring`](Colors::ring) colour just outside a control's edge, following
/// its corners. [`paint::focus_ring`](crate::paint::focus_ring) draws it,
/// for the components and for an app's own widgets alike.
///
/// ```
/// let ring = fastframe_ui::Shape::default().focus_ring;
/// assert_eq!((ring.width, ring.offset, ring.opacity), (2.0, 1.0, 0.6));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    /// The line's width, in points (2).
    pub width: f32,
    /// The gap between the control's edge and the line, in points (1).
    pub offset: f32,
    /// How strongly the ring colour shows, from 0 to 1 (0.6).
    pub opacity: f32,
}

impl Default for FocusRing {
    /// shadcn's ring: two points of the ring colour at 60%, one point clear
    /// of the control.
    fn default() -> Self {
        Self {
            width: 2.0,
            offset: 1.0,
            opacity: 0.6,
        }
    }
}

/// The current look's spacing scale, for a component laying out its
/// items.
pub(crate) fn spacing(ctx: &egui::Context) -> Spacing {
    tokens(ctx).shape.spacing
}

/// A look's spacing scale: the room components leave between the items
/// they stack or line up, from a hairline to the space between sections.
/// Every gap a component chooses is one of these, so the spaces in an
/// interface repeat rather than drift.
///
/// ```
/// let spacing = fastframe_ui::Shape::default().spacing;
/// assert_eq!(
///     spacing.scale(),
///     [2.0, 4.0, 8.0, 12.0, 16.0, 24.0],
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// Between a label and the line of text that goes with it, such as a
    /// title and its description (2).
    pub xxsmall: f32,
    /// Between things that belong together: a label and its field, the
    /// icons in a cluster (4).
    pub xsmall: f32,
    /// Between items in a row or a stack: buttons side by side, the
    /// lines of a form (8).
    pub small: f32,
    /// Between the parts of a surface: a dialog's text and its buttons
    /// (12).
    pub medium: f32,
    /// Between groups (16).
    pub large: f32,
    /// Between sections (24).
    pub xlarge: f32,
}

impl Spacing {
    /// The steps from the smallest to the largest.
    #[must_use]
    pub fn scale(&self) -> [f32; 6] {
        [
            self.xxsmall,
            self.xsmall,
            self.small,
            self.medium,
            self.large,
            self.xlarge,
        ]
    }
}

impl Default for Spacing {
    /// Tailwind's steps, as shadcn/ui spaces things: 2, 4, 8, 12, 16 and
    /// 24 points.
    fn default() -> Self {
        Self {
            xxsmall: 2.0,
            xsmall: 4.0,
            small: 8.0,
            medium: 12.0,
            large: 16.0,
            xlarge: 24.0,
        }
    }
}

impl Shape {
    /// The base font size, in points: the body text's
    /// ([`type_scale`](Self::type_scale)), 14 by default.
    #[must_use]
    pub fn font_size(&self) -> f32 {
        self.type_scale.body.size
    }
}

impl Default for Shape {
    /// shadcn's shape: 6 and 8 point corners, the default shadows
    /// ([`Elevation::default`]),
    /// 14-point text and shadcn/ui's control sizes.
    fn default() -> Self {
        Self {
            radius: 6.0,
            radius_lg: 8.0,
            type_scale: TypeScale::for_base_size(14.0),
            motion: Motion::default(),
            elevation: Elevation::default(),
            controls: ControlSizes::default(),
            metrics: crate::Metrics::default(),
            spacing: Spacing::default(),
            focus_ring: FocusRing::default(),
            segment_fill: SegmentFill::Raised,
            keycap: crate::KeycapStyle::default(),
        }
    }
}

/// Everything components read to draw themselves: a theme's [`Colors`]
/// and a look's [`Shape`] for one appearance, resolved once when the look
/// or theme is set. [`tokens`] returns the current one.
///
/// It dereferences to its colours, so `tokens.primary` reads a colour and
/// `tokens.shape.radius` a corner:
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// let tokens = Look::fastframe().with_theme(Theme::blue()).tokens(false);
/// assert_eq!(tokens.primary, Theme::blue().light.primary);
/// assert_eq!(tokens.shape.radius, Look::fastframe().shape().radius);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    /// The theme's colours for this appearance.
    pub colors: Colors,
    /// The look's shape for this appearance.
    pub shape: Shape,
}

impl Tokens {
    /// `colors` drawn in `shape`.
    #[must_use]
    pub fn new(colors: Colors, shape: Shape) -> Self {
        Self { colors, shape }
    }
}

impl std::ops::Deref for Tokens {
    type Target = Colors;

    fn deref(&self) -> &Colors {
        &self.colors
    }
}

impl std::ops::DerefMut for Tokens {
    fn deref_mut(&mut self) -> &mut Colors {
        &mut self.colors
    }
}

/// How far one surface's shadow falls: its offset, blur and spread, in
/// points. Its colour is the theme's ([`ShadowColors`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShadowShape {
    /// How far the shadow is moved, across then down.
    pub offset: [i8; 2],
    /// How far it blurs.
    pub blur: u8,
    /// How far it spreads past the surface before blurring.
    pub spread: u8,
}

impl ShadowShape {
    /// No shadow.
    pub const NONE: Self = Self {
        offset: [0, 0],
        blur: 0,
        spread: 0,
    };

    /// A shadow straight down: `down` points lower, blurred by `blur`.
    #[must_use]
    pub const fn down(down: i8, blur: u8) -> Self {
        Self {
            offset: [0, down],
            blur,
            spread: 0,
        }
    }

    /// This shadow in `color`, or none when it casts nothing.
    #[must_use]
    pub fn in_color(self, color: Color32) -> egui::Shadow {
        if self == Self::NONE {
            return egui::Shadow::NONE;
        }
        egui::Shadow {
            offset: self.offset,
            blur: self.blur,
            spread: self.spread,
            color,
        }
    }
}

impl From<egui::Shadow> for ShadowShape {
    /// The shadow's offset, blur and spread, without its colour, which is
    /// the theme's ([`ShadowColors`]): for a look whose shadows were
    /// written as egui's.
    ///
    /// ```
    /// use fastframe_ui::ShadowShape;
    ///
    /// let shadow = egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: egui::Color32::BLACK };
    /// assert_eq!(ShadowShape::from(shadow), ShadowShape::down(4, 12));
    /// ```
    fn from(shadow: egui::Shadow) -> Self {
        Self {
            offset: shadow.offset,
            blur: shadow.blur,
            spread: shadow.spread,
        }
    }
}

/// How far each surface stands off the window: a look's depth in one
/// place. The default's surfaces differ a little from one to the next;
/// [`Elevation::uniform`] gives every popup one shadow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elevation {
    /// A control or card raised off its surface, such as a primary button
    /// or a segmented control's chosen segment.
    pub raised: ShadowShape,
    /// A popover.
    pub popover: ShadowShape,
    /// A tooltip.
    pub tooltip: ShadowShape,
    /// A menu or a picker's list.
    pub menu: ShadowShape,
    /// A notification.
    pub notification: ShadowShape,
    /// A date picker's calendar.
    pub date_picker: ShadowShape,
    /// A colour picker's panel.
    pub color_picker: ShadowShape,
    /// A dialog or sheet over a dimmed window.
    pub dialog: ShadowShape,
    /// The command palette.
    pub command: ShadowShape,
}

impl Elevation {
    /// A flat look: nothing casts a shadow.
    pub const NONE: Self = Self::uniform(ShadowShape::NONE, ShadowShape::NONE, ShadowShape::NONE);

    /// A look whose popups (popovers, tooltips, menus, notifications and
    /// pickers) all cast `popover` and whose dialogs and command palette
    /// cast `dialog`.
    #[must_use]
    pub const fn uniform(raised: ShadowShape, popover: ShadowShape, dialog: ShadowShape) -> Self {
        Self {
            raised,
            popover,
            tooltip: popover,
            menu: popover,
            notification: popover,
            date_picker: popover,
            color_picker: popover,
            dialog,
            command: dialog,
        }
    }

    /// Whether anything casts a shadow.
    #[must_use]
    pub fn casts_shadows(&self) -> bool {
        *self != Self::NONE
    }
}

impl Default for Elevation {
    /// The default look's: nothing raised, and each popup's and dialog's
    /// own.
    fn default() -> Self {
        Self {
            raised: ShadowShape::NONE,
            popover: ShadowShape::down(3, 6),
            tooltip: ShadowShape::down(4, 6),
            menu: ShadowShape::down(4, 8),
            notification: ShadowShape::down(6, 12),
            date_picker: ShadowShape::down(4, 12),
            color_picker: ShadowShape::down(8, 16),
            dialog: ShadowShape::down(12, 28),
            command: ShadowShape::down(12, 28),
        }
    }
}

/// The resolved shadows of a look in a theme: each surface's
/// [`ShadowShape`] in its [`ShadowColors`] colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// A control raised off its surface.
    pub raised: egui::Shadow,
    /// A popover.
    pub popover: egui::Shadow,
    /// A tooltip.
    pub tooltip: egui::Shadow,
    /// A menu or a picker's list.
    pub menu: egui::Shadow,
    /// A notification.
    pub notification: egui::Shadow,
    /// A date picker's calendar.
    pub date_picker: egui::Shadow,
    /// A colour picker's panel.
    pub color_picker: egui::Shadow,
    /// A dialog or sheet.
    pub dialog: egui::Shadow,
    /// The command palette.
    pub command: egui::Shadow,
}

impl Tokens {
    /// Every surface's shadow: the look's [`Elevation`] in the theme's
    /// [`ShadowColors`].
    #[must_use]
    pub fn shadows(&self) -> Shadows {
        let (shape, color) = (self.shape.elevation, self.colors.shadows);
        Shadows {
            raised: shape.raised.in_color(color.raised),
            popover: shape.popover.in_color(color.popover),
            tooltip: shape.tooltip.in_color(color.tooltip),
            menu: shape.menu.in_color(color.menu),
            notification: shape.notification.in_color(color.notification),
            date_picker: shape.date_picker.in_color(color.date_picker),
            color_picker: shape.color_picker.in_color(color.color_picker),
            dialog: shape.dialog.in_color(color.dialog),
            command: shape.command.in_color(color.command),
        }
    }
}

/// The metrics of each control [`Size`](crate::Size) in a look: its
/// height, horizontal padding, text size, icon size and the gap between
/// an icon and its label, one value per size ([`PerSize`]). The
/// default is shadcn/ui's: 24, 32, 36 and 40 points tall.
///
/// Every control of a size is exactly its height: a button, a dropdown
/// button, a field, a picker and a toggle button of one size line up in a
/// row, their labels on one baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlSizes {
    /// The control's height, in points.
    pub heights: PerSize<f32>,
    /// The space left and right of a labelled control's content.
    pub paddings: PerSize<f32>,
    /// The text size, in points.
    pub text_sizes: PerSize<f32>,
    /// The size of an icon inside the control.
    pub icon_sizes: PerSize<f32>,
    /// The space between an icon and the label beside it, and between a
    /// label and the chevron after it.
    pub gaps: PerSize<f32>,
}

impl Default for ControlSizes {
    fn default() -> Self {
        // shadcn/ui's button and input sizes, `xs` to `lg`
        // (`apps/v4/registry/new-york-v4/ui/button.tsx`): `h-6`, `h-8`,
        // `h-9` and `h-10`; `px-2`, `px-3`, `px-4` and `px-6`; `text-xs`
        // then `text-sm`; `size-3` then `size-4` icons.
        Self {
            heights: PerSize::new(24.0, 32.0, 36.0, 40.0),
            paddings: PerSize::new(8.0, 12.0, 16.0, 24.0),
            text_sizes: PerSize::new(12.0, 14.0, 14.0, 14.0),
            icon_sizes: PerSize::new(12.0, 16.0, 16.0, 16.0),
            // `gap-1`, `gap-1.5`, then `gap-2` (`ui/button.tsx`).
            gaps: PerSize::new(4.0, 6.0, 8.0, 8.0),
        }
    }
}

/// WCAG's floor for text, which derived text colours meet.
const TEXT: f32 = 4.5;

/// The Neutral theme, shadcn/ui's neutral theme as a theme file: the
/// colours a theme file's left-out colours come from.
pub(crate) const NEUTRAL_THEMES: &str = include_str!("../themes/neutral.json");

#[derive(serde::Deserialize)]
struct ThemeFile {
    themes: Vec<ThemeEntry>,
}

#[derive(serde::Deserialize)]
struct ThemeEntry {
    name: String,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    colors: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Light,
    Dark,
}

/// A theme file's colours by field name (`primary_hover`), with
/// the values that did not parse left out.
type RawColors = BTreeMap<String, Color32>;

impl Tokens {
    /// The default tokens in a light appearance: the fastframe look in its
    /// own theme, what components draw with when nothing is set.
    #[must_use]
    pub fn light() -> Self {
        Tokens::clone(&defaults().light)
    }

    /// The default tokens in a dark appearance: the fastframe look in its
    /// own theme.
    #[must_use]
    pub fn dark() -> Self {
        Tokens::clone(&defaults().dark)
    }

    /// The default tokens for a dark (`true`) or light appearance.
    #[must_use]
    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

impl Colors {
    /// Reads every theme in a theme file, in the file's order.
    ///
    /// A theme file holds a `themes` list, each with a `name`, a `mode`
    /// (`light` or `dark`) and a `colors` map of colour names, such as
    /// `primary.background` or `button.primary.hover.background`. Colours are
    /// `#RRGGBB`, `#RRGGBBAA`, a named colour such as `neutral-200` or
    /// `blue-500/60`, or a gradient (drawn as its first colour). Colours a
    /// theme leaves out come from those it sets, then from the Neutral
    /// theme of its mode. A colour that does not parse is treated as left
    /// out.
    ///
    /// # Errors
    ///
    /// [`ThemeError::Json`](crate::ThemeError::Json) when the text is not
    /// a theme file.
    pub fn from_json(json: &str) -> Result<Vec<Self>, crate::ThemeError> {
        let file: ThemeFile = serde_json::from_str(json)?;
        Ok(file.themes.into_iter().map(Self::from_entry).collect())
    }

    /// Colours built from an app's palette in the colour names every
    /// fastframe app's palette understands ([`BaseColors`], the names of
    /// [`fastframe-theme`'s `BASE_COLORS`]), so the app's own palette
    /// drives the components. Everything else derives from those, then
    /// from the Neutral theme of that appearance.
    ///
    /// [`fastframe-theme`'s `BASE_COLORS`]: https://fastframe.dev/fastframe-theme/
    #[must_use]
    pub fn from_base(name: impl Into<String>, dark: bool, base: &BaseColors) -> Self {
        let mut colors = RawColors::new();
        let mut map = |color: Color32, fields: &[&str]| {
            for field in fields {
                colors.insert((*field).to_owned(), color);
            }
        };
        map(base.window, &["background", "list", "popover", "title_bar"]);
        map(
            base.panel,
            &["sidebar", "group_box", "tab_bar", "status_bar"],
        );
        map(
            base.surface,
            &["secondary", "muted", "skeleton", "tab_bar_segmented"],
        );
        map(
            base.surface_hover,
            &["secondary_hover", "accent", "list_hover", "sidebar_accent"],
        );
        map(base.surface_active, &["secondary_active", "switch"]);
        map(base.outline, &["border", "input"]);
        map(
            base.text,
            &["foreground", "secondary_foreground", "accent_foreground"],
        );
        map(base.secondary, &["muted_foreground"]);
        map(
            base.accent,
            &[
                "primary",
                "ring",
                "link",
                "selection",
                "list_highlight_foreground",
            ],
        );
        map(base.accent_hover, &["primary_hover", "link_hover"]);
        map(base.on_accent, &["primary_foreground"]);
        map(base.danger, &["danger"]);
        map(base.warning, &["warning"]);
        map(base.popover, &["popover"]);
        map(base.scrim, &["overlay"]);
        // A switch's thumb is white on every track, as on macOS and iOS:
        // every app that set its own colours chose it.
        map(Color32::WHITE, &["switch_thumb"]);
        let mode = if dark { Mode::Dark } else { Mode::Light };
        resolve(name.into(), mode, &colors, base_colors(mode))
    }

    fn from_entry(entry: ThemeEntry) -> Self {
        let colors = parse_colors(&entry.colors);
        resolve(entry.name, entry.mode, &colors, base_colors(entry.mode))
    }
}

impl Tokens {
    /// egui's own visuals in this theme's colours, so stock egui widgets
    /// (labels, text fields, combo boxes, scroll bars) sit well beside the
    /// components: `ctx.set_visuals(theme.visuals())`.
    #[must_use]
    pub fn visuals(&self) -> egui::Visuals {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let radius = egui::CornerRadius::from(self.shape.radius);
        let stroke = |color| egui::Stroke::new(1.0, color);
        visuals.panel_fill = self.background;
        visuals.window_fill = self.popover;
        visuals.window_stroke = stroke(self.border);
        visuals.window_corner_radius = egui::CornerRadius::from(self.shape.radius_lg);
        visuals.menu_corner_radius = radius;
        visuals.faint_bg_color = self.list.even;
        visuals.extreme_bg_color = self.background;
        visuals.code.bg_color = self.muted;
        visuals.hyperlink_color = self.link.rest;
        visuals.warn_fg_color = self.warning.background;
        visuals.error_fg_color = self.danger.background;
        visuals.selection.bg_fill = self.selection;
        visuals.selection.stroke = stroke(self.foreground);
        visuals.text_cursor.stroke = egui::Stroke::new(2.0, self.caret);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = self.background;
        widgets.noninteractive.weak_bg_fill = self.background;
        widgets.noninteractive.bg_stroke = stroke(self.border);
        widgets.noninteractive.fg_stroke = stroke(self.foreground);
        for (state, background, foreground) in [
            (
                &mut widgets.inactive,
                self.button.default.background,
                self.foreground,
            ),
            (
                &mut widgets.hovered,
                self.button.default.hover,
                self.foreground,
            ),
            (
                &mut widgets.active,
                self.button.default.active,
                self.foreground,
            ),
            (
                &mut widgets.open,
                self.button.default.active,
                self.foreground,
            ),
        ] {
            state.bg_fill = background;
            state.weak_bg_fill = background;
            state.bg_stroke = stroke(self.input);
            state.fg_stroke = stroke(foreground);
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
        widgets.noninteractive.corner_radius = radius;
        visuals
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::light()
    }
}

/// The tokens the components in `ctx` draw with: the current look
/// ([`set_look`](crate::set_look)) in its theme, or the fastframe look
/// when none is set, for egui's current appearance. Cheap enough for every
/// component to call every frame: it clones an [`Arc`].
#[must_use]
pub fn tokens(ctx: &Context) -> Arc<Tokens> {
    let dark = ctx.global_style().visuals.dark_mode;
    let read = || ctx.data(|data| data.get_temp::<Arc<Resolved>>(theme_id()));
    let resolved = read().unwrap_or_else(|| {
        crate::look::set_default(ctx);
        read().unwrap_or_else(|| Arc::clone(defaults()))
    });
    Arc::clone(if dark {
        &resolved.dark
    } else {
        &resolved.light
    })
}

/// A look's tokens in both appearances, built once when it is set.
struct Resolved {
    light: Arc<Tokens>,
    dark: Arc<Tokens>,
}

/// Whether tokens are set in `ctx`, by a look or on their own.
pub(crate) fn is_resolved(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<Arc<Resolved>>(theme_id()).is_some())
}

/// Sets the tokens the components draw with in each appearance.
pub(crate) fn set_resolved(ctx: &Context, light: Tokens, dark: Tokens) {
    let resolved = Arc::new(Resolved {
        light: Arc::new(light),
        dark: Arc::new(dark),
    });
    ctx.data_mut(|data| data.insert_temp(theme_id(), resolved));
}

/// Draws the components in `tokens` in both appearances, for a test that
/// needs colours no theme has.
#[cfg(test)]
pub(crate) fn set_tokens(ctx: &Context, tokens: Tokens) {
    set_resolved(ctx, tokens.clone(), tokens);
}

fn theme_id() -> Id {
    // Hashed once: every component asks for the tokens every frame.
    static ID: LazyLock<Id> = LazyLock::new(|| Id::unique("fastframe_ui::tokens"));
    *ID
}

/// The default tokens, the fastframe look's, built once.
fn defaults() -> &'static Arc<Resolved> {
    static DEFAULTS: OnceLock<Arc<Resolved>> = OnceLock::new();
    DEFAULTS.get_or_init(|| {
        let look = crate::Look::fastframe();
        Arc::new(Resolved {
            light: Arc::new(look.tokens(false)),
            dark: Arc::new(look.tokens(true)),
        })
    })
}

/// The Neutral theme's colours for a mode, which fill what a theme file
/// leaves out and has no rule to derive.
fn base_colors(mode: Mode) -> &'static RawColors {
    static BASE: OnceLock<(RawColors, RawColors)> = OnceLock::new();
    let (dark, light) = BASE.get_or_init(|| {
        let file: ThemeFile = serde_json::from_str(NEUTRAL_THEMES)
            .unwrap_or_else(|error| panic!("the bundled default theme parses: {error}"));
        let mut dark = RawColors::new();
        let mut light = RawColors::new();
        for entry in &file.themes {
            let colors = parse_colors(&entry.colors);
            match entry.mode {
                Mode::Dark => dark = colors,
                Mode::Light => light = colors,
            }
        }
        (dark, light)
    });
    match mode {
        Mode::Dark => dark,
        Mode::Light => light,
    }
}

/// A theme file's colours, keyed by field name.
fn parse_colors(raw: &BTreeMap<String, String>) -> RawColors {
    raw.iter()
        .filter_map(|(key, value)| Some((field_name(key), color::parse(value)?)))
        .collect()
}

/// The field name for a theme file key: `primary.hover.background`
/// is `primary_hover`, `link.hover.foreground` is `link_hover`, `base.red`
/// is `red`, `input.border` is `input`.
fn field_name(key: &str) -> String {
    let key = key.trim().replace('.', "_");
    let key = key.strip_prefix("base_").unwrap_or(&key);
    let key = key.strip_suffix("_background").unwrap_or(key);
    match key {
        "input_border" => "input".to_owned(),
        "link_foreground" => "link".to_owned(),
        "link_hover_foreground" => "link_hover".to_owned(),
        "link_active_foreground" => "link_active".to_owned(),
        "slider" => "slider_bar".to_owned(),
        "progress" => "progress_bar".to_owned(),
        "drag" => "drag_border".to_owned(),
        other => other.to_owned(),
    }
}

/// Resolves every colour: the file's colour, else the rule deriving it from
/// others, else (for colours with no rule) the default theme's.
#[allow(
    clippy::too_many_lines,
    reason = "one line per theme colour, in the theme format's order"
)]
/// How much of the text colour a scrollbar's thumb takes when a theme
/// sets none, at rest and under the pointer.
const THUMB_OPACITY: f32 = 0.55;
/// See [`THUMB_OPACITY`].
const THUMB_HOVER_OPACITY: f32 = 0.75;

fn resolve(name: String, mode: Mode, colors: &RawColors, base: &RawColors) -> Colors {
    let dark = mode == Mode::Dark;
    let set = |key: &str| colors.get(key).copied();
    let or_base = |key: &str| {
        set(key)
            .or_else(|| base.get(key).copied())
            .unwrap_or(if dark { Color32::BLACK } else { Color32::WHITE })
    };
    let or = |key: &str, fallback: Color32| set(key).unwrap_or(fallback);
    let active_darken = if dark { 0.2 } else { 0.1 };
    let hover_opacity = 0.9;

    let red = or_base("red");
    let green = or_base("green");
    let blue = or_base("blue");
    let yellow = or_base("yellow");
    let magenta = or_base("magenta");
    let cyan = or_base("cyan");
    let background = or_base("background");
    let light_of = |key: &str, hue: Color32| or(key, blend(background, with_opacity(hue, 0.8)));
    let hues = Hues {
        red,
        red_light: light_of("red_light", red),
        green,
        green_light: light_of("green_light", green),
        blue,
        blue_light: light_of("blue_light", blue),
        yellow,
        yellow_light: light_of("yellow_light", yellow),
        magenta,
        magenta_light: light_of("magenta_light", magenta),
        cyan,
        cyan_light: light_of("cyan_light", cyan),
    };

    let border = or_base("border");
    let foreground = or_base("foreground");
    let input = or("input", border);
    let muted = or_base("muted");
    let muted_foreground = or(
        "muted_foreground",
        blend(muted, with_opacity(foreground, 0.7)),
    );
    // A colour left out that text is drawn in must read on what it is
    // drawn on: the colour its rule derives when it has one, else the page's
    // text or background colour, whichever reads better.
    let page = blend(Color32::BLACK, background);
    let solid = |color: Color32| blend(page, color);
    let ink = |fill: Color32, preferred: Color32| {
        color::ink_on(solid(fill), preferred, [foreground, page], TEXT)
    };

    // A hover or pressed fill left out keeps its text readable where the
    // resting fill does, a shade further from the text if it must.
    let state = |key: &str, derived: Color32, fill: Color32, text: Color32| {
        set(key).unwrap_or_else(|| {
            if color::contrast_ratio(text, solid(fill)) >= TEXT {
                color::readable(solid(derived), text, TEXT)
            } else {
                derived
            }
        })
    };
    let status = |key: &str, base_color: Color32, on: Color32, warning_like: bool| {
        let background_color = or(key, base_color);
        let text = set(&format!("{key}_foreground")).unwrap_or_else(|| ink(background_color, on));
        let active_rule = darken(background_color, active_darken);
        Fill {
            background: background_color,
            hover: state(
                &format!("{key}_hover"),
                blend(background, with_opacity(background_color, hover_opacity)),
                background_color,
                text,
            ),
            active: state(
                &format!("{key}_active"),
                if warning_like {
                    blend(background, active_rule)
                } else {
                    active_rule
                },
                background_color,
                text,
            ),
            foreground: text,
        }
    };
    let primary_background = or_base("primary");
    let primary_text =
        set("primary_foreground").unwrap_or_else(|| ink(primary_background, foreground));
    let primary = Fill {
        background: primary_background,
        hover: state(
            "primary_hover",
            blend(background, with_opacity(primary_background, hover_opacity)),
            primary_background,
            primary_text,
        ),
        active: state(
            "primary_active",
            darken(primary_background, active_darken),
            primary_background,
            primary_text,
        ),
        foreground: primary_text,
    };
    let secondary_background = or_base("secondary");
    let secondary_text =
        set("secondary_foreground").unwrap_or_else(|| ink(secondary_background, foreground));
    let secondary = Fill {
        background: secondary_background,
        hover: state(
            "secondary_hover",
            blend(
                background,
                with_opacity(secondary_background, hover_opacity),
            ),
            secondary_background,
            secondary_text,
        ),
        active: state(
            "secondary_active",
            darken(secondary_background, active_darken),
            secondary_background,
            secondary_text,
        ),
        foreground: secondary_text,
    };
    let success = status("success", green, primary.foreground, false);
    let info = status("info", cyan, primary.foreground, false);
    let warning = status("warning", yellow, primary.foreground, true);
    let danger = status("danger", red, primary.foreground, true);

    // Tinted buttons: a wash of the status colour with the
    // colour as text, a shade deeper where it would not read on the
    // pressed wash or on an outlined button's.
    let tint = |key: &str, status: Fill| {
        let of = status.background;
        let active = or(&format!("button_{key}_active"), with_opacity(of, 0.4));
        Fill {
            background: or(&format!("button_{key}"), with_opacity(of, 0.2)),
            hover: or(&format!("button_{key}_hover"), with_opacity(of, 0.3)),
            active,
            foreground: set(&format!("button_{key}_foreground")).unwrap_or_else(|| {
                let text = color::readable(solid(of), solid(active), TEXT);
                color::readable(text, solid(with_opacity(status.active, 0.4)), TEXT)
            }),
        }
    };
    let solid = |key: &str, fill: Fill| Fill {
        background: or(&format!("button_{key}"), fill.background),
        hover: or(&format!("button_{key}_hover"), fill.hover),
        active: or(&format!("button_{key}_active"), fill.active),
        foreground: or(&format!("button_{key}_foreground"), fill.foreground),
    };
    let button = ButtonFills {
        default: Fill {
            background: or(
                "button",
                if dark {
                    with_opacity(input, 0.3)
                } else {
                    background
                },
            ),
            hover: or("button_hover", with_opacity(input, 0.5)),
            active: or("button_active", with_opacity(input, 0.7)),
            foreground: or("button_foreground", foreground),
        },
        primary: solid("primary", primary),
        secondary: solid("secondary", secondary),
        danger: tint("danger", danger),
        success: tint("success", success),
        warning: tint("warning", warning),
        info: tint("info", info),
    };

    let accent = or("accent", secondary.background);
    let link = or("link", primary.background);
    let list = or("list", background);
    let list_active = or(
        "list_active",
        blend(background, with_opacity(primary.background, 0.1)),
    );
    let title_bar = or("title_bar", background);
    let title_bar_border = or("title_bar_border", border);
    // The thumb floats over the content, so it is drawn in the text colour,
    // see-through enough to sit back yet 3:1 off the rows and their hover
    // in every built-in theme; brighter under the pointer.
    let scrollbar_thumb = or("scrollbar_thumb", with_opacity(foreground, THUMB_OPACITY));
    let scrollbar_thumb_hover = or(
        "scrollbar_thumb_hover",
        if set("scrollbar_thumb").is_some() {
            scrollbar_thumb
        } else {
            with_opacity(foreground, THUMB_HOVER_OPACITY)
        },
    );
    // Selections stay see-through: at most 20% for the selected
    // row and 30% for selected text.
    let cap_alpha = |color: Color32, max: f32| {
        let alpha = f32::from(color.a()) / 255.0;
        if alpha > max {
            with_opacity(color, max / alpha)
        } else {
            color
        }
    };
    let list_head = or("list_head", list);
    let list_rows = RowColors {
        background: list,
        hover: or("list_hover", with_opacity(accent, 0.6)),
        active: cap_alpha(list_active, 0.2),
        active_border: or(
            "list_active_border",
            blend(background, with_opacity(primary.background, 0.6)),
        ),
        even: or("list_even", list),
        head: list_head,
        head_foreground: or("list_head_foreground", muted_foreground),
        foot: or("list_foot", list_head),
        foot_foreground: or("list_foot_foreground", muted_foreground),
        row_border: or("list_row_border", border),
        highlight_foreground: or("list_highlight_foreground", blue),
    };

    Colors {
        name,
        dark,
        background,
        foreground,
        border,
        input,
        ring: or("ring", blue),
        caret: or("caret", primary.background),
        overlay: or_base("overlay"),
        selection: cap_alpha(or("selection", primary.background), 0.3),
        muted,
        muted_foreground,
        accent,
        accent_foreground: or("accent_foreground", foreground),
        popover: or("popover", background),
        popover_foreground: or("popover_foreground", foreground),
        primary,
        secondary,
        danger,
        success,
        warning,
        info,
        button,
        link: LinkColors {
            rest: link,
            hover: or("link_hover", link),
            active: or("link_active", link),
        },
        accordion: or("accordion", background),
        group_box: SurfaceColors {
            background: or(
                "group_box",
                blend(
                    background,
                    with_opacity(secondary.background, if dark { 0.3 } else { 0.4 }),
                ),
            ),
            foreground: or("group_box_foreground", foreground),
        },
        description_list_label: SurfaceColors {
            background: or(
                "description_list_label",
                blend(background, with_opacity(border, 0.2)),
            ),
            foreground: or("description_list_label_foreground", muted_foreground),
        },
        list: list_rows,
        // Tables follow the list colours unless a theme sets its own.
        table: RowColors {
            background: or("table", list),
            hover: or("table_hover", list_rows.hover),
            active: cap_alpha(or("table_active", list_active), 0.2),
            active_border: or("table_active_border", list_rows.active_border),
            even: or("table_even", list_rows.even),
            head: or("table_head", list_rows.head),
            head_foreground: or("table_head_foreground", muted_foreground),
            foot: or("table_foot", list_rows.head),
            foot_foreground: or("table_foot_foreground", muted_foreground),
            row_border: or("table_row_border", border),
            highlight_foreground: or("table_highlight_foreground", list_rows.highlight_foreground),
        },
        controls: ControlColors {
            progress_bar: or("progress_bar", primary.background),
            skeleton: or("skeleton", secondary.background),
            slider_bar: or("slider_bar", primary.background),
            slider_thumb: or("slider_thumb", primary.foreground),
            switch: or("switch", secondary.active),
            switch_thumb: or("switch_thumb", background),
        },
        tab: TabColors {
            background: or("tab", background),
            active: or("tab_active", background),
            foreground: or("tab_foreground", foreground),
            active_foreground: or("tab_active_foreground", foreground),
            bar: or("tab_bar", background),
            bar_segmented: or("tab_bar_segmented", secondary.background),
        },
        sidebar: SidebarColors {
            background: or("sidebar", blend(background, with_opacity(border, 0.15))),
            foreground: or("sidebar_foreground", foreground),
            border: or("sidebar_border", border),
            accent: or("sidebar_accent", accent),
            accent_foreground: or("sidebar_accent_foreground", foreground),
            primary: or("sidebar_primary", primary.background),
            primary_foreground: or("sidebar_primary_foreground", primary.foreground),
        },
        bars: BarColors {
            title: title_bar,
            title_border: title_bar_border,
            status: or("status_bar", title_bar),
            status_border: or("status_bar_border", title_bar_border),
            toolbar: or("toolbar", Color32::TRANSPARENT),
        },
        scrollbar: ScrollbarColors {
            track: or("scrollbar", background),
            thumb: scrollbar_thumb,
            thumb_hover: scrollbar_thumb_hover,
        },
        window_border: or("window_border", border),
        chart: ChartColors {
            series: [
                or("chart_1", lighten(blue, 0.4)),
                or("chart_2", lighten(blue, 0.2)),
                or("chart_3", blue),
                or("chart_4", darken(blue, 0.2)),
                or("chart_5", darken(blue, 0.4)),
            ],
            bullish: or("chart_bullish", green),
            bearish: or("chart_bearish", red),
            grid: or("chart_grid", with_opacity(border, 0.6)),
        },
        hues,
        shadows: {
            let base = ShadowColors::DEFAULT;
            let popover = set("shadow_popover");
            let dialog = set("shadow_dialog");
            let popup = |key: &str, own: Color32| or(key, popover.unwrap_or(own));
            ShadowColors {
                raised: or("shadow_raised", base.raised),
                popover: popover.unwrap_or(base.popover),
                tooltip: popup("shadow_tooltip", base.tooltip),
                menu: popup("shadow_menu", base.menu),
                notification: popup("shadow_notification", base.notification),
                date_picker: popup("shadow_date_picker", base.date_picker),
                color_picker: popup("shadow_color_picker", base.color_picker),
                dialog: dialog.unwrap_or(base.dialog),
                command: or("shadow_command", dialog.unwrap_or(base.command)),
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::from_rgb;

    /// The shadcn look's tokens: the Neutral theme in the default shape.
    fn shadcn(dark: bool) -> Tokens {
        crate::Look::shadcn().tokens(dark)
    }

    #[test]
    fn the_defaults_are_the_fastframe_looks() {
        for dark in [false, true] {
            assert_eq!(
                Tokens::for_dark(dark),
                crate::Look::fastframe().tokens(dark)
            );
        }
        assert_eq!(Tokens::default(), Tokens::light());
    }

    #[test]
    fn the_shadcn_look_is_the_neutral_theme() {
        let light = shadcn(false);
        assert_eq!(light.name, "Neutral Light");
        assert!(!light.dark);
        assert_eq!(light.background, Color32::WHITE);
        assert_eq!(light.border, from_rgb(0xe5e5e5));
        assert_eq!(light.primary.background, from_rgb(0x171717));
        assert_eq!(light.primary.hover, from_rgb(0x262626));
        assert_eq!(light.primary.foreground, from_rgb(0xfafafa));
        assert_eq!(light.shape.radius, 6.0);
        // Darker than shadcn's neutral-400, to stand 3:1 off the page.
        assert_eq!(light.ring, from_rgb(0x737373));

        let dark = shadcn(true);
        assert_eq!(dark.name, "Neutral Dark");
        assert!(dark.dark);
        assert_eq!(dark.background, from_rgb(0x0a0a0a));
        assert_eq!(dark.primary.background, from_rgb(0xfafafa));
        // Darker and lighter than shadcn's, to stand 3:1 off the page.
        assert_eq!(dark.input, from_rgb(0x646464));
        assert_eq!(light.input, from_rgb(0x8d8d8d));
    }

    #[test]
    fn button_tints_derive_from_status_colours() {
        let light = shadcn(false);
        assert_eq!(
            light.button.danger.background,
            with_opacity(light.danger.background, 0.2)
        );
        // The danger colour as text, a shade deeper where it would not read
        // on the pressed wash.
        let pressed = blend(light.background, light.button.danger.active);
        assert!(crate::contrast_ratio(light.button.danger.foreground, pressed) >= 4.5);
        assert_eq!(light.button.primary, light.primary);
        // A theme that sets the text keeps it.
        let set = &Colors::from_json(
            r##"{"themes":[{"name":"Set","mode":"light",
                "colors":{"button.danger.foreground":"#ff0000"}}]}"##,
        )
        .expect("parses")[0];
        assert_eq!(set.button.danger.foreground, from_rgb(0xff0000));
    }

    #[test]
    fn popups_take_a_theme_files_popover_shadow_and_the_rest_the_defaults() {
        let themes = Colors::from_json(
            r##"{"themes":[{"name":"Deep","mode":"dark",
                "colors":{"shadow.popover":"#00000080","shadow.tooltip":"#00000010"}}]}"##,
        )
        .expect("parses");
        let shadows = themes[0].shadows;
        let deep = Color32::from_black_alpha(128);
        assert_eq!((shadows.popover, shadows.menu), (deep, deep));
        assert_eq!(shadows.tooltip, Color32::from_black_alpha(16));
        assert_eq!(shadows.dialog, ShadowColors::DEFAULT.dialog);
        assert_eq!(shadows.command, ShadowColors::DEFAULT.command);
        assert_eq!(shadcn(true).shadows, ShadowColors::DEFAULT);
    }

    #[test]
    fn a_look_casts_its_shadows_in_the_themes_colours() {
        let tokens = crate::Look::fastframe().tokens(true);
        let popover = tokens.shadows().popover;
        assert_eq!(popover.offset, [0, 8]);
        assert_eq!(popover.color, Color32::from_black_alpha(140));
        // A shadow that casts nothing stays none, whatever its colour.
        assert_eq!(
            crate::Look::studio().tokens(true).shadows().raised,
            egui::Shadow::NONE
        );
        let flat = Tokens::new(
            shadcn(true).colors,
            Shape {
                elevation: Elevation::NONE,
                ..Shape::default()
            },
        );
        assert!(!flat.shape.elevation.casts_shadows());
        assert_eq!(flat.shadows().dialog, egui::Shadow::NONE);
    }

    /// An egui shadow gives its shape, and the theme's colour goes back
    /// on it unchanged.
    #[test]
    fn an_egui_shadow_gives_its_shape_without_its_colour() {
        let shadow = egui::Shadow {
            offset: [-2, 6],
            blur: 18,
            spread: 3,
            color: Color32::RED,
        };
        let shape = ShadowShape::from(shadow);
        assert_eq!(
            shape,
            ShadowShape {
                offset: [-2, 6],
                blur: 18,
                spread: 3,
            }
        );
        assert_eq!(shape.in_color(Color32::RED), shadow);
        assert_eq!(ShadowShape::from(egui::Shadow::NONE), ShadowShape::NONE);
    }

    #[test]
    fn a_theme_file_fills_what_it_leaves_out() {
        let themes = Colors::from_json(
            r##"{"themes":[{"name":"Plum","mode":"dark",
                "colors":{"primary.background":"#7c3aed","background":"#000000","link.foreground":"nonsense"}}]}"##,
        )
        .expect("parses");
        let plum = &themes[0];
        assert_eq!(plum.name, "Plum");
        assert!(plum.dark);
        assert_eq!(plum.primary.background, from_rgb(0x7c3aed));
        // Not set: derived from the colours that were.
        assert_eq!(
            plum.primary.hover,
            blend(Color32::BLACK, with_opacity(from_rgb(0x7c3aed), 0.9))
        );
        assert_eq!(plum.primary.active, darken(from_rgb(0x7c3aed), 0.2));
        // A colour that does not parse is left out, so the link follows
        // the primary colour.
        assert_eq!(plum.link.rest, plum.primary.background);
        // No rule: from the default dark theme.
        assert_eq!(plum.border, shadcn(true).border);
    }

    #[test]
    fn a_file_that_is_not_a_theme_file_fails() {
        assert!(matches!(
            Colors::from_json("{}"),
            Err(crate::ThemeError::Json(_))
        ));
        assert!(Colors::from_json("not json").is_err());
        let empty = r#"{"name":"Nothing","themes":[]}"#;
        assert!(matches!(
            crate::Theme::from_json(empty),
            Err(crate::ThemeError::Empty { name }) if name == "Nothing"
        ));
    }

    #[test]
    fn keys_map_to_field_names() {
        assert_eq!(field_name("primary.hover.background"), "primary_hover");
        assert_eq!(
            field_name("button.danger.foreground"),
            "button_danger_foreground"
        );
        assert_eq!(field_name("base.red.light"), "red_light");
        assert_eq!(field_name("input.border"), "input");
        assert_eq!(field_name("link.hover.foreground"), "link_hover");
        assert_eq!(field_name("progress_bar.background"), "progress_bar");
        assert_eq!(field_name("progress.bar.background"), "progress_bar");
        assert_eq!(field_name("list.active.border"), "list_active_border");
    }

    #[test]
    fn base_colours_drive_the_theme() {
        let accent = from_rgb(0x1db954);
        let theme = Colors::from_base(
            "Spotifast",
            true,
            &BaseColors {
                window: from_rgb(0x121212),
                accent,
                on_accent: Color32::BLACK,
                ..BaseColors::neutral(true)
            },
        );
        assert!(theme.dark);
        assert_eq!(theme.background, from_rgb(0x121212));
        assert_eq!(theme.primary.background, accent);
        assert_eq!(theme.primary.foreground, Color32::BLACK);
        assert_eq!(theme.button.primary.background, accent);
        assert_eq!(theme.ring, accent);
        assert_eq!(theme.border, shadcn(true).border);
        assert_eq!(theme.popover, shadcn(true).popover);
        assert_eq!(theme.overlay, shadcn(true).overlay);
    }

    /// What every app that set its colours from base colours wrote after
    /// them: links under the pointer in the accent's hover, white switch
    /// thumbs.
    #[test]
    fn base_colours_give_links_their_hover_and_switches_white_thumbs() {
        let hover = from_rgb(0x1ed760);
        let theme = Colors::from_base(
            "Spotifast",
            true,
            &BaseColors {
                accent_hover: hover,
                ..BaseColors::neutral(true)
            },
        );
        assert_eq!(theme.link.hover, hover);
        assert_eq!(theme.link.active, theme.link.rest);
        assert_eq!(theme.controls.switch_thumb, Color32::WHITE);
    }

    /// A list can take a table's colours in one assignment.
    #[test]
    fn lists_and_tables_share_their_row_colours() {
        let mut colors = shadcn(false).colors.clone();
        colors.table.hover = from_rgb(0x123456);
        colors.list = colors.table;
        assert_eq!(colors.list.hover, from_rgb(0x123456));
    }

    /// The Neutral theme's own colours under the base names give back
    /// the Neutral theme where it maps them.
    #[test]
    fn neutral_base_colours_are_the_neutral_themes() {
        for dark in [false, true] {
            let neutral = if dark { shadcn(true) } else { shadcn(false) };
            let theme = Colors::from_base("Neutral", dark, &BaseColors::neutral(dark));
            assert_eq!(theme.background, neutral.background);
            assert_eq!(theme.sidebar.background, neutral.sidebar.background);
            assert_eq!(theme.secondary.background, neutral.secondary.background);
            assert_eq!(theme.border, neutral.border);
            assert_eq!(theme.foreground, neutral.foreground);
            assert_eq!(theme.primary.background, neutral.primary.background);
            assert_eq!(theme.primary.foreground, neutral.primary.foreground);
            assert_eq!(theme.popover, neutral.popover);
            assert_eq!(theme.overlay, neutral.overlay);
        }
    }

    /// A base palette's `popover` fills popovers, and its `scrim` dims
    /// the page under a dialog (a fastframe-theme palette's `overlay`
    /// and `shadow`).
    #[test]
    fn base_popover_fills_popovers_and_scrim_dims_the_page() {
        let raised = from_rgb(0x2a2a2a);
        let scrim = Color32::from_black_alpha(140);
        let theme = Colors::from_base(
            "ZapFast",
            true,
            &BaseColors {
                window: from_rgb(0x121212),
                popover: raised,
                scrim,
                ..BaseColors::neutral(true)
            },
        );
        assert_eq!(theme.popover, raised);
        assert_eq!(theme.overlay, scrim);
        assert_eq!(theme.background, from_rgb(0x121212));
    }

    #[test]
    fn egui_visuals_take_the_theme_colours() {
        let theme = shadcn(true);
        let visuals = theme.visuals();
        assert!(visuals.dark_mode);
        assert_eq!(visuals.panel_fill, theme.background);
        assert_eq!(visuals.widgets.inactive.bg_stroke.color, theme.input);
        assert_eq!(visuals.hyperlink_color, theme.link.rest);
    }

    #[test]
    fn tables_follow_the_list_colours_unless_set() {
        let light = shadcn(false);
        assert_eq!(light.table.head_foreground, from_rgb(0x737373));
        assert_eq!(light.table.hover, from_rgb(0xf5f5f5));
        let dark = shadcn(true);
        assert_eq!(dark.table.head, dark.list.head);
        assert_eq!(dark.table.head_foreground, from_rgb(0xa3a3a3));
        assert!(dark.table.active.a() <= 52);
    }

    #[test]
    fn selections_stay_see_through() {
        let theme = shadcn(false);
        assert!(theme.list.active.a() <= 52);
        assert!(theme.selection.a() <= 77);
    }
}
