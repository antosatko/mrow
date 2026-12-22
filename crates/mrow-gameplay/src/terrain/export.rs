//! The developer console's map export: images of the terrain around a
//! point, one per generation stage, and `info.txt` with the seed, the
//! lakes, rivers, and places there, for inspecting how a spot was made.

use std::{
    collections::HashSet,
    fmt::Write as _,
    path::{Path, PathBuf},
    thread,
};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::{
    Biome, CHUNK_SIZE, Lake, REGION, RIVER_TILE, SiteMap, TerrainHeight, WATER_LEVEL,
    farmland::{Crop, Field},
    height::Stages,
    rivers::Feature,
};

/// Width and height of every image, in pixels.
pub const PIXELS: usize = 512;
/// Smallest and largest side of the exported square, in metres.
pub const SPAN: (f32, f32) = (128.0, 8192.0);

/// What to export and where.
pub struct MapRequest {
    pub seed: u32,
    /// Centre of the square, on the XZ plane.
    pub center: Vec2,
    /// Side of the square, in metres.
    pub span: f32,
    /// The car, marked on the map: position and heading (radians).
    pub car: (Vec3, f32),
    /// Folder the export's own folder is made in.
    pub folder: PathBuf,
}

/// One pixel's samples.
struct Pixel {
    /// What a town has here: a roof, a street, or paving.
    town: Option<[f32; 3]>,
    stages: Stages,
    biomes: [f32; Biome::ALL.len()],
    road: Option<super::RoadSample>,
    /// Whether that runs in a tunnel here.
    tunnel: bool,
    /// Height of the water, in a canal that holds some.
    canal: Option<f32>,
    field: Option<Field>,
}

/// Samples the terrain and writes the export; returns its folder.
pub fn export(height: &TerrainHeight, request: &MapRequest) -> Result<PathBuf, String> {
    let span = request.span.clamp(SPAN.0, SPAN.1);
    let step = span / PIXELS as f32;
    let origin = request.center - Vec2::splat(span / 2.0 - step / 2.0);
    let world = |i: usize, j: usize| origin + Vec2::new(i as f32, j as f32) * step;
    let pixels = sample(height, &world)?;

    let folder = request.folder.join(format!(
        "seed{}_x{:.0}_z{:.0}_{:.0}m",
        request.seed, request.center.x, request.center.y, span
    ));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;

    let heights: Vec<f32> = pixels.iter().map(|p| p.stages.height).collect();
    let (low, high) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let gray = |v: f32| ((v - low) / (high - low).max(1.0)).clamp(0.0, 1.0);

    let normals = normals(&heights, step);
    let mut map = relief(height, &pixels, &normals, step);
    mark(&mut map, height, request, origin, step);
    save(&folder.join("map.png"), &map)?;
    let layer = |f: &dyn Fn(&Pixel) -> [f32; 3]| pixels.iter().map(f).collect::<Vec<_>>();
    save(
        &folder.join("height.png"),
        &layer(&|p| [gray(p.stages.height); 3]),
    )?;
    save(
        &folder.join("broad.png"),
        &layer(&|p| [gray(p.stages.broad); 3]),
    )?;
    save(
        &folder.join("erosion.png"),
        &layer(&|p| diverging(p.stages.erosion / 4.0)),
    )?;
    save(
        &folder.join("water.png"),
        &layer(&|p| {
            let s = &p.stages;
            [
                ((s.broad - s.carved) / 15.0).clamp(0.0, 1.0),
                ((s.carved - s.broad) / 3.0).clamp(0.0, 1.0),
                (1.0 - s.water.outside / 90.0).clamp(0.0, 1.0),
            ]
        }),
    )?;
    save(
        &folder.join("biomes.png"),
        &layer(&|p| biome_color(p.biomes)),
    )?;
    save(
        &folder.join("continents.png"),
        &layer(&|p| diverging(p.stages.continents * 2.0)),
    )?;
    save(&folder.join("fjord.png"), &layer(&|p| [p.stages.fjord; 3]))?;

    let info = info(height, request, span, step, (low, high));
    std::fs::write(folder.join("info.txt"), info).map_err(|error| error.to_string())?;
    Ok(folder)
}

/// Samples every pixel, spread over half the machine's cores, so the game
/// and the rest of the machine keep running.
fn sample(
    height: &TerrainHeight,
    world: &(dyn Fn(usize, usize) -> Vec2 + Sync),
) -> Result<Vec<Pixel>, String> {
    let threads = thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    let rows_each = PIXELS.div_ceil(threads);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..PIXELS)
            .step_by(rows_each)
            .map(|first| {
                scope.spawn(move || {
                    let mut out = Vec::with_capacity(rows_each * PIXELS);
                    for j in first..(first + rows_each).min(PIXELS) {
                        for i in 0..PIXELS {
                            let at = world(i, j);
                            let stages = height.stages(at.x, at.y);
                            let biomes = height.biomes.weights_at(at.x, at.y, stages.continents);
                            let road = height.road(at);
                            let town = height.town_near(at);
                            out.push(Pixel {
                                town: town.and_then(|town| town.map_color(at)),
                                stages,
                                biomes,
                                road,
                                tunnel: height.bore(at).is_some_and(|bore| {
                                    bore.inside > 0.0 && bore.distance < super::ROAD_HALF_WIDTH
                                }),
                                field: height.field_at(at),
                                canal: height.roads.canal_water(at, height),
                            });
                        }
                    }
                    out
                })
            })
            .collect();
        let mut pixels = Vec::with_capacity(PIXELS * PIXELS);
        for worker in workers {
            let rows = worker
                .join()
                .map_err(|_| "a map export worker panicked".to_string())?;
            pixels.extend(rows);
        }
        Ok(pixels)
    })
}

/// Surface normals from the height grid.
fn normals(heights: &[f32], step: f32) -> Vec<Vec3> {
    let at = |i: usize, j: usize| heights[j.min(PIXELS - 1) * PIXELS + i.min(PIXELS - 1)];
    (0..PIXELS * PIXELS)
        .map(|index| {
            let (i, j) = (index % PIXELS, index / PIXELS);
            let dx = at(i + 1, j) - at(i.saturating_sub(1), j);
            let dz = at(i, j + 1) - at(i, j.saturating_sub(1));
            Vec3::new(-dx, 4.0 * step, -dz).normalize()
        })
        .collect()
}

/// The shaded map: sea, river and lake water, sand, rock, grass.
fn relief(height: &TerrainHeight, pixels: &[Pixel], normals: &[Vec3], step: f32) -> Vec<[f32; 3]> {
    let light = Vec3::new(-0.5, 0.7, -0.5).normalize();
    pixels
        .iter()
        .zip(normals)
        .map(|(pixel, &normal)| {
            let y = pixel.stages.height;
            // A road under a hill shows faintly through it.
            if pixel.tunnel {
                return [0.66, 0.6, 0.56];
            }
            if let Some(road) = pixel.road
                && road.distance < super::ROAD_HALF_WIDTH.max(step * 0.75)
            {
                return if road.bridge {
                    [0.62, 0.42, 0.22]
                } else if road.track > 0.5 {
                    [0.5, 0.38, 0.25]
                } else {
                    [0.3, 0.29, 0.27]
                };
            }
            if pixel.stages.water.outside < step * 0.5 || pixel.canal.is_some_and(|water| water > y)
            {
                return [0.22, 0.45, 0.73];
            }
            if y < WATER_LEVEL {
                let d = ((WATER_LEVEL - y) / 20.0).min(1.0);
                return [0.27 - 0.16 * d, 0.51 - 0.24 * d, 0.67 - 0.2 * d];
            }
            let field = pixel.field.filter(|field| field.cover > 0.5);
            let color = if let Some(town) = pixel.town {
                town
            } else if let Some(field) = field {
                match field.crop {
                    Crop::Wheat => [0.86, 0.72, 0.34],
                    Crop::Greens => [0.36, 0.52, 0.2],
                    Crop::Stubble => [0.74, 0.63, 0.45],
                    Crop::Ploughed => [0.45, 0.33, 0.22],
                }
            } else if normal.y < 0.75 {
                [0.49, 0.47, 0.44]
            } else if y < WATER_LEVEL + 2.0 {
                [0.78, 0.75, 0.55]
            } else {
                let k = ((y - WATER_LEVEL) / 50.0).clamp(0.0, 1.0);
                let dark = if height.is_grassland(y, normal) {
                    0.1
                } else {
                    0.0
                };
                [
                    0.31 + 0.35 * k - dark,
                    0.55 + 0.16 * k - dark,
                    0.24 + 0.31 * k - dark,
                ]
            };
            let shade = normal.dot(light).max(0.25) * 1.25;
            color.map(|c| c * shade)
        })
        .collect()
}

/// Rings for places, yellow lines for railings, dashes for railways, and a dot with a heading line for the car.
fn mark(
    map: &mut [[f32; 3]],
    height: &TerrainHeight,
    request: &MapRequest,
    origin: Vec2,
    step: f32,
) {
    let to_pixel = |at: Vec2| ((at - origin) / step).round().as_ivec2();
    let mut plot = |p: IVec2, color: [f32; 3]| {
        if p.x >= 0 && p.y >= 0 && (p.x as usize) < PIXELS && (p.y as usize) < PIXELS {
            map[p.y as usize * PIXELS + p.x as usize] = color;
        }
    };
    for site in sites(height, request) {
        let rings = (site.radius() / step * std::f32::consts::TAU).max(16.0) as i32;
        for k in 0..rings {
            let angle = k as f32 / rings as f32 * std::f32::consts::TAU;
            plot(
                to_pixel(site.center + Vec2::from_angle(angle) * site.radius()),
                [1.0; 3],
            );
        }
    }
    let half = Vec2::splat(request.span / 2.0);
    let low = ((request.center - half) / CHUNK_SIZE).floor().as_ivec2();
    let high = ((request.center + half) / CHUNK_SIZE).floor().as_ivec2();
    for x in low.x..=high.x {
        for z in low.y..=high.y {
            for rail in height.roads.rails(IVec2::new(x, z), height).iter() {
                for k in 0..4 {
                    let at = rail.start.lerp(rail.end, k as f32 / 4.0);
                    plot(to_pixel(at.xz()), [0.95, 0.85, 0.2]);
                }
            }
        }
    }
    let reach = Vec2::splat(request.span / 2.0);
    let (from, to) = (request.center - reach, request.center + reach);
    for line in height.railways.lines_near(from, to, height) {
        for (i, pair) in line.points().windows(2).enumerate() {
            let steps = (pair[0].position.distance(pair[1].position) / step).ceil() as i32;
            // Black and white, a tunnel in grey.
            let color = match i / 5 % 2 {
                _ if pair[0].tunnel > 0.0 => [0.45; 3],
                0 => [0.05; 3],
                _ => [0.95; 3],
            };
            for k in 0..steps {
                let at = pair[0]
                    .position
                    .lerp(pair[1].position, k as f32 / steps as f32);
                plot(to_pixel(at), color);
            }
        }
    }
    let (car, yaw) = request.car;
    let at = to_pixel(car.xz());
    for dx in -3..=3 {
        for dz in -3..=3 {
            if dx * dx + dz * dz <= 9 {
                plot(at + IVec2::new(dx, dz), [0.9, 0.1, 0.1]);
            }
        }
    }
    let forward = Vec2::new(-yaw.sin(), -yaw.cos());
    for k in 4..14 {
        plot(
            at + (forward * k as f32).round().as_ivec2(),
            [0.9, 0.1, 0.1],
        );
    }
}

/// The places whose centres are in the exported square.
fn sites(height: &TerrainHeight, request: &MapRequest) -> Vec<super::Site> {
    let half = request.span / 2.0;
    let low = SiteMap::region_of(request.center - half);
    let high = SiteMap::region_of(request.center + half);
    let mut found = Vec::new();
    for x in low.x..=high.x {
        for z in low.y..=high.y {
            found.extend(height.site_in_region(IVec2::new(x, z)));
        }
    }
    found
}

/// The lakes as the height field carves them (after merging), whose
/// shores reach into the exported square.
fn lakes(height: &TerrainHeight, center: Vec2, half: f32) -> Vec<Lake> {
    let low = ((center - half) / CHUNK_SIZE).floor().as_ivec2();
    let high = ((center + half) / CHUNK_SIZE).floor().as_ivec2();
    let mut seen = HashSet::new();
    let mut lakes = Vec::new();
    for x in low.x..=high.x {
        for z in low.y..=high.y {
            for feature in height.water_features(IVec2::new(x, z)).iter() {
                if let Feature::Lake(lake) = feature
                    && seen.insert((lake.center.x.to_bits(), lake.center.y.to_bits()))
                {
                    lakes.push(*lake);
                }
            }
        }
    }
    lakes
}

/// The text file: what the images hold, and the water and places here.
fn info(
    height: &TerrainHeight,
    request: &MapRequest,
    span: f32,
    step: f32,
    (low, high): (f32, f32),
) -> String {
    let half = span / 2.0;
    let mut out = String::new();
    let (car, yaw) = request.car;
    let _ = writeln!(out, "seed {}", request.seed);
    let _ = writeln!(
        out,
        "centre x {:.1} z {:.1}, span {span:.0} m, {PIXELS}x{PIXELS} px, {step:.2} m per px",
        request.center.x, request.center.y
    );
    let _ = writeln!(
        out,
        "pixel (0,0) is the corner at x {:.1} z {:.1}; x grows to the right, z grows down",
        request.center.x - half,
        request.center.y - half
    );
    let _ = writeln!(
        out,
        "car x {:.1} y {:.1} z {:.1}, heading {:.0} deg",
        car.x,
        car.y,
        car.z,
        yaw.to_degrees()
    );
    let _ = writeln!(
        out,
        "water level {WATER_LEVEL}, height range {low:.1} to {high:.1}"
    );
    out.push_str(
        "\nimages:\n\
         map.png        shaded relief; water blue, roads dark grey, bridges brown, railways\n\
         \x20              dashed, sites white rings, car red\n\
         height.png     final height, black = range low, white = range high\n\
         broad.png      continents, hills, mountains alone, same scale as height.png\n\
         erosion.png    erosion's change: red raised, blue cut, full at 4 m\n\
         water.png      red: depth water carved below broad (full 15 m), green: levee raise\n\
         \x20              (full 3 m), blue: closeness to water (full at the water, none at 90 m)\n\
         biomes.png     meadow green, forest dark green, rocky grey, fjord purple,\n\
         \x20              farmland gold, swamp olive\n\
         continents.png continent layer: red land, blue sea, full at +-0.5\n\
         fjord.png      fjord biome weight\n",
    );

    let lakes = lakes(height, request.center, half);
    let _ = writeln!(
        out,
        "\nlakes ({}): centre, radius, widest shore, level",
        lakes.len()
    );
    for lake in &lakes {
        let _ = writeln!(
            out,
            "  x {:.1} z {:.1}  r {:.1}  shore {:.1}  level {:.2}",
            lake.center.x,
            lake.center.y,
            lake.radius,
            lake.radius * Lake::SPREAD,
            lake.level
        );
    }
    let _ = writeln!(out, "overlapping lake shores:");
    for (index, a) in lakes.iter().enumerate() {
        for b in &lakes[index + 1..] {
            let gap = a.center.distance(b.center);
            if gap < (a.radius + b.radius) * Lake::SPREAD {
                let _ = writeln!(
                    out,
                    "  ({:.0}, {:.0}) and ({:.0}, {:.0}): {gap:.1} m apart, levels {:.2} / {:.2}",
                    a.center.x, a.center.y, b.center.x, b.center.y, a.level, b.level
                );
            }
        }
    }

    let reach = Vec2::splat(half + super::rivers::LONGEST);
    let tiles_low = ((request.center - reach) / RIVER_TILE).floor().as_ivec2();
    let tiles_high = ((request.center + reach) / RIVER_TILE).floor().as_ivec2();
    let inside = |p: Vec2| (p - request.center).abs().max_element() <= half;
    let _ = writeln!(
        out,
        "\nrivers passing through: spring -> end, points, lakes, end bed"
    );
    for x in tiles_low.x..=tiles_high.x {
        for z in tiles_low.y..=tiles_high.y {
            for river in height.rivers_in(IVec2::new(x, z)).iter() {
                if !river.points.iter().any(|p| inside(p.position)) {
                    continue;
                }
                let (Some(first), Some(last)) = (river.points.first(), river.points.last()) else {
                    continue;
                };
                let _ = writeln!(
                    out,
                    "  ({:.0}, {:.0}) -> ({:.0}, {:.0}), {} points, {} lakes, bed {:.1}",
                    first.position.x,
                    first.position.y,
                    last.position.x,
                    last.position.y,
                    river.points.len(),
                    river.lakes.len(),
                    last.bed
                );
            }
        }
    }

    let _ = writeln!(
        out,
        "\nroads with a site in the square: from -> to, length, bridges, tunnels, height range"
    );
    for road in height.roads.roads_near(request.center, half * 1.42, height) {
        let (Some(first), Some(last)) = (road.points.first(), road.points.last()) else {
            continue;
        };
        let (low, high) = road.points.iter().fold((f32::MAX, f32::MIN), |(l, h), p| {
            (l.min(p.height), h.max(p.height))
        });
        let _ = writeln!(
            out,
            "  ({:.0}, {:.0}) -> ({:.0}, {:.0}), {:.0} m, {} bridges, {} tunnels, {low:.1} to {high:.1}",
            first.position.x,
            first.position.y,
            last.position.x,
            last.position.y,
            (road.points.len() - 1) as f32 * 4.0,
            road.bridges().len(),
            road.tunnels(height).len()
        );
        for bridge in road.bridges() {
            let _ = writeln!(
                out,
                "    bridge ({:.0}, {:.1}, {:.0}) -> ({:.0}, {:.1}, {:.0}), {:.0} m",
                bridge.start.x,
                bridge.start.y,
                bridge.start.z,
                bridge.end.x,
                bridge.end.y,
                bridge.end.z,
                bridge.start.distance(bridge.end)
            );
        }
    }
    let _ = writeln!(out, "\nplaces (sites):");
    for site in sites(height, request) {
        let _ = writeln!(
            out,
            "  {:?} at x {:.1} z {:.1}, radius {:.0}, pad height {:.1}",
            site.kind,
            site.center.x,
            site.center.y,
            site.radius(),
            site.ground
        );
    }
    let _ = writeln!(
        out,
        "\nsite regions are {REGION} m; river tiles {RIVER_TILE} m"
    );
    out
}

/// -1 blue through mid grey to +1 red.
fn diverging(value: f32) -> [f32; 3] {
    let v = value.clamp(-1.0, 1.0);
    if v >= 0.0 {
        [0.5 + 0.5 * v, 0.5 - 0.4 * v, 0.5 - 0.4 * v]
    } else {
        [0.5 + 0.4 * v, 0.5 + 0.4 * v, 0.5 - 0.5 * v]
    }
}

fn biome_color(weights: [f32; Biome::ALL.len()]) -> [f32; 3] {
    const COLORS: [[f32; 3]; Biome::ALL.len()] = [
        [0.55, 0.8, 0.35],
        [0.15, 0.45, 0.2],
        [0.6, 0.58, 0.55],
        [0.55, 0.3, 0.7],
        [0.9, 0.75, 0.3],
        [0.35, 0.4, 0.2],
    ];
    let mut color = [0.0; 3];
    for (weight, biome) in weights.iter().zip(COLORS) {
        for (c, b) in color.iter_mut().zip(biome) {
            *c += weight * b;
        }
    }
    color
}

/// Writes `PIXELS` × `PIXELS` colours (0 to 1) as a PNG.
fn save(path: &Path, colors: &[[f32; 3]]) -> Result<(), String> {
    let data = colors
        .iter()
        .flat_map(|c| {
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            [r, g, b, 255]
        })
        .collect();
    let size = Extent3d {
        width: PIXELS as u32,
        height: PIXELS as u32,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    )
    .try_into_dynamic()
    .map_err(|error| error.to_string())?
    .save(path)
    .map_err(|error| format!("{}: {error}", path.display()))
}
