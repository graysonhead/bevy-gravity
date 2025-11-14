use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};

use bevy_gravity::*;

use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins)
        .add_plugins(EguiPlugin::default())
        .add_plugins(WorldInspectorPlugin::new())
        // Use planetary scale for realistic simulation
        .add_plugins(CelestialBodyPlugin {
            config: GravityConfig {
                length_scale: bevy_gravity::Length::from_kilometers(1000.0), // 1000 km per unit
                mass_scale: bevy_gravity::Mass::earth(),                     // Earth masses
            },
            ..default()
        })
        .add_plugins(LogDiagnosticsPlugin::default())
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_systems(Startup, (spawn_camera, spawn_scene))
        .add_systems(Update, keyboard_controls)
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

    // === Pinned Central Body Example ===
    // Using Earth as the central body (5.972e24 kg) and Moon as orbiter (7.342e22 kg)
    // At planetary scale: 1 Bevy unit = 1000 km
    // We'll pin the Earth so it remains perfectly stationary

    // Central body: Earth-like planet (PINNED)
    let earth_sphere_mesh = meshes.add(Sphere::new(0.8));
    let earth_mass = Mass::earth();

    let _earth_entity = commands
        .spawn((
            Mesh3d(earth_sphere_mesh),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.1, 0.5, 0.9), // Darker blue to indicate pinned
                emissive: LinearRgba::rgb(0.05, 0.1, 0.2), // Slight glow to show it's special
                ..default()
            })),
            Transform::from_xyz(0.0, 0.0, 0.0),
            earth_mass.clone(),
            CelestialBody {
                velocity: Vec3::ZERO, // Stationary
            },
            Pinned, // This body is pinned!
            Name::new("Earth (Pinned)"),
        ))
        .id();

    // Orbiting body: Moon-like satellite
    let moon_sphere_mesh = meshes.add(Sphere::new(0.3));
    let orbital_position = Vec3::new(3.0, 0.0, 0.0); // 3 Bevy units = 3000 km
    let orbit_axis = Vec3::Y; // Orbit around Y-axis (so orbit occurs in X-Z plane)

    // Calculate the exact velocity needed for a stable circular orbit
    let orbital_velocity = bevy_gravity::calculate_orbital_velocity_vector(
        &config,
        &earth_mass,
        orbital_position,
        orbit_axis,
    );

    let moon_mass = Mass::moon();

    let _moon_entity = commands
        .spawn((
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
            Name::new("Moon"),
        ))
        .id();

    // Add a second orbiting body for more interesting dynamics
    let asteroid_position = Vec3::new(-4.5, 0.0, 0.0);
    let asteroid_velocity = bevy_gravity::calculate_orbital_velocity_vector(
        &config,
        &earth_mass,
        asteroid_position,
        orbit_axis,
    );

    let _asteroid_entity = commands
        .spawn((
            Mesh3d(meshes.add(Sphere::new(0.15))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.6, 0.4, 0.2), // Brownish asteroid
                ..default()
            })),
            Transform::from_translation(asteroid_position),
            Mass::from_kg(1e20), // Much smaller mass
            CelestialBody {
                velocity: asteroid_velocity,
            },
            Name::new("Asteroid"),
        ))
        .id();

    // Print some info about the simulation
    let orbital_radius_bevy_units = orbital_position.length();
    let orbital_radius_meters = config.units_to_meters(orbital_radius_bevy_units);
    let orbital_radius_length = bevy_gravity::Length::from_meters(orbital_radius_meters);
    let orbital_speed = bevy_gravity::calculate_orbital_velocity(&config, &earth_mass, &orbital_radius_length);
    let real_distance_km = orbital_radius_meters / 1000.0;
    let real_speed_kmh = config.units_to_meters(orbital_speed) * 3.6; // Convert m/s to km/h

    info!("=== Pinned Orbit Simulation ===");
    info!(
        "Scale: 1 Bevy unit = {} km",
        config.length_scale.meters() / 1000.0
    );
    info!(
        "Central body: Earth ({:.2e} kg) - PINNED",
        earth_mass.kilograms
    );
    info!("Orbiting body: Moon ({:.2e} kg)", moon_mass.kilograms);
    info!(
        "Orbital distance: {:.1} Bevy units ({:.0} km)",
        orbital_radius_bevy_units, real_distance_km
    );
    info!(
        "Orbital speed: {:.4} Bevy units/s ({:.0} km/h)",
        orbital_speed, real_speed_kmh
    );
    info!("The pinned Earth will remain perfectly stationary!");
    info!("Press 'H' for keyboard controls to pin/unpin bodies during simulation!");
}

fn keyboard_controls(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    celestial_bodies: Query<(Entity, &Name, Option<&Pinned>), With<CelestialBody>>,
    mut integrator_config: ResMut<IntegratorConfig>,
) {
    // List all bodies and their current pin status on startup and when keys are pressed
    if keyboard.just_pressed(KeyCode::KeyH) {
        info!("=== Keyboard Controls ===");
        info!("Press '1' to toggle Earth pin status");
        info!("Press '2' to toggle Moon pin status");
        info!("Press '3' to toggle Asteroid pin status");
        info!("Press 'I' to toggle integrator (Symplectic Euler ↔ Leapfrog)");
        info!("Press 'H' to show this help");
        info!("=== Current Status ===");
        for (_entity, name, pinned) in &celestial_bodies {
            if pinned.is_some() {
                info!("{} - PINNED", name.as_str());
            } else {
                info!("{} - FREE", name.as_str());
            }
        }
        info!("Integrator: {:?}", integrator_config.method);
    }

    // Toggle integrator
    if keyboard.just_pressed(KeyCode::KeyI) {
        integrator_config.method = match integrator_config.method {
            IntegratorType::SymplecticEuler => IntegratorType::Leapfrog,
            IntegratorType::Leapfrog => IntegratorType::SymplecticEuler,
        };
        info!("🔄 Switched to {:?} integrator", integrator_config.method);
    }

    // Toggle pinning based on keyboard input
    if keyboard.just_pressed(KeyCode::Digit1) {
        for (entity, name, pinned) in &celestial_bodies {
            if name.as_str().contains("Earth") {
                if pinned.is_some() {
                    unpin_body(&mut commands, entity);
                    info!("🔓 Unpinned {}", name.as_str());
                } else {
                    pin_body(&mut commands, entity);
                    info!("📌 Pinned {}", name.as_str());
                }
                break;
            }
        }
    }

    if keyboard.just_pressed(KeyCode::Digit2) {
        for (entity, name, pinned) in &celestial_bodies {
            if name.as_str().contains("Moon") {
                if pinned.is_some() {
                    unpin_body(&mut commands, entity);
                    info!("🔓 Unpinned {}", name.as_str());
                } else {
                    pin_body(&mut commands, entity);
                    info!("📌 Pinned {}", name.as_str());
                }
                break;
            }
        }
    }

    if keyboard.just_pressed(KeyCode::Digit3) {
        for (entity, name, pinned) in &celestial_bodies {
            if name.as_str().contains("Asteroid") {
                if pinned.is_some() {
                    unpin_body(&mut commands, entity);
                    info!("🔓 Unpinned {}", name.as_str());
                } else {
                    pin_body(&mut commands, entity);
                    info!("📌 Pinned {}", name.as_str());
                }
                break;
            }
        }
    }
}
