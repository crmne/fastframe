# How takt.now talks, and what fastframe.dev takes from it (2026-12-05)

Sources read: `takt/docs` (index.md, `_includes/takt/home.html`, `install_box.html`, `_config.yml`, `_data/`, every collection's opening, `releases/0.1.0.md`, `changelog.md`, `get-involved.md`, `assets/css/takt.css`, `_drafts/why-i-built-takt.md`), `takt/DESIGN.md` and `takt/brand/`. Takt's site is the same Jekyll theme (jekyll-vitepress-theme) as fastframe.dev, so everything here can be copied without a new stack.

## 1. The home page leads with a name, a category and a problem

```
Meet Takt.
The job scheduler for coding agents.

Your agents start builds and tests faster than one computer can run them.
Takt queues them and runs them on every machine you own, so the one you're
using never freezes.

[ $ curl -fsSL https://takt.now/install | sh   Copy ]   (tabs: Linux, macOS, Windows)
[ Star  1.2k ]
Free and open source · Install guide · Docs
```

- **Headline:** "Meet X." then the category in plain words. No slogan to decode; a stranger knows what it is in one line.
- **Subhead:** two sentences: the reader's problem (in their words: "faster than one computer can run them"), then what the product does and the felt result ("never freezes"). About 35 words.
- **First call to action is the first real step**, not a "Get started" button: the install command in a copyable box, with tabs per OS. Then the GitHub star button (social proof, count shown). Then a quiet text line: price/licence, install guide, docs.
- No logo image in the hero (a 72 px mark above the headline instead), no emoji feature grid, no stock VitePress hero. The home page is a custom include (`layout: home`, `markdown_styles: false`, `{% include takt/home.html %}`).

## 2. Then four scenes that show, not tell

Below the hero: a scrolling story. Each section is a pinned, animated **scene** (a card in the product's own look: a terminal typing real commands and printing real result lines, beside a mock of the live dashboard) and prose beside it.

| Scene | h2 (the reader's outcome) | Proof shown |
| --- | --- | --- |
| fleet | Your agents are overwhelming your computer | five `takt run` lines, the result line `done (exit 0; used 5.4G of 8G asked, 3.6 of 4 cores, 1m51s ...)` |
| os | Every computer you own helps | `takt join vps-1 --tunnel` and its output, then Windows, iOS and Linux jobs landing on three machines |
| agent | Your agents learn it on install | the installer's summary, then an agent running tests through Takt unprompted |
| wake | Machines sleep, and wake for work | a job waking a sleeping GPU box, then Interactive mode |

- Every h2 is a plain sentence about the reader, never a feature name ("Every computer you own helps", not "Multi-machine scheduling").
- Each section is two short paragraphs: the situation, then the mechanism ("Agents type `takt run` where they'd have typed the command."). Never more.
- **Figcaptions** (small mono text under each scene) say exactly what you are looking at and credit what it borrows ("Machine stats follow OmaStats").
- Numbers are exact and odd-looking (5.4G of 8G, 1m51s, 2 cores and 4 GB, 30 minutes), which is what makes them believable.

## 3. Then a dense grid, then the things it refuses to be

- **"Also built in"**: six `dt`/`dd` pairs in a 3-column grid. Title of two to four words, one sentence of proof, linked to its docs page: "Learns job sizes. Agents ask for 16 GB and use 3. Takt books 3.5." This replaces a feature list: each item is a tiny before/after.
- **"Look at all the things we're not doing"**: seven anti-features (Kubernetes, cluster YAML, a cloud account, open ports, certificates, preemption, a plugin system), each with why you don't need it. It sells simplicity and answers "how does this compare" without naming competitors on the home page.
- **Close** with one line that repeats the promise and three links (install, overview, source).

## 4. Voice and sentence style

- Second person, present tense, short declarative sentences. Contractions are fine ("isn't", "you'd").
- Concrete nouns over abstractions: "a Mac mini on a shelf, a gaming PC, last year's laptop, a VPS you rent".
- No hype adjectives (no "blazing", "powerful", "seamless"). Speed is said with numbers.
- Docs paragraphs often open with a **bold sentence that is the claim**, then one or two plain sentences of how ("**Your computer stays usable.** Every job runs in its own box under a memory cap...").
- Honest limits up front: FAQ "Why not Nomad?" opens by conceding Nomad is more mature; release notes have "Known limits" and "Tested on real hardware".
- No em dashes anywhere.

## 5. How docs pages open

- H1 is the page title. First paragraph: one sentence saying what the thing is. Second: why it matters. Then a link to the next action ("[Install Takt](/install/) to get started.").
- The overview has "What Takt does" (five bold-led paragraphs), "The parts", a **glossary table** ("Words Takt uses"), "Why not just SSH?", the name's origin, and a **"Where to go next" table** (You want to | Read), routing by task.
- Task-shaped tables recur: "You ask | The agent" on the agents page; "Where | The job runs | It can touch" on safety.

## 6. Navigation and information architecture

- Top nav: **Docs**, **Changelog**, **Install** (styled as a solid accent button). Three items.
- Sidebar groups by what the reader is doing: Start, Use with agents, Machines, Projects, Reference.
- Footer adds Changelog, Get involved, llms.txt beside the maker line.
- Old URLs keep working (`jekyll-redirect-from`).

## 7. Typography and visual system

- Own stylesheet (`assets/css/takt.css`, loaded from `_includes/jekyll_vitepress/head_end.html`) that maps VitePress tokens onto the product's palette, so docs and dashboard look like one product.
- Three self-hosted faces: Space Grotesk (display: headline, h1 to h3), Inter (text), JetBrains Mono (code, table headers, captions, sidebar group titles in small uppercase mono).
- One accent (orange), soft neutrals, a light and a dark set of variables; cards are 1 px lines, 10 to 12 px radius, one long soft shadow.
- Headline: 700, clamp(36px, 5.6vw, 64px), tight tracking (-0.035em). Subhead 19 px in the muted colour, 40em wide.

## 8. Releases and changelog

- Release notes open with one plain paragraph on what it is for the user, then **Install**, then a packages table, then "What's in it" as bold-led bullets, "Known limits", "Tested on real hardware", "Upgrading", "Thanks".
- `/changelog/` on the site includes the committed notes files, newest first, and links GitHub releases.

## What fastframe.dev takes from this

fastframe is a library, not a CLI, so "the first real step" is a `Cargo.toml` line, and the product you can show is the components themselves, running live. Mapping:

| Takt | fastframe |
| --- | --- |
| "Meet Takt. The job scheduler for coding agents." | "egui on rails." with the category in the first line under it: the foundation for native Rust desktop apps. Not "Meet fastframe": that opening is overplayed now |
| Subhead: problem, mechanism, result | Every native egui app rebuilds the same desktop plumbing; fastframe is that plumbing, taken from four shipping apps |
| Install box | A copyable `Cargo.toml` snippet pinned to the release tag |
| Animated terminal scenes | The live WebAssembly gallery: test apps (mail, music, tracker...) with look and appearance switches, then real app screenshots |
| Exact result lines (5.4G of 8G) | The measured before/after numbers from the apps' moves to fastframe-ui (TonePush, Solco, ZapFast, Spotifast), each with its conditions |
| "Also built in" | The non-UI crates as one-line proofs (tray, updates that roll back, translations, logs, audio, notifications) |
| "Things we're not doing" | No webview, no JavaScript, no telemetry, no hosted service, no forks carried forever, no design up front |
| Top nav Docs / Changelog / Install | Guide, Gallery (first-class), Crates, Reference, and a Get started button |

Not taken: Takt's custom fonts (fastframe keeps the theme's Inter, which is also what fastframe-fonts bundles, so the site and the apps share a face), and the scroll-pinned animation script (the live gallery is the animation; a static layout is enough around it).
