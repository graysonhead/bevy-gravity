use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy_mod_picking::{PickingCameraBundle, PickingEvent};

use crate::CelestialBody;

/// Tags an entity as capable of panning and orbiting.
#[derive(Component, Reflect)]
#[reflect(Component)]
struct PanOrbitCamera {
    /// The "focus point" to orbit around. It is automatically updated when panning the camera
    pub focus: Vec3,
    pub radius: f32,
    pub upside_down: bool,
    pub tracked_entity: Option<u32>,
}

impl Default for PanOrbitCamera {
    fn default() -> Self {
        PanOrbitCamera {
            focus: Vec3::ZERO,
            radius: 5.0,
            upside_down: false,
            tracked_entity: None,
        }
    }
}

pub struct PanOrbitCameraPlugin;

impl Plugin for PanOrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PanOrbitCamera>()
            .add_startup_system(spawn_camera)
            .add_system(pan_orbit_camera)
            .add_system(set_camera_to_picked_object);
    }
}

/// Pan the camera with middle mouse click, zoom with scroll wheel, orbit with right mouse click.
fn pan_orbit_camera(
    windows: Res<Windows>,
    mut ev_motion: EventReader<MouseMotion>,
    mut ev_scroll: EventReader<MouseWheel>,
    input_mouse: Res<Input<MouseButton>>,
    mut query: Query<(&mut PanOrbitCamera, &mut Transform, &Projection)>,
    tracking_entities: Query<(Entity, &GlobalTransform, With<CelestialBody>)>,
) {
    // change input mapping for orbit and panning here
    let orbit_button = MouseButton::Right;
    let pan_button = MouseButton::Middle;

    let mut pan = Vec2::ZERO;
    let mut rotation_move = Vec2::ZERO;
    let mut scroll = 0.0;
    let mut orbit_button_changed = false;

    if input_mouse.pressed(orbit_button) {
        for ev in ev_motion.iter() {
            rotation_move += ev.delta;
        }
    } else if input_mouse.pressed(pan_button) {
        // Unset tracked object
        for (mut camera, ..) in &mut query {
            camera.tracked_entity = None;
        }
        // Pan only if we're not rotating at the moment
        for ev in ev_motion.iter() {
            pan += ev.delta;
        }
    }
    for ev in ev_scroll.iter() {
        scroll += ev.y;
    }
    if input_mouse.just_released(orbit_button) || input_mouse.just_pressed(orbit_button) {
        orbit_button_changed = true;
    }

    for (mut pan_orbit, mut transform, projection) in query.iter_mut() {
        if orbit_button_changed {
            // only check for upside down when orbiting started or ended this frame
            // if the camera is "upside" down, panning horizontally would be inverted, so invert the input to make it correct
            let up = transform.rotation * Vec3::Y;
            pan_orbit.upside_down = up.y <= 0.0;
        }
        let (mut any, tracked_object) = if let Some(tracked_entity) = pan_orbit.tracked_entity {
            let mut tracked_transform: Option<Vec3> = None;
            for (entity, &transform, _) in &tracking_entities {
                if entity.index() == tracked_entity {
                    tracked_transform = Some(transform.translation());
                }
            }
            (true, tracked_transform)
        } else {
            (false, None)
        };
        if rotation_move.length_squared() > 0.0 {
            any = true;
            let window = get_primary_window_size(&windows);
            let delta_x = {
                let delta = rotation_move.x / window.x * std::f32::consts::PI * 2.0;
                if pan_orbit.upside_down {
                    -delta
                } else {
                    delta
                }
            };
            let delta_y = rotation_move.y / window.y * std::f32::consts::PI;
            let yaw = Quat::from_rotation_y(-delta_x);
            let pitch = Quat::from_rotation_x(-delta_y);
            transform.rotation = yaw * transform.rotation; // rotate around global y axis
            transform.rotation = transform.rotation * pitch; // rotate around local x axis
        } else if pan.length_squared() > 0.0 {
            any = true;
            // make panning distance independent of resolution and FOV,
            let window = get_primary_window_size(&windows);
            if let Projection::Perspective(projection) = projection {
                pan *= Vec2::new(projection.fov * projection.aspect_ratio, projection.fov) / window;
            }
            // translate by local axes
            let right = transform.rotation * Vec3::X * -pan.x;
            let up = transform.rotation * Vec3::Y * pan.y;
            // make panning proportional to distance away from focus point
            let translation = (right + up) * pan_orbit.radius;
            pan_orbit.focus += translation;
        } else if scroll.abs() > 0.0 {
            any = true;
            pan_orbit.radius -= scroll * pan_orbit.radius * 0.2;
            // dont allow zoom to reach zero or you get stuck
            pan_orbit.radius = f32::max(pan_orbit.radius, 0.05);
        }

        if any {
            // emulating parent/child to make the yaw/y-axis rotation behave like a turntable
            // parent = x and y rotation
            // child = z-offset
            let rot_matrix = Mat3::from_quat(transform.rotation);
            let center = if let Some(tracked) = tracked_object {
                tracked
            } else {
                pan_orbit.focus
            };
            transform.translation =
                center + rot_matrix.mul_vec3(Vec3::new(0.0, 0.0, pan_orbit.radius));
        }
    }
}

fn set_camera_to_picked_object(
    mut events: EventReader<PickingEvent>,
    bodies: Query<(Entity, &GlobalTransform, With<CelestialBody>)>,
    mut cameras: Query<&mut PanOrbitCamera>,
) {
    // There should only be one camera
    for event in events.iter() {
        match event {
            PickingEvent::Clicked(e) => {
                for (entity, entity_transform, _) in &bodies {
                    if entity == *e {
                        for mut camera in &mut cameras {
                            camera.tracked_entity = Some(entity.index());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// fn camera_track_picked_object(
//     bodies: Query<(Entity, &GlobalTransform, With<CelestialBody>)>,
//     mut cameras: Query<(&PanOrbitCamera, &GlobalTransform, &mut Transform)>,
// ) {
//     for (camera, camera_glob_transform, mut camera_transform) in &mut cameras {
//         if let Some(entity) = camera.tracked_entity {
//             for (tracking_entity, &entity_transform, _) in &bodies {
//                 if entity == tracking_entity.index() {
//                     // Figure out current offset
//                     let offset = camera_glob_transform.translation() - entity_transform.translation();
//                     // Move camera to new location with offset
//                     camera_transform.translation =
//                 }
//             }
//         }
//     }
// }

fn get_primary_window_size(windows: &Res<Windows>) -> Vec2 {
    let window = windows.get_primary().unwrap();
    let window = Vec2::new(window.width() as f32, window.height() as f32);
    window
}

/// Spawn a camera like this
fn spawn_camera(mut commands: Commands) {
    let translation = Vec3::new(-2.0, 2.5, 5.0);
    let radius = translation.length();

    commands.spawn((
        Camera3dBundle {
            transform: Transform::from_translation(translation).looking_at(Vec3::ZERO, Vec3::Y),
            ..Default::default()
        },
        PanOrbitCamera {
            radius,
            ..Default::default()
        },
        PickingCameraBundle::default(),
    ));
}
