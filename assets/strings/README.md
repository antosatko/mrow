# Strings

All player-facing text lives here, one JSON file per language. `en.json` is English, the base language; other files are
translations.

| File | Purpose |
| --- | --- |
| `en.json` | English. Compiled into the game: edit it and rebuild. Every key must exist here. |
| `<id>.json` | A translation, read at startup. `id` is the language id (`de` is German). Keys it lacks fall back to English. |
| `sources/<id>.json` | The English each translated string was translated from, kept by `tools/strings_diff.py` to find strings whose English changed. Not read by the game. |
| `strings.schema.json` | JSON schema, for validation and completion in editors. |

## File format

```json
{
  "$schema": "./strings.schema.json",
  "$language": "English",
  "notice": {
    "sold": "Sold 1 {good} for {price} {gold}."
  },
  "glossary": {
    "wood": {
      "title": "Wood",
      "body": [
        "Common building material. Each piece counts toward your [capacity].",
        "Gather it from wood [pickups]."
      ],
      "facts": ["Weight | 1 capacity unit each"]
    }
  }
}
```

- **Keys** are dotted paths through the objects: the example defines
  `notice.sold`, `glossary.wood.title`, `glossary.wood.body` and
  `glossary.wood.facts`. Use lower case, digits, `-` and `_`.
- **Values** are a string, or a list of strings for paragraphs and table rows.
- **`$` keys** are metadata. `$language` is the language's name in itself,
  shown in Settings. `$schema` points editors at the schema.

## Markup

Strings are rich text. Plain text is shown as written; these constructs add
formatting:

| Write | Shows |
| --- | --- |
| `[capacity]` | The word "capacity", highlighted, opening the Capacity term's reference card. The target id is the label in lower case with spaces as `-`, so `[fast travel]` links `fast-travel`. |
| `[the limit](capacity)` | "the limit", linking the term `capacity`. Use this when the label is not the id, such as plurals, other cases, or other languages: `[Tragkraft](capacity)`. |
| `{price}` | An argument the game fills in: a number, or a term such as a resource name or the coin icon. Each string's arguments are listed below. |
| `{good: text}`, `{bad: text}` | A gain in green, a cost in red. |
| `{em: text}` | The word or number that matters, in the brightest text colour. |
| `{censor exceeded-capacity: text}` | `text` drawn as redaction bars, one per word, until the world fact `exceeded-capacity` is known. Links and arguments inside are censored too. |
| `{hide traded-at-shop: text}` | `text` left out until the world fact is known. A paragraph that ends up empty is not shown. |

The single space after `:` is part of the syntax and not shown;
anything else is content. Gates can contain links, arguments and other gates.
To write a literal bracket, double it: `{{`, `}}`, `[[`, `]]`.

Link ids are glossary term keys: `barrel`, `round`, `trail`, `hit`, `blast`,
`socket`, `energy`, `stash`, `scrap`, `shops`, `utility`, `durability`,
`power`, `top-speed`, `grip`, `handling`, `armor`, `gunnery`. A link to a term the
player has not discovered yet shows as plain text.

Fact keys are the world facts in `crates/mrow-gameplay/src/facts.rs`: `visited-shop`,
`visited-guild`, `traded-at-shop`, `gathered-gold`, `gathered-wood`,
`gathered-stone`, `exceeded-capacity`, `entered-wilderness`. The "Reveal all
progress" cheat in Settings shows all gated text.

Malformed markup, such as an unclosed `{` or an unknown gate word, is shown
as written instead of breaking the line, and the tests report it.

### Key names

Never write a key the player can rebind, such as "press E". Write
`{key-<action>}` instead: any string can use it, and it shows the first key
currently bound to that action ("E", "Right mouse"), or "(unbound)". The
action ids are those of `action.*`: `key-interact`, `key-back`,
`key-inventory`, `key-fast-travel`, `key-glossary`, `key-pause`,
`key-save-and-quit`, `key-sprint`, `key-camera-pan`, `key-bulk-ten`,
`key-bulk-hundred`, and `key-move-forward` to `key-move-right`. Escape cannot
be rebound, so name it in words.

```json
"help": "The game is paused. Close this window or press {key-pause} to resume."
```

Small labels drawn in capitals (the "eyebrow" labels above groups, such as
"Resources" in the shop) are written in sentence case; the game draws them in
capitals. Do not write them in capitals yourself.

## Keys in use

Every on-screen text is a key here. The groups:

| Group | Contents |
| --- | --- |
| `carbon.*` | Labels of shared UI parts: Close, Related, Open in glossary, the unknown-term title, the Tip and Screen guide categories. The game has English defaults for these, so they work even if a file lacks them. |
| `menu.*`, `placeholder.*`, `loading.*` | Main menu, the Load Save and Credits screens, and loading-screen captions (one of `loading.caption_1` to `_6` is picked at random). |
| `settings.*`, `keybinds.*` | Settings (in game and from the main menu) and the keybinds menu, including its status messages. |
| `action.*` | Action names in the keybinds menu, by action id (`move-forward`, `glossary`, …). |
| `garage.*` | The garage: its pages, `garage.effect.<stat>` (what a stat's level comes to), guns and vehicles. |
| `preview.*` | The buttons that turn the car's picture. |
| `gun_building.*` | The vehicle designer, including socket names (`gun_building.socket.<socket>`) and what each is for (`gun_building.about.<socket>`). |
| `upgrade.<id>.*` | A gun upgrade's `name` and `description`, by upgrade id (`incendiary`, `belt-feed`, …). |
| `binding.key.*`, `binding.mouse.*` | Names of keys and mouse buttons that are words (`space`, `shift-left`, `right`). Letters, digits and symbols are shown as they are. |
| `binding.pad.*` | Names of the inputs of controllers and steering wheels. |
| `game_menu.*`, `pause.*`, `prompt.*`, `travel.*` | In-game menu, pause window, interaction prompt, fast travel window. |
| `inventory.*`, `gear.*`, `placeholder_resource.*` | Inventory window, equipment slot names (shown on the slot's card), and the dimmed placeholder resources. |

| `item.<kind>.*` | An item's card: `title` (its name everywhere), `body` (description paragraphs), and `effects` (one line each, shown as "Effect: …"). |
| `item.*` | The parts of every item card: `category` (`{rarity}`), `facts_title`, `rarity_label`, `capacity`, `effect` (`{effect}`), `rarity.<rarity>`, `stat.<stat>`. |
| `shop.*`, `guild.*`, `exploration.*` | The shop, guild, and exploration setup windows, and the exploration debug panel. |
| `town.*`, `lumber_camp.*`, `stone_mine.*`, `town_hall.*` | Town services (`town.service.<service>` names them) and the lumber camp, stone mine, and town hall windows. |
| `bundle.*` | The window of a bundle of goods on the ground. |
| `glossary.<term>.*` | Glossary terms (see below); `glossary.window.*` and `glossary.discovered` are the glossary window. Resource names are their glossary titles (`glossary.wood.title`). |
| `notice.*` | Toasts. |

Window help and "?" tips are a pair of keys: a title (often the window's
title key) and a `…help` or `…_tip` text, shown in the reference card.

Glossary terms:

| Keys | Contents |
| --- | --- |
| `glossary.<term>.title`, `.category` | Term name and the line above it |
| `glossary.<term>.body` | Description paragraphs (at most 4) |
| `glossary.<term>.facts_title`, `.facts` | Facts table: a heading and up to 6 rows, written `"Label \| Value"` |

Arguments by key:

| Keys | Arguments |
| --- | --- |
| `notice.bought`, `notice.sold` | `{count}`, `{good}`, `{price}` (the total), `{gold}` |
| `notice.not_enough_gold` | `{good}`, `{price}`, `{gold}` (`{count}` is also passed) |
| `notice.out_of_stock`, `notice.nothing_to_sell` | `{good}` |
| `notice.picked_up`, `notice.pickup_too_heavy` | `{resource}` |
| `notice.repeats` | `{count}` (includes its leading space) |
| `shop.price` | `{price}`, `{gold}` (on trade buttons `{price}` is the signed, coloured amount) |
| `shop.stock_left`, `shop.owned` | `{stock}` or `{owned}`, and `{capacity}` |
| `inventory.capacity_value` | `{used}`, `{max}` |
| `inventory.over_capacity`, `bundle.too_heavy` | `{amount}` |
| `inventory.drop_capacity`, `bundle.weight` | `{capacity}` |
| `prompt.gather` | `{resource}` |
| `prompt.visit` | `{zone}` |
| `town.level` | `{level}`, `{max}` |
| `town.produces` | `{resource}` (plain name), `{seconds}`, `{limit}` |
| `town.guild_bonus` | `{bonus}` (percent) |
| `town.next` | `{effect}` (a `town.produces` or `town.guild_bonus` text) |
| `town.stock` | `{count}`, `{limit}`, `{resource}` |
| `town.cost_part` | `{amount}`, `{resource}` |
| `notice.town_collected` | `{count}`, `{resource}` |
| `notice.town_no_room` | `{resource}` |
| `notice.town_nothing_to_collect`, `notice.town_cannot_afford`, `notice.town_fully_built` | `{service}` |
| `notice.town_invested` | `{service}`, `{level}` |
| `glossary.discovered` | `{count}`, `{total}` |
| `saves.slot` | `{number}` |
| `saves.details` | `{character}`, `{gold}` (a number), `{when}` (one of `saves.just_now`, `…minutes_ago`, `…hours_ago`, `…days_ago`, `…unknown_time`) |
| `saves.minutes_ago`, `saves.hours_ago`, `saves.days_ago` | `{count}` |
| `notice.saved` | `{slot}` |
| `binding.pad.button`, `binding.pad.axis` | `{number}` |
| `garage.points`, `garage.points_spent` | `{left}`, `{budget}` |
| `garage.effect.<stat>` | `{value}`; also `{unit}` (`top-speed`) and `{recharge}` (`energy`) |
| `gun_building.energy`, `…energy_over` | `{energy}`, `{budget}` |
| `gun_building.change`, `…change_over` | `{before}`, `{after}`, `{budget}` |
| `gun_building.about.<socket>` | `{socket}` (its name, in its colour) |
| `shop.scrap` | `{scrap}` |
| `keybinds.waiting`, `keybinds.waiting_pad`, `keybinds.cleared` | `{action}` |
| `keybinds.not_bindable` | `{input}` |
| `keybinds.moved` | `{input}`, `{action}`, `{previous}` |
| `keybinds.swapped` | `{input}`, `{action}`, `{previous}`, `{replacement}` (the key `{previous}` got in exchange) |
| `keybinds.unbound_warning` | `{actions}` (the actions' names, comma-separated) |
| `keybinds.assigned` | `{input}`, `{action}` |
| `exploration.map_summary` | `{tiles}`, `{across}` |
| `exploration.debug_details` | `{seed}`, `{radius}`, `{tiles}`, `{tile_radius}`, `{height}`, `{jump}`, `{frequency}`, `{biome}` |

`{good}` and `{resource}` are highlighted resource or item names, and `{gold}`
is the coin icon. Write gold amounts as the number and `{gold}`, never as the
word "gold". A translation must use the same arguments as English for each
key. When it does not (English changed and the translation has not caught
up), the game skips that string and shows English instead; it also skips keys
English no longer has. `tools/strings_diff.py status` lists both.

## Using strings in code

- Carbon widgets take keys wherever they take a label: `action_button`,
  `section_header`, `muted_text`, `eyebrow_text`, `key_hint`, cells and
  tiles, `WindowSpec::new` and `with_help`, `CarbonReference::tip` and
  `guide`, and the game's `tipped_label`. For example
  `@action_button("menu.new_game", CarbonButtonTone::Secondary)`.
- A `Text` that never changes gets `CarbonText("group.key")`, as in
  `Text("") CarbonText("shop.balance")`.
- Text that a projection system fills reads `CarbonStrings`
  (`strings.text(key)`, `strings.plain(key, &args)`, or `strings.rich(…)` for
  rich text) and runs again when `CarbonStrings` changes, so switching the
  language updates it.
- A key that no file has is shown as written. That is how the Carbon showcase
  example, which has no strings, can pass plain text, and how a missing key
  shows up on screen.

## Translating

English is written first and on its own; translations catch up later. A
missing key falls back to English, so a translation that lags behind still
works. `tools/strings_diff.py` finds and fixes the strings a translation
needs: those it lacks, those whose English changed after they were
translated, and keys English no longer has.

It knows what changed because each translation has a snapshot of the English
it was translated from, `sources/<id>.json`, which the tool keeps up to date.
Commit it with the translation; the game does not read it.

Run the tool from the repository root (`python tools/strings_diff.py --help`
lists everything):

| Command | Does |
| --- | --- |
| `status assets/strings/en.json` | Counts, per translation, the strings missing, changed in English, or excess, and those whose `{arguments}` or gates differ from English. `--check` exits with 1 if any translation needs work. |
| `diff assets/strings/en.json assets/strings/de.json -o de-diff.json` | Writes a diff file with only the strings that need work. Without `-o` it prints it. |
| `apply de-diff.json` | Merges the translations filled in the diff file into `de.json` and records their English in the snapshot. Empty entries are skipped and stay outstanding. A translation whose arguments or gates differ from English is refused unless `--force` is given. |
| `diff … --fix` | Asks for each string at the prompt instead of writing a file, and saves the answers. Enter skips a string; `=` keeps the current translation of a changed one. |
| `diff … --prune`, `apply … --prune` | Also removes keys English no longer has. |
| `compare OLD NEW` | Strings added, removed, or changed between two files of one language, such as English before and after an edit. `git:HEAD:assets/strings/en.json` reads a file from git. |
| `baseline assets/strings/en.json assets/strings/de.json` | Records every string the translation has as translated from current English. For a translation made without the tool, or after reviewing it by hand. |

A diff file lists each string under `strings` with its `status` (`missing`
or `changed`), the `english` text, for a changed string the
`previous_english` and `current_translation`, and an empty `translation` to
fill in (a list for paragraph lists). Keys English no longer has are under
`excess`. The tool rewrites a translation in English's key order and keeps
its line endings.

To update a translation:

1. Run `status` to see what is outstanding.
2. Run `diff` with `-o`, fill in each `translation` (copy
   `current_translation` when it still fits), then `apply` it. Or run
   `diff --fix` and answer at the prompt.
3. Keep keys, argument names, link ids, and fact keys as they are; translate
   link labels, using `[label](id)` where the label is not the id.
4. Run `cargo test`. It checks every translation's markup, link ids, fact
   keys, and arguments, and fails on keys English does not have. It also
   checks that every key the UI code uses exists in English.

To start a new language, write a diff for a file that does not exist yet
(`diff assets/strings/en.json assets/strings/fr.json -o fr-diff.json`), set
its `$language` to the language's own name (`Français`), fill it in, and
`apply` it. Choose the language under Settings > Language; the choice is
saved in `language.txt` in the game's config folder (see
`docs/design/persistence.md`).

## Why not Fluent or another localization library

Libraries such as Fluent (`fluent-bundle`) and `rust-i18n` mainly add plural
and gender selection with locale rules (CLDR), locale-aware number and date
formatting, and bidirectional-text isolation. The game's strings need none of
these yet: counts are either fixed ("1") or a repeat suffix, and numbers are
small integers. Their message syntax also has no notion of game terms, so the
rich-text markup above would still be needed on top. The format leaves room
for plurals: when a string needs them, add a selector to the markup (or move
the affected values to Fluent messages) rather than adopting a library for
everything.

## What is not here yet

Log messages, the save and keybinds files, and the placeholder letters of
redacted text stay in code: players do not read them as text. Numbers are
formatted in code (`1.50`), not per language.

The UI font (Fira Sans) covers Latin with its extensions, Greek, and
Cyrillic; the HUD's own (Saira) only Latin, and Fira Sans stands in there.
A language in another script, such as Chinese, Arabic, or Hindi,
needs a font added to the UI crate first.
