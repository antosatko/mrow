# Mrow

A small driving game in Rust and Bevy 0.20: an endless procedural landscape of
hills, forests, mountains, and sea, and a raycast-suspension car to drive
across it.

Built as an experiment in agentic coding. Vehicles, turrets, farm machines and
landmarks are modelled by Blender scripts with CC0 textures, trees are
generated with EZ-Tree, rocks are Poly Haven scans, and the sounds are built
from recordings (Sonniss GDC bundles, the Free Firearm Sound Library). Their
licence keeps the sound files out of this repository, so a clone is silent;
the released game has them. See the
`CREDITS.md` files under `assets/` and the build scripts in `tools/`.

## Playing

Get the zip from the [releases](https://github.com/antosatko/mrow/releases),
unpack it and run `Mrow.exe`. It needs 64-bit Windows 10 or 11 and a graphics
card with Vulkan or DirectX 12. On a weaker one, pick a lower preset under
Settings → Graphics. Windows warns about the game because it is not signed:
choose "More info", then "Run anyway".

## Controls

Defaults; everything except `Esc` can be rebound in Settings → Controls.

- `W` / `Up` — accelerate
- `S` / `Down` — brake, then reverse
- `A` `D` / `Left` `Right` — steer
- `Space` — handbrake
- `Left mouse` / `F` — fire
- `Left Shift` / `Q` and `Right mouse` / `G` — front and back utility
- `Tab` / `B` — gun and utilities
- `X` — switch between your guns
- `E` — shop or repair at the place you are in
- `N` — find the way to a place
- `R` — reset the car onto its wheels, or back to the course in a race
- `C` — change camera (chase, far chase, hood)
- Hold middle mouse — look around
- `P` — pause
- `Esc` — game menu (save, load, settings), or close a window

Controllers and steering wheels work too, as an experiment. On a controller:
left stick steers, `RT` / `LT` accelerate and brake, `A` handbrake, right
stick looks, `RB` fires, `LB` aims, `X` / `B` front and back utility, `Y`
shop or repair, `View` gun and utilities, `Menu` game menu. On a wheel: the
rim, the pedals, the right paddle fires and the left one is the handbrake. The
gun aims itself, and the wheel pushes back if its driver allows it. Settings,
Controls has the strength, and switches for pedals or a force that work the
wrong way round.

## Building

SDL is built from source along with the game, which takes CMake and a C
compiler.

```sh
cargo run    # for development
cargo play   # fully optimised
cargo quick  # nearly so, but sooner built
```

To release, set the version in `Cargo.toml`, commit, and push a tag for it
(`v0.1.0`). `.github/workflows/release.yml` then builds the game and leaves a
draft release to try and publish. `cargo dist` and `tools/package.py` make the
same zip on Windows, with the sounds if they are in `assets/audio/`.

On Linux, `cargo dist-windows` replaces `cargo dist`. It needs clang and LLD on
the `PATH` (on Debian and Ubuntu they may sit in `/usr/lib/llvm-<version>/bin`),
and once:

```sh
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
```

The first build downloads Microsoft's C runtime and Windows SDK (over 1 GB);
using them means accepting
[their licence](https://go.microsoft.com/fwlink/?LinkId=2086102).

The build also runs under Steam's Proton, which is a quick way to try it:
`src/app/wine.rs` holds what it does differently there. That is no substitute
for playing it on Windows, where it draws with DirectX 12 rather than Vulkan.

## Source layout

See [DESIGN.md](DESIGN.md). Crates by layer: `mrow-core` ← `mrow-ui` /
`mrow-gameplay` ← `mrow-game-ui` ← the `mrow` binary.

`website/` is the game's website: static files with no build step, so open
`website/index.html`. `tools/blender_website.py` renders its pictures. Keep
`assets/audio/` out of it; its sound is synthesised in `website/js/audio.js`.

## Tech stack

- [Bevy 0.20](https://bevy.org/), [Avian 0.8](https://github.com/Jondolf/avian) physics,
  [noise](https://crates.io/crates/noise), [Skein](https://bevy-skein.netlify.app/)

## License

MIT. See [LICENSE](LICENSE).
