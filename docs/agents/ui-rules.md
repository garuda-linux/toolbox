# UI rules

Rules for pages, gui-kit widgets and the command line's output.

## Layout

- Toolbar spacing: 4 px between the controls of one group (a label and its
  dropdown), 8 px between groups (search, sort, tabs, refresh), as Kirigami's
  small and large spacing. The group gap is measured between what the groups
  paint, not their rects: a field's outline, a dropdown's pill, a button's
  glyph, and tabs as their pills inset `PILL_INSET` from their rects
  (`PageHeader::trailing_inset`, `header/tests/painted.rs`). Tabs and the
  refresh button stand 10 px apart because their rects touch, and 8 px would
  overlap them.
- Page header: a toolbar row as Kirigami's global toolbar, `toolbar_height`
  (46 px, `Sizes`) tall with the title at its left in the Kirigami level 1
  heading size (`PAGE_TITLE`, Regular weight, `Heading.qml`), and tabs and
  **Read Again** at its right, centred on the row. A 1 px separator in
  `outline` always shows under the row. The purpose heads the body in
  secondary text, so it scrolls with the page. The controls go under the
  title only when the title cannot fit beside them. F5 presses **Read
  again** only while it is enabled and no dialog or focused terminal is in
  the way. Its spinner turns for a read the user asked for
  (`motion::read_asked`), and for any other one that lasts over half a
  second. Dots and spinners stand still where the processor draws the
  window (`motion::set_drawn_by_cpu`), as each step draws all of it.
- A fixed toolbar under the header: search at the left, a labelled **Sort by** dropdown at the right. Filter chips
  scroll with the body.
  A chip group wraps onto as many lines as its width needs, with no
  sideways scroll, no edge fade and no scroll bar.
- The page paints under the header band. In opaque mode the band shows
  the live blur under `header_scrim`, a neutral layer thick enough for the
  header text and at least a third opaque, so an accent control scrolled
  under it blurs into a faint hue. Without the live blur it is solid
  `window`. With the glass `header_scrim` is transparent, so the band
  adds nothing over the live blur. With the glass and no live blur the
  band takes `window_glass`, so the page's words never show bare under
  the title (`widgets/page.rs`). The body starts `header_gap` below the
  separator.
- Switching page or tab starts at the top. Dialogs, the Console and a
  refresh keep the scroll position.
- The list and the details of a page each start at their top when they show
  something else, such as another search, chip or row (`Columns::subjects`).
  Closing the details keeps the place of the list.
- Details beside a list start with the shared heading (`pages/details.rs`):
  the picture and the name, the action and Close at the right, version and
  state under the name. The description and the facts follow in one card.
- Row actions sit at the right, on the middle of the whole row, however
  tall it is. When the text would get less than
  `MIN_TEXT_WIDTH` they drop under it (`ActionRow`, `split_row`).
- As in KDE's form delegates (Kirigami Addons `FormCard`), the leading icon
  or picture and the whole text block (title and detail) are centred on the
  row's height, and so are the actions (`ActionRow`). A row is as tall as
  its tallest part, with the icon's and the text's centres on one line.
- A card row's title line is at least `theme::PILL_HEIGHT` (32 px) tall
  with or without a control, and grows to its tallest control, so a line
  that holds a push button is 34 (`text_block_height_with`).
- Tag text sits on the capitals, as in the title line
  (`fonts::cap_centring`).
- Every single-line control is as tall as a push button, text + 18 = 34 px
  (`push_height`): line edits, search fields, secret and number fields, spin
  boxes, dropdowns, tabs and push buttons. A field and a button in one row
  share their edges. Multi-line text boxes grow with their text. Chips and
  the tags of parameters are 27, Kirigami's chip at a 10 pt font (`CHIP_HEIGHT`,
  `TAG_HEIGHT`). Small buttons are 24 (`SMALL_BUTTON`). Item rows are
  text + 6, link rows too, and menu items are the text line plus 8, at
  least 30 (`menu::ITEM_HEIGHT`). Rows centre their controls, and the
  edges may differ.
- A tag that tells a state beside a title (`tag`, `tag_in_line`) is 20
  tall with small secondary words (`STATE_HEIGHT`), so it stays quieter
  than the title and clear of the line below. Tags sit on the line's
  middle.
- A row's title, its tags and every description line start at one x.
- Text is centred on its capitals, not on egui's line box (`fonts::cap_centring`). A `LayoutJob` in a title line takes
  `valign: Align::Center`.
- The sidebar's head holds the search field, the **Menu** button
  (`application-menu`, the global menu's entries without the pages) and the
  collapse toggle. The two buttons touch. The collapsed rail has no menu
  button, as one more row would not fit the smallest window.
- A link (`text_link`) leads to an address outside the app. Text that acts
  or leads to another place of the app is a `text_button`: a flat button in
  the accent text colour, with a tool button's fill under the pointer.
- A dialog's fields follow Kirigami's `FormLayout` (`form_row`): the label
  ends with a colon the code adds, right-aligned at one line, and the
  control starts after it. A field's note sits under the control
  (`under_form_control`). Settings rows in a card keep the `FormCard` shape,
  without a colon.
- A number's unit is an abbreviation after the number inside its field
  (`NumberField::unit`, `spin_field`), never part of the label. The
  field's accessible name says the unit.
- Every row menu entry has an icon, or none of the menu's entries do.
- A button that runs its action at once instead of queueing it shows
  `system-run` before its text: a row's `PillButton::runs_now` (Maintenance,
  Home, the Network tests) and a dialog's `run_now_buttons` (Add User Now, Set
  Password, Reinstall the Boot Loader, a Maintenance question, Save in the
  Config Files review). Every other answer keeps its standard icon. A
  service's menu entries keep the icon of their operation.
- A Maintenance task row has **Run Now** as its button and queues from
  its ⋮ menu.
- A dropdown's open list is as wide as its button or its widest entry, at
  most `LIST_MAX_WIDTH`, and cuts a longer entry.
- A click anywhere on a row with a switch flips the switch. A click
  beside a row's button presses nothing, `Space` on the focused row does.
  Only a row that a click acts on fills under the pointer
  (`ListItem::acts`).
- One row grammar by meaning (`pages/toggles/control.rs`). A page of
  settings alone (System Tweaks, Services, the locales) has switches. A
  page that mixes settings and packages (Components, Gaming, Setup
  Assistant, App Catalog) has a button on every row: **Enable** or **Disable** for a
  setting or a service, **Install**, **Remove** or **Unqueue** and the
  word **Installed** for a package. Kernels has the same package
  buttons, as wide as theirs. Catalog and app rows end in
  the ⋮ menu before that control and cut their description after two
  lines.
- Every sidebar entry fits in its normal spacing down to 964 px window
  height and packed down to 902 px. Entries sit 36 px apart
  (`Sizes::nav_row_height`), as System Settings lays them out. Each
  highlight is 30 px tall, starts 6 px down its row and runs to the row's
  bottom, with a 9 px radius. Icon and label centre on the highlight.
  Below that the sidebar scrolls. A fade and a hairline mark a cut edge,
  the hairline alone with the glass. A group heading shows whole or not
  at all. The open page's entry never fades, and above the bottom edge
  only an entry the edge cuts does. A cut entry on the collapsed rail
  draws faded with no band over it, so the rail shows that more follows.
  The note of a running read moves no entry. It shows in a whole row the
  list leaves free above **Settings**. Without such a row only its dots show in the gap.

## Buttons and questions

- Button strengths: the doc comment of `crates/gui-kit/src/widgets/buttons.rs`.
- Changes that lose data or cut the session ask first, with a Danger
  button named after the change: destructive repairs, Remove orphans,
  Clean package cache, driver Unload, discarding configuration edits, and Stop,
  Restart and Mask on the display manager, NetworkManager, polkit, dbus
  and logind units.
- A dialog takes focus when it opens and gives it back to its opener.
  Over it only Quit and the zoom keys work
  (`UiCommand::pressed_over_dialog`), over the palette also Ctrl+K, which
  closes it. A shortcut runs once while its keys stay down, only the zoom
  steps repeat.
- egui presses again for each repeat of a held Enter or Space. A focus
  that moves on from a pressed button goes through `focus_as_keyboard` or
  `pass_focus`, which drop the repeats. What opens by itself, or takes the
  focus with `request_focus`, calls `widgets::wait_for_release`. `Modal`
  does.
- Never call `on_begin_pass` or `on_end_pass` from inside such a hook.
  egui holds its lock while the hooks run, so the window freezes for good.
  A hook is added in `toolbox_gui_kit::install` or while the UI draws.
- A push button and a remove cross take the first click of a double click
  alone (`widgets::first_click`), as that click may have changed what the
  button does or moved the next row under the pointer.
- Danger is a plain push button, as KDE draws its destructive actions:
  no red fill, text in the normal text colour, and the question says what
  goes. Its icon is `edit-delete`, or the icon of the action when the
  question names one (a service's Restart, Stop or Mask).
- A question's buttons follow KDE's button layout (`QDialogButtonBox`
  KdeLayout): the answer left, Cancel at the far right, each with its
  standard icon (`dialog-ok`, `dialog-cancel`). Answers too wide for one
  row wrap from the left, the answer above Cancel. Tab reaches the answer
  first (`widgets::confirm_buttons`).

## Look

- Every colour and size comes from the tokens in `crates/gui-kit`. Accent
  text is `accent_text` (4.5:1). Shadow blurs in these rules are Darkly's
  blur radii. egui's `Shadow::blur` spans both sides and is twice that
  (`buttons::look::BLUR_PER_RADIUS`).
  Selection in lists and palette rows fills the whole cell with
  `selection`, with no inset and no gap (`list/row.rs`,
  `press::item_fill`). In opaque mode `selection` is `accent_tint`
  (Darkly's Highlight) and its text `on_tint`, the desktop's
  HighlightedText unless that reads below 4.5:1. Then the theme's text
  or window takes its place, whichever reads better, moved until it
  reaches 4.5:1 (`selection_text` in `tokens.rs`). A hover (`item_hover`) is
  `accent_tint` at 20 %, and a selected row under the pointer
  (`tint_hover`) is `accent_tint` lightened by 10 %. The sidebar keeps its
  inset highlight.
  Tabs (segmented controls) are 34 px high (`push_height`), joined with a
  1 px overlap (no gap), each tab 80 px wide at least. The text keeps 8 px
  of margin inside the chosen pill on each side, so 12 px from the tab's
  edge with the pill's 4 px inset (`TAB_MARGIN_X`). Every corner is
  rounded. An unchosen tab has 8 px corners. Nothing in the tab control
  is dark. The chosen tab is a 9 px pill in `chosen_tab` with a 1 px
  `card_outline`, inset 4 px at the sides and 2 px above and below in its
  tab rect, as tall as the face of a field or button beside it, and a
  shadow of blur 6, 1 px down, in `control_shadow`. In opaque mode
  `chosen_tab` is the `input` fill. An unchosen tab has no fill and its
  text stands alone, and under the pointer it takes `item_hover` in the
  same inset pill, never the whole tab rect. No base line runs under the
  tabs (`widgets/tests/selection.rs`).
- Keyboard focus is a fill or a line, not a ring, as Darkly draws it.
  Only a key shows it. A click focuses without showing it
  (`press::Pointer::of_keyboard`, `focus::focus_from_keyboard`). A focused
  push button, tool button, tab, chip or removable cross fills with
  `decoration_focus`. Apply keeps its accent fill and shows a 2 px ring in
  its text colour (`on_accent`), 2 px inside its edge, as the focus colour
  is the accent in most colour schemes. An unselected list row shows a 1 px
  `accent_tint` line along its bottom edge. A selected row, sidebar entry or guide
  contents entry, whose fill hides that line, shows a 2 px ring in its
  text colour, 2 px inside its fill's edge (`focus::selected_focus_ring`),
  with and without the glass. At the edge the ring would run into the
  window. A box of a page's own content that takes a click is a `ClickSurface`: a stat
  tile, a guide search hit, a guide picture. It and a link tile keep
  their hover fill and add the `accent_tint` line along their bottom,
  inside their corners (`focus::tile_line`). Under the pointer
  the line is the weaker `accent_soft`, and focus wins when both apply. Sidebar
  and menu items take their hover fill. Two
  boxes show a ring inside their own edge, 2 px wide. The Console sheet's
  drag bar has it in `accent_ring` (`focus::edge_ring`), as it fills its
  room to the edge and a ring outside would leave the room. A guide picture
  has it in `decoration_focus` (`ClickSurface`), as a picture taller than
  the view hides a line at its bottom edge.
- A focused text field shows a halo, as Darkly's focused line edit does:
  a ring of `accent_tint` at 60 % 1 px out from the fill and a shadow of
  blur 7, 1 px down, in `control_shadow` (`focus::field_halo`). It shows
  from a click too.
- Text reaches 4.5:1 on every fill it sits on. Push buttons, dropdowns and text
  fields draw a 1 px `card_outline` at rest, which reads at least 1.1:1
  against the window and the card (`tokens/tests/cards.rs`). Text fields
  draw Darkly's line edit: a fill (`tokens.input`, the View stepped toward
  the text where it is nearly the window, as a card is) inset 2 px, the
  `card_outline` at rest, no outline under the focus halo, and a shadow of
  blur 5, 1 px down, in black at 40 (`field::REST_BLUR`).
- Apply is the one button on the solid accent (`ButtonKind::Accent`), in the
  footer, the queue's popover and the Console. Its text is `on_accent`,
  4.5:1 in every state. Every other leading button stays Primary, the grey
  `default_button`.
- A raised push button (Accent, Primary, Soft, Danger) keeps its `card_outline`
  at rest and under the pointer. The focus fill and the press fill
  replace it (`buttons.rs`). Its hover fill is `button_hover`, its pressed
  fill `button_pressed`. The shadow is 1 px down, in `control_shadow`,
  blurred 3 at rest, 6 on hover or focus and 2 while pressed
  (`buttons::look::push_blur`). A Ghost button has no outline and no
  shadow. A closed dropdown is a Soft push button with the same face
  (`buttons::paint_push_face`), and its open list draws it pressed.
- Check boxes are 16 px boxes with 5 px corners and no frame. On, they
  fill with `accent_tint` and the tick is `on_tint`.
- A field's glyph, unit and buttons are atoms of its `TextEdit`
  (`widgets/field.rs`), so the whole pill focuses the text.
- A number field with a unit centres both as one group ("5 s"). A number
  alone ends at the right.
- Push buttons, dropdowns and tool buttons have `theme::CONTROL_RADIUS`
  corners (7 px, tool buttons 9 px). Text fields, spin boxes and the search
  field have `theme::FIELD_RADIUS` corners (8 px), as Darkly's line edits.
  Filter chips are Kirigami chips with 5 px corners, so what narrows a
  list reads apart from a control.
- A disabled control has one look: egui's fade of a disabled Ui (`disabled_alpha`) over its own colours, never a swapped
  colour or a
  second fade (`widgets/press.rs`). A Ghost button stays transparent.
- Text sizes come from the steps in `fonts.rs` (`TITLE`, `PAGE_TITLE`,
  `SECTION_TITLE`, `SECTION`, `BODY`, `SMALL`), never a multiple of one.
- Text weights: Regular, Medium and SemiBold all draw in the desktop's own
  weight (`kdeglobals` `[General] font=`, its third field), Bold is the
  desktop's bold face. Descriptions and other secondary words are Plain:
  400, or the desktop's weight where that is lighter. With KDE's Inter
  Bold 10 titles, buttons and body text are therefore bold and the words
  under them are not. A field's hint and a dropdown's caption stay Regular.
  GTK reads its font and weight from its settings, and a desktop without any
  gets the bundled Inter at 400 and 700.
- A Soft button on a dialog takes the plain push button fill. Dialogs dim the
  window under them with `scrim`.
- Frosted surfaces: see [Frost](architecture.md#frost).
- Menus, popups and the header keep their frost and blur. They have a 9 px
  radius, a 1 px outline (white at 30 % in dark themes) and two shadow
  layers: 5 px down with blur 10 at 44 %, and 3 px up with blur 5 at 24 %
  (`toasts::popup_shadows`, egui's 20 and 10).
  Menu items fill with the hover colour under the pointer and with
  `decoration_focus` when pressed.
- Scrollbars are painted by the app, as Darkly's are. The strip is 21 px,
  the handle 4 px wide and 8 px on hover, centred, with 6 px end insets
  and at least 20 px long. The handle is WindowText at 35 % at rest and
  the hover colour under the pointer, and `decoration_focus` while the
  parent has the focus. On hover a groove of 8 px in WindowText at 30 %
  shows behind it. A scrollbar takes room from the page.
- Tooltips take the raised surface (`raised`), a 9 px radius, a 1 px
  `outline` and `list_padding`. A progress track is WindowText at 30 %, 4 px high with 2 px
  corners. Its fill is `accent` for an accent share and the status colour
  for the other tones (`widgets/meter.rs`).
- Cards are Darkly group boxes in both themes. In opaque mode the fill
  `card_glass` is `card` = `mix(Window, View, 0.3)`, stepped 4 % toward
  the text where View is nearly the Window colour (contrast under 1.1),
  with a 1 px `card_edge` (`card_outline`, the Window mixed 25 % toward
  WindowText) and a shadow of blur 4, 1 px down, in `card_shadow`
  (`control_shadow`). The glass rule below lists the glass values. A card
  fills the page body's width less its margins, with `CARD_RADIUS` 8 px
  corners (`widgets::card`).
- Spacing follows Kirigami's units (`theme::GRID_UNIT` 18, `SMALL_SPACING`
  4, `LARGE_SPACING` 8), see `tokens::Sizes`. A card row pads by large plus
  small spacing on both axes, a card header by large plus small above and
  small below, and a page keeps one grid unit around its content. They
  draw no light along their top (`card::light_rim`).
  Stat tiles and link tiles keep their rim. The raised menus,
  popovers, notes and dialogs keep the 1 px `top_light` line along their
  top edge in dark themes (`widgets::paint_top_light`).
- The glass follows Zed's Catppuccin Blur theme. The window's background
  (`tokens.window_glass`) is the one translucent layer, 84 % opaque
  (`WINDOW_OPACITY`, Zed's `background`), while the desktop blur is on and
  offered (`theme::set_translucent`), else opaque. Nothing stacks on it: the
  sidebar, the page area, the header band, the changes footer, the status
  bar, the Console sheet and `tokens.band` draw no fill, and `sidebar`,
  `pane` and `header_scrim` are transparent too. Cards (`card_glass`) take
  no fill and no shadow, and only their edge (`card_edge`) and the lines
  between their rows (`row_divider`) show, at the button colour at 8 %
  (`separator`, Zed's `border`). A cut sidebar entry has no fade with the
  glass (`sidebar_fade`), as an opaque fade would show as a strip. With
  the glass the chosen tab is the crust at 69 % (`chosen_tab`, Zed's
  `tab.active_background`), hovers the crust at 56 % (`item_hover`, Zed's
  `ghost_element.hover`). Selections with the glass are the crust moved
  31 % toward the accent, solid (`selection`, text `selection_text` at
  4.5:1 on it), and a selected row under the pointer keeps that fill
  (`tint_hover`), as a stronger step falls under 4.5:1 in the light theme
  (`tokens/glass.rs`). Menus, dropdown lists and popups are opaque
  (`frost_raised`), and a dropdown entry under the pointer is
  `popup_hover`, a solid step over the popup. Controls, banners, tiles,
  metrics keep their solid fills. `window` itself stays opaque, since
  widgets mix it into frames and footers. In opaque mode `sidebar` is
  `window` under `header_scrim`, so sidebar and header band read as one
  surface.
- Sidebar highlights sit 6 px in from the sidebar's edges
  (`press::paint_item`). The sidebar's own lines and the entries'
  icons and text start `NAV_INSET` from its edge.
- Section headings are FormCard's `FormHeader`: Bold at the body size
  (`BODY`), with no tile and no glyph (`widgets/heading.rs`).
  `SECTION_TITLE` (the Kirigami level 2 size) is only for an empty
  state's title (`widgets/empty.rs`).
- Icons follow [icons.md](icons.md). Row and link icons are plain colour icons
  at Kirigami sizes, with no tile behind them.
  An empty state is a Kirigami placeholder: one 96 px icon in the
  disabled text colour (`tokens.dim`), its title in Bold at the level 2
  size in the secondary colour (4.5:1 on every fill), the
  explanation below in the secondary colour.
  Rows with a status keep the status wash.
- An app without a picture, or while it loads, shows a letter tile (`widgets::paint_letter_tile`). Its hue comes from
  the package name, so
  it is the same on every page and in every language. It is decorative.
- Toggle rows always keep the picture slot, so every row aligns.
- A page body fills the window's width less its margins, headings, cards and
  notes alike (`BodyShape::Column`, the default).
  There is no narrower column for setting pages. The page toolbar's
  controls end where the cards end, beside the scroll strip, and its band
  spans the window. The User guide, App Catalog and Packages use
  `BodyShape::Panes`, so their panes scroll on their own.
- A page the pointer opened fades in and rises (`motion::PAGE_ENTER`).
  Only the body moves. Another tab, reduced motion and keyboard
  navigation show in place.

## Lists and states

- Filters are chips with an **All** chip. Counts follow a search. Chips
  of a toggle page count as "2/8" (on of total), as section headings do,
  and as "?/8" while a state they count is unread.
- A picked chip that hides every match of a search keeps its pick. The
  empty state names it and offers **Show all N matches**.
- A state (Running, Installed, Failed) is a `widgets::status_dot`, a dot
  and the word in secondary text, as a pill would repeat down the page.
- A queued change is an accent status dot everywhere (`widgets::queued_tag`), never a pill.
- A count is no state and shows as plain secondary text.
- A state that changes while it shows is a `widgets::status_word`, so
  screen readers hear it change.
- In a long live list (Services) only the focused row and every failure
  are a `live_status_dot`, the other rows a `status_dot`, so a relist does
  not read the whole list. Both look the same.
- A part that could not be read gets one banner with **Read Again**, not a
  line on every row.
- A page that could not be read at all shows a centred empty state with **Read Again** under it
  (`widgets::empty_state_action`). Its button
  sends what the header's **Read Again** and F5 send.
- A page that waits for its main content shows skeleton rows in the card
  shape of the rows to come (`widgets::skeleton_list`), named by what is
  read. A lighter `shimmer` band sweeps them in one phase for the whole
  list (`motion::SHIMMER_PERIOD`). Out of sight, with less motion asked
  for or where the processor draws the window, the bars stand still and ask
  for no frames. Three dots are only for a short wait inside a loaded page.
- Two texts to merge stand side by side (`widgets::Sides`), the one in use
  at the left. Lines wrap inside their column, and lines both hold show in
  both. A change is a radio group of its two sides: each side is one radio
  button as large as its lines, with the mark in its gutter. Both sides lie
  on `Tokens::change_wash`, the chosen one has a 3 px `accent` bar at its
  left and the text colour, the other one the wash's ink at 4.5:1. Actions
  on every change stand above the columns, the dialog's answers at its
  foot under a rule. The dialog takes the window only while the selected
  copy is compared or edited. A copy that is gone, the same as the file in
  use or an older save shows its line and answers in a medium dialog.
  In a window narrower than 720 px the list of the files is a dropdown
  above the columns (`LEAST_LIST_WINDOW`).
- Cut text ends in "…" and shows whole in a tooltip and to screen readers.
- Orca reads no text value of a dropdown, so `widgets::Select` gives its
  choice as the description.
- A list that a search field moves through (the palette) keeps the focus in
  the field. Its marked row is the field's active descendant, so Orca reads
  each row the mark reaches.
- Copy buttons only on technical values (versions, addresses, device
  paths, UUIDs).
- A guide code block's copy button is the small button over its top right
  corner (`widgets::corner_button`). It fades in while the pointer is on
  the block or the button holds the focus, and stays in the Tab order
  and the accessibility tree while hidden. Code runs under it.

## Shell

- The queue is a KDE footer toolbar under the page (`shell/changes/bar.rs`):
  the page area's full width, 47 px tall (KCM footer margins of 13 px and a
  34 px push button), with a Kirigami separator line above it. "N changes
  queued" sits at the left, **Review** (`document-preview`) and **Apply**
  (`dialog-ok-apply`, on the accent) at the right. Review opens its
  popover upward, which keeps the frost. A page with its own way to apply
  hides the footer (`PageView::queue_shown`).
  While the list is open, **Hide** stands where **Review** stood and the
  footer keeps the room of **Apply** (`shell/changes/buttons.rs`), so a
  second click on the same spot closes the list again.
- A destructive change of the queue (`SummaryCode::destructive`) has a minus in the error colour.
  A change with a title of its own names its package as the detail
  (`ChangeView::names_package`).
- The palette finds what a page lists, not only the page. A row of a page
  with a search opens it searched for the row (`Reveal::Listed`). A page's
  `page-*-keywords` text holds the words it is found by besides its name. A
  whole keyword ranks as the start of the name, so none may be the name of a
  command or a maintenance task.
- The Console is a resizable sheet over the page. The page is not dimmed
  and stays usable. Its scroll area ends at the sheet's top, so a control
  brought into view lands above the sheet. A click on the sheet never
  reaches the page.
- The Console terminal owns every key except Ctrl+Tab and Ctrl+Shift+Tab,
  which move focus out, and Ctrl+1 to Ctrl+9, which open their page. A
  terminal would send Ctrl+4 as SIGQUIT. Once nothing runs it owns no key but
  those that scroll it, and as its cursor is gone, a key's focus shows as the
  line of a focused tile. The editor of a configuration file takes the focus
  as it starts, no other run moves it there. A key that hides the Console
  gives the focus back to what held it before, or to the page's first control.
- Toasts are Kirigami passive notifications: at the bottom centre of the
  page area, 8 px above its edge, the newest on top, `tight_gap` apart.
  The Console and the open list of queued changes push them up, so no note
  covers a button of theirs.
  They take the Complementary colour set at 90 % opacity, no icon and no
  Close button, and a click closes one. Tab reaches a note as a button
  named by its text. A note stays seven seconds, the
  same for an error (`toasts::TIME`), not counting the time it spends
  under the pointer or with the focus, and grows with its text up to
  `toasts::MAX_WIDTH` (450 px) before it wraps.
- A banner that comes and goes above other controls has a `no_banner` in its
  place while it does not show. egui numbers the controls below it, and a
  number that shifts loses them the focus.
- A banner is a Kirigami `InlineMessage`: a 1 px frame in its type
  colour, the card with that colour at 20 % over it (`banner::WASH`,
  Kirigami's `opacity: 0.20`), its status mark (`paint_status_tile`) and
  its actions as push buttons at the right. Information takes the
  link colour (`tokens.roles.information`), blue as its mark is, and a
  neutral note too. Kirigami's active text colour is peach in some schemes,
  which reads as a warning.
- A quieter wash, the card with the status colour at 12 %
  (`tokens.banner_wash`, `BANNER_WASH`), fills lines that are no banner:
  added and removed lines in the configuration review, and the guide's
  warning callouts.
- A dialog is a Kirigami `Dialog`: `CARD_RADIUS` corners (8 px), a 1 px
  frame between the card and the text colour, Darkly's two popup shadow
  layers as menus have them (`toasts::paint_popup_shadow`), and a rule
  under the title.
  A dialog with a long body draws its answers apart
  (`Modal::show_answered`, `widgets::above_answers` inside a column), and
  the body scrolls in the room they leave, by the wheel and by the page
  keys. What scrolls on its own in there takes the page keys once all of it
  shows or its top has reached the top of the room (`widgets::show_paged`,
  `show_paged_rows`), and comes back into sight as it moves. A list of names
  (`TextRows`) keeps five rows there, so the words around it scroll.
- Tab order: sidebar, header, page body, status bar last. Controls inside
  a row in visual order.
- A list, a chip group and the sidebar's entries take one Tab stop
  (`widgets/roving.rs`). A list's is its last focused row, a chip group's
  the selected chip, the sidebar's the open page. Up and Down (Left and
  Right on chips) move it, Home and End go to the ends. Tests
  reach a row by these keys, not by an accessibility focus, which egui
  ignores on a widget that is not a Tab stop.

## Texts

- en-US follows the KDE HIG capitalization. Title Case for buttons, menu
  items, tabs, page and section headings, window and dialog titles and
  toolbar actions. Sentence case for labels, descriptions, check box and
  switch labels, tooltips, messages and notes. Product and technical names
  keep their own case. The German texts are not changed by this rule.
- Transifex: [translations.md](translations.md).

## Command line

- Output goes through `toolbox_cli::output::Paint`: a bold title with a
  dimmed summary, rows indented by two, a state mark per row (● on, ○ off,
  ? unknown, ✗ failed, with ASCII glyphs `*`, `o`, `?`, `x`), later
  columns dimmed, `error:`, `warning:` and `hint:` lines. Marked lists
  have no header row. Colour follows `--color` (`output::ColorEnv`).
- `-q` leaves out spinners and `hint:` lines, never an error.
- Long cells are cut to the terminal width with `…` (ASCII `...`), never
  the name, never in a pipe. Each column after the name keeps at least
  ten columns (`output/columns.rs`), so a very narrow terminal still
  wraps.
- A program's failure is one `error:` line. Its own words show only with
  `-v`, else a hint names the flag. A text with a second line is an error
  and its hint.
- Text errors go to standard error. Under a read's `--json` standard
  output holds the JSON alone, standard error one `{"schema":1,"error":…}`
  object per error once the exit code is known (`out::kept_errors`).
  A change under `--json` keeps its JSON Lines errors on standard output.
- Output is English and JSON is locale free. JSON goes through
  `output::json` or `json_line`. Give a plain value a named field. A row
  is known by `id`. `name` is a display name only. `state` is a row's
  condition in one word, other states get their own key.
- `list` for collections, `show` for one state view. Every read takes
  `--json`, every `list` takes `--search`.
- Lists and `show` page through a pager on a terminal (`crates/commands/src/pager.rs`), never under `--json`, questions
  or
  running output.
- A change reads as a timeline: plan, question, run. Lists, `show` (also
  `queue show`'s `Planned` list) and errors keep the look above.
  - Plan: `◆ Plan · 3 steps`, then a tree (`├─`, `└─`) of steps, each
    with its label and its command lines dimmed under it
    (`apply/planned.rs`). On a terminal a command line is cut at the
    edge like a cell (`Paint::fitted`), in a pipe it stays whole. A change outside the helper, such as
    `network radio` or `settings set --dry-run`, builds its steps as
    `apply::Branch` and prints them with `apply::tree_of`.
  - Question: `◇ Run 3 steps? [y/N]`, `◇ Run it? [y/N]` for one step.
    `interrupt::asked` takes its question, a change shown as a plan asks
    `apply::question`. Other questions stay `Continue? [y/N]`
    (`confirm::CONTINUE`). No terminal and no `--yes` refuses. `--dry-run` prints the plan and
    exits 0.
  - Run (`apply/show.rs`): `● <label>  1/3` starts a step, without the
    counter for a single step. The program's output hangs off a dim
    `│  ` gutter (`apply/gutter.rs`), written again after every `\r`,
    `\n` and cursor move to column 1 (`CSI E`, `F`, `G`, `H`, `f`). A
    move to a later column adds the gutter's width. On a terminal a
    program's line wider than its pty ends in `…` (ASCII `...`) and the
    rest up to the next line or move to column 1 is dropped, escape
    sequences still pass. `✓ <label>` ends it with its time at the right edge. A failed
    step is `✗ <label> failed`, a cancelled one `⊘ <label> cancelled`,
    one that never ran `○ <label>  not run`, one the helper's test mode
    skipped `○ <label>  skipped`.
  - Closing: `◆ Done · 3 steps in 41.2s`, `◆ Test mode, nothing was
changed · …` for a dry run, `◆ Not finished · 2 of 3 steps`,
    `◆ Cancelled · 0 of 2 steps`.
  - Every `error:` and `hint:` line of a run is held until after the
    closing line, a refused password and a helper that stopped included.
    A stream that ends without `PlanFinished` still prints them
    (`apply/follow.rs`). Warnings go out at once.
  - A failed step's error carries its last lines (`show/cut.rs`) only
    when standard output is not a terminal, so they are on the terminal
    once, in place of the hint that points above them.
  - A step's label is `PlannedAction::label` in `toolbox-plan`, a short
    English name that follows the operation or the switch ("Restart
    services", "Turn on hblock"), never the command line with the
    helper's placeholders. A const fn with one arm per variant, no `_`.
  - A step's area is `PlannedAction::area` (`toolbox_plan::Area`). Nerd
    glyphs show its icon (`Glyphs::icon`) in place of `●` and before the
    label in the plan. Unicode and ASCII show none.
  - Glyphs (`output::Glyphs`): Nerd Font glyphs when `fc-list : family`
    names a `Nerd Font`, `SSH_CONNECTION` is unset and `TERM` is not
    `linux`. Otherwise Unicode, ASCII without a UTF-8 locale.
    `GARUDA_TOOLBOX_GLYPHS=nerd|unicode|ascii` overrides. fc-list runs
    only for a plan shown on a terminal, never in a pipe, under `--json`
    or for a list.
  - The program's pty gets the terminal's size less the gutter, and
    SIGWINCH sends the new size (`apply/resize.rs`). A pipe, a file and
    a run without colour get the cut lines of `toolbox_pty::Screen` behind
    the gutter.
- Ctrl+C, Ctrl+\, SIGTERM and SIGHUP stop a change alike (130, 131, 143, 129) and end
  `status --watch` with 0.
- `status` and `doctor` exit 9 when something needs attention.
- Exit codes go in the man page and `docs/src/cli.md`, not in `--help`.
- Completion is dynamic (`toolbox_cli::complete`) and never needs root or
  the helper.
- Logging: see [logging.md](logging.md).
