use eframe::egui;
use egui::{Key, KeyboardShortcut, Modifiers};
use fastframe_ui::{Button, Command, CommandDialog, CommandGroup, CommandIndex, CommandItem, Kbd};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Command",
    slug: "command",
    description: "A command palette: a search field over grouped commands that narrows by fuzzy match, in place or as a dialog.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    dialog_open: bool,
    last: Option<CommandIndex>,
}

/// The palette the inline and dialog examples share: two groups, one
/// command disabled, the second group with shortcuts.
fn suggestions(ctx: &egui::Context) -> Command<'static> {
    let glyph = |name| super::empty::glyph(ctx, name);
    Command::new("suggestions")
        .group(
            CommandGroup::new("Suggestions")
                .item(CommandItem::new("Calendar").icon(glyph("sun")))
                .item(
                    CommandItem::new("Search Emoji")
                        .icon(glyph("search"))
                        .keywords(["smile", "icon"])
                        .checked(true),
                )
                .item(
                    CommandItem::new("Calculator")
                        .icon(glyph("plus"))
                        .disabled(true),
                ),
        )
        .separator()
        .group(
            CommandGroup::new("Settings")
                .item(
                    CommandItem::new("Profile")
                        .icon(glyph("building"))
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::P)),
                )
                .item(
                    CommandItem::new("Billing")
                        .icon(glyph("hard-drive"))
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::B)),
                )
                .item(
                    CommandItem::new("Settings")
                        .icon(glyph("refresh"))
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::S)),
                ),
        )
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.command;

    section(ui, "Inline", |ui| {
        ui.vertical(|ui| {
            // docs:begin inline
            let palette = suggestions(ui.ctx()).width(380.0).show(ui);
            if let Some(command) = palette.confirmed {
                state.last = Some(command);
            }
            // docs:end
        });
    });

    section(ui, "Dialog", |ui| {
        // docs:begin dialog
        let open_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
        if ui
            .add(Button::new("Open Menu").style(&fastframe_ui::button_styles::Outline))
            .clicked()
        {
            state.dialog_open = true;
        }
        ui.add(Kbd::shortcut(open_shortcut));
        let palette = suggestions(ui.ctx()).placeholder("Type a command or search...");
        if let Some(response) = CommandDialog::new(&mut state.dialog_open)
            .shortcut(open_shortcut)
            .show(ui.ctx(), palette)
            && let Some(command) = response.confirmed
        {
            state.last = Some(command);
        }
        // docs:end
    });

    section(ui, "Quick actions", |ui| {
        // docs:begin quick
        let ctx = ui.ctx().clone();
        let palette = Command::new("quick")
            .items([
                CommandItem::new("New File").icon(super::empty::glyph(&ctx, "plus")),
                CommandItem::new("Duplicate").icon(super::empty::glyph(&ctx, "folder")),
                CommandItem::new("Move to Trash").icon(super::empty::glyph(&ctx, "inbox")),
            ])
            .searchable(false)
            .width(380.0)
            .show(ui);
        if let Some(command) = palette.confirmed {
            state.last = Some(command);
        }
        // docs:end
    });

    section(ui, "Scrollable", |ui| {
        // docs:begin scrollable
        let groups = [
            ("Navigation", ["Home", "Inbox", "Documents", "Folders"]),
            ("Actions", ["New File", "Copy", "Rename", "Delete"]),
            (
                "Account",
                ["Profile", "Notifications", "Help & Support", "Sign Out"],
            ),
            ("Tools", ["Palette", "Terminal", "Globe", "Clock"]),
        ];
        let mut palette = Command::new("scrollable").max_height(220.0).width(380.0);
        for (index, (heading, commands)) in groups.into_iter().enumerate() {
            if index > 0 {
                palette = palette.separator();
            }
            palette =
                palette.group(CommandGroup::new(heading).items(commands.map(CommandItem::new)));
        }
        if let Some(command) = palette.show(ui).confirmed {
            state.last = Some(command);
        }
        // docs:end
    });

    section(ui, "Last confirmed", |ui| {
        let text = match state.last {
            Some(command) => format!("Group {}, command {}", command.group, command.item),
            None => "Nothing yet".to_owned(),
        };
        ui.label(text);
    });
}
