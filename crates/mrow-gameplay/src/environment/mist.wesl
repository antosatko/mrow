//! Draws the mist over the water of the Spires (`mist_air.wesl`). Each pixel's
//! line of sight is cut to the box of air the mist can be in and to what
//! stands or floats behind it, and walked in a few steps, each at its own
//! offset so the steps do not show.

import package::environment::mist_air::mist_before;
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world},
    utils::interleaved_gradient_noise,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

@vertex
fn vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    // Right at the near plane, in front of everything.
    return vec4(position.xy, 1.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var behind = 0.0;
@if(DEPTH_PREPASS)
    behind = prepass_depth(position, 0u);
    let ndc = frag_coord_to_ndc(position).xy;
    let eye = view.world_position.xyz;
    // The sky is as far as can be.
    let to = position_ndc_to_world(vec3(ndc, max(behind, 1e-5))) - eye;
    let ray = normalize(to);
    let end = select(length(to), 4000.0, behind <= 1e-5);
    var frame = 0u;
@if(TEMPORAL_JITTER)
    frame = globals.frame_count;
    let air = mist_before(eye, ray, end, interleaved_gradient_noise(position.xy, frame), 1.0);
    if all(air == vec4(0.0)) {
        discard;
    }
    return air;
}
