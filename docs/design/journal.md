# Photo journal

`gameplay/journal.rs`, `ui/journal.rs`. In Zen (`GameMode::has_journal`) the
player photographs what they come across, and the photo becomes the picture of
its entry in the journal. Nothing counts, scores, pays or runs out: the journal
only shows what was found, and hints at the rest.

## Subjects (`journal/subject.rs`)

`Subject` lists the entries and `Category` the pages. A subject's `key` names
its strings (`journal.subject.<key>.name` and `.hint`), its line in the file
and its picture, so it must not change. To add one, extend both enums' lists,
have `recognise.rs` find it, and write its strings.

## Taking a photo (`journal/shutter.rs`)

`InputAction::TakePhoto` works while no window is open, also from the free
camera and at the harpoon gun. `Shutter::open` is true for that one frame, and
the HUD and the toasts hide in it (`hud_visibility_projection`), so the window
can be captured as it is, whatever the render scale. The capture arrives a few
frames later. A task then finds the subjects, crops the picture to 16:9, makes
it 480 × 270 and writes it. One photo is under way at a time.

A photo goes into every entry it fills for the first time, and into that of its
main subject, whose picture it replaces, and any whose picture is lost. Other filled entries it shows keep
theirs; else each photo on a rainy day would replace that of the rain. A toast
says what came of it.

## What a photo shows (`journal/recognise.rs`)

It is judged by the camera and the world as they were in that frame, not by its
pixels, off the main thread, as looking at land nobody was near can be slow.

- **Things** (landmarks, places, trains, ships, the lighthouse, waterfalls, the
  low sun and the moon) must be in the frame, not behind land, and within a
  distance of their own that keeps them larger than a speck. Fog and the view distance shorten that distance, as what
  is not drawn cannot be photographed. The height field and the
  columns of the Spires hide things; trees, houses and the Reefs' stacks do not.
- **Areas** (kinds of land, rivers, lakes, towns, the Spires and the Reefs)
  must fill a share of the picture, measured by lines of sight spread over it
  that end where they meet land or water.
- **Weather** needs only to be there, and the camera out of a tunnel.

The main subject is the thing nearest the middle, else the largest area, else
the weather.

## Where it is kept

`journal.txt` in the data folder has the key of each filled entry, and
`journal/<key>.jpg` its picture. Like the race records it belongs to the player
and not to a save: every new drive is a new world and replaces the autosave, so
a journal in the save would begin again with it, and it takes many worlds to
find what is rare. Saves know nothing of it.

An entry whose picture is missing or damaged stays filled, says so, and takes a
new one. Lines that name no subject are left out. The pictures are read in the
background once a Zen drive starts.

## The window (`ui/screens/journal.rs`)

`UiLayer::Journal`, from `InputAction::Journal` or the game menu. A tab per
category, its entries as cards, and the chosen one large with its hint. The
card with focus is the one shown large (`show_focused_entry`), so the arrow
keys are enough to leaf through it.
