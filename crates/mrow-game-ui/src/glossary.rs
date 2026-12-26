//! The glossary: the terms strings can link with `[label](id)`, their
//! colours, and what each is related to. Their text is `glossary.<id>` in
//! the strings database. A socket keeps its colour wherever it is named or
//! drawn, so the word in a description and the socket on the tree match.

use mrow_gameplay::{utilities::UtilitySlot, weapons::Socket};
use mrow_ui::{
    CarbonHighlight, CarbonIcon, CarbonInline, CarbonReference, CarbonReferenceIndex,
    CarbonStrings, CarbonTerm, intern_label,
};

const fn entry(
    key: &'static str,
    highlight: CarbonHighlight,
    related: &'static [&'static CarbonReference],
) -> CarbonReference {
    CarbonReference {
        related,
        ..CarbonReference::localized(key, CarbonIcon::Workshop, highlight)
    }
}

static BARREL: CarbonReference = entry(
    "glossary.barrel",
    socket_highlight(Socket::Barrel),
    &[&SOCKET, &ENERGY],
);
static ROUND: CarbonReference = entry(
    "glossary.round",
    socket_highlight(Socket::Round),
    &[&SOCKET, &HIT, &BLAST],
);
static TRAIL: CarbonReference = entry(
    "glossary.trail",
    socket_highlight(Socket::Trail),
    &[&SOCKET, &ROUND],
);
static HIT: CarbonReference = entry(
    "glossary.hit",
    socket_highlight(Socket::Hit),
    &[&SOCKET, &BLAST],
);
static BLAST: CarbonReference = entry(
    "glossary.blast",
    socket_highlight(Socket::Blast),
    &[&SOCKET, &HIT],
);
static SOCKET: CarbonReference = entry(
    "glossary.socket",
    CarbonHighlight::Accent,
    &[&BARREL, &ROUND, &TRAIL, &HIT, &BLAST],
);
static ENERGY: CarbonReference = entry("glossary.energy", CarbonHighlight::Accent, &[&GUNNERY]);
static STASH: CarbonReference = entry("glossary.stash", CarbonHighlight::Accent, &[&SOCKET]);
static SCRAP: CarbonReference = entry("glossary.scrap", CarbonHighlight::Gold, &[&SHOPS]);
static SHOPS: CarbonReference = entry("glossary.shops", CarbonHighlight::Accent, &[&SCRAP]);
static UTILITY: CarbonReference = entry("glossary.utility", CarbonHighlight::Accent, &[&SHOPS]);
static DURABILITY: CarbonReference =
    entry("glossary.durability", CarbonHighlight::Accent, &[&ARMOR]);
static POWER: CarbonReference = entry("glossary.power", CarbonHighlight::Common, &[&TOP_SPEED]);
static TOP_SPEED: CarbonReference = entry("glossary.top-speed", CarbonHighlight::Common, &[&POWER]);
static GRIP: CarbonReference = entry("glossary.grip", CarbonHighlight::Common, &[&HANDLING]);
static HANDLING: CarbonReference = entry("glossary.handling", CarbonHighlight::Common, &[&GRIP]);
static ARMOR: CarbonReference = entry("glossary.armor", CarbonHighlight::Common, &[&DURABILITY]);
static GUNNERY: CarbonReference = entry("glossary.gunnery", CarbonHighlight::Common, &[&ENERGY]);

static ENTRIES: [(&str, &CarbonReference); 18] = [
    ("barrel", &BARREL),
    ("round", &ROUND),
    ("trail", &TRAIL),
    ("hit", &HIT),
    ("blast", &BLAST),
    ("socket", &SOCKET),
    ("energy", &ENERGY),
    ("stash", &STASH),
    ("scrap", &SCRAP),
    ("shops", &SHOPS),
    ("utility", &UTILITY),
    ("durability", &DURABILITY),
    ("power", &POWER),
    ("top-speed", &TOP_SPEED),
    ("grip", &GRIP),
    ("handling", &HANDLING),
    ("armor", &ARMOR),
    ("gunnery", &GUNNERY),
];

/// Every term by id, for `CarbonReferenceIndex`.
pub(crate) fn index() -> CarbonReferenceIndex {
    CarbonReferenceIndex {
        entries: ENTRIES.into_iter().collect(),
    }
}

/// The colour a socket has everywhere.
pub(crate) const fn socket_highlight(socket: Socket) -> CarbonHighlight {
    match socket {
        Socket::Barrel => CarbonHighlight::Stone,
        Socket::Round => CarbonHighlight::Gold,
        Socket::Trail => CarbonHighlight::Uncommon,
        Socket::Hit => CarbonHighlight::Wood,
        Socket::Blast => CarbonHighlight::Epic,
    }
}

const fn socket_entry(socket: Socket) -> &'static CarbonReference {
    match socket {
        Socket::Barrel => &BARREL,
        Socket::Round => &ROUND,
        Socket::Trail => &TRAIL,
        Socket::Hit => &HIT,
        Socket::Blast => &BLAST,
    }
}

pub(crate) fn socket_name(strings: &CarbonStrings, socket: Socket) -> String {
    strings.text(&format!("gun_building.socket.{}", socket.key()))
}

pub(crate) const fn slot_label(slot: UtilitySlot) -> &'static str {
    match slot {
        UtilitySlot::Front => "utility_kind.front",
        UtilitySlot::Side => "utility_kind.side",
        UtilitySlot::Back => "utility_kind.back",
    }
}

/// A socket's name in its colour, opening its card.
pub(crate) fn socket_term(strings: &CarbonStrings, socket: Socket) -> CarbonInline {
    let entry = socket_entry(socket);
    CarbonInline::Term(CarbonTerm {
        label: intern_label(&socket_name(strings, socket)),
        icon: None,
        highlight: entry.highlight,
        reference: Some(entry),
    })
}
