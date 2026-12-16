# City generator demo

A standalone draft for choosing how cities should look. The game has its own
version of the hill town (`docs/design/towns.md`) and does not use this one. Open `index.html` in a browser; there is nothing to install or build.

Move the sliders, then press **Copy settings** to share a look. The address bar
also holds the settings. Double-click a slider to reset it.

## How it works

Each stage is one file, listed in the order it runs:

1. `site.js`: river, sea and hills.
2. `mainroads.js`: cheapest paths join the old town, the villages around it and
   the roads out. They avoid slopes and water and prefer existing roads, so
   routes merge and fork. Ring roads are added last.
3. `districts.js`: how built-up each place is, its kind of district, and the
   two street directions there, spread out from main roads, shores and slopes.
4. `streets.js`: each area between main roads is cut in two along those
   directions, again and again, until blocks reach the district's size. Some
   streets are then closed into dead ends and the rim opened to the fields.
5. `buildings.js`: parks, squares, churches, and buildings along each street.

`graph.js` keeps streets and blocks as one planar graph, so streets never cross
without a junction. `city.js` runs the stages and measures the result. `map.js`,
`view3d.js` and `ui.js` only display it.

## Why this method

- Tracing streets through a direction field (Chen et al. 2008, *Interactive
  Procedural Street Modeling*) bends well with roads and rivers, but on its own
  tends to look like a warped grid. Here the field only steers the cuts.
- Real street networks grow piece by piece without an overall plan, and block
  areas vary enormously (Barthelemy and Flammini 2008, *Modeling urban street
  patterns*). Repeated cutting gives that mix and mostly T-junctions.
- The panel compares each city with measurements of real ones (Boeing 2019,
  *Urban Spatial Order*). Crossroads are 7 to 30% of junctions in the European
  cities listed and 51 to 57% in Chicago and Manhattan.
