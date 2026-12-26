//! Mends Solari's shaders where this game's scenes break them, as they load.

use bevy::{prelude::*, shader::Source};

/// A line of a shader, and what goes in its place.
struct Mend {
    file: &'static str,
    line: &'static str,
    mended: &'static str,
}

const MENDS: [Mend; 6] = [
    // Every surface whose normal points away from the camera would be black.
    // Leaves and backlit blades of grass have such normals on purpose, to
    // shade as a whole. This bends the direction to the camera until it is
    // on the surface's bright side.
    Mend {
        file: "bevy_solari/realtime/initial_path.wesl",
        line: "    let wo = normalize(view.world_position - world_position);",
        mended: "    let to_eye = normalize(view.world_position - world_position);
    let wo = normalize(to_eye + world_normal * max(0.1 - dot(to_eye, world_normal), 0.0));",
    },
    // Leaves drawn lie among their copies, which are coarser and would shade
    // them all: rays from leaves start some way out of the crown. Others
    // start further off the farther the surface is, as positions read from
    // the depth are less exact there.
    Mend {
        file: "bevy_solari/realtime/initial_path.wesl",
        line: "    var path = new_path_state(world_position, world_normal, wo, material);",
        mended: "    var path = new_path_state(world_position, world_normal, wo, material);
    let mark = textureLoad(package::realtime::bindings::gbuffer, pixel_id, 0).b >> 28u;
    let off = 0.002 + 0.0008 * distance(view.world_position, world_position);
    path.ray_origin += world_normal * select(off, 0.35, mark == 6u);",
    },
    // What glows is stored as it shall look, whatever the exposure.
    Mend {
        file: "bevy_solari/realtime/no_restir.wesl",
        line: "    pixel_color += surface.material.emissive;",
        mended: "",
    },
    Mend {
        file: "bevy_solari/realtime/restir.wesl",
        line: "    pixel_color += surface.material.emissive;",
        mended: "",
    },
    // One pixel that is no number, or far too bright, spoils what the
    // denoiser remembers of the whole picture.
    Mend {
        file: "bevy_solari/realtime/no_restir.wesl",
        line: "    pixel_color *= view.exposure;",
        mended: TAME,
    },
    Mend {
        file: "bevy_solari/realtime/restir.wesl",
        line: "    pixel_color *= view.exposure;",
        mended: TAME,
    },
];

const TAME: &str = "    pixel_color = pixel_color * view.exposure + surface.material.emissive;
    pixel_color = select(vec3(0.0), min(pixel_color, vec3(64.0)), pixel_color >= vec3(0.0));";

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, mend);
}

fn mend(mut loaded: MessageReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>) {
    for event in loaded.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let Some(shader) = shaders.get(*id) else {
            continue;
        };
        let path = shader.path.replace('\\', "/");
        let mends = || MENDS.iter().filter(|mend| path.ends_with(mend.file));
        if mends().next().is_none() {
            continue;
        }
        let mut source = shader.source.as_str().to_owned();
        for mend in mends() {
            if !source.contains(mend.line) {
                warn!("Solari's {} has changed and is not mended", mend.file);
            }
            source = source.replace(mend.line, mend.mended);
        }
        if let Some(mut shader) = shaders.get_mut(*id) {
            shader.source = Source::Wesl(source.into());
            debug!("Mended {path}");
        }
    }
}
