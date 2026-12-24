# Weather

`gameplay/weather.rs` owns what the weather is, `gameplay/environment/` how it
looks, and forecast stations tell the player what comes next.

## Schedule (`weather.rs`)

A drive runs through spells of `Clear`, `Cloudy`, `Fog`, `Rain`, and `Storm`,
1.3 to 3.5 minutes each and clear ones twice as long, always starting clear;
about half of a drive is sunny. `spells(seed)` lists them from
the world's start, and `WeatherKind::next` holds what may follow what. The
clock is the time driven (it stops with the physics), so the same world has the same weather until the
player changes it, and a forecast is never wrong. Saves keep `WeatherClock`:
the time, how far the player has heard the forecast, and what forecast
stations changed. The same clock turns the day (`day.rs`): 24 hours take two
real ones. `Weather::today` counts the days, by which gas stations fill up and
raiders come back (`visits.rs`).

`Look` (cloud, gloom, haze, rain, storm, each 0 to 1) eases from one kind to
the next; everything visible reads it rather than the kind. Rain soaks the
ground in seconds and it dries in a minute (`wet`). Wet ground takes a share
of every car's tire grip that depends on the ground kind (`Footing::wet_loss`), except in zen drives.

The console's `weather <kind>` holds one kind (`Weather::forced`) and
`weather auto` lets it change again. Forecasts ignore it. A fight
can bring its own weather (`Weather::haunt`), over all of these while it lasts.

## Drawing (`environment/`)

- `air.rs` dims the sun and raises the sky's light under cloud, so shadows
  soften. It sets `EnvironmentMapLight` directly: Bevy reads the intensity on
  `AtmosphereEnvironmentMapLight` only when it is inserted. It also drives the
  camera's `DistanceFog` and the ground's wetness (`ground.wesl`: darker, with
  puddles on asphalt). `haze_color` is shared by fog, cloud sheet, and rain.
- `clouds.rs` closes the sheet. A skirt and floor under it carry the haze, so
  the far edge of the land meets the sky in one colour. Cloud shadows keep the
  fair-weather pattern.
- `rain.rs` is one mesh of quads that `rain.wesl` wraps around the camera and
  stretches along their motion past it. Near `SNOW_LINE` drops become flakes.
- `lens.rs` adds drops on the lens as a full-screen pass, present only while
  it rains. The idea is from bevy-vfx-bag; the drops are procedural. It
  runs after motion blur and bloom, so they never smear the drops.
- `lightning.rs` strikes around the player in storms, for show only, with
  thunder delayed by distance.

## Forecast stations

`terrain/summits.rs` finds the highest peak in each 1400 m cell and gives most
of the big ones a station: at least 78 m high and 48 m above the land 400 m
around it, which leaves about one cell in six. The height field levels a pad
for it, and it is built like any other site (`SiteKind::Station`,
`places/layout.rs`). A winding track leads up (see [roads.md](roads.md)) and
the guide can lead there; `SiteMap` does not know stations, so
`TerrainHeight::place_at` is the lookup that finds both.

Interact opens `UiLayer::Forecast` (`ui/forecast.rs`,
`ui/screens/forecast.rs`) with the next `FORECAST` spells, also in zen drives.
Its buttons send `SkyRequest`s. An hour moves the time on, never back, and the
sky sweeps after it behind the open window. A weather lasts `CHOSEN` seconds,
ahead of the schedule, the drive's rules and the console, and is part of the
forecast; the schedule then goes on where it would have been.
After that the HUD shows the next change for as long as the forecast reaches.
`tp station` goes to the nearest one.
