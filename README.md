# Mrow

A small driving game in Rust and Bevy 0.20: an endless procedural landscape of
hills, forests, mountains, and sea, and a raycast-suspension car to drive
across it.

Built as an experiment in agentic coding, following the structure of
delta-slayers. Cars are CC0 models from mint.gg, trees are generated with
EZ-Tree, rocks are Poly Haven scans, and the sounds are CC0 recordings
(Freesound, the Free Firearm Sound Library, Kenney). See the `CREDITS.md`
files under `assets/` and the build scripts in `tools/`.

## Running

```sh
cargo run
```

## Controls

Defaults; everything except `Esc` and left click can be rebound in
Settings → Keybinds.

- `W` / `Up` — accelerate
- `S` / `Down` — brake, then reverse
- `A` `D` / `Left` `Right` — steer
- `Space` — handbrake
- `R` — reset the car onto its wheels
- `C` — change camera (chase, far chase, hood)
- Hold middle mouse — look around
- `P` — pause
- `Esc` — game menu (save, load, settings), or close a window

## Source layout

See [DESIGN.md](DESIGN.md). Crates by layer: `mrow-core` ← `mrow-ui` /
`mrow-gameplay` ← `mrow-game-ui` ← the `mrow` binary.

## Tech stack

- [Bevy 0.20](https://bevy.org/), [Avian 0.8](https://github.com/Jondolf/avian) physics,
  [noise](https://crates.io/crates/noise), [Skein](https://bevy-skein.netlify.app/)

## License

MIT. See [LICENSE](LICENSE).
