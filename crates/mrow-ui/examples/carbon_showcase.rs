//! Carbon component catalogue. Run from the workspace root:
//!
//!     cargo run -p mrow-ui --example carbon_showcase
//!
//! Four tabs show the current widgets with working interactions:
//! - Inventory: the paper doll over a portrait, resource cells with hover
//!   cards and placeholders, selectable item tiles, stat bars, and badges.
//! - Trade: balance and prices as rich text with the coin term, compact
//!   resource trade cells, and item art tiles; buying updates the balance.
//! - Reference: a reading panel whose terms open the shared reference card,
//!   with nested entries (links, Related, Back), tip markers, and headings with
//!   tips. Hover a term for 600 ms, or click it to pin the card.
//! - Windows & toasts: a draggable window with help and Close, and toasts of
//!   each status that hold while hovered and dismiss on click.
//!
//! Cursors follow each element's action (pointer, help, grab and grabbing).
//! Showcase state lives in example-only components; the game drives the same
//! widgets from its own models.

use bevy::{
    asset::AssetPlugin,
    feathers::{FeathersPlugins, dark_theme::create_dark_theme, theme::UiTheme},
    picking::events::PointerClick,
    prelude::*,
    ui_widgets::Activate,
};
use mrow_ui::{
    CarbonButtonTone, CarbonHighlight, CarbonIcon, CarbonInline, CarbonPlugin, CarbonReference,
    CarbonReferenceTrigger, CarbonRichText, CarbonSelection, CarbonStatus, CarbonTab, CarbonTerm,
    CarbonTextTone, CarbonTheme, CarbonToast, ReferenceBody,
    ReferenceSpan::{Link, Text as T},
    WindowCloseRequested, WindowSize, WindowSpec, action_button, badge, eyebrow_text,
    item_art_card, item_tile_optional, key_hint, muted_text, notification_stack,
    notification_toast, page_header, panel, paper_doll, paper_doll_slot, reference_card,
    reference_term, resource_cell, resource_grid, resource_trade_cell, rich_text, root, screen_tab,
    screen_tabs, section_header, section_header_with_tip, stat_bar, tile_grid, tile_with_actions,
    tip_marker, window,
};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Carbon UI Showcase".into(),
                        resolution: (1360, 900).into(),
                        ..default()
                    }),
                    ..default()
                })
                // The showcase uses the game's assets (icon atlas, portrait,
                // item art), two levels above this crate.
                .set(AssetPlugin {
                    file_path: "../../assets".into(),
                    ..default()
                }),
        )
        .add_plugins(FeathersPlugins)
        .insert_resource(UiTheme(create_dark_theme()))
        .add_plugins(CarbonPlugin)
        .init_resource::<Wallet>()
        .add_systems(Startup, scene.spawn())
        .run();
}

fn scene() -> impl SceneList {
    bsn_list! {
        Camera2d
        --
        @showcase()
        --
        @demo_window()
        --
        @demo_toasts()
        --
        @reference_card()
    }
}

// ---------------------------------------------------------------------------
// Reference entries. Statics may link to each other in cycles.

static GOLD: CarbonReference = CarbonReference {
    title: "Gold",
    category: "Resource / Currency",
    icon: CarbonIcon::Coin,
    highlight: CarbonHighlight::Gold,
    body: ReferenceBody::Paragraphs(&[&[
        T("Coins the merchant takes for every trade. Sell "),
        Link("wood", &WOOD),
        T(" or "),
        Link("stone", &STONE),
        T(" to earn more."),
    ]]),
    facts_title: "Resource record",
    facts: &[("Weight", "100 coins per unit"), ("Used for", "Trading")],
    related: &[&WOOD, &STONE],
    requires: None,
    details: None,
};

static WOOD: CarbonReference = CarbonReference {
    title: "Wood",
    category: "Resource / Material",
    icon: CarbonIcon::Wood,
    highlight: CarbonHighlight::Wood,
    body: ReferenceBody::Paragraphs(&[&[
        T("Common building material. The merchant pays "),
        Link("gold", &GOLD),
        T(" for it."),
    ]]),
    facts_title: "Resource record",
    facts: &[("Weight", "1 unit each")],
    related: &[&STONE, &GOLD],
    requires: None,
    details: None,
};

static STONE: CarbonReference = CarbonReference {
    title: "Stone",
    category: "Resource / Material",
    icon: CarbonIcon::Stone,
    highlight: CarbonHighlight::Stone,
    body: ReferenceBody::Paragraphs(&[&[
        T("Sturdy building material, heavier than "),
        Link("wood", &WOOD),
        T("."),
    ]]),
    facts_title: "Resource record",
    facts: &[("Weight", "1.5 units each")],
    related: &[&WOOD, &GOLD],
    requires: None,
    details: None,
};

static BRINE_WIGHT: CarbonReference = CarbonReference {
    title: "Brine-wight",
    category: "Local folklore / Unconfirmed",
    icon: CarbonIcon::Skull,
    highlight: CarbonHighlight::Accent,
    body: ReferenceBody::Paragraphs(&[
        &[
            T(
                "A coastal name for something believed to return from the water. Accounts disagree about whether it describes a ",
            ),
            Link("wight", &WIGHT),
            T(", a condition of the "),
            Link("watercourse", &WATERCOURSE),
            T(", or an old debt given a shape."),
        ],
        &[T(
            "The name appears in two apprentice statements. Neither is detailed enough to establish what was encountered.",
        )],
    ]),
    facts_title: "Field record",
    facts: &[
        ("Reports", "2"),
        ("Classification", "Disputed"),
        ("Threat", "Unknown"),
    ],
    related: &[&WIGHT, &BRINE, &WATERCOURSE],
    requires: None,
    details: None,
};

static WIGHT: CarbonReference = CarbonReference {
    title: "Wight",
    category: "Bestiary term / Classification",
    icon: CarbonIcon::Skull,
    highlight: CarbonHighlight::Accent,
    body: ReferenceBody::Paragraphs(&[
        &[T(
            "A term for a person or creature believed to persist after death. It names a broad category, not a particular being.",
        )],
        &[
            T("The word alone does not establish whether a "),
            Link("brine-wight", &BRINE_WIGHT),
            T(" is undead, or even a creature."),
        ],
    ]),
    facts_title: "Known properties",
    facts: &[
        ("Origin", "Death or burial rites"),
        ("Weakness", "Not established"),
    ],
    related: &[&BRINE, &BRINE_WIGHT],
    requires: None,
    details: None,
};

static BRINE: CarbonReference = CarbonReference {
    title: "Brine",
    category: "Material / Water",
    icon: CarbonIcon::Flask,
    highlight: CarbonHighlight::Accent,
    body: ReferenceBody::Paragraphs(&[&[
        T("Water with a high concentration of salt. The old "),
        Link("watercourse", &WATERCOURSE),
        T(" is fresh on most maps, though the miller's notes mention a taste of salt."),
    ]]),
    facts_title: "Reference",
    facts: &[
        ("Composition", "Salt water"),
        ("Mill sample", "Not collected"),
    ],
    related: &[&WATERCOURSE, &BRINE_WIGHT],
    requires: None,
    details: None,
};

static WATERCOURSE: CarbonReference = CarbonReference {
    title: "West watercourse",
    category: "Location / Greybridge",
    icon: CarbonIcon::Map,
    highlight: CarbonHighlight::Accent,
    body: ReferenceBody::Paragraphs(&[&[
        T("An older channel beneath the west foundation of the mill. The miller's reference to "),
        Link("brine", &BRINE),
        T(" has not been confirmed."),
    ]]),
    facts_title: "Survey notes",
    facts: &[
        ("Known entrance", "Not established"),
        ("Current flow", "Unsurveyed"),
    ],
    related: &[&BRINE, &BRINE_WIGHT],
    requires: None,
    details: None,
};

fn term(label: &'static str, entry: &'static CarbonReference) -> CarbonInline {
    CarbonInline::Term(CarbonTerm {
        label,
        icon: None,
        highlight: entry.highlight,
        reference: Some(entry),
    })
}

fn coin() -> CarbonInline {
    CarbonInline::Term(CarbonTerm {
        label: "Gold",
        icon: Some(CarbonIcon::Coin),
        highlight: CarbonHighlight::Gold,
        reference: Some(&GOLD),
    })
}

/// "`amount` ⦿`suffix`"
fn gold_line(amount: u32, suffix: &str) -> CarbonRichText {
    CarbonRichText(vec![
        CarbonInline::text(format!("{amount} ")),
        coin(),
        CarbonInline::text(suffix.to_owned()),
    ])
}

// ---------------------------------------------------------------------------
// Page shell and tabs.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ShowcasePage {
    #[default]
    Inventory,
    Trade,
    Reference,
    Windows,
}

#[derive(Component, Default, Clone, Copy)]
struct ShowcaseTab(ShowcasePage);

#[derive(Component, Default, Clone, Copy)]
struct ShowcaseContent(ShowcasePage);

fn showcase() -> impl Scene {
    bsn! {
        @root()
        Children [
            Node {
                width: percent(100),
                height: percent(100),
                min_width: px(0),
                min_height: px(0),
                max_width: px(1440),
                flex_grow: 1.0,
                padding: UiRect::axes(px(24), px(20)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: px(13),
                overflow: Overflow::scroll_y(),
            }
            Children [
                @page_header(
                    "Carbon showcase",
                    "Carbon showcase",
                    "Each tab demonstrates a group of Carbon widgets with working interactions. Hover highlighted terms and \"?\" markers for reference cards."
                )
                --
                @screen_tabs()
                Children [
                    @showcase_tab("Inventory", ShowcasePage::Inventory, true)
                    --
                    @showcase_tab("Trade", ShowcasePage::Trade, false)
                    --
                    @showcase_tab("Reference cards", ShowcasePage::Reference, false)
                    --
                    @showcase_tab("Windows & toasts", ShowcasePage::Windows, false)
                ]
                --
                @inventory_page()
                --
                @trade_page()
                --
                @reference_page()
                --
                @windows_page()
            ]
        ]
    }
}

fn showcase_tab(label: &'static str, page: ShowcasePage, selected: bool) -> impl Scene {
    bsn! {
        @screen_tab(label, selected)
        ShowcaseTab(page)
        on(move |_activate: On<Activate>,
            mut tabs: Query<(&ShowcaseTab, &mut CarbonTab)>,
            mut contents: Query<(&ShowcaseContent, &mut Node)>| {
            for (tab_page, mut tab) in &mut tabs {
                tab.selected = tab_page.0 == page;
            }
            for (content_page, mut node) in &mut contents {
                node.display = if content_page.0 == page { Display::Flex } else { Display::None };
            }
        })
    }
}

/// A page's content row; hidden unless it is the selected tab.
fn page(page: ShowcasePage) -> impl Scene {
    let display = if page == ShowcasePage::default() {
        Display::Flex
    } else {
        Display::None
    };
    bsn! {
        Node {
            display,
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Start,
            column_gap: px(14),
            row_gap: px(14),
        }
        ShowcaseContent(page)
    }
}

/// A flexible column inside a page.
fn column(basis: f32) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(basis),
            min_width: px(260),
            flex_direction: FlexDirection::Column,
            row_gap: px(13),
        }
    }
}

// ---------------------------------------------------------------------------
// Inventory: paper doll, resources, selectable tiles, stats.

const PORTRAIT_SIZE: Vec2 = Vec2::new(210.0, 372.0);

#[derive(Component, Default, Clone, Copy)]
struct ShowcaseItem(&'static str);

#[derive(Component, Default, Clone, Copy)]
struct SelectionFeedback;

fn inventory_page() -> impl Scene {
    let slots = vec![
        paper_doll_slot("Head", CarbonIcon::Helmet, Vec2::new(118.0, 30.0)),
        paper_doll_slot("Neck", CarbonIcon::Amulet, Vec2::new(116.0, 80.0)),
        paper_doll_slot("Shoulders", CarbonIcon::Pauldrons, Vec2::new(63.0, 110.0)),
        paper_doll_slot("Torso", CarbonIcon::Cuirass, Vec2::new(122.0, 150.0)),
        paper_doll_slot("R Arm", CarbonIcon::GauntletRight, Vec2::new(35.0, 181.0)),
        paper_doll_slot("L Arm", CarbonIcon::GauntletLeft, Vec2::new(185.0, 157.0)),
        paper_doll_slot("Legs", CarbonIcon::Greaves, Vec2::new(114.0, 260.0)),
        paper_doll_slot("Boots", CarbonIcon::Boots, Vec2::new(110.0, 338.0)),
    ];
    let resources: Vec<Box<dyn Scene>> = vec![
        resource(&GOLD, "312"),
        resource(&WOOD, "7"),
        resource(&STONE, "0"),
        resource(&PLACEHOLDER, "-"),
    ];
    bsn! {
        @page(ShowcasePage::Inventory)
        Children [
            Node { width: px(250), flex_shrink: 0.0, flex_direction: FlexDirection::Column }
            Children [
                @panel(percent(100))
                Children [
                    @section_header_with_tip("Character", CarbonReference::tip(
                        "Paper doll",
                        "paper_doll draws a portrait and places square, translucent paper_doll_slots over the body parts they equip."
                    ))
                    --
                    @paper_doll("character/drkorba.png", PORTRAIT_SIZE, Rect::from_corners(Vec2::ZERO, PORTRAIT_SIZE), slots)
                ]
            ]
            --
            @column(520.0)
            Children [
                @panel(percent(100))
                Children [
                    @section_header_with_tip("Resources", CarbonReference::tip(
                        "Resource cells",
                        "resource_cell shows a tinted icon, coloured name, and amount; resource_grid lays cells out in fixed columns. Hover a cell for its reference card. Dimmed cells are placeholders."
                    ))
                    --
                    @resource_grid(4, resources)
                ]
                --
                @panel(percent(100))
                Children [
                    @section_header("Selectable tiles")
                    --
                    @tile_grid(bsn_list! {
                        @showcase_item(CarbonIcon::Sword, "Iron longsword", None, true)
                        --
                        @showcase_item(CarbonIcon::Shield, "Round shield", None, false)
                        --
                        @showcase_item(CarbonIcon::Flask, "Healing draught", Some("3"), false)
                    })
                    --
                    Text("Selected Iron longsword.")
                    SelectionFeedback
                    TextFont { font_size: px(12) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                ]
                --
                @panel(percent(100))
                Children [
                    @section_header("Condition")
                    --
                    @stat_bar("Health", "86 / 100", 0.86, CarbonStatus::Positive)
                    --
                    @stat_bar("Stamina", "62 / 80", 0.775, CarbonStatus::Warning)
                    --
                    @stat_bar("Capacity", "92 / 100", 0.92, CarbonStatus::Danger)
                    --
                    Node { flex_direction: FlexDirection::Row, column_gap: px(8), row_gap: px(6), flex_wrap: FlexWrap::Wrap }
                    Children [
                        @badge("NEUTRAL", CarbonStatus::Neutral)
                        --
                        @badge("POSITIVE", CarbonStatus::Positive)
                        --
                        @badge("WARNING", CarbonStatus::Warning)
                        --
                        @badge("DANGER", CarbonStatus::Danger)
                    ]
                ]
            ]
        ]
    }
}

static PLACEHOLDER: CarbonReference = CarbonReference {
    category: "Placeholder resource",
    icon: CarbonIcon::Anvil,
    highlight: CarbonHighlight::Quiet,
    ..CarbonReference::tip(
        "Iron",
        "A resource planned for later, shown dimmed to preview the layout.",
    )
};

fn resource(entry: &'static CarbonReference, amount: &'static str) -> Box<dyn Scene> {
    let trigger = Some(*entry);
    Box::new(bsn! {
        @resource_cell(entry.icon, entry.title, entry.highlight, bsn! { Text(amount) })
        CarbonReferenceTrigger(trigger)
    })
}

fn showcase_item(
    icon: CarbonIcon,
    title: &'static str,
    quantity: Option<&'static str>,
    selected: bool,
) -> impl Scene {
    bsn! {
        @item_tile_optional(icon, title, quantity, selected)
        ShowcaseItem(title)
        on(move |_activate: On<Activate>,
            mut items: Query<(&ShowcaseItem, &mut CarbonSelection)>,
            mut feedback: Query<&mut Text, With<SelectionFeedback>>| {
            for (item, mut selection) in &mut items {
                selection.selected = item.0 == title;
            }
            for mut text in &mut feedback {
                text.0 = format!("Selected {title}.");
            }
        })
    }
}

// ---------------------------------------------------------------------------
// Trade: rich-text prices, compact trade cells, item art tiles.

#[derive(Resource)]
struct Wallet(u32);

impl Default for Wallet {
    fn default() -> Self {
        Self(40)
    }
}

#[derive(Component, Default, Clone, Copy)]
struct BalanceText;

#[derive(Component, Default, Clone, Copy)]
struct TradeFeedback;

fn trade_page() -> impl Scene {
    let resources: Vec<Box<dyn Scene>> = vec![
        trade_resource(&WOOD, 2, "Buy", CarbonButtonTone::Primary),
        trade_resource(&STONE, 3, "Buy", CarbonButtonTone::Primary),
        trade_resource(&WOOD, 1, "Sell", CarbonButtonTone::Secondary),
        trade_resource(&STONE, 2, "Sell", CarbonButtonTone::Secondary),
    ];
    let items = vec![
        trade_item("items/lahvicka.png", "Flask", 15),
        trade_item("items/bolaso.png", "Bolas", 35),
        trade_item("items/sekacek.png", "Cleaver", 40),
    ];
    bsn! {
        @page(ShowcasePage::Trade)
        Children [
            @column(600.0)
            Children [
                @panel(percent(100))
                Children [
                    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(12) }
                    Children [
                        @eyebrow_text("BALANCE")
                        --
                        @rich_text(2, 20.0, CarbonTextTone::Ink, gold_line(40, ""))
                        BalanceText
                    ]
                    --
                    @rich_text(16, 12.0, CarbonTextTone::Muted, CarbonRichText(vec![
                        CarbonInline::text("Amounts of "),
                        coin(),
                        CarbonInline::text(" are written as the number and the coin. Buying changes the balance."),
                    ]))
                    --
                    Text("Buy something.")
                    TradeFeedback
                    TextFont { font_size: px(12) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
                ]
                --
                @panel(percent(100))
                Children [
                    @section_header("Resources")
                    --
                    @resource_grid(2, resources)
                    --
                    @eyebrow_text("ITEMS")
                    --
                    @tile_grid(items)
                ]
            ]
        ]
    }
}

fn trade_resource(
    entry: &'static CarbonReference,
    price: u32,
    action: &'static str,
    tone: CarbonButtonTone,
) -> Box<dyn Scene> {
    let trigger = Some(*entry);
    let caption = gold_line(
        price,
        if tone == CarbonButtonTone::Primary {
            ", 20 left"
        } else {
            ", 7 owned"
        },
    );
    let buying = tone == CarbonButtonTone::Primary;
    let name = entry.title;
    Box::new(bsn! {
        @resource_trade_cell(
            entry.icon,
            entry.title,
            entry.highlight,
            trigger,
            rich_text(6, 11.0, CarbonTextTone::Muted, caption),
            bsn_list! {
                @action_button(action, tone)
                on(move |_activate: On<Activate>,
                    mut wallet: ResMut<Wallet>,
                    mut balance: Query<&mut CarbonRichText, With<BalanceText>>,
                    mut feedback: Query<&mut Text, With<TradeFeedback>>| {
                    trade(buying, name, price, &mut wallet, &mut balance, &mut feedback);
                })
            }
        )
    })
}

fn trade_item(art: &'static str, name: &'static str, price: u32) -> Box<dyn Scene> {
    Box::new(tile_with_actions(
        item_art_card(
            art,
            name,
            rich_text(6, 10.0, CarbonTextTone::Quiet, gold_line(price, "")),
        ),
        bsn_list! {
            @action_button("Buy", CarbonButtonTone::Primary)
            on(move |_activate: On<Activate>,
                mut wallet: ResMut<Wallet>,
                mut balance: Query<&mut CarbonRichText, With<BalanceText>>,
                mut feedback: Query<&mut Text, With<TradeFeedback>>| {
                trade(true, name, price, &mut wallet, &mut balance, &mut feedback);
            })
        },
    ))
}

fn trade(
    buying: bool,
    name: &str,
    price: u32,
    wallet: &mut Wallet,
    balance: &mut Query<&mut CarbonRichText, With<BalanceText>>,
    feedback: &mut Query<&mut Text, With<TradeFeedback>>,
) {
    let message = if !buying {
        wallet.0 += price;
        format!("Sold 1 {name} for {price}.")
    } else if wallet.0 >= price {
        wallet.0 -= price;
        format!("Bought 1 {name} for {price}.")
    } else {
        format!("Not enough gold for {name}.")
    };
    for mut line in balance.iter_mut() {
        *line = gold_line(wallet.0, "");
    }
    for mut text in feedback.iter_mut() {
        text.0 = message.clone();
    }
}

// ---------------------------------------------------------------------------
// Reference cards: nested entries, tips, terms.

fn reference_page() -> impl Scene {
    let reading = CarbonRichText(vec![
        CarbonInline::text("The miller reports a "),
        term("brine-wight", &BRINE_WIGHT),
        CarbonInline::text(" seen near the "),
        term("west watercourse", &WATERCOURSE),
        CarbonInline::text(". Apprentices describe the smell of "),
        term("brine", &BRINE),
        CarbonInline::text(" on the mill wheel, and one insists it was a "),
        term("wight", &WIGHT),
        CarbonInline::text(". Payment is offered in "),
        coin(),
        CarbonInline::text("."),
    ]);
    bsn! {
        @page(ShowcasePage::Reference)
        Children [
            @column(560.0)
            Children [
                @panel(percent(100))
                Children [
                    @section_header("Field report")
                    --
                    @rich_text(64, 15.0, CarbonTextTone::Ink, reading)
                    --
                    @muted_text("Hover a highlighted term for 600 ms to open its card, or click to pin it. Links and Related entries inside the card open nested entries; Back or Escape returns one level, Close or a click outside closes it.", 12.0)
                ]
            ]
            --
            @column(360.0)
            Children [
                @panel(percent(100))
                Children [
                    @section_header_with_tip("Tips instead of captions", CarbonReference::tip(
                        "Tip markers",
                        "A small \"?\" beside a label or heading holds what used to be a caption underneath it. Hover it, or click to pin."
                    ))
                    --
                    @tipped_setting("Pan sensitivity", "Middle-mouse drag speed.")
                    --
                    @tipped_setting("Walk speed", "Normal keyboard and click-to-move speed.")
                    --
                    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(6) }
                    Children [
                        Text("Inline reference term:")
                        TextFont { font_size: px(13) }
                        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                        --
                        @reference_term(
                            "tithe",
                            "Tithe",
                            "Guild custom / Payment",
                            "A portion of a harvest or income paid to an institution. In Greybridge the guild collected it in grain."
                        )
                    ]
                ]
            ]
        ]
    }
}

fn tipped_setting(title: &'static str, description: &'static str) -> impl Scene {
    bsn! {
        Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(7) }
        Children [
            Text(title)
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            @tip_marker(CarbonReference::tip(title, description))
        ]
    }
}

// ---------------------------------------------------------------------------
// Windows and toasts.

#[derive(Component, Default, Clone, Copy)]
struct DemoWindow;

#[derive(Component, Default, Clone, Copy)]
struct DemoToast(usize);

#[derive(Component, Default, Clone, Copy)]
struct DemoToastText(usize);

const TOASTS: [(CarbonStatus, &str); 4] = [
    (CarbonStatus::Positive, "Bought 1 Flask."),
    (CarbonStatus::Warning, "Too heavy to pick up Stone."),
    (CarbonStatus::Danger, "Over capacity: you cannot move."),
    (CarbonStatus::Neutral, "Nothing to gather yet."),
];

fn windows_page() -> impl Scene {
    let toast_buttons: Vec<_> = TOASTS
        .iter()
        .enumerate()
        .map(|(index, (_, message))| {
            bsn! {
                @action_button(message, CarbonButtonTone::Secondary)
                on(move |_activate: On<Activate>,
                    mut toasts: Query<(&DemoToast, &mut Visibility, &mut CarbonToast)>,
                    mut texts: Query<(&DemoToastText, &mut Text)>| {
                    show_toast(index, &mut toasts, &mut texts);
                })
            }
        })
        .collect();
    bsn! {
        @page(ShowcasePage::Windows)
        Children [
            @column(420.0)
            Children [
                @panel(percent(100))
                Children [
                    @section_header("Window shell")
                    --
                    @muted_text("Every menu and dialog uses one window: title bar with optional \"?\" help and Close, dragging by the title bar (grab cursor), and a scrolling body.", 12.0)
                    --
                    @action_button("Open window", CarbonButtonTone::Primary)
                    on(|_activate: On<Activate>, mut windows: Query<&mut Visibility, With<DemoWindow>>| {
                        for mut visibility in &mut windows {
                            *visibility = Visibility::Inherited;
                        }
                    })
                ]
            ]
            --
            @column(420.0)
            Children [
                @panel(percent(100))
                Children [
                    @section_header("Toasts")
                    --
                    @muted_text("Toasts stack in the bottom-right corner. Hovering holds one open; clicking dismisses it.", 12.0)
                    --
                    {toast_buttons}
                ]
            ]
        ]
    }
}

fn demo_window() -> impl Scene {
    let spec = WindowSpec::new("Demo window", WindowSize::Compact)
        .with_help(
            "Demo window",
            "Drag the title bar to move the window. Close hides it again.",
        )
        .closable();
    bsn! {
        @window(40, spec, bsn_list! {
            @muted_text("Windows are presentation only: the owner observes WindowCloseRequested and decides what closing means.", 12.0)
            --
            @key_hint("E", "Key hints label in-world prompts")
            --
            @action_button("Primary action", CarbonButtonTone::Primary)
            --
            @action_button("Destructive action", CarbonButtonTone::Danger)
        })
        DemoWindow
        Visibility::Hidden
        on(|close: On<WindowCloseRequested>, mut windows: Query<&mut Visibility, With<DemoWindow>>| {
            if let Ok(mut visibility) = windows.get_mut(close.entity) {
                *visibility = Visibility::Hidden;
            }
        })
    }
}

fn demo_toasts() -> impl Scene {
    let slots: Vec<_> = (0..TOASTS.len())
        .map(|slot| {
            bsn! {
                @notification_toast(bsn! { Text("") DemoToastText(slot) })
                DemoToast(slot)
                on(move |_click: On<PointerClick>, mut toasts: Query<(&DemoToast, &mut Visibility)>| {
                    for (toast, mut visibility) in &mut toasts {
                        if toast.0 == slot {
                            *visibility = Visibility::Hidden;
                        }
                    }
                })
            }
        })
        .collect();
    bsn! { @notification_stack(50, px(16), slots) }
}

fn show_toast(
    index: usize,
    toasts: &mut Query<(&DemoToast, &mut Visibility, &mut CarbonToast)>,
    texts: &mut Query<(&DemoToastText, &mut Text)>,
) {
    let (status, message) = TOASTS[index];
    for (toast, mut visibility, mut carbon) in toasts.iter_mut() {
        if toast.0 == index {
            *visibility = Visibility::Inherited;
            carbon.status = status;
        }
    }
    for (slot, mut text) in texts.iter_mut() {
        if slot.0 == index {
            text.0 = message.to_owned();
        }
    }
}
