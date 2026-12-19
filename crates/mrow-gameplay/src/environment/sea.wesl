//! The sea surface. Water looks like water through four things a plain
//! shiny material lacks:
//! - waves: two long swells plus several octaves of noise chop, each moving
//!   at deep-water speed for its wavelength, bend the surface normal so
//!   reflections break up without a repeating pattern;
//! - Fresnel: little reflection looking down into it, a mirror at a low
//!   angle (`apply_pbr_lighting` with water's F0 of 0.02);
//! - depth colour: light passing through water loses red first, so shallow
//!   water is clear and deep water dark blue-green. The thickness comes
//!   from the depth prepass behind the surface;
//! - foam where the water meets the land.
//! Vertex green is murk: marsh pools absorb fast in brown, with calm water
//! and no foam.
//! Output is premultiplied alpha: what shows through is only the light the
//! water lets pass.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::{view, globals},
    view_transformations::depth_ndc_to_view_z,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Water {
    // x, y: distances where the water starts to fade out and is gone.
    fade: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;

// Light lost per metre of water, red to blue.
const ABSORPTION: vec3<f32> = vec3(0.45, 0.10, 0.06);
// Colour of the light water scatters back.
const SCATTER: vec3<f32> = vec3(0.015, 0.06, 0.07);
// The same for murky marsh water, stained brown by peat and silt: opaque
// within half a metre.
const MURKY_ABSORPTION: vec3<f32> = vec3(4.0, 4.6, 6.5);
const MURKY_SCATTER: vec3<f32> = vec3(0.05, 0.045, 0.018);
const FOAM_DEPTH: f32 = 0.5;

// Integer hash of a lattice point: exact at any distance from the origin,
// unlike sin()-based hashes, which turn blocky far out.
fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

// Value noise and its gradient: (value, d/dx, d/dy).
fn noise_gradient(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(i);
    let b = hash(i + vec2(1.0, 0.0));
    let c = hash(i + vec2(0.0, 1.0));
    let d = hash(i + vec2(1.0, 1.0));
    let k = a - b - c + d;
    return vec3(
        a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y,
        du * vec2((b - a) + k * u.y, (c - a) + k * u.x),
    );
}

fn value_noise(p: vec2<f32>) -> f32 {
    return noise_gradient(p).x;
}

// Surface slope (d height / dx, d height / dz) of one long swell.
fn swell(p: vec2<f32>, t: f32, direction: vec2<f32>, wavelength: f32, steepness: f32) -> vec2<f32> {
    let k = 6.2831853 / wavelength;
    // Deep-water waves travel at sqrt(g / k).
    let speed = sqrt(9.81 / k);
    let d = normalize(direction);
    return d * steepness * cos(k * (dot(d, p) - speed * t));
}

// Slope of the wind chop: octaves of noise, each smaller, turned, and
// drifting at its own deep-water speed, so nothing lines up or repeats.
// `detail` fades the finest octaves out with distance.
fn chop(p: vec2<f32>, t: f32, detail: f32) -> vec2<f32> {
    var slope = vec2(0.0);
    var wavelength = 7.0;
    var angle = 0.4;
    for (var octave = 0; octave < 5; octave++) {
        let rotation = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
        let frequency = 1.0 / wavelength;
        let speed = sqrt(9.81 * wavelength / 6.2831853);
        let q = rotation * p * frequency + vec2(speed * t * frequency, f32(octave) * 17.3);
        let g = noise_gradient(q).yz;
        // Steeper short waves, as wind chop is.
        let steepness = 0.12 * mix(1.0, detail, f32(octave) / 4.0);
        slope += transpose(rotation) * g * steepness;
        wavelength *= 0.47;
        angle += 1.7;
    }
    return slope;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    // Vertex green: how murky the water is (marsh pools), which also stills it.
    let murk = in.color.g;
    let t = globals.time;
    let distance = length(in.world_position.xyz - view.world_position);

    // Fine chop fades with distance, where it would only shimmer; the
    // surface gets rougher instead, which is what the eye sees of waves too
    // small to make out.
    let detail = 1.0 / (1.0 + distance / 40.0);
    let waves = swell(p, t, vec2(1.0, 0.3), 23.0, 0.04)
        + swell(p, t, vec2(-0.5, 1.0), 14.0, 0.03)
        + chop(p, t, detail);
    let slope = waves * (1.0 - 0.75 * murk);
    let normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    // Water between the surface and what is behind it, along the view.
    var thickness = 100.0;
@if(DEPTH_PREPASS)
    thickness = max(
        depth_ndc_to_view_z(in.position.z) - depth_ndc_to_view_z(prepass_depth(in.position, 0u)),
        0.0,
    );
    let through = exp(-mix(ABSORPTION, MURKY_ABSORPTION, murk) * thickness);
    let passes = (through.r + through.g + through.b) / 3.0;

    // Foam along the shore, broken up and drifting.
    let froth = value_noise(p * 1.7 + vec2(t * 0.3, t * 0.2)) * 0.6 + value_noise(p * 4.1 - t * 0.4) * 0.4;
    let foam = (1.0 - smoothstep(0.0, FOAM_DEPTH, thickness)) * smoothstep(0.35, 0.65, froth) * (1.0 - murk);

    let n_dot_v = clamp(dot(normal, normalize(view.world_position - in.world_position.xyz)), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);

    pbr_input.N = normal;
    pbr_input.material.base_color = vec4(mix(mix(SCATTER, MURKY_SCATTER, murk) * (1.0 - passes), vec3(0.85), foam), 1.0);
    let far_roughness = mix(pbr_input.material.perceptual_roughness, 0.22, 1.0 - detail);
    pbr_input.material.perceptual_roughness = mix(far_roughness, 0.8, foam);
    var lit = apply_pbr_lighting(pbr_input);

    // What shows through: light the water passes and the surface does not
    // reflect. The far edge of the sea fades out through vertex alpha, and
    // rivers by each pixel's distance, as the ground does.
    var shown = in.color.a;
    if water.fade.y > water.fade.x {
        let away = length(p - view.world_position.xz);
        shown *= 1.0 - clamp((away - water.fade.x) / (water.fade.y - water.fade.x), 0.0, 1.0);
    }
    let alpha = max(1.0 - (1.0 - fresnel) * passes, foam) * shown;
    lit = vec4(lit.rgb * shown, alpha);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, lit);
    return out;
}
