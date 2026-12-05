---
title: What is fastframe?
description: What fastframe is, the four native egui apps it comes from, what it gives an app, and the rules for what goes in it.
nav_order: 1
---

fastframe is the foundation for native desktop apps written in Rust with [egui](https://github.com/emilk/egui). Your app draws its interface; fastframe does the desktop work around it, and gives you a full set of themed components to draw with.

Every native app rebuilds the same things: text that looks like the rest of the desktop, fonts for every script, themes, a tray, media keys, notifications, a log for bug reports, updates. fastframe is those pieces, taken from four apps that already ship them on Linux, macOS and Windows.

[Get started](/getting-started/), or [open the gallery](/components/) to see the components running in your browser.

## The apps it comes from

| App | What it is |
| :--- | :--- |
| [ZapFast](https://zapfast.rocks) | A WhatsApp client |
| [Spotifast](https://spotifast.rocks) | A Spotify client |
| [Solco](https://getsolco.com) | A DJ library manager for Pioneer and AlphaTheta players |
| [TonePush](https://docs.tonepush.rocks) | An editor for Line 6 HX pedals and the StompStation PRO |

Each is one native binary, with no browser engine. [Chat with Work Desktop](https://github.com/crmne/chatwithwork-desktop), the desktop app for [Chat with Work](https://chatwithwork.com), was an egui app too, and part of fastframe was extracted from it. It is now a Tauri app whose window is the Chat with Work web app, and it still uses fastframe's audio, notifications and start-at-login crates.

## What fastframe does

**Text looks native.** Hinting and antialiasing follow the desktop's settings. Inter is bundled with tabular figures, and installed fonts cover every script Inter lacks. See [fastframe-text](/fastframe-text/) and [fastframe-fonts](/fastframe-fonts/).

**Components come ready.** [fastframe-ui](/fastframe-ui/) draws gpui-kit's components with egui: buttons, inputs, tables, sidebars, dialogs, menus and dozens more, in four looks and 21 bundled theme files, light and dark. Each one has [a page](/components/) that runs it beside its code.

**The app keeps running without a window.** A tray item on every platform, the window back on demand at its size and place, one running copy per user, start at login. See [fastframe-tray](/fastframe-tray/) and [fastframe-shell](/fastframe-shell/).

**It talks to the desktop.** Notifications with click actions, media keys and now playing, sleep and wake, audio that survives device changes. See [fastframe-notifications](/fastframe-notifications/), [fastframe-now-playing](/fastframe-now-playing/), [fastframe-power](/fastframe-power/) and [fastframe-audio](/fastframe-audio/).

**It updates itself, safely.** Signed updates from GitHub releases or an HTTPS feed. If the new version doesn't start, the previous one comes back. See [fastframe-update](/fastframe-update/).

**It stays fast.** Components keep a frame budget: spinners step at 10 frames a second and stop in a window in the background. When TonePush moved onto fastframe-ui and egui 0.38, a frame of its library with 2,000 tones went from 7.4 ms to 0.63 ms, and its start from 2.3 s to 0.30 s.

## Words fastframe uses

| Word | Meaning |
| :--- | :--- |
| Crate | One `fastframe-*` package with one job. Apps take only the ones they use. |
| Look | How fastframe-ui draws its components: shadcn (gpui-kit's), fastframe, Signal or Studio. |
| Theme | The colours a look draws with. A gpui-kit theme file loads unchanged. |
| Gallery | Every fastframe-ui component, and test apps that combine them, in the browser and natively with `cargo run -p fastframe-gallery`. |
| Fork | The apps' builds of egui and winit, carrying fixes sent upstream until a release includes them. See [the forks](/getting-started/#egui-and-winit-forks). |

## Principles

- **Extract from working apps, never design up front.** Code arrives here after it has shipped in an app.
- **Shared, or general enough to be.** A piece moves in once two apps have it, or once one app has shipped it and it is general enough for the others. An app's own product need stays in that app.
- **Small crates, one workspace.** Each piece is its own `fastframe-*` crate, so an app takes only what it uses.
- **Good defaults, few knobs.** A crate does the right thing with no configuration. Apps keep their own decisions (branding, layout, product choices).
- **No telemetry, no hosted services.** Nothing here phones home or depends on a server run by us.
- **Fix upstream.** Bugs in egui, winit and friends are fixed in those projects, not carried here as patches forever.

## What stays in the apps

fastframe owns what is the same in every app. Each app keeps its interface, its layout, its branding, its palette and how it maps onto egui's visuals, its wording, and when it checks for updates. Each crate page ends with what it leaves to the app, and why.

## Status

Young, and growing piece by piece. APIs can change between releases. fastframe publishes [GitHub releases](https://github.com/crmne/fastframe/releases) and apps depend on a release tag; nothing is on crates.io yet. The release notes name every change an app has to make to upgrade.

## Where to go next

| You want to | Read |
| :--- | :--- |
| Add fastframe to an egui app | [Getting started](/getting-started/) |
| See every component running | [The gallery](/components/) |
| Pick the crates you need | [The crates](/fastframe-text/) |
| See what each app replaced | [Moving apps onto fastframe](/moving-apps/) |
| Send a change | [Contributing](/contributing/) |
