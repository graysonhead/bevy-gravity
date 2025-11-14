use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};

use bevy_gravity::*;

/// Marker component for the controls panel UI
#[derive(Component)]
struct ControlsPanel;

/// Marker component for the energy display UI
#[derive(Component)]
struct EnergyDisplay;

/// Marker component for the time scale display UI
#[derive(Component)]
struct TimeScaleDisplay;

/// Component to mark a camera that should track a specific celestial body
#[derive(Component)]
struct CameraTracker {
    target_name: String,
    offset: Vec3,
}

/// Resource to store the initial state of the orbiter for reset functionality
#[derive(Resource)]
struct OrbiterInitialState {
    position: Vec3,
    velocity: Vec3,
}

/// Type alias for query of celestial bodies without camera tracker (for camera tracking system)
type BodyTransformQuery<'w, 's> = Query<'w, 's, (&'static Transform, &'static Name), (With<CelestialBody>, Without<CameraTracker>)>;

pub fn main() {
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Gravity WASM - Two Bodies Orbital Simulation".into(),
                canvas: Some("#bevy".to_owned()),
                resolution: (1200, 1000).into(),
                ..default()
            }),
            ..default()
        }))
        // Use planetary scale for realistic simulation
        .add_plugins(CelestialBodyPlugin {
            config: GravityConfig {
                length_scale: bevy_gravity::Length::from_kilometers(1000.0), // 1000 km per unit (same as planetary())
                mass_scale: bevy_gravity::Mass::earth(),                     // Earth masses
            },
            ..default()
        })
        // Override path prediction config for longer predictions
        .insert_resource(bevy_gravity::PathPredictionConfig {
            prediction_steps: 100000, // Predict many steps into the future for complete orbits
            prediction_timestep: bevy_gravity::TimeInterval::from_seconds(1.0 / 60.0),
            enabled: true,
            auto_disable_threshold: None, // Auto-disable at 100x+ speed
        })
        .add_plugins(LogDiagnosticsPlugin::default())
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_systems(
            Startup,
            (
                spawn_camera,
                spawn_scene,
                spawn_controls_ui,
                spawn_energy_ui,
                spawn_time_scale_ui,
            ),
        )
        .add_systems(
            Update,
            (
                handle_velocity_controls,
                handle_ui_controls,
                handle_time_scale_controls,
                update_energy_display,
                update_time_scale_display,
                update_camera_tracking,
            ),
        )
        .run();
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 8.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        CameraTracker {
            target_name: "Earth".to_string(),
            offset: Vec3::new(0.0, 8.0, 0.0),
        },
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

    // === Compact High-Speed Simulation ===
    // Using much smaller scale for faster orbital periods
    // At this scale: 1 Bevy unit = 1000 km (same as before)
    // But using much closer orbits and smaller masses for faster simulation

    // Central body: Smaller mass for faster orbits
    let earth_sphere_mesh = meshes.add(Sphere::new(0.4));
    let earth_mass = Mass::earth(); // Much smaller than Earth for faster orbits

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
            max_display_points: 1000000,
        },
        Name::new("Central Body"),
    ));

    // Orbiting body: Close, fast orbit
    let moon_sphere_mesh = meshes.add(Sphere::new(0.15));
    let orbital_position = Vec3::new(1.0, 0.0, 0.0); // Much closer: 1 Bevy unit = 1000 km
    let orbit_axis = Vec3::Y; // Orbit around Y-axis (so orbit occurs in X-Z plane)

    // Calculate the exact velocity needed for a stable circular orbit
    let orbital_velocity = bevy_gravity::calculate_orbital_velocity_vector(
        &config,
        &earth_mass,
        orbital_position,
        orbit_axis,
    );

    let moon_mass = Mass::from_kg(1e15); // Much smaller orbiting body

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
            path_color: Color::srgb(1.0, 1.0, 0.0), // Yellow path for orbiter
            max_display_points: 1000000,
        },
        Name::new("Orbiter"),
    ));

    // Store initial state for reset functionality
    commands.insert_resource(OrbiterInitialState {
        position: orbital_position,
        velocity: orbital_velocity,
    });

    // Print some info about the simulation
    let orbital_radius = orbital_position.length();
    let orbital_radius_length =
        bevy_gravity::Length::from_meters(config.units_to_meters(orbital_radius));
    let orbital_speed =
        bevy_gravity::calculate_orbital_velocity(&config, &earth_mass, &orbital_radius_length);
    let real_distance_km = config.units_to_meters(orbital_radius) / 1000.0;
    let real_speed_kmh = config.units_to_meters(orbital_speed) * 3.6; // Convert m/s to km/h

    info!("=== Compact High-Speed Orbital Simulation ===");
    info!(
        "Scale: 1 Bevy unit = {} km",
        config.length_scale.kilometers()
    );
    info!("Central body: ({:.2e} kg)", earth_mass.kilograms);
    info!("Orbiting body: ({:.2e} kg)", moon_mass.kilograms);
    info!(
        "Orbital distance: {:.1} Bevy units ({:.0} km)",
        orbital_radius, real_distance_km
    );
    info!(
        "Orbital speed: {:.4} Bevy units/s ({:.0} km/h)",
        orbital_speed, real_speed_kmh
    );
    info!("*** Fast orbit for quick visualization without time acceleration ***");
    info!("Camera positioned above, looking down on the orbital plane");
    info!("Controls:");
    info!("  Up/W: Increase orbiter velocity");
    info!("  Down/S: Decrease orbiter velocity");
    info!("  R: Set orbiter to circular orbit");
    info!("  P: Pin/Unpin central body");
    info!("  T: Reset central body to origin");
    info!("  F1: Toggle controls panel");
}

fn spawn_controls_ui(mut commands: Commands) {
    // Create the main controls panel
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(20.0),
                right: Val::Px(20.0),
                width: Val::Px(280.0),
                padding: UiRect::all(Val::Px(15.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            BorderRadius::all(Val::Px(10.0)),
            ControlsPanel,
        ))
        .with_children(|parent| {
            // Title
            parent.spawn((
                Text::new("Controls"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 1.0, 1.0)),
                Node {
                    margin: UiRect::bottom(Val::Px(10.0)),
                    ..default()
                },
            ));

            // Control descriptions
            let controls = [
                "Up / W: Increase orbiter velocity",
                "Down / S: Decrease orbiter velocity",
                "R: Set orbiter to circular orbit",
                "O: Reset orbiter to start position",
                "P: Pin/Unpin central body",
                "T: Reset central body to origin",
                "",
                "Time Controls:",
                "Space: Pause/Resume",
                "+ / Page Up: Increase time speed",
                "- / Page Down: Decrease time speed",
                "1: Reset to normal speed",
                "0: Precision mode (0.1x)",
                "",
                "F1: Toggle this panel",
            ];

            for control in controls.iter() {
                parent.spawn((
                    Text::new(*control),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.9, 0.9, 0.9)),
                    Node {
                        margin: UiRect::bottom(Val::Px(4.0)),
                        ..default()
                    },
                ));
            }
        });
}

fn spawn_energy_ui(mut commands: Commands) {
    // Create the energy display panel
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(20.0),
                left: Val::Px(20.0),
                width: Val::Px(300.0),
                padding: UiRect::all(Val::Px(15.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            BorderRadius::all(Val::Px(10.0)),
            EnergyDisplay,
        ))
        .with_children(|parent| {
            // Title
            parent.spawn((
                Text::new("System Energy"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 1.0, 1.0)),
                Node {
                    margin: UiRect::bottom(Val::Px(10.0)),
                    ..default()
                },
            ));

            // Kinetic Energy
            parent.spawn((
                Text::new("Kinetic: -- J"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.3, 1.0, 0.3)),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                Name::new("KineticEnergyText"),
            ));

            // Potential Energy
            parent.spawn((
                Text::new("Potential: -- J"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.3, 0.3)),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                Name::new("PotentialEnergyText"),
            ));

            // Total Energy
            parent.spawn((
                Text::new("Total: -- J"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 1.0, 0.3)),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                Name::new("TotalEnergyText"),
            ));
        });
}

fn spawn_time_scale_ui(mut commands: Commands) {
    // Create the time scale display panel
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(20.0),
                left: Val::Px(20.0),
                width: Val::Px(200.0),
                padding: UiRect::all(Val::Px(15.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            BorderRadius::all(Val::Px(10.0)),
            TimeScaleDisplay,
        ))
        .with_children(|parent| {
            // Title
            parent.spawn((
                Text::new("Time Scale"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 1.0, 1.0)),
                Node {
                    margin: UiRect::bottom(Val::Px(10.0)),
                    ..default()
                },
            ));

            // Current speed display
            parent.spawn((
                Text::new("1x"),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(Color::srgb(0.3, 1.0, 0.3)), // Green for normal speed
                Node {
                    margin: UiRect::bottom(Val::Px(8.0)),
                    ..default()
                },
                Name::new("TimeScaleText"),
            ));

            // Steps per frame indicator (for transparency)
            parent.spawn((
                Text::new("1 step/frame"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.7, 0.7, 0.7)),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                Name::new("StepsPerFrameText"),
            ));
        });
}

fn handle_ui_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut panel_query: Query<&mut Visibility, With<ControlsPanel>>,
) {
    // Toggle controls panel with F1
    if keyboard.just_pressed(KeyCode::F1) {
        for mut visibility in panel_query.iter_mut() {
            *visibility = match *visibility {
                Visibility::Visible => Visibility::Hidden,
                Visibility::Hidden => Visibility::Visible,
                Visibility::Inherited => Visibility::Hidden,
            };
        }
    }
}

fn handle_time_scale_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut time_scale: ResMut<bevy_gravity::TimeScale>,
) {
    // Pause/Resume with Space
    if keyboard.just_pressed(KeyCode::Space) {
        time_scale.toggle_pause();
        info!("Time scale: {}", time_scale.speed_display());
    }

    // Increase time scale with + or Page Up
    if keyboard.just_pressed(KeyCode::Equal) || keyboard.just_pressed(KeyCode::PageUp) {
        time_scale.step_up();
        info!("Time scale: {}", time_scale.speed_display());
    }

    // Decrease time scale with - or Page Down
    if keyboard.just_pressed(KeyCode::Minus) || keyboard.just_pressed(KeyCode::PageDown) {
        time_scale.step_down();
        info!("Time scale: {}", time_scale.speed_display());
    }

    // Reset to normal speed with 1
    if keyboard.just_pressed(KeyCode::Digit1) {
        time_scale.reset();
        info!("Time scale: {}", time_scale.speed_display());
    }

    // Precision mode with 0
    if keyboard.just_pressed(KeyCode::Digit0) {
        time_scale.set_scale(0.1);
        info!("Time scale: {}", time_scale.speed_display());
    }
}

fn handle_velocity_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut all_bodies: Query<(Entity, &mut CelestialBody, &mut Transform, &Name)>,
    pinned_query: Query<Entity, With<Pinned>>,
    initial_state: Res<OrbiterInitialState>,
) {
    // Handle Moon velocity controls
    let velocity_change_percent = 0.05; // 5% change per keypress

    // First, find Earth's position (we need this before modifying anything)
    let mut earth_position = Vec3::ZERO;
    for (_entity, _body, transform, name) in &all_bodies {
        if name.as_str() == "Earth" {
            earth_position = transform.translation;
            break;
        }
    }

    // Orbiter velocity controls - find Orbiter and apply changes
    for (_entity, mut celestial_body, mut transform, name) in &mut all_bodies {
        if name.as_str() == "Orbiter" {
            let mut velocity_modified = false;

            // Increase velocity with Up Arrow or W key
            if keyboard.just_pressed(KeyCode::ArrowUp) || keyboard.just_pressed(KeyCode::KeyW) {
                let velocity_magnitude = celestial_body.velocity.length();
                if velocity_magnitude > 0.0 {
                    let new_magnitude = velocity_magnitude * (1.0 + velocity_change_percent);
                    celestial_body.velocity = celestial_body.velocity.normalize() * new_magnitude;
                    velocity_modified = true;
                    info!(
                        "Moon velocity increased to: {:.6}",
                        celestial_body.velocity.length()
                    );
                }
            }

            // Decrease velocity with Down Arrow or S key
            if keyboard.just_pressed(KeyCode::ArrowDown) || keyboard.just_pressed(KeyCode::KeyS) {
                let velocity_magnitude = celestial_body.velocity.length();
                if velocity_magnitude > 0.0 {
                    let new_magnitude = velocity_magnitude * (1.0 - velocity_change_percent);
                    celestial_body.velocity = celestial_body.velocity.normalize() * new_magnitude;
                    velocity_modified = true;
                    info!(
                        "Moon velocity decreased to: {:.6}",
                        celestial_body.velocity.length()
                    );
                }
            }

            // Reset to circular orbital velocity with R key
            if keyboard.just_pressed(KeyCode::KeyR) {
                // Calculate Moon's current position relative to Earth
                let moon_position = transform.translation;
                let relative_position = moon_position - earth_position;
                let orbit_axis = Vec3::Y; // Orbit around Y-axis

                // Use the same config as our simulation
                let config = GravityConfig {
                    length_scale: bevy_gravity::Length::from_kilometers(1000.0),
                    mass_scale: bevy_gravity::Mass::earth(),
                };
                let earth_mass = Mass::earth();

                // Calculate circular orbital velocity for current position
                let orbital_velocity = bevy_gravity::calculate_orbital_velocity_vector(
                    &config,
                    &earth_mass,
                    relative_position,
                    orbit_axis,
                );

                celestial_body.velocity = orbital_velocity;
                velocity_modified = true;
                let orbital_distance = relative_position.length();
                info!(
                    "Orbiter velocity set to circular orbit: {:.3} units/s at distance {:.3}",
                    celestial_body.velocity.length(),
                    orbital_distance
                );
            }

            // Reset to initial position and velocity with O key
            if keyboard.just_pressed(KeyCode::KeyO) {
                transform.translation = initial_state.position;
                celestial_body.velocity = initial_state.velocity;
                velocity_modified = true;
                info!(
                    "Orbiter reset to initial state: pos={:?}, vel={:?}",
                    initial_state.position, initial_state.velocity
                );
            }

            if velocity_modified {
                break;
            }
        }
    }

    // Handle Central Body pin/unpin and reset controls
    // Pin/Unpin Central Body with P key
    if keyboard.just_pressed(KeyCode::KeyP) {
        // Find Central Body entity
        for (entity, _, _, name) in &all_bodies {
            if name.as_str() == "Central Body" {
                if pinned_query.contains(entity) {
                    // Unpin Central Body
                    bevy_gravity::unpin_body(&mut commands, entity);
                    info!("Central Body unpinned - now free to move");
                } else {
                    // Pin Central Body
                    bevy_gravity::pin_body(&mut commands, entity);
                    info!("Central Body pinned - position fixed");
                }
                break;
            }
        }
    }

    // Reset Central Body position with T key
    if keyboard.just_pressed(KeyCode::KeyT) {
        for (_entity, mut celestial_body, mut transform, name) in &mut all_bodies {
            if name.as_str() == "Central Body" {
                // Reset Central Body to origin
                transform.translation = Vec3::ZERO;
                celestial_body.velocity = Vec3::ZERO;

                info!("Central Body reset to origin");
                break;
            }
        }
    }
}

fn update_energy_display(
    mut text_query: Query<(&mut Text, &Name)>,
    bodies_with_velocity: Query<(&CelestialBody, &Mass)>,
    bodies_with_position: Query<(Entity, &Mass, &GlobalTransform)>,
    config: Res<GravityConfig>,
) {
    // Calculate energies
    let kinetic_energy = bevy_gravity::calculate_total_kinetic_energy(&config, &bodies_with_velocity);
    let potential_energy =
        bevy_gravity::calculate_total_potential_energy(&config, &bodies_with_position);
    let total_energy = kinetic_energy + potential_energy;

    // Helper function to format energy values in scientific notation
    let format_energy = |energy: f32| -> String {
        if energy.abs() < 1e-3 || energy.abs() > 1e6 {
            format!("{:.2e} J", energy)
        } else {
            format!("{:.2} J", energy)
        }
    };

    // Update text displays
    for (mut text, name) in text_query.iter_mut() {
        match name.as_str() {
            "KineticEnergyText" => {
                **text = format!("Kinetic: {}", format_energy(kinetic_energy));
            }
            "PotentialEnergyText" => {
                **text = format!("Potential: {}", format_energy(potential_energy));
            }
            "TotalEnergyText" => {
                **text = format!("Total: {}", format_energy(total_energy));
            }
            _ => {}
        }
    }
}

fn update_time_scale_display(
    mut text_query: Query<(&mut Text, &mut TextColor, &Name)>,
    time_scale: Res<bevy_gravity::TimeScale>,
) {
    // Calculate steps for display (but don't consume the accumulator)
    let temp_scale = time_scale.clone();
    let steps_this_frame = if temp_scale.paused {
        0
    } else if temp_scale.scale >= 1.0 {
        temp_scale.scale.floor() as u32
    } else {
        // For sub-1x speeds, show fractional info
        1
    };

    for (mut text, mut color, name) in text_query.iter_mut() {
        match name.as_str() {
            "TimeScaleText" => {
                **text = time_scale.speed_display();

                // Color coding for different speeds
                *color = if time_scale.paused {
                    TextColor(Color::srgb(0.5, 0.5, 0.5)) // Gray for paused
                } else if time_scale.scale < 1.0 {
                    TextColor(Color::srgb(0.3, 0.3, 1.0)) // Blue for slow motion
                } else if time_scale.scale == 1.0 {
                    TextColor(Color::srgb(0.3, 1.0, 0.3)) // Green for normal
                } else if time_scale.scale <= 10.0 {
                    TextColor(Color::srgb(1.0, 1.0, 0.3)) // Yellow for moderate acceleration
                } else {
                    TextColor(Color::srgb(1.0, 0.3, 0.3)) // Red for high acceleration
                };
            }
            "StepsPerFrameText" => {
                if time_scale.paused {
                    **text = "Paused".to_string();
                } else if time_scale.scale < 1.0 {
                    **text = format!("~{:.1} steps/sec", time_scale.scale * 60.0);
                } else {
                    **text = format!("{} steps/frame", steps_this_frame);
                }
            }
            _ => {}
        }
    }
}

fn update_camera_tracking(
    mut camera_query: Query<(&mut Transform, &CameraTracker)>,
    body_query: BodyTransformQuery,
) {
    for (mut camera_transform, tracker) in camera_query.iter_mut() {
        // Find the target body
        for (body_transform, name) in &body_query {
            if name.as_str() == tracker.target_name {
                let target_position = body_transform.translation;
                let new_camera_position = target_position + tracker.offset;

                // Update camera position and look at target
                camera_transform.translation = new_camera_position;
                *camera_transform = camera_transform.looking_at(target_position, Vec3::Z);
                break;
            }
        }
    }
}
