//! Taking a photo: the key opens the shutter for one frame, in which the
//! interface hides itself, and the window is captured. A task then finds the
//! subjects (`recognise.rs`), makes the picture small and saves it.

use std::{collections::BTreeSet, fs, io, path::Path, sync::Arc};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::storage::Storage;

use super::{
    Album, Journal, PhotoOutcome, Subject, picture_file,
    recognise::{Mover, Scene, recognise},
    shot::{Shot, kept},
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::GameplayCamera,
    controls::{ActionInput, InputAction},
    notifications::GameNotice,
    railways::Carriage,
    settings::PlayerSettings,
    ships::{Ship, Wrecked},
    spires::Waterfall,
    terrain::{Terrain, TerrainHeight, visible_range},
    ui_stack::UiStack,
    weather::Weather,
};

/// Size of the journal's pictures, in pixels.
const SIZE: UVec2 = UVec2::new(480, 270);
/// Seconds after which a photo that never came is given up.
const PATIENCE: f32 = 5.0;

/// The camera's shutter. One photo is taken at a time.
#[derive(Resource, Default)]
pub struct Shutter {
    open: bool,
    /// The photo on its way from the graphics card, and since when.
    awaited: Option<(Entity, f32)>,
    developing: Option<Task<Result<Photo, String>>>,
}

impl Shutter {
    /// Whether this frame is photographed, so nothing of the interface may
    /// show.
    pub fn open(&self) -> bool {
        self.open
    }

    fn busy(&self) -> bool {
        self.open || self.awaited.is_some() || self.developing.is_some()
    }

    pub(super) fn reset(mut shutter: ResMut<Self>) {
        *shutter = default();
    }
}

/// A developed photo.
struct Photo {
    picture: Image,
    /// The entries it goes into.
    subjects: Vec<Subject>,
}

pub(super) fn press(
    input: ActionInput,
    ui: Res<UiStack>,
    mut shutter: ResMut<Shutter>,
    mut cues: MessageWriter<SoundCue>,
) {
    if input.just_pressed(InputAction::TakePhoto) && ui.is_empty() && !shutter.busy() {
        shutter.open = true;
        cues.write(SoundCue::flat(Sfx::LampShutter).gain(0.4));
    }
}

/// Captures the frame about to be drawn, with all it shows as it is now.
#[allow(clippy::too_many_arguments)]
pub(super) fn expose(
    mut shutter: ResMut<Shutter>,
    camera: Single<(&Camera, &GlobalTransform), With<GameplayCamera>>,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    settings: Res<PlayerSettings>,
    storage: Res<Storage>,
    time: Res<Time<Real>>,
    trains: Query<&GlobalTransform, With<Carriage>>,
    ships: Query<(&GlobalTransform, Has<Wrecked>), With<Ship>>,
    falls: Query<(&GlobalTransform, &Waterfall)>,
    mut commands: Commands,
) {
    if !shutter.open {
        return;
    }
    shutter.open = false;
    let look = weather.look();
    // How far one sees through the haze (`environment/air.rs`), and how far
    // the land is drawn.
    let clear = 160.0 / look.haze.powf(1.5).max(0.01);
    let drawn = visible_range(settings.graphics.view_chunks());
    let sight = clear.min(drawn.element_sum() / 2.0);
    let trains = trains.iter().map(|place| Mover {
        subject: Subject::Train,
        at: place.translation() + Vec3::Y * 2.0,
        reach: sight.min(150.0),
    });
    let ships = ships.iter().map(|(place, wrecked)| Mover {
        subject: if wrecked {
            Subject::Wrecks
        } else {
            Subject::Ships
        },
        at: place.translation() + Vec3::Y * 4.0,
        reach: clear.min(400.0),
    });
    let falls = falls.iter().map(|(place, fall)| Mover {
        subject: Subject::Waterfall,
        at: place.translation() + Vec3::Y * fall.height / 2.0,
        reach: sight.min(250.0),
    });
    let scene = Scene {
        shot: Shot::new(camera.0, camera.1),
        sight,
        look,
        day: weather.day(),
        movers: trains.chain(ships).chain(falls).collect(),
    };
    let land = terrain.height.clone();
    let folder = storage.journal_folder();
    let mut roll = Some((scene, land, folder));
    let photo = commands
        .spawn(Screenshot::primary_window())
        .observe(
            move |captured: On<ScreenshotCaptured>,
                  journal: Res<Journal>,
                  album: Res<Album>,
                  mut shutter: ResMut<Shutter>| {
                // One given up on may still come.
                let awaited = shutter.awaited.is_some_and(|(it, _)| it == captured.entity);
                let Some((scene, land, folder)) = roll.take().filter(|_| awaited) else {
                    return;
                };
                shutter.awaited = None;
                let (image, pictured) = (captured.image.clone(), journal.pictured(&album));
                shutter.developing = Some(
                    AsyncComputeTaskPool::get()
                        .spawn(async move { develop(image, &scene, &land, &folder, &pictured) }),
                );
            },
        )
        .id();
    shutter.awaited = Some((photo, time.elapsed_secs()));
}

/// Finds the subjects, and saves the small picture for each entry it goes
/// into: every one without, and the one the picture is most of.
fn develop(
    image: Image,
    scene: &Scene,
    land: &Arc<TerrainHeight>,
    folder: &Path,
    pictured: &BTreeSet<Subject>,
) -> Result<Photo, String> {
    let subjects: Vec<Subject> = (recognise(scene, land).into_iter().enumerate())
        .filter(|(i, subject)| *i == 0 || !pictured.contains(subject))
        .map(|(_, subject)| subject)
        .collect();
    let full = image.try_into_dynamic().map_err(|e| e.to_string())?;
    let size = UVec2::new(full.width(), full.height()).as_vec2();
    let part = (size * kept(size.x / size.y)).as_uvec2().max(UVec2::ONE);
    let corner = (size.as_uvec2() - part) / 2;
    // The alpha channel holds brightness, so it is dropped.
    let small = full
        .crop_imm(corner.x, corner.y, part.x, part.y)
        .thumbnail_exact(SIZE.x, SIZE.y)
        .to_rgb8();
    for subject in &subjects {
        let save = || -> Result<(), String> {
            fs::create_dir_all(folder).map_err(|e| e.to_string())?;
            // Written beside the old picture first, so that a crash cannot
            // leave half of one.
            let new = folder.join("new.jpg");
            small.save(&new).map_err(|e| e.to_string())?;
            let renamed: io::Result<()> = fs::rename(&new, picture_file(folder, *subject));
            renamed.map_err(|e| e.to_string())
        };
        // The entry still counts, with the picture until the game closes.
        if let Err(error) = save() {
            warn!("Could not save the picture of {}: {error}", subject.key());
        }
    }
    Ok(Photo {
        picture: Image::from_dynamic(small.into(), true, RenderAssetUsages::RENDER_WORLD),
        subjects,
    })
}

/// Puts a developed photo into the journal and says so.
pub(super) fn file(
    mut shutter: ResMut<Shutter>,
    mut journal: ResMut<Journal>,
    mut images: ResMut<Assets<Image>>,
    mut notices: MessageWriter<GameNotice>,
    storage: Res<Storage>,
    time: Res<Time<Real>>,
) {
    if let Some((_, since)) = shutter.awaited
        && time.elapsed_secs() - since > PATIENCE
    {
        shutter.awaited = None;
        notices.write(GameNotice::Photo(PhotoOutcome::Failed));
    }
    let Some(photo) = (shutter.developing.as_mut()).and_then(|task| block_on(poll_once(task)))
    else {
        return;
    };
    shutter.developing = None;
    let outcome = match photo {
        Ok(photo) if photo.subjects.is_empty() => PhotoOutcome::Nothing,
        Ok(photo) => journal.enter(&storage, &photo.subjects, &images.add(photo.picture)),
        Err(error) => {
            warn!("Could not develop a photo: {error}");
            PhotoOutcome::Failed
        }
    };
    notices.write(GameNotice::Photo(outcome));
}
