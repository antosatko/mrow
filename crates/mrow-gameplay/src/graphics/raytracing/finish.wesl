//! Adds to the raytraced picture what Solari does not know: point and spot
//! lights with their shadow maps, and the fog of the air. Output is
//! premultiplied alpha: the light to add, and how much of the picture the fog
//! hides.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_pbr::{
    deferred::functions::pbr_input_from_deferred_gbuffer,
    prepass::utils::prepass_depth,
};
import bevy_pbr::render::{
    clustered_forward as clustering, mesh_view_types, pbr_functions, pbr_lighting as lighting, shadows,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::{clustered_lights, deferred_prepass_texture, fog, view},
    pbr_types::{PbrInput, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT, STANDARD_MATERIAL_FLAGS_UNLIT_BIT},
};

// Lamps that rays find by themselves lack this flag (`lamps.rs`).
const RASTERED: u32 = mesh_view_types::POINT_LIGHT_FLAGS_AFFECTS_LIGHTMAPPED_MESH_DIFFUSE_BIT;
const SHADOWED: u32 = mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;

fn lamps(in: PbrInput) -> vec3<f32> {
    let material = in.material;
    let color = material.base_color.rgb;
    let n_dot_v = max(dot(in.N, in.V), 0.0001);
    var surface: lighting::LightingInput;
    surface.layers[0].NdotV = n_dot_v;
    surface.layers[0].N = in.N;
    surface.layers[0].R = reflect(-in.V, in.N);
    surface.layers[0].perceptual_roughness = material.perceptual_roughness;
    surface.layers[0].roughness = lighting::perceptualRoughnessToRoughness(material.perceptual_roughness);
    surface.P = in.world_position.xyz;
    surface.V = in.V;
    surface.diffuse_color = pbr_functions::calculate_diffuse_color(color, material.metallic, 0.0, 0.0);
    surface.metallic = material.metallic;
    surface.F0_dielectric = pbr_functions::calculate_F0_dielectric(material.reflectance);
    surface.F0_metallic = color;
    surface.F_ab = lighting::F_AB(material.perceptual_roughness, n_dot_v);

    let view_z = dot(vec4(
        view.view_from_world[0].z,
        view.view_from_world[1].z,
        view.view_from_world[2].z,
        view.view_from_world[3].z,
    ), in.world_position);
    let near = clustering::unpack_clusterable_object_index_ranges(
        clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic)
    );
    let shaded = (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    var light = vec3(0.0);
    for (var i = near.first_point_light_index_offset; i < near.first_spot_light_index_offset; i += 1u) {
        let id = clustering::get_clusterable_object_id(i);
        let flags = clustered_lights.data[id].flags;
        if (flags & RASTERED) == 0u { continue; }
        var shadow = 1.0;
        if shaded && (flags & SHADOWED) != 0u {
            shadow = shadows::fetch_point_shadow(id, in.world_position, in.world_normal, in.frag_coord.xy);
        }
        light += lighting::point_light(id, &surface, true, true) * shadow;
    }
    for (var i = near.first_spot_light_index_offset; i < near.first_rect_light_index_offset; i += 1u) {
        let id = clustering::get_clusterable_object_id(i);
        var shadow = 1.0;
        if shaded && (clustered_lights.data[id].flags & SHADOWED) != 0u {
            shadow = shadows::fetch_spot_shadow(
                id, in.world_position, in.world_normal, clustered_lights.data[id].shadow_map_near_z, in.frag_coord.xy,
            );
        }
        light += lighting::spot_light(id, &surface, true) * shadow;
    }
    return light * view.exposure;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let packed = textureLoad(deferred_prepass_texture, vec2<i32>(in.position.xy), 0);
    let depth = prepass_depth(in.position, 0u);
    // The sky, and what is not drawn deferred.
    if depth == 0.0 || all(packed == vec4(0u)) { discard; }
    let pixel = pbr_input_from_deferred_gbuffer(vec4(in.position.xy, depth, 0.0), packed);

    var light = vec3(0.0);
    if (pixel.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        light = lamps(pixel);
    }
    var hidden = 0.0;
@if(DISTANCE_FOG) {
    if fog.mode != mesh_view_types::FOG_MODE_OFF
            && (pixel.material.flags & STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u {
        let at = pixel.world_position.xyz;
        let air = pbr_functions::apply_fog(fog, vec4(0.0, 0.0, 0.0, 1.0), at, view.world_position, in.position.xy).rgb;
        let white = pbr_functions::apply_fog(fog, vec4(1.0), at, view.world_position, in.position.xy).rgb;
        let passes = clamp(white.g - air.g, 0.0, 1.0);
        light = light * passes + air;
        hidden = 1.0 - passes;
    }
}
    return vec4(light, hidden);
}
