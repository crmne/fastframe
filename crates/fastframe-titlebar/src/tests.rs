use super::*;
use egui::{CursorIcon as C, ResizeDirection as D, pos2};

#[test]
fn the_title_bar_is_drawn_only_where_supported_and_chosen() {
    assert!(enabled_for(true, true));
    assert!(!enabled_for(true, false));
    assert!(!enabled_for(false, true));
    assert!(!enabled_for(false, false));
}

/// The portal gives GNOME's button layout as a plain string, where gsettings
/// quoted it; both read the same, and a side may be empty.
#[test]
fn gnome_button_layouts_read_with_or_without_quotes() {
    use Button::*;
    for layout in [
        "'close,minimize:appmenu,maximize'",
        "close,minimize:appmenu,maximize",
    ] {
        assert_eq!(
            Layout::from_gnome(layout),
            Some(Layout {
                left: vec![Close, Minimize],
                right: vec![Maximize],
            }),
            "{layout}"
        );
    }
    assert_eq!(
        Layout::from_gnome("appmenu:close"),
        Some(Layout {
            left: vec![],
            right: vec![Close],
        })
    );
    assert_eq!(
        Layout::from_gnome("close:close,minimize"),
        Some(Layout {
            left: vec![Close],
            right: vec![Minimize],
        }),
        "a button appears once"
    );
    assert_eq!(Layout::from_gnome("close,minimize"), None);
}

/// KWin keeps its layout in `kwinrc`, one letter per button; only its
/// decoration group counts, and a key it lacks takes KWin's default.
#[test]
fn kwin_button_layouts_read_from_kwinrc() {
    use Button::*;
    let kwinrc = |left: &str, right: &str| {
        format!(
            "[Desktops]\nButtonsOnRight=X\n\n[org.kde.kdecoration2]\n\
             BorderSize=None\n{left}\n{right}\nShowToolTips=false\n\n\
             [Windows]\nButtonsOnLeft=I\n"
        )
    };
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft=", "ButtonsOnRight=IAX")),
        Layout::standard()
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft = XIA", "ButtonsOnRight = MS")),
        Layout {
            left: vec![Close, Minimize, Maximize],
            right: vec![],
        },
        "spaces around the equals sign, and window-menu letters skipped"
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft=XS", "ButtonsOnRight=HIAXF")),
        Layout {
            left: vec![Close],
            right: vec![Minimize, Maximize],
        },
        "a button appears once"
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft=X", "")),
        Layout {
            left: vec![Close],
            right: vec![Minimize, Maximize],
        },
        "a missing key is KWin's default"
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft=M", "ButtonsOnRight=")),
        Layout {
            left: vec![],
            right: vec![],
        },
        "an empty key is no buttons"
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft[$i]=X", "ButtonsOnRight[$i]=IA")),
        Layout {
            left: vec![Close],
            right: vec![Minimize, Maximize],
        },
        "an immutable key reads as a plain one"
    );
    assert_eq!(
        Layout::from_kwinrc("[org.kde.kdecoration2][$i]\nButtonsOnLeft=X\nButtonsOnRight=\n"),
        Layout {
            left: vec![Close],
            right: vec![],
        },
        "an immutable group reads as a plain one"
    );
    assert_eq!(
        Layout::from_kwinrc(&kwinrc("ButtonsOnLeft[de]=X", "")),
        Layout::standard(),
        "a localized key is another key"
    );
    assert_eq!(Layout::from_kwinrc(""), Layout::standard());
    assert_eq!(
        Layout::from_kwinrc("[Windows]\nButtonsOnRight=X\n"),
        Layout::standard(),
        "the keys count only in the decoration group"
    );
}

/// Each desktop's layout comes from its own reader alone. KWin's is taken
/// as it is, even with no buttons, while GNOME's falls back to close alone
/// when it has no buttons and to [`Layout::standard`] when unread.
#[test]
fn each_desktop_reads_its_own_button_layout() {
    use Button::*;
    let close_alone = Layout {
        left: vec![],
        right: vec![Close],
    };
    let unasked = || -> Option<String> { panic!("read on another desktop") };
    let unread = |_: &str| -> Option<String> { panic!("read on another desktop") };
    let kde = |kwinrc: Option<&str>| {
        desktop_layout(Desktop::Kde, unasked, |path| {
            (path == KWINRC).then_some(kwinrc?.to_owned())
        })
    };
    let gnome =
        |layout: Option<&str>| desktop_layout(Desktop::Gnome, || layout.map(str::to_owned), unread);
    assert_eq!(
        kde(Some(
            "[org.kde.kdecoration2]\nButtonsOnLeft=XA\nButtonsOnRight=I\n"
        )),
        Layout {
            left: vec![Close, Maximize],
            right: vec![Minimize],
        }
    );
    assert_eq!(
        kde(Some(
            "[org.kde.kdecoration2]\nButtonsOnLeft=\nButtonsOnRight=\n"
        )),
        Layout {
            left: vec![],
            right: vec![],
        },
        "an empty KWin layout stays empty"
    );
    assert_eq!(kde(None), Layout::standard(), "no kwinrc is KWin's default");
    assert_eq!(
        gnome(Some("'close,minimize:'")),
        Layout {
            left: vec![Close, Minimize],
            right: vec![],
        }
    );
    assert_eq!(gnome(Some("appmenu:")), close_alone, "no GNOME buttons");
    assert_eq!(gnome(None), Layout::standard(), "no GNOME setting");
    assert_eq!(
        desktop_layout(Desktop::Other, unasked, unread),
        Layout::standard()
    );
}

/// The Plasma global theme's `kdedefaults/kwinrc` fills in the keys the
/// user's own `kwinrc` leaves out, and the user's own win.
#[test]
fn the_plasma_themes_kwin_defaults_fill_in_under_the_users() {
    use Button::*;
    let theme = "[org.kde.kdecoration2]\nButtonsOnLeft=X\nButtonsOnRight=IA\n";
    let kde = |user: Option<&str>| {
        desktop_layout(
            Desktop::Kde,
            || panic!("GNOME read on KDE"),
            |path| match path {
                KWINRC => user.map(str::to_owned),
                KDEDEFAULTS_KWINRC => Some(theme.to_owned()),
                other => panic!("read {other}"),
            },
        )
    };
    assert_eq!(
        kde(None),
        Layout {
            left: vec![Close],
            right: vec![Minimize, Maximize],
        },
        "the theme's layout without a kwinrc"
    );
    assert_eq!(
        kde(Some("[org.kde.kdecoration2]\nButtonsOnRight=AI\n")),
        Layout {
            left: vec![Close],
            right: vec![Maximize, Minimize],
        },
        "each key from the user's file first"
    );
    assert_eq!(
        kde(Some(
            "[org.kde.kdecoration2]\nButtonsOnLeft=\nButtonsOnRight=\n"
        )),
        Layout {
            left: vec![],
            right: vec![],
        },
        "the user's empty layout over the theme's"
    );
}

/// Mirrored, each end's buttons go to the other end with the outermost one
/// still outermost, and mirroring twice gives the layout back.
#[test]
fn a_mirrored_layout_keeps_the_outermost_button_outermost() {
    use Button::*;
    assert_eq!(
        Layout::standard().mirrored(),
        Layout {
            left: vec![Close, Maximize, Minimize],
            right: vec![],
        }
    );
    let split = Layout::from_gnome("close,minimize:maximize").unwrap();
    assert_eq!(
        split.mirrored(),
        Layout {
            left: vec![Maximize],
            right: vec![Minimize, Close],
        }
    );
    assert_eq!(split.mirrored().mirrored(), split);
}

/// The buttons' room follows them to the other end, and back once the
/// interface reads left to right again.
#[test]
fn a_mirrored_interface_moves_the_buttons_room() {
    let ctx = egui::Context::default();
    let room = || footprint_for(false, &shown(&ctx, &Layout::standard()), 48.0);
    let right = room();
    assert_eq!((right.left, right.right), (0.0, 113.0));
    set_mirrored(&ctx, true);
    let left = room();
    assert_eq!((left.left, left.right), (113.0, 0.0));
    assert_eq!(left.height, right.height);
    set_mirrored(&ctx, false);
    assert_eq!(room(), right);
}

#[test]
fn the_buttons_take_their_slots_and_a_margin() {
    let standard = Layout::standard();
    assert_eq!(
        footprint_for(false, &standard, 48.0),
        Footprint {
            left: 0.0,
            right: 3.0 * 36.0 + 5.0,
            height: 48.0,
        },
        "Windows' buttons and the resize border beside them"
    );
    let gnome = Layout::from_gnome("close:minimize,maximize").unwrap();
    assert_eq!(
        footprint_for(true, &gnome, 48.0),
        Footprint {
            left: 36.0 + 14.0,
            right: 2.0 * 36.0 + 14.0,
            height: 41.0,
        }
    );
    let none = Layout::from_gnome("appmenu:").unwrap();
    assert_eq!(
        footprint_for(true, &none, 48.0),
        Footprint {
            left: 0.0,
            right: 0.0,
            height: 41.0,
        }
    );
}

/// A wide header shares the caption row with the buttons; a narrow one moves
/// under it. Spotifast's top bar needs 510 points beside them.
#[test]
fn a_header_goes_beside_the_buttons_while_both_fit() {
    let windows = footprint_for(false, &Layout::standard(), 48.0);
    assert_eq!(
        windows.reserve(800.0, 510.0),
        Reserve {
            inline_width: 113.0,
            push_down: 0.0,
        }
    );
    assert_eq!(
        windows.reserve(623.0, 510.0),
        Reserve {
            inline_width: 113.0,
            push_down: 0.0,
        }
    );
    assert_eq!(
        windows.reserve(622.0, 510.0),
        Reserve {
            inline_width: 0.0,
            push_down: 48.0,
        }
    );
    assert_eq!(
        Footprint::default().reserve(100.0, 510.0),
        Reserve::default(),
        "no buttons, no room taken"
    );
}

#[test]
fn edges_and_corners_resize_the_window() {
    let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let at = |x, y| resize_direction(window, pos2(x, y));
    assert_eq!(at(400.0, 300.0), None, "the middle");
    assert_eq!(at(900.0, 300.0), None, "outside");
    assert_eq!(at(2.0, 300.0), Some((D::West, C::ResizeHorizontal)));
    assert_eq!(at(798.0, 300.0), Some((D::East, C::ResizeHorizontal)));
    assert_eq!(at(400.0, 2.0), Some((D::North, C::ResizeVertical)));
    assert_eq!(at(400.0, 598.0), Some((D::South, C::ResizeVertical)));
    assert_eq!(at(2.0, 2.0), Some((D::NorthWest, C::ResizeNwSe)));
    assert_eq!(at(798.0, 598.0), Some((D::SouthEast, C::ResizeNwSe)));
    // Within the corner's length along an edge, both ways.
    assert_eq!(at(8.0, 2.0), Some((D::NorthWest, C::ResizeNwSe)));
    assert_eq!(at(2.0, 592.0), Some((D::SouthWest, C::ResizeNeSw)));
    assert_eq!(at(792.0, 2.0), Some((D::NorthEast, C::ResizeNeSw)));
    assert_eq!(at(20.0, 2.0), Some((D::North, C::ResizeVertical)));
}

/// Windows' buttons reach the top right corner of a maximized window, so a
/// pointer pushed along the top edge or into the corner lands on them.
/// Otherwise they start where the resize border ends, with no gap between.
#[test]
fn windows_buttons_reach_the_edges_the_resize_border_leaves() {
    assert_eq!(windows_buttons(true, 48.0), (0.0, 48.0));
    let (inset, height) = windows_buttons(false, 48.0);
    assert_eq!(inset + height, 48.0, "down to the header's foot");
    let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let at = |x, y| resize_direction(window, pos2(x, y));
    assert_eq!(at(800.0 - inset - 0.5, inset + 0.5), None, "the buttons");
    assert_eq!(
        at(800.0 - inset - 0.5, inset),
        None,
        "the buttons' top row is not also the resize border"
    );
    assert_eq!(at(700.0, inset - 0.5), Some((D::North, C::ResizeVertical)));
    assert_eq!(
        at(800.0 - inset + 0.5, 20.0),
        Some((D::East, C::ResizeHorizontal))
    );
}

/// The buttons Windows' controls draw fill the top right corner of a
/// maximized window and stop at the resize border of a restored one. In a
/// mirrored interface they do the same at the top left.
#[cfg(windows)]
#[test]
fn windows_buttons_are_drawn_from_the_edges_they_reach() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let style = Style {
        icon: egui::Color32::GRAY,
        button: egui::Color32::TRANSPARENT,
        header_height: 48.0,
    };
    for (maximized, mirrored) in [(true, false), (false, false), (true, true), (false, true)] {
        let ctx = egui::Context::default();
        set_mirrored(&ctx, mirrored);
        for _ in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            viewport.maximized = Some(maximized);
            let mut output = ctx.run_ui(input, |ui| {
                caption_buttons(ui, &style, &Labels::default());
            });
            output.textures_delta.clear();
        }
        let drawn = |id: &str| ctx.memory(|memory| memory.area_rect(egui::Id::unique(id)));
        let (left, right) = (
            drawn("fastframe-titlebar-left"),
            drawn("fastframe-titlebar-right"),
        );
        let (buttons, other) = if mirrored {
            (left, right)
        } else {
            (right, left)
        };
        let (inset, height) = windows_buttons(maximized, 48.0);
        let start = if mirrored {
            inset
        } else {
            800.0 - inset - 3.0 * 36.0
        };
        let expected = Rect::from_min_size(pos2(start, inset), vec2(3.0 * 36.0, height));
        let case = format!("maximized: {maximized}, mirrored: {mirrored}");
        assert_eq!(buttons, Some(expected), "{case}");
        assert_eq!(other, None, "{case}: nothing at the other end");
    }
}

/// Changing the language of an open window moves the buttons in the next
/// frame, both ways: Close answers a click at the edge it moved to, with
/// Minimize innermost, and nothing answers where the buttons were.
#[test]
fn the_buttons_change_ends_in_an_open_window() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let style = Style {
        icon: egui::Color32::GRAY,
        button: egui::Color32::TRANSPARENT,
        header_height: 48.0,
    };
    let ctx = egui::Context::default();
    let frame = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            caption_buttons(ui, &style, &Labels::default());
        });
        output.textures_delta.clear();
        output
            .viewport_output
            .remove(&egui::ViewportId::ROOT)
            .map(|viewport| viewport.commands)
            .unwrap_or_default()
    };
    let click = |x: f32| {
        let at = pos2(x, 28.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut commands = frame(vec![egui::Event::PointerMoved(at), button(true)]);
        commands.extend(frame(vec![button(false)]));
        commands.retain(|command| {
            matches!(
                command,
                egui::ViewportCommand::Close
                    | egui::ViewportCommand::Minimized(_)
                    | egui::ViewportCommand::Maximized(_)
            )
        });
        commands
    };
    // The middles of the outermost and innermost buttons, from their edge.
    let (outer, inner) = if cfg!(any(target_os = "linux", target_os = "freebsd")) {
        (LINUX_MARGIN + 14.0, LINUX_MARGIN + 2.0 * BUTTON + 14.0)
    } else {
        (RESIZE_BORDER + 18.0, RESIZE_BORDER + 2.0 * BUTTON + 18.0)
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    for mirrored in [false, true, false] {
        set_mirrored(&ctx, mirrored);
        frame(Vec::new());
        let from = |edge: f32, mirrored: bool| if mirrored { edge } else { 800.0 - edge };
        let case = format!("mirrored: {mirrored}");
        assert_eq!(click(from(outer, !mirrored)), [], "{case}: the other end");
        assert_eq!(
            click(from(outer, mirrored)),
            [egui::ViewportCommand::Close],
            "{case}: the edge"
        );
        assert_eq!(
            click(from(inner, mirrored)),
            [egui::ViewportCommand::Minimized(true)],
            "{case}: innermost"
        );
    }
}

/// With the title bar off, nothing is drawn or reserved on Windows and
/// Linux. macOS keeps the traffic lights, whose room is always reserved.
#[test]
fn nothing_is_reserved_while_the_title_bar_is_off_but_the_traffic_lights() {
    let ctx = egui::Context::default();
    set_enabled(false);
    assert!(!visible(&ctx));
    let expected = if cfg!(target_os = "macos") {
        Footprint {
            left: 84.0,
            right: 0.0,
            height: 48.0,
        }
    } else {
        Footprint::default()
    };
    assert_eq!(footprint(&ctx, 48.0), expected);
}

/// A title bar is no stop for the Tab key: the header's widgets take it.
#[test]
fn the_drag_area_takes_no_keyboard_focus() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 40.0));
    let mut id = None;
    for events in [vec![], vec![tab()], vec![]] {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| id = Some(area(ui, rect).id));
        output.textures_delta.clear();
    }
    assert_ne!(ctx.memory(|memory| memory.focused()), id);
}

/// The system keeps the button's release once it moves the window, so the
/// next press on the area starts a drag of its own.
#[test]
fn a_drag_starts_again_after_the_system_moved_the_window() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 40.0));
    let press = |at: egui::Pos2| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    let drag = |events: Vec<egui::Event>| {
        let mut started = false;
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            if area(ui, rect).drag_started() {
                started = true;
                start_drag(ui.ctx());
            }
        });
        output.textures_delta.clear();
        started
    };
    let (from, to) = (pos2(100.0, 20.0), pos2(150.0, 20.0));
    drag(vec![egui::Event::PointerMoved(from)]);
    drag(vec![press(from)]);
    assert!(drag(vec![egui::Event::PointerMoved(to)]), "the first drag");
    // No release: the system kept it.
    drag(vec![egui::Event::PointerMoved(from)]);
    drag(vec![press(from)]);
    assert!(drag(vec![egui::Event::PointerMoved(to)]), "the next one");
}

/// A right-click on the drag area asks for the window menu where it was
/// pressed; a left click, or one beside the area, does not.
#[test]
fn a_right_click_on_the_drag_area_asks_for_the_window_menu() {
    let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 40.0));
    let press = |at: egui::Pos2, button: egui::PointerButton| {
        let ctx = egui::Context::default();
        let mut asked = None;
        let events = |pressed: bool| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            events(true),
            events(false),
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = area(ui, rect);
                asked = asked.or(window_menu_press(ui, &response));
            });
            output.textures_delta.clear();
        }
        asked
    };
    let at = pos2(120.0, 20.0);
    assert_eq!(press(at, egui::PointerButton::Secondary), Some(at));
    assert_eq!(press(at, egui::PointerButton::Primary), None);
    assert_eq!(
        press(pos2(120.0, 60.0), egui::PointerButton::Secondary),
        None
    );
}

/// eframe's frame holds only the root window, so a right-click in a child
/// viewport asks for no menu, and a child viewport takes none the root's
/// header asked for.
#[test]
fn only_the_root_viewport_asks_for_the_window_menu() {
    let ctx = egui::Context::default();
    let child = egui::ViewportId::from_hash_of("child");
    let at = pos2(120.0, 20.0);
    let pass = |viewport_id: egui::ViewportId, run: &mut dyn FnMut(&egui::Context)| {
        let input = egui::RawInput {
            viewport_id,
            viewports: std::iter::once((viewport_id, egui::ViewportInfo::default())).collect(),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| run(ui.ctx()));
        output.textures_delta.clear();
    };
    let mut taken = None;
    pass(child, &mut |ctx| {
        note_window_menu(ctx, at);
        taken = take_window_menu(ctx);
    });
    assert_eq!(taken, None, "a child's right-click");
    pass(egui::ViewportId::ROOT, &mut |ctx| {
        taken = take_window_menu(ctx)
    });
    assert_eq!(taken, None, "a child's right-click, seen from the root");

    pass(egui::ViewportId::ROOT, &mut |ctx| note_window_menu(ctx, at));
    pass(child, &mut |ctx| taken = take_window_menu(ctx));
    assert_eq!(taken, None, "the root's right-click, seen from a child");
    pass(egui::ViewportId::ROOT, &mut |ctx| {
        taken = take_window_menu(ctx)
    });
    assert_eq!(taken, Some(at), "the root's right-click");
    pass(egui::ViewportId::ROOT, &mut |ctx| {
        taken = take_window_menu(ctx)
    });
    assert_eq!(taken, None, "taken once");
}

fn tab() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
