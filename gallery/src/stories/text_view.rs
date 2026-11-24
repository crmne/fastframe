use eframe::egui;
use fastframe_ui::TextView;

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Text view",
    slug: "text-view",
    description: "Renders Markdown or plain text: headings, emphasis, code, quotes, lists, rules and tables, all selectable.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    clicked: Option<String>,
}

const DOCUMENT: &str = "\
# Release notes

The **sync engine** now retries *failed* uploads and keeps `drafts` \
across restarts. Read the [migration guide](https://example.com/guide) \
or visit https://example.com for more.

## What changed

Uploads resume where they stopped, ~~from the start~~.

### Smaller fixes

A long paragraph wraps within the view's width, keeping the body size \
and a comfortable line height, so a reply from an assistant reads like a \
document rather than a log.";

const LISTS: &str = "\
- Bullets change shape as lists nest
  - Second level
    - Third level
- Back at the top

1. Numbered from one
2. Nested numbers turn to letters
   1. First
   2. Second

- [x] Write the parser
- [ ] Ship it";

const CODE: &str = "\
Inline `code` sits on the accent colour.

```rust
fn main() {
    println!(\"Hello, fastframe\");
}
```

    an indented block has no language";

const QUOTE: &str = "\
> A block quote is muted behind a bar.
>
> > And quotes nest.

Above and below a rule:

---

the gap is the same.";

const TABLE: &str = "\
| Component | Status | Lines |
|:----------|:------:|------:|
| Bubble | Done | 480 |
| Text view | In review | 1,900 |
| `Questionnaire` | Planned | 0 |";

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.text_view;

    section(ui, "Markdown", |ui| {
        // docs:begin markdown
        ui.add(TextView::markdown(DOCUMENT));
        // docs:end
    });

    section(ui, "Lists", |ui| {
        // docs:begin lists
        ui.add(TextView::markdown(LISTS));
        // docs:end
    });

    section(ui, "Code", |ui| {
        // docs:begin code
        ui.add(TextView::markdown(CODE));
        // docs:end
    });

    section(ui, "Quotes and rules", |ui| {
        // docs:begin quotes
        ui.add(TextView::markdown(QUOTE));
        // docs:end
    });

    section(ui, "Table", |ui| {
        // docs:begin table
        ui.add(TextView::markdown(TABLE));
        // docs:end
    });

    section(ui, "Handling links", |ui| {
        ui.vertical(|ui| {
            // docs:begin links
            let view = TextView::markdown(
                "Links open in the app: [one](https://example.com/one), <https://example.com/two>.",
            )
            .open_links(false)
            .show(ui);
            if let Some(url) = view.clicked_link {
                state.clicked = Some(url);
            }
            // docs:end
            ui.add(TextView::plain(&format!(
                "Last clicked: {}",
                state.clicked.as_deref().unwrap_or("nothing yet")
            )));
        });
    });

    section(ui, "Plain text", |ui| {
        // docs:begin plain
        ui.add(TextView::plain(
            "Plain text keeps *asterisks* and line breaks\nas they are.",
        ));
        ui.add(TextView::markdown("Not selectable.").selectable(false));
        // docs:end
    });
}
