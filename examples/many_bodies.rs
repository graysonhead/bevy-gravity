use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};

use gravity::*;

use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};


use rand::{distributions::Standard, Rng};

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins)
        .add_plugins(EguiPlugin::default())
        .add_plugins(WorldInspectorPlugin::new())
        // .add_plugins(PanOrbitCameraPlugin)
        .add_plugins(CelestialBodyPlugin)
        .add_plugins(LogDiagnosticsPlugin::default())
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        // .add_plugins(DefaultPickingPlugins)
        // .add_plugins(DebugLinesPlugin::with_depth_test(true))
        .add_systems(Startup, (spawn_camera, spawn_scene))
        .run();
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-2.0, 2.5, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        PointLight {
            intensity: 1500.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));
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

        let sphere_mesh = meshes.add(Sphere::new(0.45));

        commands.spawn((
            Mesh3d(sphere_mesh.clone()),
            MeshMaterial3d(materials.add(StandardMaterial { ..default() })),
            Transform::from_xyz(x_offset, y_offset, z_offset),
            Mass {
                mass: size * 1000000.0,
            },
            CelestialBody {
                velocity: Vec3::new(x_initial_velocity, y_initial_velocity, z_initial_velocity),
            },
            Name::new(format!("Planet_{}", i)),
        ));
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
