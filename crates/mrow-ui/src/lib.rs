//! Carbon UI components for Mrow.
//!
//! All UI hierarchy is authored with Bevy Scene Notation. The crate provides
//! presentation primitives and small presentation-only behaviours; it does not
//! own game state or game navigation.

mod display;
mod drawing;
mod dusk;
mod form;
mod item_drag;
mod layout;
mod markup;
mod navigation;
mod notifications;
mod reference;
mod rich_text;
mod strings;
mod theme;
mod widgets;

pub use display::{set_display, show_node};
pub use drawing::{Drawing, DrawnIcon, load_drawings};
pub use dusk::{control_theme, heading, narrow_font};
pub use form::{
    CarbonDropdown, CarbonDropdownChanged, CarbonTextChanged, CarbonTextField, OpenDropdown,
    dropdown, text_field,
};
pub use item_drag::{CarbonDragItem, CarbonDropTarget, CarbonItemDrag, CarbonItemDropped};
pub use layout::{
    CarbonWindow, WindowCloseRequested, WindowSize, WindowSpec, overlay_backdrop, window,
    window_actions, window_columns, window_columns_scrolling, window_columns_with, window_section,
    window_single_column, window_split, window_summary,
};
pub use markup::{
    CarbonReferenceIndex, GateKind, Markup, MarkupContext, MarkupNode, MarkupReferences, Tone,
    intern_label, link_id,
};
pub use navigation::{
    CarbonNavigation, FocusOnHover, KeepsArrows, PageTab, ScrollWindow, TurnPage,
};
pub use notifications::{CarbonToast, notification_stack, notification_toast};
pub use reference::{
    CarbonGlossary, CarbonReference, CarbonReferenceCard, CarbonReferenceTrigger, CarbonReveal,
    GlossaryRequested, ReferenceBody, ReferenceDetails, ReferenceDetailsFn, ReferenceSpan,
    ReferenceText, ResolvedReference, UNKNOWN_TITLE_KEY, reference_card, section_header_with_tip,
    tip_marker,
};
pub use rich_text::{
    CarbonInline, CarbonRichLabel, CarbonRichText, CarbonTerm, rich_label, rich_text,
};
pub use strings::{
    CARBON_DEFAULTS, CarbonStrings, CarbonText, CarbonUppercase, StringTable, StringValue,
};
pub use theme::{
    CarbonButtonTone, CarbonHighlight, CarbonPlugin, CarbonSelection, CarbonStatus, CarbonTab,
    CarbonTextTone, CarbonTheme,
};
pub use widgets::{
    BUTTON_HEIGHT, CARBON_ICONS, CarbonIcon, CarbonItemGrid, Chooser, ITEM_GRID_MIN_CELL, MenuItem,
    PAPER_DOLL_SLOT_SIZE, action_button, badge, chooser, chooser_row, equipment_slot, eyebrow_text,
    fitting_columns, gear_slot, item_art_card, item_art_slot, item_art_tile, item_grid,
    item_grid_cell, item_grid_tile, item_icon_card, item_tile, item_tile_optional, key_badge,
    key_hint, key_hint_with, menu_item, muted_text, page_header, page_title, panel, paper_doll,
    paper_doll_slot, paper_doll_slot_with, reference_term, resource_cell, resource_grid,
    resource_trade_cell, root, screen_tab, screen_tabs, section_header, stat_bar, tile_grid,
    tile_with_actions,
};
