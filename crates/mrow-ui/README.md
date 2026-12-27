# mrow-ui

Game-specific Bevy UI composition helpers for Mrow. The crate uses
Bevy Feathers controls and theme tokens where they fit, with a restrained
Carbon-inspired visual language for game-specific presentation.

## Visual direction

Carbon stands on muted warm browns with cream text and one burnt orange accent
(`CarbonTheme`). Orange is for what is chosen, the way on, and focus; status
colours appear only where they say something. Keep text at least 4.5:1 against
its ground, and none under 12 px. Titles, headings and menus are set in Saira
Semi Condensed (`heading`), everything read as sentences in Fira Sans.

Windows do not float (`WindowSize`): a `Sheet` fills the screen, a `Dock`
stands along the left edge, and a `Menu` lies there on a shade that runs out,
so the world stays in view. Lists are parted by thin lines rather than boxes.

What a control does shows in its shape:

| Control | Use |
| --- | --- |
| `menu_item` | a line of a menu |
| `chooser(Chooser::Page, ..)`, underlined | the pages of a window |
| `chooser(Chooser::Switch, ..)`, joined | the halves of a page |
| `chooser(Chooser::Filter, ..)`, an outlined chip | what a list shows |
| `screen_tab`, filled orange when selected | a choice that takes effect |
| `action_button` | an action; one `Primary` a screen |

## Setup

Install Bevy Feathers and the game's presentation plugin once:

```rust
use bevy::{
    feathers::{theme::UiTheme, FeathersPlugins},
    prelude::*,
};

app.insert_resource(UiTheme(control_theme()));
app.add_plugins((FeathersPlugins, CarbonPlugin));
```

Add `CarbonPlugin` after `DefaultPlugins`: it replaces Bevy's ASCII-only
default font with Fira Sans Regular (`assets/fonts/`, SIL Open Font License),
which covers Latin with its extensions, Greek, and Cyrillic.

Compose components with BSN. Scenes do not own game state; attach observers
that update the relevant model or navigation resource at the call site.

```rust
bsn! {
    @page_header(
        "Inventory",
        "Carried items",
        "Items currently carried by the party."
    )
    --
    @screen_tabs()
    Children [
        @screen_tab("Items", true)
        --
        @screen_tab("Equipment", false)
    ]
    --
    @panel(percent(100))
    Children [
        @section_header("Pack")
        --
        @item_tile_optional(CarbonIcon::Sword, "Iron longsword", None, false)
        --
        @action_button("Equip", CarbonButtonTone::Primary)
        on(|_activate: On<Activate>| {
            // Send a game request or update navigation state here.
        })
    ]
}
```

## Icon policy

Icons are used only where they carry the information:

- Buttons, section titles, and stat bars are text only. Their labels already
  say what they do or show, so an icon would be decoration.
- Resource cells (`resource_cell`, `resource_trade_cell`) lead with a small
  icon in the resource's highlight colour; resources are always compact cells,
  never tiles, so they stay distinct from items.
- Tiles for goods without artwork (`item_tile`, `item_icon_card`) and gear
  slots draw their icon as a large, low-contrast watermark behind the name, so
  the tile is recognisable at a glance while the text stays readable.
- `equipment_slot` is the one icon-only control.

Icons are drawn from SVG files while the game runs, with `resvg`, at the very
pixels each covers, so they are sharp at every resolution and UI scale:
`DrawnIcon` names the file and the part of it, and `draw_icons` gives the
node its picture after layout. Files hold no text.

`CarbonIcon` glyphs come from `assets/ui/icons/hud-icons.svg` (cells of 64).
To add an icon, add a `<symbol>` and a `<use>` that puts it in a cell, and the
`CarbonIcon` variant with that cell. The coin glyph is a thick,
angled coin with a reeded edge so it reads as currency even at text size.

## Components

- FeathersPlugins and UiTheme provide the shared widget controls and theme.
  CarbonTheme and CarbonPlugin retain game-specific palette tokens, hover-card
  timing, and selection projection.
- root and panel provide full-window and raised-surface layout.
- page_title and page_header provide plain titles or titles with contextual help;
  screen_tabs and screen_tab provide rows of choices, chooser_row and chooser what picks the view. Each
  carries a CarbonTab; update its selected field to project its styling.
- section_header, action_button, badge, eyebrow_text, muted_text, and
  key_hint provide common hierarchy, helper copy, and keyboard affordances.
- dropdown(slots) and text_field(placeholder, max_characters) are form controls
  built on Feathers' select and text input. Write a dropdown's options and
  selected index to its CarbonDropdown component from projection, and observe
  CarbonDropdownChanged on it; observe CarbonTextChanged on a text field. Both
  are focusable and keyboard driven.
- item_grid, item_grid_cell, and item_grid_tile draw a visible grid of square
  item cells with draggable item tiles; paper_doll_slot_with is a gear slot
  that can show one. Mark drop places with CarbonDropTarget and observe
  CarbonItemDropped on them; the owner requests the move, Carbon only drags.
  Items can also be picked up and dropped with Enter.
- Titles (page_title, page_header, window) are single-line text: a wrapping
  title is measured as one word per line and reserves that height.
- window is the one window shell: backdrop, place (WindowSize), title bar
  from WindowSpec (title, and the Close button at the top
  right), and a scrolling content
  column. Close triggers WindowCloseRequested on the window root (CarbonWindow);
  the owner observes it and decides what closing means. Windows own no
  navigation, lifetime, or initial visibility: callers attach those.
  window_summary, window_columns, window_split, window_single_column,
  window_section, and window_actions lay out the content. window_columns_scrolling
  keeps the sidebar in place while the main column scrolls on its own, with
  a scrollbar, for content that grows without bound. item_grid(columns, cells) shares its width
  between `columns` square cells per row, so a growing grid is sized in
  whole rows by its cell count.
- stat_bar displays a value and semantic progress fill.
- item_tile and item_tile_optional are square, selectable icon tiles;
  item_art_tile is a passive image-first tile for inventory presentation.
  item_art_card and item_icon_card are the passive art and icon tiles with a
  caller-supplied caption, so a projection system can keep it current.
  tile_grid wraps tiles; tile_with_actions stacks buttons under a tile.
  resource_cell is the compact cell for a stackable resource (icon, coloured
  name, value); resource_trade_cell adds a price line and actions below the
  name. resource_grid lays cells out in a fixed number of equal columns.
  equipment_slot provides a caption-free placeholder, while gear_slot creates
  labelled square equipment positions for character gear grids. paper_doll
  draws a full-body portrait and places paper_doll_slots over the body parts
  they equip. Slots are square, translucent 50 px (PAPER_DOLL_SLOT_SIZE) tiles with
  the item tiles' surface and corners, centred on positions in the doll's
  coordinates. A paper doll slot shows only its icon; its label (a strings
  key) names it on a reference card shown on hover or focus.
  Each tile exposes CarbonSelection so a screen can change its selected
  appearance without rebuilding the scene.
- notification_stack places fixed toast slots in the bottom-right corner,
  stacked upward; notification_toast is one slot. Set CarbonToast.status to
  recolour a toast's accent; a hovered toast is highlighted. Each toast has
  Hovered (to hold it open) and receives PointerClick (to dismiss it); the
  screen's projection system owns its text and Visibility.
- reference_card is the one shared reference card from the UI design: spawn
  it once. CarbonReferenceTrigger on any node opens it after a 600 ms hover
  dwell; it stays open while the pointer is on the trigger or card. Terms in
  rich_text, tip_marker, and reference_term also pin it on click. Entries
  (CarbonReference: title, category, icon, paragraphs with links, facts,
  related) nest: links navigate inside the card with Back and Escape. An
  entry's details hook (a plain fn) adds what static text cannot hold when
  the card is shown, such as an item's stats from game data: a category
  line, paragraphs, and facts rows.
  CarbonReferenceCard::is_open lets a game leave Escape and right-click to an
  open card. tip_marker and section_header_with_tip replace captions with a
  small "?" trigger.
- rich_text is a wrapping line of words and highlighted terms (CarbonTerm:
  a coloured word, or a tinted icon alone), filled from its CarbonRichText
  component. A term with a reference opens the reference card.
  CarbonHighlight picks the term colour (accent, or the gold, wood, and
  stone theme tokens). rich_label(key, slots, size, tone) is one that shows a
  strings key and follows the language; change its CarbonRichLabel to show
  another.
- Markup (Markup::parse, render) is rich text in textual form: [label](id)
  links an entry registered in CarbonReferenceIndex, {name} is an argument,
  {censor key: text} and {hide key: text} gate text on CarbonReveal keys, and
  doubled brackets are literal. {good: text}, {bad: text} and {em: text}
  (Tone) colour a gain, a cost, or the word that matters. CarbonInline::Status draws text in a status
  colour (CarbonStatus), for signed amounts such as costs and gains.
  CarbonInline::Redacted draws censored words
  as bars. CarbonStrings is a strings database: JSON tables per language with
  per-key fallback to the base language; CarbonReference::localized reads an
  entry's text from it. Every widget label parameter is a strings key: the
  widget tags its Text with CarbonText(key), which is filled from the
  database and refreshed when the language changes; a key the database lacks
  is shown as written. CarbonUppercase on a CarbonText draws it in capitals
  (eyebrow_text does this), so strings stay in sentence case.
  CarbonStrings::set_shared sets arguments every string can use, such as the
  name of a bound key; arguments passed to plain or rich take precedence.
  The game's assets/strings/README.md documents the syntax for authors.


Keyboard navigation: every `window` is a modal tab group, so Tab and Shift+Tab
cycle its controls; the arrow keys move to the nearest control in that
direction while a button, checkbox, or "?" is focused; Enter and Space activate
it; and the focused control shows a Feathers focus outline. Focus follows the
topmost visible window (title-bar controls have tab index 1, so content comes
first) and is cleared when no window is open. Focusing a "?" opens its
reference card. The window scrolls to what gets focus, and Up and Down scroll
it where no control is further on; `ScrollWindow` scrolls it too. `TurnPage`
picks the tab beside the one shown, among the `Chooser::Page`s and `PageTab`s
of the window. Sliders and text fields keep Left and Right, a dropdown opens on
Enter only, and a field with `KeepsArrows` keeps them all. A window that opens
over another gives focus back where it was. Set `CarbonNavigation::enabled` to
false to switch arrow navigation and automatic focus off, for example while
capturing a key. Give new focusable widgets a `TabIndex` and a
`FocusIndicator`, or `FocusOnHover` if they mark focus themselves, as menu
lines do.

Cursors follow what a pointer press would do, using Bevy's `EntityCursor`
(installed by FeathersPlugins): Feathers controls set their own; Carbon gives
clickable terms and links, card buttons, selectable tiles, and toasts the
pointer; and "?" help and tip markers the help cursor. Plain text and
passive tiles keep the default arrow. Give new interactive widgets an
`EntityCursor` that matches their action.

All hierarchies are BSN scenes. Plugin systems only project interaction state
into existing components; they do not spawn or rebuild UI trees.

The crate exposes the current Feathers-backed game UI helpers and Carbon presentation API.

## Showcase

Run the component catalogue from the workspace root:

```sh
cargo run -p mrow-ui --example carbon_showcase
```

It loads the game's assets (`../../assets` from this crate) and has four
tabs with working interactions:

- Inventory: the paper doll over the portrait, resource cells (with a
  placeholder) that open reference cards, selectable tiles, stat bars, badges.
- Trade: balance and prices as rich text with the coin term, compact resource
  trade cells, and item art tiles; buying and selling update the balance.
- Reference cards: a reading panel whose terms open nested reference entries
  (links, Related, Back, Escape), tip markers, and a reference term.
- Windows & toasts: a window with help and Close, and toasts of each
  status that hold while hovered and dismiss on click.

Cursors change with each element's action. Columns wrap when the window is too
narrow. The game uses the same widgets for its inventory, shop, settings,
menus, and toasts.
