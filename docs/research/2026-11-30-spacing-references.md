# Spacing: the reference values behind each look

Follows `2026-11-29-spacing.md`. That note measured our looks against
the original kit; this one moves each look onto the reference it is named after:
shadcn/ui for the shadcn look, pre-Tahoe macOS for fastframe and Signal,
and Logic Pro and Final Cut Pro for Studio. The last section,
"Scaled to shadcn", supersedes the sizes in the fastframe, Signal and
Studio tables: those looks now keep their references' layout at shadcn's
scale. All values are in points (one
CSS pixel taken as one point). Read 30 November 2026.

## What became per look

Spacing that every look shared as constants is now in
[`Metrics`](../../crates/fastframe-ui/src/metrics.rs), so each look sets
its own:

- three edges instead of one: the **text line** (`content_inset`, where
  sidebar and list text sits; a row's fill `inset` plus its padding), the
  **bar inset** (`bar_inset`, toolbar, title bar and status bar ends) and
  the **page inset** (`page_inset`, a page's content);
- toolbars per size, the title bar and the status bar (`BarMetrics`:
  least height, padding, gap);
- menu rows (`MenuMetrics`);
- the gaps between a sidebar's rows and between its groups;
- a table's header height per size;
- a settings page (`SettingsMetrics`: page inset, gap between groups,
  group padding, least row height and padding, gap between rows, with
  hairlines between rows that touch);
- the popover offset and a form's row gaps.

The test apps' rules (`gallery/src/stories/test_apps/rules.rs`) check
bars against the bar inset, pages against the page inset and other panels
against the text line.

## shadcn look: shadcn/ui

Sources: `shadcn-ui/ui` `main`, `apps/v4/registry/new-york-v4/ui/*.tsx`
(Tailwind v4, one step is 4); the blocks `dashboard-01`, `sidebar-01`,
`sidebar-07`, `sidebar-13`; the examples `tasks`, `dashboard`,
`playground`, `dialog-demo` and `sheet-demo`; Mail, Music and Forms from
`apps/www` before "chore: deprecate www (#8629)"; Sonner's `styles.css`.

| What | shadcn/ui | Source |
| --- | --- | --- |
| Controls xs / sm / default / lg | 24 / 32 / 36 / 40 tall, 8 / 12 / 16 / 24 across, icon gap 4 / 6 / 8 / 8, text 12 / 14 / 14 / 14, icons 12 / 16 / 16 / 16 | `button.tsx`, `input.tsx` |
| Content and page inset | 16 (`p-4`, `px-4`); 24 on wide pages | Mail, sidebar-07, dashboard-01 |
| Sidebar | fill 8 in (`SidebarGroup p-2`), text 16 (`SidebarMenuButton p-2`), rows 32 (`h-8`) 4 apart (`gap-1`), groups 24 apart | `sidebar.tsx` |
| Menu | rows 32 (`py-1.5`) back to back, padding 4, item inset 8, icons 16 with 8 gap, separator 9 (`my-1 h-px`) | `dropdown-menu.tsx` |
| Table | cells `p-2` round a 20 line (36), head `h-10` (40) | `table.tsx` |
| Toolbars | Small 40, Medium 52 (Mail's column headers: `p-2` round `size-9`), `gap-2` | Mail |
| Title bar | 48 (`--header-height`) | dashboard-01 |
| Dialog | `p-6` (24), `sm:max-w-lg` (512) | `dialog.tsx` |
| Popover | `p-4` (16), `sideOffset` 4 | `popover.tsx` |
| Tooltip | `px-3 py-1.5` (12 by 6) | `tooltip.tsx` |
| Sheet, toast | 16 | `sheet.tsx`, Sonner |
| Form rows | `gap-4` (16) at the default size | `dialog-demo.tsx` |
| Settings | flat sections 32 apart, fields 24 apart (`space-y-8`, `gap-7`), wide page 24 in | Forms |
| Avatar | 24 / 32 / 40 | `avatar.tsx` |
| Badge | 22 (`px-2 py-0.5 text-xs` and its border) | `badge.tsx` |
| Switch | 32 by 18, thumb 16; `sm` 24 by 14, thumb 12 | `switch.tsx` |
| Tabs | list `h-9 p-[3px]`, triggers `px-2`, no gap | `tabs.tsx` |

## fastframe and Signal: macOS 14 and 15

Sources: Apple's macOS Sequoia Sketch design templates (January 2025,
before Tahoe), read from their symbol masters; Apple Support guide
screenshots of Mail, Notes, Reminders, Calendar and Music from Sonoma and
Sequoia (October 2024 snapshots, calibrated on the traffic lights); Qt's
`qmacstyle_mac.mm`, WebKit's `RenderThemeMac.mm`, Mozilla's
`nsNativeThemeCocoa.mm`; WWDC20 10104 and WWDC25 310. Tahoe made small
controls taller, so these are the tighter, pre-26 values.

macOS uses three lines where we used one: selection fills 10 in, text and
icons 16 in, page content 20 in; toolbar ends sit 12 in.

| What | macOS | Ours now |
| --- | --- | --- |
| Sidebar rows | 28, back to back; fill 10 in; text 16; section titles at 16 | rows 28, no gap, fill 10, text 16 |
| List and table | fill 10 in; table rows 20 (inset style about 24), header 28 | rows [20, 20, 24, 28], header 28 |
| Pages, forms, sheets | 20 | 20 |
| Toolbars | ends 12, items 8 apart (14 between groups) | ends 12, items 8 apart |
| Title bar | 28 alone, 38 compact, 52 unified | 38 |
| Menus | rows 22 back to back, padding 5, labels 15 from the edge, separators 9 | the same |
| Forms | rows 36 (50 with a subtitle) split by hairlines inset 10, 10 across, groups 10 apart | the same; descriptions in the 11-point subheadline |
| Body text | SF 13 / 16 | Inter 13 / 17 (Inter is taller than SF) |
| Controls | regular 20 to 22 | 20 / 24 / 28 / 32 kept, by the maintainer's call |

Signal shares fastframe's geometry and has no design note that asks for
other spacing (`2026-11-25-signal-look.md`), so it follows the same model
with its own corners and controls.

## Studio: Logic Pro and Final Cut Pro

Sources: Apple Newsroom's Final Cut Pro 11 and Logic Pro 11.1 images
(November 2024, 3840 by 2560, about 1.8 pixels per point on a 14-inch
MacBook Pro), the Logic Pro 11.2 and 13.0, Final Cut Pro 11.1 and Motion
7.0 user guides (2x crops). Measured to about half a point.

Why they read as pro tools and not cramped: small text and small
controls, with the air in bars taller than their controls, in 8 to 10
point edges and in 21 to 24 point rows; regions told apart by tone, with
lines only for seams; inspector groups under header bands; and density
that changes by level.

| What | Logic / Final Cut | Studio now |
| --- | --- | --- |
| Body text | SF 11 | Inter 11 / 14 (about SF 11.5 by x-height) |
| Section titles | 11 semibold, mixed case | 11 semibold, mixed case |
| Controls | mini 14, small 17 to 18, toolbar 20, large 24 | 16 / 18 / 20 / 24 |
| Window toolbar | 32 to 33 around 20 controls, items 8 apart | 32, 6 round its items, 8 apart |
| Pane header, footer | 28 to 29; footer 25.6 | footer (status bar) 26 |
| Rows | lists 23 to 28; inspector rows 21 to 23, touching, hairlines | lists, trees, sidebars 24; tables 20 / 22 / 24 / 28 |
| Inspector sections | a band in the pane's tone, a block a shade lighter 5 to 6.5 in | settings groups 6 in, rows touching (24 for one line, about 40 with a description), labels 8 into the block |
| Tones (dark) | toolbar `#393939`, pane headers `#1d1d1d`, panes `#212121`, groups `#2d2d2d`, seams near black | toolbar `#2b2c30`, pane headers `#151619`, panes `#1d1e21`, groups `#2f3034`, seams `#0c0d0f` |
| Popover | 12 to 20 across, corner 6 | 12, corner 6 |
| Slider | track about 2, small thumb | bar 2, thumb 10 |

Studio's themes set the new `toolbar.background` colour, which fills a
pane's toolbar; other themes leave it transparent.

## Scaled to shadcn

Later the same day the maintainer read the renders side by side: the
fastframe and Signal looks read as small text, Studio as tiny, grey and
boxy, and shadcn as normal-sized. Apple's metrics assume SF at 13 points
on a Retina Mac viewed at a Mac's distance; drawn with Inter, on other
displays and next to web apps, they read a size small. Apple's values
times 1.25 land almost exactly on shadcn's (20, 24, 28 and 32-point
controls become 25, 30, 35 and 40; 22-point menu rows 27.5; 28-point
sidebar rows 35), so shadcn's ladder is now the base of every look, and
the macOS and Logic references keep only their proportions and layout.
Thirteen times 1.25 is 16, too large for body text, so the looks take
shadcn's 14.

| What | shadcn | fastframe and Signal | Studio |
| --- | --- | --- | --- |
| Body, secondary text | 14, 12 | 14 on 18, 12 on 16 | 13 on 17, 12 on 16 |
| Controls xs / sm / md / lg | 24 / 32 / 36 / 40 | 24 / 32 / 36 / 40 | 22 / 28 / 32 / 36 |
| Fill inset, text line, page, bar ends | 8, 16, 16, 16 | 12, 20, 24, 16 | 6, 12, 16, 12 |
| Sidebar rows | 32, 4 apart | 32, back to back | 28, back to back |
| Menu rows | 32 | 28 | 28 |
| Table rows, header | 28 / 32 / 36 / 40, 40 | 28 / 28 / 32 / 36, 36 | 24 / 24 / 28 / 32, 28 |
| Toolbars sm / md, title bar, status bar | 40 / 52, 48, 24 | 40 / 52, 48, 28 | 36 / 44, 44, 28 |
| Settings rows | flat, 24 apart | 44 (about 58 with a subtitle), hairlines | 32 (about 48 with a subtitle), hairlines, flat groups |

fastframe and Signal keep macOS's structure: the selection fill inset
from the pane's edges with the text on its own line further in, sidebar
rows back to back, hairline-split settings rows and toolbar items 8
apart. Studio stays the denser sibling, a step under shadcn, but drops
the inspector blocks and the tone-stepped regions: its settings groups
are flat under their titles, its chrome (title bar, sidebar, toolbars,
status bar) is one shade off the content, and its own theme lights state
in its cyan instead of ink.
