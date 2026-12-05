# Component inventory: four apps against the original kit

The four apps (ZapFast, Spotifast, TonePush, Solco) hold 123 distinct general components once duplicates are merged: 70 of them match a component of the original kit and 53 have no equivalent there. Of the original kit's 85 listed components, at least one app already has 70, and 15 have no app counterpart. The 53 general components the original kit lacks are the candidates for fastframe-ui beyond a plain port of the original kit. This note merges the four per-app inventories made on 2026-11-24 (read-only audit, nothing in the apps changed).

Counts: distinct general components = matches in the original kit (app has it) + extras the original kit lacks. A component of the original kit counts as matched when any app has a function whose job it covers, even if a looser fit; app-specific items are excluded (last section). Several apps' near-identical widgets are one component.

## The original kit's components

Cells give the function or type name and file:line. Paths are relative to each app's `src/` (TonePush: `crates/tonepush-gui/src/`; Solco: repository root, so `src/...` where shown).

| Component | ZapFast | Spotifast | TonePush | Solco | Notes |
|---|---|---|---|---|---|
| Accordion |  |  |  |  | No app has one. |
| Alert | `status_banner` ui/mod.rs:561 | `banner` ui/mod.rs:466; `error_row` ui/widgets.rs:3206 | `banner` theme/widgets.rs:1254; `notice` pro/firmware.rs:2091 | `banner` ui/update.rs:1114; `inline_notice` ui.rs:35370 | Four banners plus inline notices. TonePush's Mood-tinted banner is the best base; Spotifast adds Retry. |
| Attachment | `attachment_tray` ui/attachment_preview.rs:90; `upload_strip` ui/conversation.rs:2393 |  |  |  | ZapFast only: file tiles with remove, add tile, per-file progress and cancel. |
| Avatar | `avatar` ui/widgets.rs:309; `avatar_stack` ui/call.rs:824; corner badge :387 | `account_avatar` ui/topbar.rs:432; `icon_medallion` ui/soloist.rs:214 |  |  | ZapFast is the base (initials, hue, clickable, stack, badge). Spotifast adds the icon medallion. |
| Badge | `count_badge` ui/widgets.rs:430; unread dot :468 | `top_bar_badge` ui/topbar.rs:113; explicit badge :2524 | `Chip` theme/widgets.rs:828; `slot_chip` shell.rs:770 | `status_dot` theme.rs:3596; `RailMark` theme.rs:2205 | ZapFast count badge plus Solco rail mark (99+, stays in bounds). Spotifast collapses to icon when tight. |
| Bubble | `bubble` ui/widgets.rs:1498; corners :1481 |  |  | `chat_bubble` ui/chat.rs:188 | ZapFast has tails and Apple Messages curves. |
| Button | `pill_button` theme.rs:1134; `soft_button` theme.rs:1192; `danger_button` ui/dialogs.rs:2182 | `pill_button` theme.rs:725; `big_button` ui/login.rs:625 | `Button` theme/widgets.rs:97 | `primary_button` theme.rs:2697; `secondary_button` :3133; `danger_button` :2711 | TonePush's builder (tones, sizes, icon, trailing, hint) is the strongest base; Solco's disabled-caret and danger_outline fold in. |
| Checkbox | `round_check` ui/widgets.rs:1277; `select_box` ui/conversation.rs:11668 | `picker_row` check ui/widgets.rs:1092 | `checkbox` theme/widgets.rs:2017 | `checkbox` theme.rs:2526; `paint_check_box` :2471 | Solco has mixed and disabled states, ZapFast the round variant with a proper role. |
| Collapsible |  |  |  |  | No app has one (tree disclosure is in Tree). |
| DropdownButton |  | `dropdown_button` ui/sidebar.rs:350 | `split_button` theme/widgets.rs:393; `choice_button` pages.rs:60 | `split_button` theme.rs:2847; `menu_button` :2975 | Solco's split button (live caret, primary or outline by next step) is the base. |
| Icon | `Icon`, `paint_icon` theme.rs:886, :988 | `Icon`, `paint_icon` theme.rs:443, :550 | `icons!`, `paint_icon` theme/mod.rs:792, :1070 | `icon` theme.rs:3584 | Already in fastframe-icons; all four paint tinted at a centre without layout. |
| Image |  | `cover`, `paint_cover` ui/widgets.rs:22, :44; `sticky_cover` :199; art loader images.rs:141 | `Art`, `fit` theme/mod.rs:1008, :1055 | artwork placeholder ui.rs:30102 | Spotifast has the fallback chain that never flashes a placeholder; TonePush letterboxes and handles sprite strips. |
| Kbd | `shortcut_label` ui/keys.rs:1144; shortcuts row ui/dialogs.rs:970 | shortcuts sheet ui/dialogs.rs:152 | `keycaps` theme/widgets.rs:1860 | `keycap` ui/shortcuts.rs:91 | TonePush keycaps plus Solco's row splitter; ZapFast adds platform-aware key names. |
| Label | `text`, `paragraph`, `subtle` theme.rs:1386 | `label` theme.rs:953; `subtle` :1026 | `label` theme/widgets.rs:1228; `caption` :1219 | `baseline_label` theme.rs:3105 | Spotifast is bidi aware; Solco aligns to a title baseline. |
| Marker |  |  |  |  | No app has a match (TonePush's two-part `Marker` is a chip, see Tag). |
| Message | `typing_bubble` ui/conversation.rs:4495 |  |  | `chat_panel` ui/chat.rs:58 | Chat is app-shaped in both; only the pieces are general. |
| MessageScroller | `sticky_date_header` ui/conversation.rs:2909 | `lyrics_follow` ui/lyrics.rs:23 |  | `chat_transcript` ui/chat.rs:107 | ZapFast sticky header; Solco sticks to newest. |
| Pagination |  |  |  | `step_dots` ui/first_run.rs:412 | Pager dots only (a Stepper-like pager). |
| Progress | `circular_progress` theme.rs:1352; `progress_bar` ui/settings.rs:1569 | `progress` ui/show.rs:446; `step_progress` ui/soloist.rs:183 | `progress` theme/widgets.rs:1296 | `progress_line` theme.rs:3539; `usage_bar` ui/export_page.rs:3050 | Fold circular (ZapFast), Mood tint (TonePush), stacked usage bar (Solco) into one. |
| Questionnaire |  |  |  |  | ZapFast's poll ballot is app-specific, see last section. |
| Radio |  |  |  |  | No plain radio in any app; cards and swatches are in other rows. |
| Rating |  |  | `stars` library_view.rs:345; `paint_stars` table.rs:565 | `menu_rating` theme.rs:4303; `table_rating` ui.rs:35924 | Both clear on re-click; TonePush previews on hover and paints without allocating. |
| Skeleton |  | `skeleton_rows`, `skeleton_cards` ui/widgets.rs:3080, :3116 |  |  | Static (no repaint) is the useful trait. |
| Slider | `audio_scrubber` ui/conversation.rs:11261 | `slider` ui/widgets.rs:3288; `gain_slider` ui/settings.rs:2810 | `slider` theme/widgets.rs:1961 |  | Spotifast is the base (AccessKit, Dragging vs Committed, wheel notches, vertical bipolar). |
| Spinner | `spinner` theme.rs:1322 | `spinner` theme.rs:931 | `spinner` theme/legacy.rs:21 | `spinner` theme.rs:1127 | Same 250 degree arc, paced repaint at 30 fps in all four. |
| Stepper |  | `step_progress` ui/soloist.rs:183; `numbered_step` ui/login.rs:413 | `stepper` theme/widgets.rs:1340; `numbered` pro/firmware.rs:1987 | `stepper_row` theme.rs:2017 | TonePush horizontal with failed state; Solco vertical with waiting-count badge. |
| Switch | `switch` ui/widgets.rs:1127 | `switch` ui/widgets.rs:3668 | `toggle` theme/widgets.rs:1932 | `switch` theme.rs:2433 | ZapFast encodes state by shape too (WCAG 1.4.1); take that. |
| Tag | `chip` ui/widgets.rs:1945; `removable_chips` ui/new_group.rs:179 | `dismissible_chip` theme.rs:778 | `Tag` theme/widgets.rs:950; `Marker` :1084 | `rule_chip` ui/query_field.rs:843 | TonePush Tag/Marker paint without allocating; Spotifast adds X on hover. |
| TextView | `line` ui/widgets.rs:46; `rich_text` :249 | `ellipsised` ui/widgets.rs:2798; `bidi::layout` bidi.rs:74 | `paint_runs` put.rs:889; `elided` shell.rs:74 | `elided` theme.rs:2302 | ZapFast colour emoji with copy restore; Spotifast bidi. |
| Toggle | `soft_button` active theme.rs:1192 |  | `IconButton::on` theme/widgets.rs:485 | `selectable_icon_button` theme.rs:2398 | Icon toggles with on/off glyphs (Solco) or filled state (TonePush). |
| Tooltip | `truncation_tooltip` ui/chats.rs:1829 |  |  |  | Only shows when text is cut; the other apps use egui's plain tooltip. |
| Input | `framed_text_field` ui/dialogs.rs:1853 | `dialog_text_field` ui/dialogs.rs:313; `text_edit_menu` ui/widgets.rs:3494 | `field` library_view.rs:201 | `text_field_frame` ui.rs:15260 | Spotifast's native clipboard menu and TonePush's hover-underline inline field are the extras. |
| Textarea | `composer_frame` ui/conversation.rs:2242 |  |  |  | ZapFast only; chat-composer shaped. |
| Editor |  |  |  |  | No app has one. |
| Select | `select` ui/settings.rs:1095 | `select` ui/settings.rs:2711 | `choice_row` library_view.rs:283 | `menu_chooser` ui.rs:4054 | Solco paints its caret (no font glyph); ZapFast renders emoji in options. |
| Combobox | `autocomplete_popup` ui/conversation.rs:1224 | `playlist_picker` ui/widgets.rs:898 |  |  | Spotifast adds tri-state checks; both keep focus in the field. |
| NumberInput |  | `slider_with_value` ui/settings.rs:224 | `tempo` shell.rs:1033 | `compact_bpm_editor` ui.rs:29405 | Slider plus drag value (Spotifast) and click-to-type (TonePush). |
| DatePicker | `calendar` ui/pane.rs:524; `day_chip` :416 |  |  |  | See Calendar. |
| TimeField |  |  |  |  | No app has one. |
| OtpInput |  |  |  |  | No app has one. |
| Speech |  |  |  |  | No app has one. |
| ColorPicker | `swatches` ui/labels.rs:500 |  | `paint_led` swatch pane.rs:1230 | `swatch` theme.rs:3489 | Swatches only, no full picker. ZapFast gives them radio roles and spoken names. |
| Form |  | `labelled_field` ui/widgets.rs:3803 |  | `form_row` theme.rs:3523; `metadata_field` ui.rs:33444 | Label-above (Spotifast) and label-column (Solco). |
| DescriptionList |  | shortcuts grid ui/dialogs.rs:152 | `facts_rows` pro/firmware.rs:1906; `fact_row` pro/libraries.rs:1319; `outcomes` theme/widgets.rs:1520 | `detail_rows` ui.rs:30677 | TonePush has three shapes (key/value, outcomes, facts). |
| GroupBox | `settings_card` ui/settings.rs:1605 | `settings_section` ui/settings.rs:357 | `card` theme/widgets.rs:1245 | `card_frame` ui/export_page.rs:2859; `settings_card` theme.rs:2600 | Rounded titled card in all four. |
| Root |  |  |  |  | No app has one. |
| Theme | `Palette` theme.rs:61 | `Palette` theme.rs:17 | `Palette` theme/mod.rs:33 | `Palette` theme.rs:333 | Already in fastframe-theme. TonePush's Mood roles and component tokens are the extension ideas. |
| Dialog | `dialog_frame` ui/dialogs.rs:14; title bar :924 | `modal_frame` ui/dialogs.rs:10 | `dialog` theme/widgets.rs:1431; header/body/footer :1461-1571 | `dialog_frame` ui.rs:29763; title/footer theme.rs:3554-3570 | TonePush has header, body and footer slots; footer is right-to-left. |
| Notification | `toasts` ui/mod.rs:682 | `toast_stack` ui/mod.rs:703 |  |  | ZapFast: errors persist with Copy, avoids the composer. Spotifast: fixed wrap width. |
| Popover |  | `anchored_popover` ui/devices.rs:376 |  |  | Pinned above trigger, clamped to window. |
| Resizable |  | `side_panel_yielding` ui/mod.rs:185; `column_grip` ui/queue.rs:166 |  | `panel_edges` theme.rs:723 | Spotifast panel yields width and restores it. |
| Scrollable | `chip_scroll_row` ui/widgets.rs:1390; `reveal_focus` theme.rs:1288 | `chip_row_scroller` ui/widgets.rs:3459 | `preset_list` shell.rs:304 |  | Chip scroller exists twice; merge. |
| Sheet | `docking_pane` ui/pane.rs:135 |  |  | `side_panel` ui/chat.rs:25; `task_drawer` ui/task_drawer.rs:64 | ZapFast docks or floats by width. |
| Sidebar | `rail` ui/rail.rs:157; `rail_destination` :284 | `sidebar_nav_row` ui/sidebar.rs:1002 | `rail_row` browser.rs:1197; `sidebar_toggle` shell.rs:1468 | `nav_row` theme.rs:1864; folded rail theme.rs:2205 | Solco auto-fold with badges; ZapFast icon rail with shortcuts in tooltips. |
| StatusBar | `activity_strip` ui/call.rs:101 |  | `state_line` shell.rs:817 |  | TonePush state line (dot-separated parts, inline Skip). |
| Toolbar | `selection_bar` ui/conversation.rs:11683; `fitted_header` ui/chats.rs:462 | `action_row` ui/collection.rs:326 |  | `toolbar` ui.rs:16555 | ZapFast drops the title before a collision; Solco plans groups by width. |
| Diff |  |  |  |  | No app has one. |
| Calendar | `calendar` ui/pane.rs:524 |  |  |  | ZapFast only. |
| Carousel | `carousel` ui/conversation.rs:8683 | `shelf` ui/widgets.rs:3011 |  |  | ZapFast has arrows and partial next card; Spotifast is a titled shelf. |
| Command |  |  |  |  | No app has a command palette. |
| Chart |  | `spectrum` ui/player_bar.rs:276 |  | `meters` ui.rs:27626 | Both are audio-flavoured. |
| List | `list_row` ui/chats.rs:1529; `list_nav` ui/list_nav.rs:63 | `picker_row` ui/widgets.rs:1092 | `list_row` pages.rs:68 | `row_order` ui/row_order.rs:23 | ZapFast list_nav gives the accessible listbox. |
| Menu | `menu_item` ui/widgets.rs:605; `submenu` :545; `menu_frame` :948 | `menu_item` ui/widgets.rs:428; `submenu_item` :521; `menu_frame` :663 | `menu_*` theme/widgets.rs:1616-1870 | `menu_*` theme.rs:4060, :4175-4367 | Four near-identical menu kits. Base: Solco's MenuMark grammar plus ZapFast type-ahead and TonePush keycap hints. |
| Settings | `setting_row` ui/widgets.rs:1196; `settings_search` ui/settings.rs:316 | `setting_row` ui/widgets.rs:3727; filter ui/settings.rs:25 | `setting_row` pages.rs:86 | `setting_row` theme.rs:2630 | Spotifast and Solco wrap the control below when narrow. |
| DataTable |  | `table` ui/collection.rs:774 | `table::show` table.rs:289 | `table` ui.rs:20304; header cell :33872 | Solco and TonePush sit on egui_table; Solco's header, widths and selection are the strongest. |
| Dock | `docking_pane` ui/pane.rs:81 | `side_panel_yielding` ui/mod.rs:185 |  |  | Docks beside content when there is room. |
| GridLayout | `call_grid` ui/call.rs:882; `tile_grid` ui/picker.rs:1711 | `card_grid` ui/widgets.rs:3055; `virtual_card_grid` :380; reorder grid ui/sidebar.rs:1749 |  |  | Spotifast virtualised and reorderable. |
| Tabs | `picker_tabs` ui/picker.rs:139 | `chips` ui/widgets.rs:3411 | `tabs` theme/widgets.rs:1884; `segmented` :619 | `tabs` ui.rs:28105 | TonePush underline tabs with counts. |
| Tree |  | `library_tree` ui/sidebar.rs:1036 |  | `tree_rows` ui.rs:35956; `chooser_row` :36703 | Solco has inline rename, drop zones and tri-state. |
| VirtualList | `list_nav` ui/list_nav.rs:63 | `virtual_rows` ui/widgets.rs:347 | `table` rows table.rs:289 | `table` paged rows ui.rs:20304 | Spotifast keeps one neighbour alive for Tab. |
| AlertDialog | `confirm_destructive` ui/dialogs.rs:1648; `confirm_pair` :1754 | `confirm_dialog` ui/dialogs.rs:60 | dialog footer theme/widgets.rs:1571 |  | Right-aligned destructive action plus Cancel in all three. |
| Breadcrumb |  |  |  |  | No app has one. |
| ButtonGroup | `card_actions` ui/conversation.rs:9469 |  | `split_button` theme/widgets.rs:393 | `DeckGroup` theme.rs:1672; `deck_segment` :1758 | Solco shared outline and rounded outer corners are the base. |
| Clipboard | error toast Copy ui/mod.rs:682 | `text_edit_menu` ui/widgets.rs:3494 |  | `copy_command` ui/update.rs:1132 | Copy button on a command (Solco) is the only widget. |
| ContextMenu | `context_menu` ui/conversation.rs:7251 | `item_menu` ui/widgets.rs:1174 | `context_menu_or_key` theme/widgets.rs:1769 | tree menu ui.rs:36785 | TonePush opens it from Shift+F10 too. |
| Empty | `empty_state` ui/widgets.rs:957 | `empty_state` ui/widgets.rs:3233 |  | `empty_state` ui.rs:4481 | Icon, title, body; Solco picks text by why it is empty. |
| FocusTrap | `tab_order` ui/focus.rs:160; `overlay_focus` ui/overlay.rs:150 |  |  |  | ZapFast only. |
| HoverCard |  |  |  |  | No app has one. |
| InputGroup | `search_field` ui/widgets.rs:1007 | `search_field` ui/widgets.rs:3567 | `search_field` theme/widgets.rs:2058 | `title_search` ui.rs:15260 | Four search pills. ZapFast has RTL and vibrant tint, Solco the invalid state. |
| Link | `link` theme.rs:1424 | `link` theme.rs:981; `inline_links` ui/widgets.rs:1622 |  | `help_link` ui.rs:29752 | Spotifast has role, focus ring and RTL. |
| Plot |  | `response_plot` ui/settings.rs:2867 | `waveform` pro/libraries.rs:1343; `eq_curve` lib.rs:6286 |  | Audio-flavoured. |
| Separator | `menu_separator` ui/widgets.rs:911; `panel_edge` :1442 | `menu_separator` ui/widgets.rs:653 | `rule` shell.rs:954 | `vertical_rule` theme.rs:1854; `bleed_rule` ui.rs:29602 | Solco physical-pixel hairlines. |
| Shimmer |  |  |  |  | No app has one (Spotifast skeletons are static by design). |
| TitleBar | `header_room` ui/mod.rs:938; ui/pane.rs:185 | `caption_buttons` ui/mod.rs:669 |  | title helpers ui.rs:359-390 | Overlaps fastframe-titlebar, which already exists. |
| ToggleGroup | `filter_chip` ui/widgets.rs:1990 | `chips`, `wrapped_chips` ui/widgets.rs:3411, :3434 | `segmented` theme/widgets.rs:619 | `segmented` theme.rs:3164 | TonePush segmented has theme-specific lift and prefix/suffix counts. |

## In our apps, not in the original kit

### Controls

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Rotary knob | 270 degree dial, vertical drag, Shift for fine, default tick, shaded face | TonePush `dial` theme/widgets.rs:2120 | `Knob` |
| Token query field | Text where finished `field:value` rules become chips, fuzzy suggestions, Backspace reopens last chip | Solco `query_field` ui/query_field.rs:425; chip editor ui.rs:28184 | `TokenField` |
| Click-to-rename text | Title or tree row that becomes a focused field on click, Enter commits, focus loss cancels, select-all on focus | TonePush `deck_title` shell.rs:965, `select_all` library_view.rs:257; Solco tree rename ui.rs:36219 | `EditableText` |
| Choice cards and tiles | Selectable cards or picture tiles, ring on chosen, equal heights, radio role | Solco `choice_tiles` theme.rs:3300, `choice_card` ui.rs:28869; Spotifast `skin_cards` ui/skin_cards.rs:103 | `ChoiceCard` |
| Value scale colour | One 0 to 100 cool-to-warm scale for readings and meters | Solco `value_color` theme.rs:4346; reading cell ui.rs:35511 | `ValueScale` |

### Media and audio

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Waveform | Peak or mirrored waveform, zoomed tile-cached view, overview with visible window, row preview, recording strip | Solco waveform_view.rs:26, ui.rs:31468, :35707; TonePush `waveform` pro/libraries.rs:1343; Spotifast ui/player_bar.rs:342; ZapFast ui/conversation.rs:11574 | `Waveform` |
| Timeline ruler and overlays | Bar ruler, beat grid, playhead, loop region, cue heads, fractional pixels while moving | Solco ui.rs:32670-33321 | `TimelineOverlays` |
| LED indicator | Lit dot with two-step glow or dark ring | TonePush `paint_led` theme/widgets.rs:1205 | `Led` |
| Media controls overlay | Scrim with play/pause, time, seek, sound, expand, plus white-on-scrim text | ZapFast ui/conversation.rs:10790, :6564 | `MediaControls` |
| Image viewer (lightbox) | Full-window viewer with zoom, pan, pinch, prev/next, thumbnail strip, click outside closes | ZapFast ui/image_preview.rs:35; Spotifast `image_lightbox` ui/dialogs.rs:665 | `Lightbox` |
| Image cropper | Crop rectangle with 8 handles and cursors, quarter turns | ZapFast ui/image_editor.rs:45 | `Cropper` |
| QR code | Vector-painted QR with quiet zone | ZapFast qr.rs:26 | `QrCode` |
| Media card | Cover, title, subtitle, hover play button with separate click; link preview variant | Spotifast `card` ui/widgets.rs:2874; ZapFast link preview ui/conversation.rs:9946 | `MediaCard` |

### Lists and drag

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Drag ghost | Chip or card on the tooltip layer that follows the pointer, optionally saying what a drop does | Spotifast ui/widgets.rs:2470; TonePush dnd.rs:839, theme/legacy.rs:75 | `DragGhost` |
| Drop target highlight | Dashed edge or accent card with a sentence saying what dropping does | ZapFast ui/mod.rs:526; TonePush dnd.rs:741, pro/libraries.rs:1370; Solco tree drop zones ui.rs:36103 | `DropZone` |
| Reorder parting and drop line | Rows ease apart around the slot, accent line, grid slot from pointer | Spotifast ui/queue.rs:520, ui/collection.rs:1022, ui/sidebar.rs:1798 | `ReorderList` |
| Drag edge autoscroll | Scrolls near a ScrollArea edge while dragging, frame-rate independent | Spotifast ui/widgets.rs:2412; ZapFast ui/conversation.rs:5231 | `edge_autoscroll` |
| Row selection model | Single, toggle, range with anchor, primary vs secondary fill, Escape clears | Spotifast app.rs:14417; TonePush table.rs:289; Solco ui.rs:20304 | `Selection` |
| Stable row order | Keeps shown order across refreshes until the user re-sorts | Solco ui/row_order.rs:23 | `StableOrder` |
| Column chooser and presets | Right-click column list, named built-in and user layouts with validated names | TonePush `column_menu` table.rs:534; Solco ui/column_presets.rs:258 | `ColumnPresets` |
| Load more on scroll | Fires next-page load near the bottom | Spotifast ui/widgets.rs:416 | `load_more` |
| Middle-click autoscroll | Chromium-style autoscroll owned by the list it started in | Spotifast autoscroll/active.rs:358 | `AutoScroll` |
| Scroll-list edge fade | Fade only while more content lies beyond the edge | TonePush shell.rs:304; ZapFast `fade_*` ui/widgets.rs:1334; Spotifast ui/widgets.rs:3459 | `edge_fade` |

### Layout

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Page and section head | Title, subtitle or caption with a right-to-left action slot the title yields to | ZapFast ui/chats.rs:384; TonePush `page_head` shell.rs:1481, `section_head` pages.rs:107, `lens_head` pane.rs:978 | `PageHead` |
| Responsive plan and tiers | Per-width decision of which groups stay, collapse or move behind a toggle; S/M/L tiers | Solco ui.rs:31901; TonePush `Tier` theme/mod.rs:482 | `Responsive` |
| Narrow list/detail slide | Eased slide between list and detail in a narrow window | ZapFast ui/mod.rs:224 | `SlideNav` |
| Cycling pinned banner | One-line banner cycling items, segment bar showing position | ZapFast ui/conversation.rs:189 | `CyclingBanner` |
| Call-out card | Tinted card with icon, title, line and action | TonePush `sending_card` shell.rs:502; `fact_card` pro/firmware.rs:2116 | `CalloutCard` |

### Text

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Section caption | Small uppercase spaced caption, with optional rule, aside or accent marker | TonePush `caption` theme/widgets.rs:1219, `section` library_view.rs:171; Solco sidebar label theme.rs:2336; Spotifast ui/settings.rs:340; ZapFast `section_title` theme.rs:1386 | `Caption` |
| Marquee text | One line that eases across when too wide, fading edges, RTL aware | ZapFast ui/widgets.rs:178 | `Marquee` |
| Bidi text layout | RTL detection, wrapping, ellipsis at reading end, field reordering | Spotifast bidi.rs:74; ZapFast ui/widgets.rs:87 | `bidi` |
| Ink and cap centring | Centre text by visual ink or cap height against icons | ZapFast ui/widgets.rs:981; TonePush baseline helpers widgets.rs:23 | `ink_middle` |
| Readout and countdown | Value with label beneath in tabular figures, countdown columns | Solco ui.rs:29455; Spotifast ui/prerelease.rs:517 | `Readout` |
| Font roles | regular/medium/semibold/bold plus tabular, display, mono | ZapFast theme.rs:630; Spotifast theme.rs:273; Solco theme.rs:1087 | `fonts` (exists in fastframe-fonts) |

### Effects

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Elevation and shadows | Lift shadow with lit top edge, shadow below or beside panels, drop shadow under covers | ZapFast ui/widgets.rs:923, :1413; Spotifast ui/widgets.rs:314; Solco theme.rs:723 | `Raised` |
| Gradients and paint primitives | Gradient quads, radial and dashed shapes, arcs, glow | ZapFast ui/widgets.rs:1227; Spotifast ui/widgets.rs:329; TonePush theme/paint.rs:66-295 | `paint` |
| Header wash and scroll shadow | Page header gradient that scrolls away, shadow that deepens with scroll | Spotifast ui/mod.rs:552 | `HeaderWash` |
| Frosted glass | GL blur under a rect, glass buttons | ZapFast ui/glass.rs:28 | `Glass` (glow only) |
| Eased colour transition | Fill animates toward a new tint per channel | Spotifast ui/player_bar.rs:395 | `ease_color` |
| Activity glyphs | Typing dots, static listening bars, turning ring, activity mark | ZapFast ui/conversation.rs:4564; Spotifast ui/friends.rs:347; Solco ui.rs:35206 | `ActivityGlyph` |
| Dotted surface | Dot-grid background | TonePush theme/paint.rs:271 | `dots` |

### Infrastructure

| Component | What it is | Apps | Suggested name in fastframe-ui |
|---|---|---|---|
| Focus ring | focus-visible ring, layout neutral, flips on accent, scrolls into view | ZapFast ui/mod.rs:470, theme.rs:1263; Spotifast theme.rs:559 | `focus` |
| Menu type-ahead | Typed letters move to next row, layout-agnostic, consumes keys | ZapFast ui/widgets.rs:825 | `menu_typeahead` |
| Screen reader announcer | Live-region pair that re-reads identical messages | ZapFast announcer.rs:62 | `Announcer` |
| Reduced motion | Follow OS setting, slow decorative motion while a reader is attached | ZapFast motion.rs:93; Spotifast motion.rs:58 | `motion` |
| Repaint pacing | Delayed 30 fps repaint instead of every frame, fixed-beat scheduler | Spotifast theme.rs:873; TonePush theme/legacy.rs:14; Solco theme.rs:1127 | `repaint` |
| Wheel notches | Convert wheel deltas to whole notches | Spotifast ui/widgets.rs:3255 | `wheel_notches` |
| Layout guards | Without-widening scope, steady id scope, centred row | Solco ui.rs:34931, ui/export_page.rs:2771, ui/first_run.rs:397 | `layout` |
| Colour helpers | blend, WCAG contrast, readable_on | ZapFast theme.rs:1453-1482; Spotifast ui/mod.rs:694 | `color` |
| Image cache | CPU-scaled mipmapped copies per pixel size, release after upload | Spotifast images.rs:141 | `ImageCache` |
| Semantic tone (Mood) | Neutral, ok, hot, accent, info, danger roles with ink and soft well | TonePush `Mood` theme/widgets.rs:786 | `Tone` |
| Component gallery | Synthetic app showing components without real data | Solco ui/gallery.rs:6 | `gallery` (exists) |
| Frame timing recorder | Opt-in per-frame percentiles to JSON lines | Solco ui/frame_stats.rs:59 | `frame_stats` |

## Behaviours to keep

- Menu type-ahead: letters jump to the next matching row, wrap, work on any layout (incl. Arabic), consume the keys (ZapFast).
- Disabled menu rows stay readable and focusable with an accessible reason, and swallow clicks (ZapFast, TonePush).
- One menu row grammar: icon/check/swatch slot, right hint, stay-open rows, header, danger row last (Solco, TonePush, ZapFast).
- Submenus sized to the widest label and clamped to the window; submenu can host a text field (ZapFast, Spotifast, TonePush).
- Keyboard-opened context menu (Shift+F10) anchored under the row (TonePush).
- Filterable picker takes Up/Down/Enter before the text field sees them; tri-state checks (Spotifast).
- Focus-visible rings only after keyboard use, per-widget geometry, flip on accent fills, scroll into view once (ZapFast, Spotifast).
- Overlay focus goes to first control on open and back to the opener on close; deliberate Tab order (ZapFast).
- Accessible virtual lists: one Tab stop, active descendant, stable node ids, one off-screen neighbour kept alive (ZapFast, Spotifast).
- Stable widget ids across virtual-slot reuse and repeated cell builds, so focus follows the item (Spotifast, TonePush).
- Every custom control sets a role, label and state (Button, Checkbox, Slider, Radio, ComboBox, Link, Progress) (ZapFast, Spotifast, Solco).
- Live-region announcer that re-reads identical messages (ZapFast).
- Reduced motion: OS setting honoured, slower decorative steps while a screen reader is attached (ZapFast, Spotifast).
- Paced repaint (30 fps via request_repaint_after) so spinners cannot burn a core with vsync off (ZapFast, Spotifast, TonePush, Solco).
- Static skeletons and glyphs that request no frames (Spotifast).
- State not by colour alone: switch shape, dots on Differs, dashed OFF tags (ZapFast, TonePush).
- RTL everywhere: ellipsis at reading end, button labels reordered, field alignment from direction, marquee from the right (ZapFast, Spotifast).
- Colour emoji in every text path; copy restores original sequences (ZapFast).
- Painted glyphs (carets, chevrons, checks, dots) instead of font glyphs, so no tofu (Solco, Spotifast).
- Physical-pixel hairlines and pixel snapping at any scale factor (Solco, ZapFast).
- Cap-height or ink centring so text aligns with icons across fonts (ZapFast, TonePush).
- Tabular figures for timers and counters (ZapFast, Solco, TonePush).
- Button hint on the label baseline; dialog footers laid out right to left so confirm lands last (TonePush, Solco, ZapFast, Spotifast).
- Shared-outline button groups with rounded outer corners and a non-interactive reading slot (Solco).
- Split button whose main half can be disabled while the caret stays live (Solco, TonePush).
- Segmented selection differs by theme (dark lifts with line, light with glow) (TonePush).
- Responsive rows computed from caller width: setting controls wrap below, columns drop, badges collapse to icons, panels yield width and restore it (Solco, Spotifast, ZapFast).
- Header rows drop their title before colliding with actions; reserve room for caption buttons (ZapFast, TonePush).
- Toasts: errors persist with Copy, info fades, stay clear of the input, fixed wrap width (ZapFast, Spotifast).
- Chip rows scroll with the plain wheel, hide the scrollbar, fade the clipped edge (ZapFast, Spotifast).
- Fade lists only while more content lies beyond (TonePush).
- Table polish: whole-cell sortable headers, right-aligned numerics, elided names with hover, stale-sort 'Sort again', separate sort keys, stable order across refreshes (Solco, TonePush).
- Table selection: primary vs secondary fill, range with anchor, hand-dragged widths persisted with responsive growth (Solco, Spotifast).
- Drag affordances: ghost says what a drop does, edge autoscroll, animated row parting, accent drop line (Spotifast, TonePush).
- Knob ergonomics: fixed 200 pt drag span, Shift for ten times finer, unrounded value kept, default tick resets (TonePush).
- Slider semantics: Dragging vs Committed, preview on press, wheel notches, AccessKit increment (Spotifast).
- Rating clears on re-click, hover previews (TonePush, Solco).
- Inline edit fields: underline only on hover or focus, fitted width, select-all on rename (TonePush, Solco).
- Text fields get a native Cut/Copy/Paste menu that keeps selection (Spotifast).
- Token field: finished rules become chips, fuzzy suggestions, invalid in red (Solco).
- Images never flash a placeholder: nearest GPU copy, previous image, thumbnail, then placeholder (Spotifast).
- Hover play overlay keeps its click apart from the card's and ignores the second click of a double click (Spotifast).
- Image zoom treats touchpads reported as wheel lines as pinch (ZapFast).
- Paint-without-allocating forms (`size()` + `paint(rect)`) so chips and stars can sit in table cells or hang off a tile (TonePush).
- Vibrant (translucent) tint variants for surfaces, plus real blur under headers (ZapFast).
- Raised surfaces with one lift shadow and lit top edge; one panel-edge pass instead of per-panel shadows (ZapFast, Solco).
- Resize-aware textures: stretch while resizing, redraw sharp when settled (Solco).
- Sticky date header visible only while scrolling; scroll-to-reveal for keyboard focus without animation (ZapFast).
- Semantic palette: accent only for the next action, hot for unsaved, ok for verified; contrast tested over every theme; readable_on corrects theme-file colours (TonePush, Solco, ZapFast).
- Layout guards: clip overflow instead of widening, keep state when blocks move, re-run a frame to centre (Solco).
- Middle-click autoscroll matching Chromium (Spotifast).

## App-specific, staying in the apps

- **ZapFast**: Delivery ticks, mention badge, unread divider, hover action cluster, location card, album grid, poll ballot, sticker card, account switcher, centred login card, wallpaper, app logo mark, context-menu contents.
- **Spotifast**: Track row and its columns, explicit badge, page hero, quick access tiles, gradient tile, cover hover play overlay, transport toggles, spectrum, response curve plot, lyrics follow-scroll, proxy two-column form, credit line, app logo, winamp and WMP skin pieces (sprite view, sprite button and slider, skin menu, pixel text, bitmap font, skin engine).
- **TonePush**: Footswitch, source switch art, mini chain strip, chain wells, board tile, jack and wire pieces, browser card face, EQ curve editor, sync mark, tap tempo, status box, preset row, LED colour swatch.
- **Solco**: Brand lockup, hot-cue pads and cue list rows, key and feel cells, play button, toolbar composition, drive card, letter page, library table columns.
