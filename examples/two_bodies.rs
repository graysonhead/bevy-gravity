use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};

use gravity::*;

use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins)
        .add_plugins(EguiPlugin::default())
        .add_plugins(WorldInspectorPlugin::new())
        // Use planetary scale with faster time for better visualization
        .add_plugins(CelestialBodyPlugin {
            config: GravityConfig {
                meters_per_unit: 1e6,              // 1000 km per unit (same as planetary())
                kilograms_per_mass_unit: 5.972e24, // Earth masses
                seconds_per_time_unit: 100.0,      // Accelerated physics for faster orbits
            },
        })
        .add_plugins(LogDiagnosticsPlugin::default())
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_systems(Startup, (spawn_camera, spawn_scene))
        .run();
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 8.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
    ));
}

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<GravityConfig>,
) {
    // Add lighting
    commands.spawn((
        PointLight {
            intensity: 1500.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));

    // === Real-World Inspired Masses ===
    // Using Earth as the central body (5.972e24 kg) and Moon as orbiter (7.342e22 kg)
    // At planetary scale: 1 Bevy unit = 1000 km
    // Earth-Moon distance ≈ 384,400 km ≈ 384 Bevy units
    // But we'll use a closer orbit (3 units = 3000 km) for better visualization

    // Central body: Earth-like planet
    let earth_sphere_mesh = meshes.add(Sphere::new(0.8));
    let earth_mass = Mass::earth();

    commands.spawn((
        Mesh3d(earth_sphere_mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.7, 1.0), // Earth-like blue
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 0.0),
        earth_mass.clone(),
        CelestialBody {
            velocity: Vec3::ZERO, // Stationary
        },
        PathPrediction {
            display_path: true,
            path_color: Color::srgb(0.0, 1.0, 0.0), // Green path for Earth
            max_display_points: 1000,
        },
        Name::new("Earth"),
    ));

    // Orbiting body: Moon-like satellite
    let moon_sphere_mesh = meshes.add(Sphere::new(0.3));
    let orbital_position = Vec3::new(3.0, 0.0, 0.0); // 3 Bevy units = 3000 km (much closer than real Moon)
    let orbit_axis = Vec3::Y; // Orbit around Y-axis (so orbit occurs in X-Z plane)

    // Calculate the exact velocity needed for a stable circular orbit
    let orbital_velocity = gravity::calculate_orbital_velocity_vector(
        &config,
        &earth_mass,
        orbital_position,
        orbit_axis,
    );

    let moon_mass = Mass::moon();

    commands.spawn((
        Mesh3d(moon_sphere_mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.7), // Moon-like gray
            ..default()
        })),
        Transform::from_translation(orbital_position),
        moon_mass.clone(),
        CelestialBody {
            velocity: orbital_velocity,
        },
        PathPrediction {
            display_path: true,
            path_color: Color::srgb(1.0, 1.0, 0.0), // Yellow path for Moon
            max_display_points: 1000,
        },
        Name::new("Moon"),
    ));

    // Print some info about the simulation
    let orbital_radius = orbital_position.length();
    let orbital_speed = gravity::calculate_orbital_velocity(&config, &earth_mass, orbital_radius);
    let real_distance_km = config.units_to_meters(orbital_radius) / 1000.0;
    let real_speed_kmh = config.units_to_meters(orbital_speed) * 3.6; // Convert m/s to km/h

    info!("=== Two Bodies Orbital Simulation ===");
    info!(
        "Scale: 1 Bevy unit = {} km",
        config.meters_per_unit / 1000.0
    );
    info!("Central body: Earth ({:.2e} kg)", earth_mass.kilograms);
    info!("Orbiting body: Moon ({:.2e} kg)", moon_mass.kilograms);
    info!(
        "Orbital distance: {:.1} Bevy units ({:.0} km)",
        orbital_radius, real_distance_km
    );
    info!(
        "Orbital speed: {:.4} Bevy units/s ({:.0} km/h)",
        orbital_speed, real_speed_kmh
    );
    info!("Camera positioned above, looking down on the orbital plane");
}
