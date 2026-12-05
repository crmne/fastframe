---
title: All crates
seo:
  title: "fastframe crates: tray, notifications, updates and more"
description: Every fastframe crate by what it does for an egui or Rust desktop app. Components, tray, notifications, media keys, start at login, self-update and more.
permalink: /crates/
nav_order: 0
---

{% assign total = 0 %}{% for group in site.data.crate_groups %}{% assign total = total | plus: group.crates.size %}{% endfor -%}
fastframe is {{ total }} small crates, each with one job, grouped here by what they do for an app. An app depends on the ones it uses and nothing else. Every crate shipped in an app first: [ZapFast](https://zapfast.rocks), [Spotifast](https://spotifast.rocks), [Solco](https://getsolco.com) or [TonePush](https://docs.tonepush.rocks).

{% for group in site.data.crate_groups %}
## {{ group.title }}

{{ group.lede }}

{% for entry in group.crates -%}
- [{{ entry.heading }}](/{{ entry.name }}/) (`{{ entry.name }}`): {{ entry.line }}
{% endfor %}
{% endfor %}

Every crate builds on Linux, macOS and Windows. Add one from a release tag, as [Getting started](/getting-started/) shows.
