# UI

Ported from the Carbon UI of delta-slayers; `crates/mrow-ui/README.md`
documents the widget library.

- **Look**: see "Visual direction" in the widget library's README. Screens
  outside the drive stand on a picture (`dusk_land` in `screens/window.rs`).
  The HUD has a palette of its own (`hud_look.rs`).
- **Main menu**: Continue (when an autosave exists), Play, Load game,
  Settings, Credits, Exit.
- **Starting a game**: Play opens the mode screen (`screens/modes.rs`), one
  picture card per `GameMode`, and each mode its own setup. Adventure and Zen go to
  the garage (`screens/garage.rs`), which shows only what the mode has, and
  start in a world with a random seed. Race goes to the race screen
  (`screens/races.rs`): the list of challenges, the chosen one's details and
  the custom race's options; races with the player's own car go on to the
  garage ([racing.md](racing.md)). A new mode needs its rules in
  `gameplay/mode.rs`, its strings and where its card leads.
- **Garage**: the car on its stage beside one page at a time (`GaragePage`:
  Car, Gun, Utility, Drive); see [vehicles.md](vehicles.md). In Adventure the
  Car page is the part and paint editor ([car-parts.md](car-parts.md#the-editor)),
  which the vehicle designer shows too.
- **Loading**: the step under way, a bar with the share done, and a tip that
  changes every few seconds. `gameplay/loading.rs` reports both in
  `LoadingProgress`; the steps' shares of the bar follow how long they take,
  and the bar creeps on within a step that has nothing to count.
- **In game**: Escape opens the game menu (Continue, Save, Load, Settings,
  exit to the main menu, which is where the game is quit); Pause opens the pause window; Back closes the
  topmost window. The gun-building key opens and closes the vehicle
  designer ([gun-building.md](gun-building.md)). Every overlay pauses physics. Losing window focus during
  play opens the pause window.
- **Welcome** (first launch only, while pronouns are unset): asks for the
  player's pronouns, then opens the main menu.
- **Settings** (screen and in-game window), in tabs (`SettingsTab`): General
  (language, pronouns, mph, UI scale), Display (window, brightness and colour,
  lens effects), Graphics (presets and what they set, see
  [environment.md](environment.md#graphics-settings)), Audio (master, sounds, music and interface volume), Camera
  (chase distance, follow, press or hold to aim, field of view), Controls (camera sensitivity,
  keybinds). Most rows are a `NumberSetting`, `ToggleSetting` or
  `ChoiceSetting` (`screens/setting_controls.rs`); a new setting is one more
  variant there, its row and its strings. Saved to `settings.txt`, one named
  value per line. The tab shown is kept until the game
  closes. `number_texts_projection` puts any number's text right that is not its
  setting. Pages not shown are hidden as well as out of the layout, so the
  keyboard skips them.
- **Keybinds**: two bindings per `InputAction` and a third for the controller
  or wheel last used, saved to `keybinds.txt`.
  An input drives one action per `ActionContext`; Back is an Interface
  action, so right mouse both closes windows and works the back utility.
  Every mouse button can be bound, Escape cannot; while capturing, a
  left click on a button acts on that button, elsewhere it binds the left
  button.
- **Controllers** (`ui/pad.rs`): their D-pad, confirm, back and menu buttons
  press the arrow keys, Enter and Escape, so whatever works by keyboard works
  by controller. Prompts name the inputs of the device last used
  (`ActivePad`). The right stick scrolls. Previous tab and Next tab
  (Q and E, the shoulder buttons, a wheel's paddles) leaf through a screen's
  tabs (`screens/page_tabs.rs`), with the buttons shown beside them while a
  controller is in use. Whatever a hovered card shows, a focused one shows too
  (`Pointed`). Only typing, such as a save's name, needs a keyboard.
- **Developer console** (Console key, \` or F1 by default): the target
  command-oriented shell is specified in [dev-console.md](dev-console.md). The
  current console is a window with a command log that stays scrolled to its end,
  and a field. Enter sends the line through `ConsoleRequest`; Up and Down recall
  earlier lines.
  `gameplay/console/command.rs` parses it, `gameplay/console.rs` runs it and
  records the outcome in `ConsoleLog` for `ui/console.rs` to word. `help`
  lists the commands; each one's text is `console.commands.<id>`. To add one,
  extend `CommandName`, `Command`, `parse`, and `Game::run`.
  - `tp <target>` goes to the nearest biome, place, river bank, road, or
    run-up to a ramp truck, a rest site or a tunnel, or a railway station;
    `tp <x> <z>` to a point, whose ground is found on a thread of its own, since
    the first height in a new region takes seconds. The car is held there until the chunks around it load.
  - A line started with `&` may finish in the background
    (`gameplay/console/background.rs`). Only `tp <target>` uses this: its
    search runs on its own thread, and if it takes over 100 ms the console
    logs that it is still searching. The drive goes on, and the car is
    teleported when the search ends. After the first 100 ms the search gets
    about 2 ms of work per frame (`console/pace.rs`), checked between rings
    and cells, so it barely competes with the drive. A single town layout
    still runs in one piece. `stop`, or the Stop button that shows under the
    log while a search runs, ends it at its next check. A newer teleport
    stops it too. Other commands ignore the `&`.
  - `seed <number>` starts a new drive in that world (`ChosenSeed`), which
    replaces the autosave like any new drive.
  - `map` exports the terrain around the car on a background thread (see
    [terrain.md](terrain.md#map-export)).
  - `god`, `time` and `enemies` last until the drive ends and are not saved.
    `spawn` and `kill` go through `EnemyOrders`, carried out once the console
    closes, as the drive is paused until then.
- **Journal** (Zen only): the Journal key or the game menu opens the photo
  journal; see [journal.md](journal.md).
- **Saves** (not in races): autosave every minute of driving, as a fight begins and ends (by
  the `Score`; none in between, so "try again" starts before the fight) and on
  leaving the game (`persistence/autosave.rs`), five manual slots with rename and
  delete.
  Lines of a save that cannot be read are left out, and a position or clock
  beyond all reason is reset, so that damage costs only what it hit
  (`parse_save`). A file with no seed or position gives way to its backup; if
  that is no better, it is set aside as `.broken` and a new game starts.
- **Toasts**: `GameNotice` messages worded from `notice.*` strings, each with
  a picture (`ui/notifications.rs`). Rewards are only numbers; sentences are
  for what the player must be told.

Menu screens (every `AppState` but Loading and InGame) update only on window
and keyboard events, plus a 100 ms tick for UI timers (`ui/update_mode.rs`;
16 ms while a controller is connected, as its input wakes nothing), so an idle menu costs almost no CPU. A pending state change asks for a redraw,
so it does not wait for the tick. Anything that animates on a menu screen
must fit that tick or send `RequestRedraw` while it runs.

## Car preview

`gameplay/car/preview.rs` renders the chosen car, with its gun and utilities,
on a stage of its own to an image (`CarPreview`): its own render layer and
camera, which exist only while a screen shows it. `ui/preview.rs` picks the car
(the garage's setup or the drive's) and turns it by drag or by the ← → buttons;
`screens/preview.rs` is the picture.

## Text

Player-facing text lives in `assets/strings/en.json`
([README](../../assets/strings/README.md)). Keep it to what the player needs
at that moment: one idea a sentence, a number instead of a description, help
in at most three short paragraphs. Prefer rich text (`rich_label`): game terms link their
glossary entry (`ui/glossary.rs`), `{good:}` and `{bad:}` mark gains and
costs, `{em:}` the word that matters.
