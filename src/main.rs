use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
    render::camera::ScalingMode,
};

mod camera;
mod gravity;

use bevy_inspector_egui::WorldInspectorPlugin;
use bevy_mod_picking::{DefaultPickingPlugins, PickableBundle};
use bevy_prototype_debug_lines::*;
pub use camera::*;
pub use gravity::*;

use rand::Rng;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::rgb(0.2, 0.2, 0.2)))
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins)
        .add_plugin(WorldInspectorPlugin::new())
        .add_plugin(PanOrbitCameraPlugin)
        .add_plugin(CelestialBodyPlugin)
        .add_plugin(LogDiagnosticsPlugin::default())
        .add_plugin(FrameTimeDiagnosticsPlugin::default())
        .add_plugins(DefaultPickingPlugins)
        .add_plugin(DebugLinesPlugin::with_depth_test(true))
        .add_system(bevy::window::close_on_esc)
        // .add_startup_system(spawn_camera)
        .add_startup_system(spawn_scene)
        .run();
}

// fn spawn_camera(mut commands: Commands) {
//     commands.spawn(Camera3dBundle {
//         transform: Transform::from_xyz(-2.0, 2.5, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
//         ..default()
//     });
// }

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn(PointLightBundle {
        point_light: PointLight {
            intensity: 1500.0,
            shadows_enabled: true,
            ..default()
        },
        transform: Transform::from_xyz(4.0, 8.0, 4.0),
        ..default()
    });
    let mut rng = rand::thread_rng();

    let initial_offset = 0.0..10.0;
    let initial_velocity = -0.1..1.0;
    let size = 0.1..0.5;

    for i in 0..3 {
        let x_offset = rng.gen_range(initial_offset.clone());
        let y_offset = rng.gen_range(initial_offset.clone());
        let z_offset = rng.gen_range(initial_offset.clone());

        let x_initial_velocity = rng.gen_range(initial_velocity.clone());
        let y_initial_velocity = rng.gen_range(initial_velocity.clone());
        let z_initial_velocity = rng.gen_range(initial_velocity.clone());
        let size = rng.gen_range(size.clone());

        commands
            .spawn(PbrBundle {
                mesh: meshes.add(Mesh::from(shape::Icosphere {
                    radius: size,
                    subdivisions: 16,
                })),
                material: materials.add(Color::rgb(0.67, 0.84, 0.92).into()),
                transform: Transform::from_xyz(x_offset, y_offset, z_offset),
                ..default()
            })
            .insert(Mass { mass: size * 1000000.0 })
            .insert(CelestialBody {
                velocity: Vec3::new(x_initial_velocity, y_initial_velocity, z_initial_velocity),
            })
            .insert(Name::new(format!("Planet_{}", i)))
            .insert(PickableBundle::default());
    }
    // commands
    //     .spawn(PbrBundle {
    //         mesh: meshes.add(Mesh::from(shape::Icosphere { radius: 0.2, subdivisions: 16})),
    //         material: materials.add(Color::rgb(0.67, 0.84, 0.92).into()),
    //         transform: Transform::from_xyz(1.0, 0.0, 0.0),
    //         ..default()
    //     })
    //     .insert(Mass { mass: 1000000.0 })
    //     .insert(CelestialBody {
    //         velocity: Vec3::new(0.0, 0.0, 0.2),
    //     })
    //     .insert(Name::new("Planet"));
    // commands
    //     .spawn(PbrBundle {
    //         mesh: meshes.add(Mesh::from(shape::Icosphere { radius: 0.2, subdivisions: 16})),
    //         material: materials.add(Color::rgb(0.67, 0.84, 0.92).into()),
    //         transform: Transform::from_xyz(0.0, 0.0, 0.0),
    //         ..default()
    //     })
    //     .insert(Mass { mass: 1000000.0 })
    //     .insert(CelestialBody {
    //         velocity: Vec3::new(0.0, 0.4, 0.0),
    //     })
    //     .insert(Name::new("Planet"));
}
