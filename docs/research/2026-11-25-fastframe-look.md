# The fastframe look

fastframe-ui gets a look of its own, so an app built with it is recognisable as a fastframe app: not shadcn/ui's web look (which `Look::shadcn()` keeps, unchanged, as the base) and never a platform's (no macOS, GTK or Windows). This note sets out the mechanism every look uses, then the first candidate, **fastframe**, distilled from what ZapFast, Spotifast, TonePush and Solco already share. The numbers behind each choice come from those apps' theme and widget code; see "Where it comes from" at the end.

## The mechanism: a `Look`

A `Look` (`crates/fastframe-ui/src/look.rs`) is everything that makes an app look like itself, set once:

```rust
fastframe_ui::set_look(ctx, Look::fastframe());
// later, to follow the system appearance:
fastframe_ui::apply(ctx, fastframe_ui::look(ctx).tokens(dark));
```

It holds a light and a dark `Shape` (everything but colour), the `Theme` it is drawn in (colour, see "Looks and themes" below) and, per environment key, the look's styles:

- `look.style::<K>(value)`: the style every component reading key `K` draws with when neither it nor the area around it names one.
- `look.replace::<K, B>(value)`: drawn wherever a component would draw the built-in style `B`, whether the component names `B`, the area around it sets `B`, or `B` is its default. This is how a look restyles a checkbox, an outline button or a segmented control that a story or an app names explicitly, the way SwiftUI's `.toggleStyle(.checkbox)` names a kind and the platform draws it.

Resolution is: the component's own style, else the environment's (`ui.button_style(..)`), else the look's default, else the built-in default; and when the result is a built-in style the look replaces, the replacement. An app's own style types are never replaced.

Cost: the look's values sit at the bottom of each key's environment slot, so resolving a style is still the one `ctx.data_mut` lookup the environment read already was (`environment::style`), with no allocation; a component that names its own style now makes that one lookup too, to check for a replacement. Style traits gained `Any` as a supertrait so a replacement can be keyed by the built-in's `TypeId`; style objects are therefore `'static` (`&'a (dyn ButtonStyle + 'static)`), which every style in the workspace already was.

Crates beside fastframe-ui use the same map: each declares its key (`fastframe_ui_dock::DockStyleKey`, `fastframe_ui_diff::DiffStyleKey`, `fastframe_ui_editor::CodeEditorStyleKey`) with `environment::Key` and `environment::StyleKey`, resolves it with `environment::style`, and an app adds its styles to its look: `Look::fastframe().replace::<DockStyleKey, dock_styles::Standard>(Arc::new(dock_styles::Fastframe))`. fastframe-ui never depends on them. I chose the typed map over a `set_look` hook per crate because a hook would need its own storage, its own reset when the look changes and its own lookup per widget; the map gets all three from the environment for free.

What a look's `Shape` carries:

| Token | What it is | shadcn | fastframe |
|---|---|---|---|
| `Shape::controls` (`ControlSizes`) | height, padding, text and icon size per `Size`, and field heights | 20/24/32/32, fields 20/24/32/44 | 20/24/28/32, fields the same |
| `Shape::elevation` (`Elevation`) | shadows: raised, popover, dialog | `None`: each surface keeps its own shadcn shadow | see below |
| `TextStyles::section` with `TextStyle::tracking` and `uppercase` | the caption over a group | 12 semibold, unused | 11 semibold capitals, +0.8 |
| `radius`, `radius_lg`, `shadow`, `font_size`, `text_styles`, `motion` | corners, whether controls cast shadows, the base size and type scale, transition durations | 6, 8, 14 | 7, 10, 13 |
| `Shape::metrics` (`Metrics`) | the geometry of the components without a style: row heights, padding and corners of lists, trees, sidebars, the command palette and tables; padding and corners of tooltips, popovers, dialogs, sheets, notifications, settings and empty states; calendar cells, slider sizes, field and description-list padding | shadcn's | see "Components without styles" |

Hooks added to styles so a look can change what the component measures: `ButtonStyle::font`, `GroupBoxStyle::title_style`, `MenuStyle::row_height`.

To build a new look: write its two shapes, write one style per component (an enum whose variants stand for the built-ins it replaces is the simplest), give it a theme of its own if none of the built-ins fits (a theme file in `crates/fastframe-ui/themes/` and a constructor in `crates/fastframe-ui/src/themes.rs`), and register them in a constructor like `Look::fastframe()` in `crates/fastframe-ui/src/fastframe_styles/mod.rs`. Add it to `LOOKS` in `gallery/src/app.rs` to see every story in it (`?look=<name>`), and in any theme (`?theme=<name>`).

## Looks and themes

A look decides shape: its styles, corners, density, type scale, motion and depth. A `Theme` (`crates/fastframe-ui/src/themes.rs`) decides colour: a light and a dark `Colors`, every colour token by the theme files' names. Any look takes any theme, the built-in ones and every bundled theme (Catppuccin, Gruvbox, Tokyo Night and the rest) alike:

```rust
fastframe_ui::set_look(ctx, Look::fastframe());                             // its own theme
fastframe_ui::set_look(ctx, Look::fastframe().with_theme(Theme::blue()));  // another
fastframe_ui::set_theme(ctx, Theme::named("Catppuccin").unwrap());          // later, keeping the look
```

Every look comes with its own theme (shadcn: Neutral; fastframe: fastframe; Signal: Signal; Studio: Studio), which it draws in until another is set. Components still read one resolved struct through `fastframe_ui::theme(ctx)`: `Tokens`, the theme's `Colors` and the look's `Shape` for the current appearance. `Tokens` dereferences to its colours, so `theme.primary` reads a colour as before and `theme.shape.radius` a corner. It is built when the look or theme is set or the appearance changes, never per frame, and `theme(ctx)` clones an `Arc`, also when nothing is set (the defaults are built once).

Until 2026-11-26 colour was split in two: a look's themes carried both shape and colour, and a separate `Palette` overrode just the accent tokens, beside a theme switcher for the bundled presets. Carmine found two colour concepts confusing ("palettes and themes should be the same thing"), so the palettes became ordinary themes and the shape moved out of the theme into the look. A theme that sets only an accent is still a whole theme: Blue is Neutral's greys with a blue accent, and fastframe in Blue is the fastframe look on those greys, not on fastframe's paper.

The built-in themes are each look's own, then shadcn/ui's colour themes on Neutral's greys, then the colours Signal and Studio had before their defaults turned neutral ("Signal orange", "Studio cyan"). Each keeps the text on its primary fill at WCAG AA (4.5:1) or better at rest, under the pointer and pressed, and its links at 4.5:1 on a white page and on fastframe's graphite; the exception is Orange's light fill, the logo's own colour, at 4.4:1.

| Theme | Light fill / hover / pressed, on | Dark fill / hover / pressed, on | The default of |
|---|---|---|---|
| Neutral | `#171717` / `#262626` / `#0a0a0a`, `#fafafa` | `#fafafa` / `#f5f5f5` / `#e5e5e5`, `#171717` | shadcn (fastframe, Signal and Studio take its accent on their own greys) |
| Orange (the logo's) | `#d9412b` / `#c93a24` / `#b8361f`, `#ffffff` | `#f4683a` / `#f7835c` / `#e85a30`, `#2a1006` | |
| Blue | `#2563eb` / `#1d4ed8` / `#1e40af`, `#ffffff` | `#60a5fa` / `#93c5fd` / `#3b82f6`, `#0b1a33` | |
| Green | `#15803d` / `#166534` / `#14532d`, `#ffffff` | `#4ade80` / `#86efac` / `#22c55e`, `#052e16` | |
| Violet | `#7c3aed` / `#6d28d9` / `#5b21b6`, `#ffffff` | `#a78bfa` / `#c4b5fd` / `#9876f8`, `#1e0b47` | |
| Rose | `#e11d48` / `#be123c` / `#9f1239`, `#ffffff` | `#fb7185` / `#fda4af` / `#f43f5e`, `#3b0412` | |
| Cyan (Studio's signal) | `#0879a0` / `#066a8c` / `#055c7a`, `#ffffff` | `#3ab7da` / `#5cc6e3` / `#2aa2c4`, `#04161c` | |

In the coloured themes the ring, caret, bars and selected-row edge are the fill; text selection is the fill at 30 %, a selected row's wash at 12 % in light and 15 % in dark; links sit a step deeper than the fill in light (Tailwind's 700) so they read on Studio's grey page too. Neutral is shadcn's neutral theme as the original kit ships it (`themes/neutral.json`, formerly `shadcn.json`): ink fill, an ink caret and links, and blue text selection, selected rows and chart ramp, with one change: its light focus ring is `#737373` (neutral-500, 4.7:1 on white) rather than shadcn's `#a3a3a3` (neutral-400, 2.5:1), so it meets WCAG 1.4.11's 3:1; the dark ring was already `#737373`. Cyan takes Studio's signal cyan from `themes/studio.json`. Signal orange and Studio cyan are `themes/signal.json` and `themes/studio.json` as they are.

Every look's own theme keeps its focus ring at 3:1 or better against its page (`every_looks_own_focus_ring_stands_off_its_page`): fastframe's orange 4.3:1 on paper and 6:1 on graphite; Neutral's `#737373` on white, on `#0a0a0a`, and on Signal's and Studio's greys, all between 3.5:1 and 4.7:1. Signal orange's light ring (`#ff5f1a` on bone) is 2.7:1, one reason it is no longer Signal's default.

### fastframe's default: neutral, with the logo's orange on focus

fastframe draws in the fastframe theme: its stone greys (Tailwind's stone, grey with the faintest warmth) with Neutral's accent, and Orange's ring, caret and selection. Ink fills every primary button, switch, checkbox, bar and selected row, and the logo's orange is left on three things only, the keyboard focus ring, the text caret and selected text. I compared it with plain neutral (gallery: `?look=fastframe&theme=neutral`) and kept the orange for two reasons. Neutral's grey ring (`#a3a3a3`) stands only 2.4:1 off fastframe's paper, under WCAG 1.4.11's 3:1 for a focus indicator, while the orange stands 4.3:1 off it (and 6:1 off graphite). And these are the moments someone is working in a control, so a small, transient touch of the logo marks a fastframe app without colouring the page; at rest the screen is ink on paper. Plain neutral stays one switch away for an app that wants no colour at all.

The gallery has a theme switcher beside the look switcher ("Look's own", then every built-in theme and every bundled preset), `?theme=blue` on the web and `FASTFRAME_THEME=blue` natively; the frame-cost bench reads `FASTFRAME_THEME` too.

## fastframe: principles

1. **Desktop density.** Controls are 28 points tall at the default size: the height every one of the four apps gives a menu row, Solco a nav row, and about what TonePush and Solco give a button (30). A toolbar button, a text field, a pop-up and a sidebar row line up on one 4-point grid. Small is 24, extra small 20, large 32. Text is Inter at 13 (all four apps set buttons at 13).
2. **Pills for actions, soft corners for containers.** Labelled buttons and toggle buttons are pills (ZapFast, Spotifast). Fields and pop-ups have 7-point corners, cards and menus 10 (TonePush and Solco's menus), segmented tracks 8 with the lifted segment 6, so the curves stay concentric.
3. **Depth where something floats or can be pressed, none elsewhere.** Neutral buttons, the switch's thumb, the pop-up button and the lifted segment are raised: a soft one-point shadow and, in dark, a lit top edge (ZapFast's raised recipe); in light, a hairline. Pressing sinks a control: its shadow goes and its fill darkens. Menus and popovers float on a 24-point blur. Cards, settings groups, alerts and tables sit flat.
4. **Ink, not colour, for the primary.** A restrained warm-neutral palette (paper in light, graphite in dark) whose primary is ink: near-black in light, near-white in dark (Neutral's accent). fastframe's logo orange, which filled every primary button, switch and selection until 2026-11-26, was too strong for everyday use (Carmine: "quite strong... the primary in [the original kit] is just white, so it's much more palatable"); it stays one theme away as `Theme::orange()`, and any other theme fits the look as well. Whatever the theme, the accent fills primary actions, switches and checked boxes, marks focus, and washes what is selected. Danger, warning, success and info appear only on what they describe.
5. **Captions with character.** Group titles are 11-point semibold capitals tracked +0.8 points in the secondary colour (Solco's and TonePush's), set from `TextStyles::section`, on group boxes and sidebar groups. Titles otherwise are semibold, never bold.
6. **Text centred on its ink.** Inherited from fastframe-ui: labels are centred on their capitals, not egui's text box.
7. **Crisp hairlines.** Card, alert and tab-rule edges are one physical pixel wide on pixel-snapped rects (Solco's `1/ppp` hairlines), so they stay sharp at 125 and 150 per cent.
8. **Focus that reads everywhere.** The keyboard focus ring is two points of the accent one point clear of the control, so it reads on an accent fill, on paper and on graphite; fields show focus with an accent edge and a three-point accent halo instead (TonePush's search field).
9. **Calm, paced motion.** 0.12 s for small things (ZapFast and Spotifast's 0.12), 0.2 s for things moving in place, 0.32 s for large travel, all easing out. The switch's thumb grows as it slides on, so on and off differ by shape as well as colour (ZapFast, for WCAG 1.4.1).

## fastframe: tokens

Colours (the theme file `crates/fastframe-ui/themes/fastframe.json` holds every key; it still carries the orange, which `Theme::fastframe()` replaces with Neutral's accent, so the accent rows below are `Theme::orange`'s):

| Role | Light | Dark |
|---|---|---|
| Page (`background`) | `#fcfbf9` | `#141518` |
| Panel (`sidebar`, title and status bars) | `#f4f3ef` | `#18191d` |
| Raised surface, popover | `#ffffff` | `#202227` |
| Card (`group_box`) | `#ffffff` | `#1b1c20` |
| Neutral fill / hover / pressed (`secondary`) | `#efeee9` / `#e7e6e0` / `#dddbd4` | `#26282d` / `#2e3036` / `#373a41` |
| Sunken track (`tab_bar_segmented`) | `#ebeae5` | `#0f1013` |
| Hairline (`border`) / field edge (`input`) | `#e4e2dc` / `#d5d3cc` | `#2b2d33` / `#3a3d44` |
| Ink / secondary text | `#1c1c1e` / `#68696e` | `#ecebe7` / `#9fa1a8` |
| Accent / hover / pressed / on accent (`Theme::orange`) | `#d9412b` / `#c93a24` / `#b8361f` / `#ffffff` | `#f4683a` / `#f7835c` / `#e85a30` / `#2a1006` (the file's pressed `#d9412b` carried its dark text at 4.0:1) |
| Link | `#c93a24` | `#f4683a` |
| Danger (rose crimson, kept apart from the orange accent) | `#be1550` | `#f5577d` |
| Warning | `#b5761c` | `#edc04e` |
| Success | `#1f8f5c` | `#4cc38a` |
| Info | `#2f6bd0` | `#74a6ff` |
| Switch track off / thumb | `#d9d7d0` / `#ffffff` | `#3a3d44` / `#f4f3f0` |
| Selection wash | accent at 12 % | accent at 20 % |

Sizes:

| Token | XSmall | Small | Medium | Large |
|---|---|---|---|---|
| Control and field height | 20 | 24 | 28 | 32 |
| Text size | 11 | 12 | 13 | 14 |
| Icon size | 12 | 14 | 15 | 16 |
| Button padding (pill) | 8 | 10 | 14 | 16 |
| Switch track | 26×16 | 32×18 | 38×22 | 44×26 |
| Checkbox and radio | 12 | 14 | 16 | 18 |
| Progress bar | 2 | 3 | 4 | 6 |

Radii: fields and pop-ups 7, cards, alerts and menus 10, menu rows 6, segmented track 8 (segment 6), checkbox a quarter of its side, everything pressable and labelled a pill.

Type scale (Inter): large title 24/30 semibold, title 20/26, title 2 17/22, title 3 15/20, headline 13/18 semibold, body 13/18, callout 12/16, subheadline 12/16, caption 11/14, section caption 11/14 semibold capitals +0.8.

Elevation:

| | Light | Dark |
|---|---|---|
| Raised | 0,1 blur 3, black 10 % | 0,1 blur 3, black 43 % |
| Popover | 0,8 blur 24, black 14 % | 0,8 blur 24, black 55 % |
| Dialog | 0,16 blur 48, black 19 % | 0,16 blur 48, black 67 % |

Motion: quick 0.12 s, standard 0.2 s, slow 0.32 s, ease-out cubic.

## fastframe: what each style does

All in `crates/fastframe-ui/src/fastframe_styles/`, public as `fastframe_ui::fastframe_styles::*`.

| Component | Style | What it draws |
|---|---|---|
| Button | `Button::{Standard, Outline, Ghost, Link, Plain}` | Standard: a raised neutral pill, or a pill filled with its tint (primary, destructive), lit along its top, semibold; pressing sinks it. Outline: a hairline pill, in the tint when it has one. Ghost: nothing until hovered; the accent wash while selected. Link: accent text, underlined on hover. Labels in medium weight. A button that names its own corners keeps them; one inside a `ButtonGroup` draws flat. |
| Toggle | `Toggle::{Switch, Checkbox, Button, OutlineButton}` | A 38×22 switch whose raised thumb grows as it slides on; a 16-point checkbox with a heavy check; pill toggle buttons washed with the accent when on. |
| Picker | `Picker::{Menu, Radio, Segmented}` | A raised pop-up button with up and down chevrons; round radios that fill with the accent around a white dot; a sunken track with the chosen segment lifted. Tiles, cards and picture cards keep their built-in (app-derived) drawing. |
| Input (and every field that draws through it) | `Input::Bordered` | A well: white on paper, darker than the page in dark, a hairline edge that turns accent with a halo when focused and danger when invalid. Inline and plain keep their drawing. |
| Date picker | `DatePicker::{Field, Graphical}` | The field as the input well; the inline calendar on a flat card. |
| Progress | `Progress::{Automatic, Linear, Circular, Ring}` | A 4-point pill bar; the four apps' turning arc (three quarters of a turn, round ends, secondary colour); a ring with a round-ended arc. Orbit, dots and bars keep their drawing, and an app that names the original `Circular` keeps its spinner. |
| Disclosure | `Disclosure::{Row, Accordion}` | A 28-point row with a chevron turning from right to down; accordion items with the chevron at the end turning half a turn, titles in medium weight. |
| Alert | `Alert::{Standard, Banner, Callout}` | A soft wash of the tint (10 % light, 16 % dark) with a hairline of it, the icon in the tint and the words in the ink; neutral when untinted; banners square and centred. |
| Group box | `GroupBox::{Card (look default), Plain, Fill, Outline}` | A flat card with a hairline and the large radius under a section caption. `Card` is the look's default, so a group that names `Plain` still draws plain. |
| Tab bar | `TabBar::{Standard, Underline, Outline, Pill, Segmented}` | Underlined tabs over a hairline, the ink underline sliding; outline pills with the chosen one raised; pills with an accent wash; the lifted segmented track. |
| Menu | `Menu` | The popover surface, radius 10, popup shadow, hairline edge, 28-point rows with a neutral highlight, destructive rows in danger. |
| Tag | `Tag::{Filled, Outline}` | Small pills in the tag's colours. |
| Badge | `Badge` | A count pill or dot cut out of what it sits on by a ring of the page colour. |
| Drag | `Drag::{Standard, Outline}` | A floating ghost card with the popup shadow; dashed or solid accent drop targets with the accent wash under a drag. |
| Editable text | `EditableText::{Field, Underline}` | A soft fill on hover and the input well while renaming; TonePush's underline. |
| Dock (fastframe-ui-dock) | `dock_styles::Fastframe` | The tab bar on the panel colour at the look's control height, the chosen tab on the page colour. |

### Components without styles

Lists, tables, trees, sidebars, the command palette, dialogs, sheets, popovers, hover cards, tooltips, notifications, calendars, breadcrumbs, pagination, settings, description lists, empty states, keycaps, avatars and sliders have no style of their own. Every one of them draws a fill, an edge and a shadow in shapes a few numbers decide, so a look defines them completely through its shape and theme, and a style trait would add a second way to say the same thing. They read:

- colours from the theme, shadows from `Elevation` (popover for tooltips, popovers, hover cards and notifications, dialog for dialogs, sheets and the palette, raised for a slider's thumb);
- text from the type scale, never a number: running text and labels in `body`, a heading in `headline`, a title in `title3`, hints, counts, shortcuts, footers and weekday names in `caption`, a list's section header in `callout` (or the look's `section` caption when it sets those in capitals, as the sidebar's group labels do);
- control heights, text, padding and icon sizes from `ControlSizes`, wherever a component has a `Size`;
- everything else from `Shape::metrics` (`fastframe_ui::metrics`): a `RowMetrics` (height, padding, corners, inset) for list, tree, sidebar and palette rows, a `SurfaceMetrics` (padding, corners) for each surface, `TableMetrics` for table rows and cells by size, `CalendarMetrics` for day cells, `SliderMetrics`, and field and description-list padding by size. Corners are a `Corner`: a multiple of the look's radius or large radius (so they follow a look that changes them), points, or a pill.

The defaults reproduce shadcn's look exactly. fastframe's:

| Component | fastframe |
|---|---|
| List rows | 28 points at least, 8 by 4 of padding, the fill 4 in from the sides with 6-point corners (a menu row's), the accent wash when selected; section headers as tracked capital captions |
| Tree rows | 28, the same inset fill, 16 a level |
| Sidebar rows | 28, 8 across, 6-point corners, 10 in from the sidebar's sides |
| Command palette | 28-point rows, 10 across; the palette at the large radius (10), so its rows, 4 inside, take 6; the search field at the control height |
| Tables | rows as tall as controls (20, 24, 28 and 32 by size), cells 10 by 4 at the default size, the large radius when bordered |
| Tooltips | 8 by 4 of padding, 6-point corners, the popover shadow |
| Popovers and hover cards | 12 of padding, the large radius, the popover shadow |
| Dialogs | 20 of padding, 12-point corners, the dialog shadow |
| Sheets | 16 by 12, square, the dialog shadow |
| Notifications | 14 by 12, the large radius, the popover shadow |
| Settings | 16 of padding, the field radius on its search field, groups as cards |
| Dropdown group headings (menu picker, combobox, palette, breadcrumb) | the section caption, as the sidebar's group labels |
| Empty states | 24 of padding, the dashed edge at the large radius |
| Calendars | round days (pills) in 24, 28 and 32-point cells, a chosen range joined into one band round at its ends, weekdays in the caption size |
| Sliders | a 4-point bar (a progress bar's), a 16-point thumb on the raised shadow |
| Combobox and menu-picker fields | 6, 8, 10 and 12 of padding by size, as the input well |
| Description lists | cells 10 by 5 at the default size |

## Where it comes from

| Choice | ZapFast | Spotifast | TonePush | Solco |
|---|---|---|---|---|
| 28-point rows and controls | menu rows 28 | menu rows 28 | menu rows 28, buttons 30 | menu and nav rows 28, buttons 30 |
| Pill buttons | yes | yes | radius 8 | radius 6 |
| 13-point button text | semibold 13 | semibold 13 | 13 | semibold 13 |
| Switch about 38×22 | 40×22, knob grows | 40×22 | 34×20 | 38×22 |
| Checkbox 15-16, stroke 1.5 | round | round | 16, radius 4 | 15, radius 4 |
| Raised surfaces | lit top edge, 0,2/6 shadow | drop shadow (dark) | primary glow and top line | panel mesh shadow |
| Popup shadow 0,8/24 | 0,6/20 | 0,6/20 | 0,8/24 | 0,8/24 |
| Menu radius 10 | 8 | 8 | 10 | 10 |
| Caption 11 semibold caps tracked | bold 17 titles | bold 18 with accent bar | 11 semibold caps +0.07em | 11 semibold caps +0.8 |
| Accent selection wash | 0.18 | 0.20 | neutral | 0.18 |
| Segmented lift | | | yes | accent wash |
| 0.12 s motion | 0.12 | 0.12 | egui default | egui default |
| Physical-pixel hairlines | | | | yes |

`Theme::orange` is fastframe's own: the two ends of its logo tile's gradient. Light mode fills with the bottom, `#d9412b`, carrying white as the logo does (4.4:1), and sets links in the deeper `#c93a24` (4.9:1 on paper); dark mode fills with the top, `#f4683a`, carrying dark text (5.9:1; white would be 3:1), and uses it for links too (5.6:1 on graphite). It is none of the apps' accents (ZapFast and Spotifast green, TonePush amber, Solco violet), so a fastframe app reads as fastframe's.

## Studio: a second candidate

`Look::studio()` (`crates/fastframe-ui/src/studio_styles/`, colours in `crates/fastframe-ui/themes/studio.json`, gallery `?look=studio`) is the dense pro-tool look: what audio, video and design tools do well when people work in them all day, and what TonePush already does. It is built on the same mechanism as fastframe and replaces the same built-in styles, so the two compare component by component. It imitates no one product and no platform.

Since 2026-11-26 Studio is drawn by default in the Studio theme: its own greys with ink where the cyan was. The cyan described below is the "Studio cyan" theme (its greys and cyan, `?look=studio&theme=studio-cyan`), and the Cyan theme puts the same cyan on Neutral's greys.

### Principles

1. **Density first.** Controls are 22 points tall at the default size (18, 20, 22, 26 from extra small to large), Inter at 12 (10, 11, 12, 13). A toolbar, an inspector row, a field, a menu row and a segmented strip share one height, so a panel holds about a third more than at fastframe's 28. Titles stay close to the body (20, 16, 14, 13): in a tool they label panels, they do not announce pages.
2. **Flat panels split by seams.** Nothing on the page is raised (`Elevation::raised` is none). Regions are flat panels a step off the page, edged by a seam; in dark the seam is darker than both sides, so a panel or control reads as cut into the surface rather than floating over it. Group boxes are panels, not cards: 4-point corners, 10-point padding, the caption above.
3. **Square-ish corners.** 3 points on controls and fields, 4 on panels, menus and popovers, 2 on checkboxes, tags and the switch's cap. A button that names its own corners keeps them.
4. **Controls read as instruments.** Fields, tracks and checkboxes are sunken wells (darker than the panel in dark, with a rim a little lighter than the well, as light catches the lip of a recess; white with a grey line in light). Buttons are flat keys with a seam and, in dark, a faint lit line along the top; pressing sinks them a step. A toggle button lights when on, filled with the signal colour as a mute or arm key does. The switch is a square cap sliding in a sunken track with a grip line, marked with IEC 60417's line (on) and circle (off) so the state reads by shape. Pop-ups are keys with a solid caret behind a seam. Progress rings are gauges: three quarters of a turn, seven to five o'clock, with a pointer tick, as a knob's travel (TonePush's knobs). A dot badge is a lit lamp with a glow (TonePush's LEDs). Disclosures turn a small solid triangle; accordion headers are panel header bands.
5. **Colour is signal.** Neutrals carry the interface. One signal cyan marks only state: on, chosen, focused, running, the menu row under the pointer, the tab underline. Danger, warning, success and info appear only on what they describe, alerts as a faint opaque wash over the panel colour with the icon lit. Text on a badge's fill is whichever of black or white reads.
6. **Dark first, light real.** The dark theme is cool graphite with darker chrome (sidebars, title and status bars) around a slightly lighter workspace; the light one is the same structure in cool greys with white wells, not an inversion.
7. **Quick motion.** 0.08 s, 0.14 s and 0.22 s, easing out: a tool answers at once.
8. **Focus that reads everywhere.** Two points of the signal colour one point clear of the control, square-ish like it; fields take a signal edge and a one-point halo instead.

### Tokens

Colours (`themes/studio.json` holds every key):

| Role | Light | Dark |
|---|---|---|
| Page, workspace (`background`) | `#e9eaec` | `#1d1e21` |
| Chrome (`sidebar`, title, status and tab bars, table heads) | `#dfe0e3` | `#17181a` |
| Panel (`group_box`) | `#f1f2f3` | `#222326` |
| Popover, menu | `#f9f9fa` | `#2a2b2f` |
| Control face / hover / pressed (`secondary`) | `#f7f7f8` / `#ffffff` / `#d9dade` | `#2e2f33` / `#36373c` / `#252629` |
| Well (`tab_bar_segmented`, `switch`): fields, tracks, checkboxes | `#ffffff` | `#131416` |
| Seam (`border`) / control edge (`input`) | `#c2c3c8` / `#b0b2b7` | `#141518` / `#0a0b0c` |
| Row rule (`table.row.border`) | `#d6d7da` | `#28292c` |
| Ink / secondary text | `#1b1c1f` / `#5c5e65` | `#d6d7da` / `#8a8c92` |
| Signal / hover / pressed / on signal | `#0879a0` / `#066a8c` / `#055c7a` / `#ffffff` | `#3ab7da` / `#5cc6e3` / `#2aa2c4` / `#04161c` |
| Danger | `#d0372b` | `#ee5547` |
| Warning | `#a86400` | `#f0a73a` |
| Success | `#1f8a3b` | `#5ac86e` |
| Info | `#3d5fd6` | `#8aa2ff` |
| Switch cap | `#ffffff` | `#c9cacf` |
| Chosen wash | signal at 16 % | signal at 24 % |

Sizes:

| Token | XSmall | Small | Medium | Large |
|---|---|---|---|---|
| Control and field height | 18 | 20 | 22 | 26 |
| Text size | 10 | 11 | 12 | 13 |
| Icon size | 11 | 12 | 13 | 14 |
| Button padding | 5 | 6 | 8 | 10 |
| Switch track | 24×12 | 26×14 | 30×16 | 36×20 |
| Checkbox and radio | 10 | 11 | 12 | 14 |
| Progress bar | 2 | 3 | 4 | 6 |
| Gauge (ring) | 18 | 24 | 32 | 44 |

Radii: controls and fields 3, panels, menus, popovers and drag ghosts 4, checkboxes, tags and the switch cap 2, banners 0.

Type scale (Inter): large title 20/26 semibold, title 16/22, title 2 14/20, title 3 13/18, headline 12/16 semibold, body 12/16, callout 11/15, subheadline 11/15, caption 10/13, section caption 10/13 semibold capitals +0.7.

Elevation: raised none; popover 0,4 blur 14 (black 16 % light, 59 % dark); dialog 0,12 blur 36 (22 %, 71 %).

Motion: quick 0.08 s, standard 0.14 s, slow 0.22 s, ease-out cubic.

### What each style does

All public as `fastframe_ui::studio_styles::*`, with `dock_styles::Studio` for the dock.

| Component | Style | What it draws |
|---|---|---|
| Button | `Button::{Standard, Outline, Ghost, Link, Plain}` | Standard: a flat key with a seam and a faint lit top line, sinking a step when pressed; lit with the signal wash and edge when selected; filled with its tint, semibold, for primary and destructive. Outline: a seam, in the tint when it has one. Ghost: nothing until hovered, lit when selected. Link and plain: text. |
| Toggle | `Toggle::{Switch, Checkbox, Button, OutlineButton}` | The power-symbol switch; a 12-point sunken checkbox filled with the signal and a check; keys that light when on. |
| Picker | `Picker::{Menu, Radio, Segmented}` | A key with a solid caret behind a seam; 12-point sunken radios with a signal dot; a sunken strip split by seams with the chosen segment lit. Tiles and cards keep their built-in drawing. |
| Input, date picker field, editable text | `Input::Bordered`, `DatePicker::{Field, Graphical}`, `EditableText::{Field, Underline}` | The well with a seam, a signal edge and one-point halo when focused, danger when invalid; the inline calendar on a flat panel. |
| Progress | `Progress::{Automatic, Linear, Circular, Ring}` | A slim meter in a sunken track; a quarter arc turning over a faint ring; the gauge with a pointer. Orbit, dots and bars keep their drawing, and an app that names the original `Circular` keeps its spinner. |
| Disclosure | `Disclosure::{Row, Accordion}` | A 22-point row with a turning solid triangle; panel header bands with the triangle first and a seam under. |
| Alert | `Alert::{Standard, Banner, Callout}` | A faint wash of the tint with a line of it and the icon lit; a flat panel when untinted; banners square. |
| Group box | `GroupBox::{Panel (look default), Plain, Fill, Outline}` | A flat panel with a seam under a 10-point tracked caption. |
| Tab bar | `TabBar::{Standard, Underline, Outline, Pill, Segmented}` | Tabs over a seam with a sliding two-point signal underline; seam-edged keys; chips lit with the wash; the lit segmented strip. |
| Menu | `Menu` | The popover panel, radius 4, 22-point rows, the highlighted row filled with the signal colour (danger for a destructive one). |
| Tag, badge | `Tag::{Filled, Outline}`, `Badge` | 2-point labels; a square-ish count cut out of what it marks, or a lit lamp. |
| Drag | `Drag::{Standard, Outline}` | A floating panel ghost; dashed or solid signal drop targets washed under a drag. |
| Dock | `dock_styles::Studio` | Square tabs on the chrome colour, the chosen one on the page colour edged by seams. |

### Where it comes from

TonePush is the nearest of the four apps: its dark graphite with darker chrome (`bg_deep`, `bg`, `panel`), its knobs (the gauge's 270-degree sweep and pointer), its footswitch LEDs (the lamp badge) and its 11-point tracked captions. The rest are conventions most audio, video and design tools share rather than any one product's: controls at 20 to 24 points, sunken wells for values, keys that light when armed, panel headers with a solid triangle, seams between flat panels, and colour kept for state. The signal cyan is chosen to be none of the four apps' accents (TonePush amber, ZapFast and Spotifast green, Solco violet) nor fastframe's indigo.
