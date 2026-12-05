//! A shop's back office: a sidebar of sections with counts, a column of
//! orders under underlined tabs with a crowded toolbar attached to its
//! table, an order's detail with a smaller tab bar and a table of line
//! items without a header row, a confirmation to delete the order and a
//! dialog to edit its customer.

use eframe::egui;
use fastframe_ui::{
    Avatar, Badge, Button, Column, Dialog, Field, Form, Input, Label, Picker, SidebarHeader,
    SidebarMenuItem, Size, SplitColumn, SplitView, SplitViewState, Tab, TabBar, Table, TableState,
    Tag, TextRole, TitleBar, Toggle, Toolbar, button_styles, picker_styles, tab_bar_styles, tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_row, centred_stack, padded, page_inset};

pub(crate) const APP: TestApp = TestApp {
    name: "Admin",
    slug: "test-admin",
    click: None,
    draw,
};

/// The back office asking before it deletes an order.
pub(crate) const CONFIRM: TestApp = TestApp {
    name: "Admin, delete order",
    slug: "test-admin-confirm",
    click: None,
    draw: |ui, state, probe| {
        state.admin.confirm = true;
        draw(ui, state, probe);
    },
};

/// The back office editing an order's customer.
pub(crate) const EDIT: TestApp = TestApp {
    name: "Admin, edit customer",
    slug: "test-admin-edit",
    click: None,
    draw: |ui, state, probe| {
        state.admin.edit = true;
        draw(ui, state, probe);
    },
};

pub(crate) const STORY: Story = Story {
    name: "Admin",
    slug: "test-admin",
    description: "A shop's back office: sections with counts, orders under tabs with a crowded toolbar, an order's line items, a confirmation and an edit dialog.",
    show: |ui, state| super::window(ui, state, &APP),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Paid,
    Unpaid,
    Refunded,
    Cancelled,
}

/// A made-up order: number, customer, total and status.
type Order = (u32, &'static str, &'static str, Status);

const ORDERS: [Order; 18] = [
    (1042, "Ana Ruiz", "€84.00", Status::Paid),
    (1041, "Ben Ito", "€12.50", Status::Unpaid),
    (1040, "Cleo Marsh", "€230.00", Status::Paid),
    (1039, "Dev Patel", "€46.90", Status::Refunded),
    (1038, "Ivo Lund", "€19.00", Status::Paid),
    (1037, "Mara Quint", "€1,120.00", Status::Paid),
    (1036, "Rhea Stone", "€64.20", Status::Cancelled),
    (1035, "Fern Post", "€38.00", Status::Unpaid),
    (1034, "Ana Ruiz", "€9.90", Status::Paid),
    (1033, "Otto Brandt", "€152.40", Status::Paid),
    (1032, "Lena Vos", "€71.00", Status::Refunded),
    (1031, "Sami Okafor", "€27.80", Status::Paid),
    (1030, "Ben Ito", "€310.00", Status::Paid),
    (1029, "Nora Ek", "€44.00", Status::Unpaid),
    (1028, "Cleo Marsh", "€88.10", Status::Paid),
    (1027, "Dev Patel", "€15.00", Status::Paid),
    (1026, "Ivo Lund", "€203.60", Status::Cancelled),
    (1025, "Mara Quint", "€56.00", Status::Paid),
];

/// The open order's line items: product, quantity and line total.
const ITEMS: [(&str, &str, &str); 3] = [
    ("Linen apron, sand", "× 2", "€48.00"),
    ("Enamel mug, 350 ml", "× 1", "€14.00"),
    ("Beeswax wraps, set of 3", "× 1", "€22.00"),
];

pub(crate) struct State {
    split: SplitViewState,
    section: usize,
    tab: usize,
    detail_tab: usize,
    search: String,
    status: Option<&'static str>,
    period: Option<&'static str>,
    orders: TableState,
    items: TableState,
    confirm: bool,
    edit: bool,
    name: String,
    email: String,
    phone: String,
    marketing: bool,
}

impl Default for State {
    fn default() -> Self {
        let mut orders = TableState::default();
        orders.selection.select(0);
        Self {
            split: SplitViewState::default(),
            section: 0,
            tab: 0,
            detail_tab: 0,
            search: String::new(),
            status: None,
            period: Some("7d"),
            orders,
            items: TableState::default(),
            confirm: false,
            edit: false,
            name: "Ana Ruiz".to_owned(),
            email: "ana.ruiz@example.org".to_owned(),
            phone: String::new(),
            marketing: true,
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.admin;
    let ctx = ui.ctx().clone();
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let title = TitleBar::new().title("Harbour Goods").show(ui, |bar| {
        bar.right(|ui| {
            let side = tokens(ui.ctx()).shape.controls.heights[Size::Small];
            let account = ui.add(Avatar::new().name("Fern Post").diameter(side));
            let alerts = Badge::new().count(128).max(999).small().show(ui, |ui| {
                ui.add(
                    Button::icon_only(glyph(ui.ctx(), "bell"))
                        .small()
                        .style(&button_styles::Ghost),
                )
            });
            probe.bar_items("title bar actions", [&account, &alerts]);
            alerts
        })
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    let body = ui.available_rect_before_wrap();
    let mut columns_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let mut section = state.section;
    let mut split = std::mem::take(&mut state.split);
    SplitView::new("admin", &mut split)
        .detail(true)
        .sidebar_width(200.0, 180.0..=280.0)
        .content_width(470.0, 360.0..=560.0)
        .show(&mut columns_ui, |column| match column {
            SplitColumn::Sidebar(nav) => {
                nav.header(|nav| {
                    let tile = tokens(nav.ui().ctx()).hues.green;
                    let icon = glyph(nav.ui().ctx(), "building");
                    nav.add_header(
                        SidebarHeader::new("Harbour Goods")
                            .subtitle("Back office")
                            .icon(icon)
                            .tile(tile),
                    );
                });
                nav.content(|nav| {
                    nav.group("Store", |nav| {
                        for (index, (name, icon, count)) in [
                            ("Orders", "inbox", Some(128)),
                            ("Customers", "star", None),
                            ("Products", "folder", Some(7)),
                            ("Discounts", "check", None),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let mut item = SidebarMenuItem::new(name)
                                .icon(glyph(nav.ui().ctx(), icon))
                                .active(section == index);
                            if let Some(count) = count {
                                item = item.badge(count);
                            }
                            if nav.item(item).clicked() {
                                section = index;
                            }
                        }
                    });
                    nav.group("Fulfilment", |nav| {
                        for (name, count) in [("To pack", 42), ("Returns", 3), ("Reviews", 1204)] {
                            nav.item(SidebarMenuItem::new(name).badge(count));
                        }
                    });
                });
            }
            SplitColumn::Content(ui) => orders(ui, state, probe),
            SplitColumn::Detail(ui) => order(ui, state, probe),
        });
    state.split = split;
    state.section = section;
    dialogs(&ctx, state, probe);
}

/// The orders column: a heading, tabs, and the table with its toolbar.
fn orders(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let page = page_inset(ui);
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let heading = centred_row(ui, |ui| {
            let names = centred_stack(ui, |ui| {
                ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                let title = ui.add(Label::new("Orders").font(TextRole::Title2));
                let count = ui.add(
                    Label::new("312 orders, 42 to pack")
                        .font(TextRole::Subheadline)
                        .color(theme.muted_foreground),
                );
                probe.stack("orders heading", [title.rect, count.rect]);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let new = ui.add(Button::primary("New order").small());
                probe.centred("orders heading and action", [&names.response, &new]);
                probe.right_edge("orders column", &new);
            });
        });
        let tabs = TabBar::new("order-tabs", &mut state.tab)
            .tab(Tab::new("All").suffix("312"))
            .tab(Tab::new("Unfulfilled").suffix("42"))
            .tab(Tab::new("Unpaid").suffix("7"))
            .tab(Tab::new("Archived"))
            .style(&tab_bar_styles::Underline)
            .show(ui);
        let query = state.search.to_lowercase();
        let shown: Vec<&Order> = ORDERS
            .iter()
            .filter(|order| order.1.to_lowercase().contains(&query))
            .collect();
        let columns = [
            Column::new("order", "Order").width(64.0),
            Column::new("customer", "Customer").width(120.0).fill(),
            Column::new("total", "Total").width(96.0).text_right(),
            Column::new("status", "Status").width(96.0),
        ];
        // The filters and actions on the orders are the table's top.
        let table = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            filters(ui, state, probe);
            Table::new(&mut state.orders, &columns)
                .id_salt("orders")
                .attached_top(true)
                .size(Size::Small)
                .max_height(ui.available_height())
                .show_cells(ui, shown.len(), |ui, cell| {
                    let (number, customer, total, status) = *shown[cell.row];
                    match cell.column {
                        0 => {
                            cell.label(ui, format!("#{number}"));
                        }
                        1 => {
                            cell.label(ui, customer);
                        }
                        2 => {
                            cell.label(ui, total);
                        }
                        _ => {
                            ui.add(status_tag(status).size(Size::XSmall));
                        }
                    }
                })
        });
        probe.stack(
            "orders column",
            [
                heading.response.rect,
                tabs.response.rect,
                table.response.rect,
            ],
        );
        probe.right_edge("orders column", &table.response);
    });
}

fn status_tag(status: Status) -> Tag<'static> {
    match status {
        Status::Paid => Tag::success("Paid"),
        Status::Unpaid => Tag::warning("Unpaid"),
        Status::Refunded => Tag::info("Refunded"),
        Status::Cancelled => Tag::new("Cancelled"),
    }
}

/// The toolbar on top of the orders: a search taking what room is left,
/// a status, the period and export, as much as the column has room for.
fn filters(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    Toolbar::new().attached().show(ui, |bar| {
        let search = bar.add(
            Input::search(&mut state.search)
                .placeholder("Search")
                .small(),
        );
        bar.right(|bar| {
            let status = bar.add(
                Picker::new("order-status", &mut state.status)
                    .placeholder("Status")
                    .items([
                        (Some("paid"), "Paid"),
                        (Some("unpaid"), "Unpaid"),
                        (Some("refunded"), "Refunded"),
                    ])
                    .small()
                    .width(96.0),
            );
            let period = bar.add(
                Picker::new("order-period", &mut state.period)
                    .items([
                        (Some("today"), "Today"),
                        (Some("7d"), "7d"),
                        (Some("30d"), "30d"),
                    ])
                    .style(&picker_styles::Segmented)
                    .small(),
            );
            let download = glyph(bar.ui().ctx(), "download");
            let export = bar.button(Button::icon_only(download).style(&button_styles::Outline));
            if !state.confirm && !state.edit {
                probe.bar("orders toolbar", [&search, &status, &period, &export]);
            }
        });
    });
}

/// The open order: its number, customer and state, tabs, its line items
/// and what can be done with it.
fn order(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let page = page_inset(ui);
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let heading = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing.xxsmall;
            let title = ui.add(Label::new("Order #1042").font(TextRole::Title3));
            let placed = ui.add(
                Label::new("Placed today at 09:14 by Ana Ruiz")
                    .font(TextRole::Subheadline)
                    .color(theme.muted_foreground),
            );
            probe.stack("order heading", [title.rect, placed.rect]);
        });
        let tags = centred_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = spacing.xsmall;
            let paid = ui.add(Tag::success("Paid").size(Size::Small));
            let unfulfilled = ui.add(Tag::warning("Unfulfilled").size(Size::Small));
            let gift = ui.add(Tag::new("Gift").size(Size::Small));
            probe.controls("order tags", [&paid, &unfulfilled, &gift]);
        });
        let tabs = TabBar::new("order-detail-tabs", &mut state.detail_tab)
            .tab(Tab::new("Items").suffix("3"))
            .tab(Tab::new("Customer"))
            .tab(Tab::new("Timeline").suffix("12"))
            .style(&tab_bar_styles::Pill)
            .small()
            .show(ui);
        let columns = [
            Column::new("product", "").width(160.0).fill(),
            Column::new("quantity", "").width(44.0).text_right(),
            Column::new("total", "").width(80.0).text_right(),
        ];
        // Line items read as a list: no header row over them.
        let items = Table::new(&mut state.items, &columns)
            .id_salt("items")
            .size(Size::Small)
            .header_height(0.0)
            .row_selectable(false)
            .max_height(ui.available_height())
            .show_cells(ui, ITEMS.len(), |ui, cell| {
                let (product, quantity, total) = ITEMS[cell.row];
                let text = match cell.column {
                    0 => product,
                    1 => quantity,
                    _ => total,
                };
                cell.label(ui, text);
            });
        let total = centred_row(ui, |ui| {
            let label = ui.add(Label::new("Total, paid by card").font(TextRole::Headline));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let amount = ui.add(Label::new("€84.00").font(TextRole::Headline));
                probe.centred("order total", [&label, &amount]);
                probe.right_edge("order detail", &amount);
            });
        });
        let actions = centred_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = spacing.small;
            let fulfil = ui.add(Button::primary("Fulfil").small());
            let edit = ui.add(
                Button::new("Edit customer")
                    .small()
                    .style(&button_styles::Outline),
            );
            if edit.clicked() {
                state.edit = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let delete = ui.add(Button::destructive("Delete").small());
                if delete.clicked() {
                    state.confirm = true;
                }
                probe.controls("order actions", [&fulfil, &edit]);
                probe.centred("order actions and delete", [&fulfil, &edit, &delete]);
                probe.right_edge("order detail", &delete);
            });
        });
        probe.right_edge("order detail", &items.response);
        probe.stack(
            "order detail",
            [
                heading.response.rect,
                tags.response.rect,
                tabs.response.rect,
                items.response.rect,
                total.response.rect,
                actions.response.rect,
            ],
        );
    });
}

/// The confirmation before deleting the order, and the customer's edit.
fn dialogs(ctx: &egui::Context, state: &mut State, probe: &mut Probe) {
    Dialog::new("delete-order")
        .title("Delete order #1042?")
        .footer(|ui| {
            let delete = ui.add(Button::destructive("Delete order"));
            let cancel = ui.add(Button::new("Cancel"));
            probe.controls("confirm footer", [&delete, &cancel]);
        })
        .show(ctx, &mut state.confirm, |ui| {
            ui.add(Label::new(
                "The order, its three line items and its payment record are removed for good. \
                 Ana Ruiz is not told, and her payment is not refunded.",
            ));
        });

    let name = &mut state.name;
    let email = &mut state.email;
    let phone = &mut state.phone;
    let marketing = &mut state.marketing;
    Dialog::new("edit-customer")
        .title("Edit customer")
        .description("Changes apply to every order Ana Ruiz has placed.")
        .footer(|ui| {
            let save = ui.add(Button::primary("Save"));
            let cancel = ui.add(Button::new("Cancel"));
            probe.controls("edit footer", [&save, &cancel]);
        })
        .show(ctx, &mut state.edit, |ui| {
            let spacing = tokens(ui.ctx()).shape.spacing;
            ui.spacing_mut().item_spacing.y = spacing.large;
            ui.add(
                Label::new(
                    "Ana has 12 orders, the last placed today. Order updates go to the email \
                     below, so check it with her before you change it.",
                )
                .color(tokens(ui.ctx()).muted_foreground),
            );
            Form::vertical().show(ui, |form| {
                form.field(Field::new().label("Name").required(true), |ui| {
                    ui.add(Input::new(name));
                });
                form.field(Field::new().label("Email").required(true), |ui| {
                    ui.add(Input::new(email));
                });
                form.field(
                    Field::new()
                        .label("Phone")
                        .description("Only for the courier."),
                    |ui| {
                        ui.add(Input::new(phone).placeholder("+31 6 1234 5678"));
                    },
                );
                form.field(Field::new(), |ui| {
                    ui.add(Toggle::new(marketing, "Sends her the newsletter"));
                });
            });
        });
}
