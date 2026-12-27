# Driving

## Car physics (`gameplay/car/`)

The car is one Avian dynamic rigid body (a box collider, 1200 kg, lowered
centre of mass) with four raycast wheels; wheels have no colliders. Each fixed
step, `car/physics.rs` casts a ray down from each wheel mount:

- **Suspension**: a spring on compression plus a damper on the contact
  point's vertical velocity (damped to about 0.75 of critical, so the car
  settles after bumps), applied at the mount. The spring force is the
  wheel's load.
- **Drawn wheels** (`car/visual.rs`): each follows its suspension length and
  spin, blended between physics steps like the body. `wheel_tuck` moves them
  inward as they rise past rest, so hard landings keep them behind the wings.
- **Tires** (`tire_forces`): engine force (all-wheel drive, full until close
  to top speed and fading to zero there, so drag and the engine balance at
  about 96% of top speed on the flat), brakes (a braking wheel grips up to 40% harder along its way, of which
  the brake leaves some, like ABS, so the car still steers under hard braking) and rolling resistance (never
  more than stops the wheel in one step), and a lateral force that removes a share of sideways slip
  (`front_grip`, `rear_grip`). The sum is limited to the
  friction circle `load * friction`, scaled down on slopes past about 30°
  to `slope_grip` (`slope_traction`).
- **Handbrake**: locks the rear wheels and takes the engine off all four. A
  locked wheel stops turning and slides: it drags against the way it moves
  with `handbrake_grip` of its friction, so it slows the car and lets the tail
  swing out, but keeps `LOCKED_GUIDE` of it sideways, so it stops straight
  unless steered. A standing car stays put, throttle or not.
- **Standing still**: below 0.4 m/s without throttle, each wheel remembers
  where it stands (`Wheel::hold`), takes up its share of gravity and pulls
  back to that spot, all within its grip. So a stopped car stays put on
  slopes and in currents, until it drives off, is shoved, or the ground is
  too steep or slippery to hold it.
- **Footing** (`terrain/footing.rs`): each ground kind has a grip
  multiplier on that friction limit, a share of it rain takes, and a
  multiplier on rolling resistance. Grass is the reference, asphalt grips
  hardest, and sand, field soil and mud drag hard. Every chunk keeps the
  blended footing every 2 m (`ChunkFooting`, on the chunk's collider
  entity). Each wheel reads it where its ray hits. Anything else the wheel
  hits (bridges, towns, buildings) drives like asphalt.
- **Anti-roll bars**: each wheel's load gains force in proportion to how
  much more it is compressed than its axle partner (`ANTI_ROLL`), which,
  with a low centre of mass and angular damping, keeps the body level.
- **Drag and downforce**: quadratic air drag on the body (no linear
  damping, which would cap the speed well under top speed), and downforce that
  grows with the square of forward speed, pressing the wheels down for more
  grip in fast corners. Upside down in the air there is none, or the car
  would fly on it.
- **Water**: each fixed step, `find_water_line` stores the water's surface
  under every car (`WaterLine`, from `TerrainHeight::water_over`): a
  river, lake, marsh pool or canal over the point, else the sea. Once the
  body dips below it, water drag pulls it toward the water's own speed (a
  river's current carries it along) by a share per second and
  engine force drops, both in proportion to how submerged the body is
  (`submersion`). Beds and the seabed are drivable. Wheels touching ground
  under water (`Wheel::in_water`) leave no skid marks or dust.
- **Skipping** (`car/skim.rs`): with a float ring fitted
  ([utilities.md](utilities.md)), the player's car meeting the sea at over
  55 km/h, where the sea is more than 1.2 m deep, bounces off the surface
  like a thrown pebble: it keeps 97% of its flat speed, hops up by a share
  of it, is turned level along its path, and throws a ring of spray
  (`effects::splash`). It skips until it is too slow, then sinks.

All constants are in `TUNING` in `gameplay/car.rs`.

## Body collisions (`gameplay/car/contacts.rs`)

The body collider is a rounded box, so it slides over ridges rather than
catching on them. A collision hook (`CarContactHooks`) handles floor contacts
(pushing along the car's up axis) while the car is upright. On at least
three wheels with suspension travel left, the suspension carries the car,
so they are dropped as scrapes on bumps. Otherwise (airborne, or a wheel
bottomed out on a hard landing) they act as a frictionless, bounceless bump
stop, so the car keeps its speed. Suspension force is capped at `MAX_LOAD`
times the wheel's share of the car's weight, so landings cannot catapult
it. Front, back, and side hits, and every contact while tipped, collide as
usual, and so does all contact with another car. The car's `CenterOfMass` is
exactly as set (`NoAutoCenterOfMass`).

Cars collide with each other as free bodies: enemies, rivals, wrecks and
parked cars all have a mass, and the solver shares out the momentum. A
parked car (`terrain/parked.rs`) is `Static` until a moving body is a few
physics steps from it (`let_loose`), or a weapon throws it; then it is
`Dynamic`, slides on locked wheels, knocks over props in its way, and is
taken away once 400 m from the player. `crash` sounds each crash by the change
of speed it caused; one with a parked car also costs the player durability.

## Collision layers (`gameplay/layers.rs`)

`Ground` (default: terrain and authored meshes), `Car`, `Prop` (standing
trees and rocks, sensors that detect only the car, and solid railings and
cars other than the player's), and `Debris` (knocked
props, which collide with the ground and each other but never the car or
its wheel rays). Wheel rays hit only `Ground`.

## Controls (`car/input.rs`)

`read_controls` turns actions into `CarControls`. Brake brakes while rolling
forward and reverses below 1 m/s; Accelerate brakes while reversing.
Steering is progressive: the steering input starts moving slowly, so taps make
small corrections, and speeds up to full rate over 0.25 s of holding;
counter-steering is immediate, and releasing recentres quickly. The input
scales the lock, which narrows with speed (`steer_limit`). Reset car puts the car upright above the ground where it is.
All input is ignored while an overlay is open.

**Controllers and wheels** are read through SDL, not Bevy's gilrs, which
`app/mod.rs` turns off. Controllers are Bevy `Gamepad`s made by
`bevy_sdl_gamepad`. Wheels are read straight from SDL's joysticks by
`controls/wheel.rs`; a `Gamepad` SDL also makes of one is ignored. `controls/pad.rs` turns
both into how far each `InputAction` is pressed (`Pads`), so pedals, triggers
and sticks are analogue. Each action has one input on a pad and one on a wheel
(`PadBinds`). The keybinds menu calls all this experimental.

- A pad's stick has a small dead zone, a curve that is finer near the middle,
  and the same speed-dependent lock as the keys. It moves the wheels at a
  limited rate, faster back to the middle to catch a slide. The right stick
  adds to the mouse wherever that turns the view (`ActionInput::look`).
- A steering wheel is passed on as it is: linear, unsmoothed, with no dead
  zone and the full lock at any speed. Holding the brake pedal after stopping
  keeps the car still; pressing it again reverses.
- Which axis is which pedal, and which way it counts, is known per maker and
  system (`wheel::Layout`): Logitech's drivers order the axes differently on
  Windows and Linux. A pedal does nothing until it first moves. Where the
  direction is not known, it is learnt from where the pedal rests; binding a
  pedal in the menu records it, and the Reverse the pedals setting turns all
  of them round.
- A wheel binds only what is in reach with both hands on the rim. Free look,
  the free camera and the console stay with mouse and keyboard, and the gun
  aims itself ([weapons.md](weapons.md#auto-aim-with-a-wheel-weaponsautoaimrs)).

**Force feedback.** `car/feel.rs` works out what the rim does (`WheelForce`)
and `controls/wheel/force.rs` plays it as three endless SDL effects: a push, a
shake and a drag.

- The rim is pulled to where the front of the car is going, not to its
  middle, so in a slide it turns into the countersteer. Cornering adds a pull
  back to straight. The pull grows with speed, fades on slippery ground and
  past the tyres' peak slip, and is gone in the air. The wheel's own
  centring spring is switched off.
- Collisions are told from sudden changes of the car's speed and throw the
  rim; enemy hits do so less. High speed, rough ground, sliding tyres, blasts,
  landings and the gun (`CameraShake`) shake it.
- A controller in use rumbles for the same events, but not for speed or the
  road.
- `feedback` in the settings scales all of it. Whether a positive push turns
  left is SDL's convention and has not been seen on every driver, hence the
  Reverse the wheel's force setting.
- On Linux the kernel's driver must know the wheel: an Xbox G923 works out of
  the box, the PlayStation one needs `new-lg4ff`. On Windows, Logitech's
  G HUB brings the driver.

## Camera (`gameplay/camera.rs`)

Chase, far chase, and hood views (Change camera cycles them). The chase view's
direction comes from the mouse or right stick alone, and the camera is placed from it
around where the car is now: smoothing its position in the world would let it
trail at speed and twist the view. Only its distance, its height over bumps,
and how far the ground lifts it are smoothed, and none of them turns the view.
While driving the cursor is captured and the mouse orbits the view (speed set in Settings); the
wheel zooms. Holding Aim (left Ctrl, V) brings any of the chase views in over
the car's right shoulder, magnifies 1.6 times, slows the mouse to match,
closes the crosshair in and tightens the gun's spread (`STEADY`). The chase view looks a little above the car, so the crosshair
points past it. Looking up lowers the camera only so far (`EYE_LOWEST`);
beyond that the view tilts upward, so the crosshair can aim well above the
horizon. By default only the mouse turns the view; with the camera
follow setting on, it turns with the car's direction of travel and swings
back behind it once the mouse rests for 1.2 s while moving, but holds still
while the player aims or fires. Speed widens the field of view (62° to 80°),
speed and acceleration pull the camera back, and `CameraShake` trauma (hard
landings, knocked props) shakes it. The
camera never goes below the sea surface. Sky, haze, and lighting are in
[environment.md](environment.md). The camera renders with SSAO
(contact shadows under the car and props) and TAA to clean its noise; the
sun's first shadow cascade is tight so the car's shadow stays sharp.

### Hit flashes (`gameplay/camera/flash.rs`, `ui/flash_hud.rs`)

The picture answers a `CarHit` by its cause. Enemy fire lights the side of the
view it came from red (`CarHit::toward`; every side a little when unknown),
knocks and falls darken the view for a moment, and explosions
(`CarHit::blast`) flash once and drain the colour. `HitFlash` holds what is
left of each. A new blow raises it and never adds up, and bright pops keep
`POP_REST` apart, so that steady fire does not strobe. The camera's colour
grading does the dark, bright and grey parts; the HUD draws the edges, jolts
the gauges a little, leaves the lost durability white in its bar for a
moment, and pulses red edges while durability is low. Knocks show in every
mode, also where they do no damage. The `hit_flash` setting scales it all,
down to nothing at 0.

### Free camera (`gameplay/camera/freecam.rs`)

The Freecam action (H) or the console's `freecam` lets the camera fly on its
own; the world runs on and the car rolls without a driver. `ActionInput`
hides the driving actions while it flies and `ActionInput::flying` reads them
for the flight. `TerrainFocus` follows the camera, and `TerrainAnchor` keeps
land under the car. The HUD is hidden meanwhile; the
`show_hud` setting hides it while driving too.

## HUD (`ui/screens/hud.rs`, `ui/hud.rs`)

Pictures rather than words, without panels: parts stand on fades of one dark
violet and share the colours, icons and fades of `ui/hud_look.rs`. Red is kept
for what can wreck the car, amber for what is working or shows the way. Icons
come from `assets/ui/icons/driving-icons.svg`, white with a dark halo and
tinted in code, and are drawn while the game runs
([how](../../crates/mrow-ui/README.md)). The font is Saira Semi
Condensed (`assets/ui/fonts/`), with the interface's for letters it lacks.

- **Bottom middle** (`ui/hud.rs`): speed, durability to its left and energy to
  its right, both emptying away from it, and above them the gun and the
  utilities with a charge line, a stretch per use.
- **Top** (`ui/compass.rs`): the compass shows the full circle as the camera
  sees it, straight ahead in its middle, behind at both ends. Hunting enemies
  are filled, the larger the nearer; raiders unaware of the player are
  outlined (`gameplay/threats.rs`). The guide's goal hangs below it, and never
  gives a distance. Under that a boss's or a siege's bar, and the call
  (`ui/calls.rs`): a picture and a word for a few seconds when danger comes.
- **Corners** (`ui/utility_hud.rs`): cargo with how whole it is and the next
  weather on the left, scrap on the right with the notifications above it.

While nothing goes on, the middle shrinks to the speed and two thin bars, and
the gun and the utilities go (`HudViewModel::busy`); a race always shows them.
The utilities' keys show for the first 25 s of a drive. `ui/weapon_hud.rs` is in
[weapons.md](weapons.md).

## Feedback effects (`gameplay/car/effects.rs`)

Each `Wheel` records its contact point and slide speed (`slip`). Sliding
wheels lay dark skid-mark segments on the ground (capped, oldest recycled);
sliding or fast wheels throw what they run on (dust, sand, snow, spray, tyre
smoke) as particles ([particles.md](particles.md)). Neither appears under
water.

## Praise (`gameplay/praise.rs`)

Now and then a feat (a jump of 1 s or more that lands upright, a drift of
1.8 s, holding near top speed, every 5 km, or knocking over 4 props within
8 s) sends `GameNotice::Praise`, shown as a positive toast calling the
player a good boy, girl, or person by their pronouns. A 40 s cooldown keeps
it occasional (distance milestones ignore it). Praise is a surprise: no
menu, setting, or hint mentions it.
