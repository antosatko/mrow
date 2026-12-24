# Roads

## Network (`gameplay/terrain/roads/`, `gameplay/bridges.rs`)

Two sites are joined by a road when they are under 1.5 km apart and no
third site is nearer to both (a relative neighbourhood graph), so roads
branch between places instead of criss-crossing, and each road is decided
from the sites near it alone. `route.rs` runs A* on a 16 m grid in a box
around the pair: grades cost more the steeper they are, the sea, ground
within 35 m of a lake, and other places' pads are off limits, river banks
cost extra, and each river crossing costs as much as a long detour, so
roads cross rarely and straight across. The search tracks the heading:
a road turns at most 45 degrees per step with two straight steps between
turns, so hairpins sweep about 40 m wide, and each turn costs 90 m of road
in the open but 12 m in forest, so switchbacks stay on wooded hillsides,
where the view does not invite speed.

A road runs straight through a place along its local X axis, and the
buildings stand beside it. Roads come in from either side
(`TerrainHeight::entrances`) and meet in the middle; a town's
come in along its main streets, and a station is the top of its climb. A
road is straight until 40 m past the place's edge (10 m where it pays to turn
sooner, `Door::either`) and keeps off the rest of
the place. `scout.rs` first looks roughly for the way between two places, and
`network::facing` turns each place to the ways its roads will set out. Its
roads are shared out over the two sides (`assigned`); using the other costs
as much as a 500 m detour. The turn comes from `TerrainHeight::standing`
sites, before any is turned, so nothing that decides it may ask for
`site_in_region`.

`profile.rs` simplifies and rounds
the route, resamples it every 4 m, averages the ground along it, eases it
onto each pad, limits the grade to 9%, or up to 15% around spots where the
road would otherwise stand more than 3 m above the land, and lifts it over rivers; a bridge
spans the river and its banks to where the ground nears the deck. Where a
road still stands on a bank over 7 m high, `lay` routes it again around that
spot, up to twice, and keeps the lowest. Roads are
cached per pair of sites and their segments indexed per 64 m cell. Near
each end a road follows any road from the same site with a lower key that
runs within 25 m of it, as that road finally runs (`trunk.rs`), up to the
last place they meet (straying up to 120 m in between, unless the trunk is
a detour), taking its points exactly and then
easing onto its own course, so roads leaving a place together share a
trunk and fork. A fork that would start just short of a river takes the
trunk's bridge and forks on the far bank, and a road that crosses a river
within 40 m of where such a road crosses it eases onto that road's bridge
and back off (`share_crossings`), so roads never build two bridges side by
side. A road forks at least 110 m before the
place it leads to, so it comes in along its own driveway. A join that would
make a road jump more than 16 m between points, double back or end elsewhere
is abandoned and the road keeps its own course.

Roads between places that touch further out, where they share no trunk, are
brought together by `junctions.rs`: it finds, per 256 m square, where two lie
at different heights, and eases both within 36 to 96 m to the middle of the
two (or to the one on a bridge), along the slope they share. The change
depends only on where a point lies, so roads on one trunk still agree.

A bridge reaches out until the ground is within 0.6 m of its deck, so
its ends meet raised road, but at most 20 m from the water; past that a
raised road is an embankment. The lift onto a bridge rounds over its top
on a 400 m vertical curve before the 9% grade, so a fast car is not
thrown off the crest.

The height field shapes the ground to the nearest road after the start
area and before site pads (`RoadSample::shape`): the 7 m surface and its
shoulders lie at the road's height, uphill ground is cut back in a steep
wall roughened into rock ledges, and dips are filled with 39° embankments,
none of which spill into the water beyond the shoulder (the road itself
always stands, even beside a river channel). The surface is the asphalt
ground kind with gravel shoulders, and props keep off it. `bridges.rs`
builds each bridge (deck, rails, stone abutments into each bank, piers;
planks for roads, stone and cobbles in towns, textured at real size by
`bridges/shape.rs`)
when the chunk under its middle loads. The console's `tp road` goes
to the nearest road, and map exports draw roads and list them.

## Tunnels (`terrain/roads/tunnels.rs`, `terrain/openings.rs`, `gameplay/tunnels.rs`)

A cut becomes a tunnel only where the hill stands at least 7.4 m over the
road for 48 m or more and 10 m somewhere; every lesser cut stays open. None is
bored in water, in a town, on a place's levelled ground (the tunnel starts
past it) or within 45 m of a road that does not run along it: a tunnel that
comes nearer is shortened, so forks and crossings stay in the open. Links
are bored like the roads between places. `RoadPoint::tunnel` is the distance past the
nearest portal, negative on the run-up, where ramp trucks, rest sites,
junctions and tracks keep away and the cut widens to the tunnel's width.

The tube is 13 m wide inside, against 10 m between the walls of an open cut,
to make up for the shorter view. The ground over it is the natural hill:
`RoadSample::among` finds no road there. `Openings` leaves the cells in a
portal out of the ground's collider and of every level of detail, which
keeps the finest cells around them. The headwall is deep enough to cover the
edges of that hole, and as high as the hill behind it. A tunnel stands while
the chunk under its middle or either portal is loaded, and is meshed in
pieces that fade by themselves, so a hole never shows without its portal.

Since the land's height over a tunnel is the hill's, anything that may be
inside asks `TerrainHeight::floor` with its own height instead. The camera is
held inside the walls and vault (`camera.rs`, `in_tunnel`), and rain is
hidden. The sky's light is shut out by occlusion in the lining's second UV,
so the lamps' point lights light the car and the road alike. `tp tunnel`
puts the car 60 m short of the nearest one, facing it.

## Links (`terrain/roads/links.rs`)

Every way out of a town that no road above uses gets a link, searched
with the same A* (`route::search`) up to 1.3 km from the town's centre. It
ends at a free side of a place nearby, best of all one that only one road
reaches, or in a level junction on another road, which closes a loop. A place
whose roads all come in on one side gets a link out of the other, which loops
around to a road within about 500 m, so nearly every place is a way through;
on a headland there may be no room. A link that would circle on itself or run along a
high bank is left out. A link never crosses a road and stays on
land nearer its own town (or place) than any other. Links depend on the roads
between places, those of places on those of towns, and climbs may meet any of
them, never the other way round. `RoadMap::links` caches them; they are not
in `RoadMap::road`, so code that walks the network (`way.rs`) asks for both.

## Mountain tracks (`terrain/roads/climb.rs`)

Every forecast station gets a rough track (`RoadMap::climb`, cached per summit
cell, routed when first needed). A hybrid A* over position and heading goes
from the station down to a road within 800 m, in 12 m arcs of a few fixed
radii down to 18 m hairpins, keeping near the land at no more than 9.5% (5% in
hairpins). `Limits` loosen in steps where there is no such way. About 70% of
climbs are kept to one face of the mountain, where they stack up in
switchbacks; the rest wind around the summit. A climb whose legs would crowd
each other is dropped; if nothing fits, that station has no track.

`settle` then lays the track on the lowest land under its width, at most about
15% steep, so it is dug into the slope and does not stand on a bank, except
to meet its road in a level junction. `RoadPoint::track` (1 on a track, easing
to 0 at the junction) makes `RoadSample::shape` lean it with the land, roughen
it and press in two wheel ruts, with softer cut banks, and makes the ground
packed earth, stones and tufts of grass with frayed edges and patchy snow
instead of asphalt. Only hairpins get a railing, and there are no ramp trucks.

Stacked legs lie close, so `RoadSample` carries bounds from every road near:
one leg's cut or embankment runs up to the next leg's shoulder and never over
it. `tp climb` goes to the foot of the nearest track, facing up.

## Ramp trucks (`gameplay/terrain/roads/ramps.rs`, `gameplay/ramp_trucks.rs`)

About half the roads that have a long straight, gentle stretch (240 m
within 1.5 m of its chord, under 6%, 160 m clear of either end) get a ramp
truck there, picked by a hash of the road so it is always the same: about
one per 5 km² of land. It stands on the right-hand shoulder facing a
random way along the road. Its ramp starts flush with the road and rises
over 16 m to a 4.4 m lip as `(e^(2.6 t) - 1) / (e^2.6 - 1)`, from about 3°
to about 38°, onto a flatbed trailer, ending over the cab
(`props/semi-truck.glb`, or a box without it). The ramp's trimesh collider
comes from that curve; `props/ramp-truck.glb` draws ramp and trailer to the
same measures, and plain shapes stand in without it. Trucks are built with the chunk
under the ramp's foot, like bridges. The collider's foot is sunk into the
road so that wheels meet no ledge; what is drawn is raised to lie on the ground
(`trim_ramps`). Weapons, or a hard crash into the cab or trailer, break the
truck to pieces; the ramp itself never gives way to a car. `tp ramp` puts the car 120 m short of
the nearest one, lined up with it.

## Rest sites (`terrain/roads/rests.rs`)

Some roads between places get one rest site, on a straight and nearly level
stretch away from farmland, towns, and water. The road's highest such spots
are judged by how far the land on each side lies below them, less for
forest; the best is taken, nearly always where the view is fine and now and
then otherwise. `RoadPoint::rest` says how much of the lay-by lies on which
side, as `canal` does (`strip.rs` finds either), and `LayBy` levels and paves
the ground. `places.rs` builds the bays, shelter, and sign;
`furnishings.rs` the tables, trees, and fence at the edge. Railings, ramp
trucks, and junctions keep off. `tp rest` puts the car 40 m short of the
nearest.

## Railings (`terrain/roads/railings.rs`, `gameplay/railings.rs`)

A railing stands on the outside of a bend sharper than 10 degrees over
40 m, plus 1 degree per 1% of grade, and on 80% of the stretches raised
2 m or more over the land beside them, on that side. A side the road is cut
into never gets one, nor do bridges (they have rails), driveways, forks and
ramp trucks; it breaks off where the road's edge jumps at a kink, and
anything shorter than 36 m is left out. The map export draws
them yellow.

Each 4 m length is a standing prop (`PropKind::Rail`), so weapons, blasts
and enemy cars knock it away like a tree. Against the player's car it is
solid: `CarContactHooks` lets the physics hold and slide the car along it
until the car's momentum into the face it meets passes `BREAKING`, then marks
it `Broken` and drops the contact, so the crash costs the set share of speed
and few points of durability instead of a dead stop. The face matters: past a
gap the car meets the end of the next length nearly head-on. While it is going
through (`RailCrash`) the lengths beside the gap give way to much less
(`TORN`), and one the car lies on is crushed.
