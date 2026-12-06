# fastframe-gallery

Every fastframe-ui component in every variant, and seven test apps that put
the components together as real applications do.

```sh
cargo run -p fastframe-gallery                       # the whole gallery
cargo run -p fastframe-gallery -- button              # one story alone
cargo run -p fastframe-gallery -- --look studio --dark
```

## Test apps

Made-up full-window apps on synthetic content, drawn with fastframe-ui's
public API only, to check how components sit beside each other: the padding
inside panels, the gaps between groups, toolbar and sidebar rhythm, labels
beside fields and the text of neighbouring controls on one line.

| App | What it combines |
| --- | --- |
| `mail` | Split view with a sidebar, a searchable list, toolbars, tags, attachments, a reply box, a status bar |
| `settings` | Settings pages in a sidebar, switches, pickers, a slider, a form, a group box |
| `music` | Sidebar with playlists, a segmented picker, a table with tags, a now-playing bar with sliders and a badge |
| `tracker` | Tabs, a filter toolbar with pickers and avatars, a table with tags, pagination, a dialog, a command palette |
| `code` | Dock with a tree, the code editor, a diff and a problems list, a breadcrumb, a split button, a status bar |
| `chat` | Conversations, a message scroller with bubbles, a marker, attachments, a composer, a popover |
| `admin` | Sidebar counts past 99, underlined and pill tabs with counts, a crowded toolbar on a narrow table, a table without a header row, a confirmation and an edit dialog |
| `notes` | A sidebar with counts that folds to a rail, a note list, a small dock split three ways with overflowing tabs, avatar groups of pictures and initials, a shortcut, a status bar, a popover with an underlined tab bar |

Run one alone, in a window of its own:

```sh
cargo run -p fastframe-gallery -- app mail
cargo run -p fastframe-gallery -- app music --look studio --dark
cargo run -p fastframe-gallery -- app tracker --look fastframe --theme catppuccin --light
```

`--look` takes `fastframe` (the default), `signal`, `shadcn` or `studio`;
`--theme` any built-in theme or bundled preset, in lower case with dashes
(`signal-orange`); `--dark` and `--light` choose the appearance, which
otherwise follows the system. The same flags work for the whole gallery,
where the apps are listed under "Test apps".

Eight more states are drawn by the checks and contact sheets and open alone
too: `settings-account`, `tracker-dialog`, `tracker-palette`, `chat-popover`,
`admin-confirm`, `admin-edit`, `notes-rail` and `notes-share`. The checks open
the settings window's Account page with a click; alone it opens on General.

### Checks and contact sheets

```sh
# Spacing rules over every app, look, appearance and 1x/2x density, and
# no two buttons touching outside a button group or a split button.
cargo test -p fastframe-gallery test_apps

# Every finding of every rule, including the ones left for a decision.
cargo test -p fastframe-gallery -- --ignored spacing_report --nocapture

# One PNG per app (each look, light and dark) in .cache/test-apps/.
cargo test --release -p fastframe-gallery -- --ignored contact_sheets
```

The contact sheets are painted headless by a small software rasteriser,
so they need no window or GPU. `FASTFRAME_SHEETS=dir` writes them
elsewhere, `FASTFRAME_SHEETS_PPP=2` paints at 2x and
`FASTFRAME_SHEETS_APP=mail` paints one app.

### Frame costs

```sh
# Every test app (each look, light and dark) and every story, at rest,
# hovering and scrolling: UI pass and tessellation time, passes,
# allocations, shapes, new text layouts, child Uis and idle repaints.
cargo test --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::frame_bench

# Where each test app's per-frame allocations come from.
cargo test --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::allocation_sites

# What every story and test app that animates on its own (a spinner, a
# shimmer) costs while idle: frames a second, how many drew something new,
# and CPU ms a second, each frame drawn when the last asked for it.
cargo test --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::frame_rate
```

`FASTFRAME_BENCH_ONLY=mail` runs only the targets whose name contains
`mail`, `FASTFRAME_BENCH_STORIES=0` leaves the stories out,
`FASTFRAME_BENCH_FRAMES` sets the frames measured (300) and
`FASTFRAME_BENCH_TSV=file` also writes every row to a file, to compare
two runs. `src/frame_bench.rs` describes every column.
