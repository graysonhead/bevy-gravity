use bevy::prelude::*;
use bevy_gravity::{CelestialBodyPlugin, GravityConfig, Mass, CelestialBody, PathPrediction};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(CelestialBodyPlugin {
            config: GravityConfig::planetary(),
            ..default()
        })
        .insert_resource(TimeScale(1.0))
        .add_systems(Startup, (setup, spawn_controls_ui))
        .add_systems(Update, (
            time_scale_controls,
            update_time_scale,
            moon_velocity_controls,
            toggle_controls_panel,
        ))
        .run();
}

#[derive(Resource)]
struct TimeScale(f32);

#[derive(Component)]
struct Moon;

#[derive(Component)]
struct ControlsPanel;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<GravityConfig>,
) {
    // Camera
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 5.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
    ));

    // Sun (center, pinned) - Very massive to keep earth in orbit
    let sun_mass = Mass::from_kg(1.0e28);
    let sun_mesh = meshes.add(Sphere::new(0.3));
    commands.spawn((
        Mesh3d(sun_mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.9, 0.2),
            emissive: Color::srgb(1.0, 0.8, 0.0).into(),
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 0.0),
        sun_mass.clone(),
        CelestialBody { velocity: Vec3::ZERO },
        bevy_gravity::Pinned,
        PathPrediction {
            display_path: true,
            path_color: Color::srgb(1.0, 0.9, 0.2),
            max_display_points: 500,
        },
    ));

    // Earth (orbiting sun)
    let earth_position = Vec3::new(2.0, 0.0, 0.0);
    let orbit_axis = Vec3::Y; // Orbit in X-Z plane
    let earth_velocity = bevy_gravity::calculate_orbital_velocity_vector(
        &config,
        &sun_mass,
        earth_position,
        orbit_axis,
    );

    // Earth mass much heavier than moon for stable moon orbit
    let earth_mass = Mass::from_kg(5.0e25);
    let earth_mesh = meshes.add(Sphere::new(0.10)); // Smaller visual size
    commands.spawn((
        Mesh3d(earth_mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.5, 1.0),
            ..default()
        })),
        Transform::from_translation(earth_position),
        earth_mass.clone(),
        CelestialBody { velocity: earth_velocity },
        PathPrediction {
            display_path: true,
            path_color: Color::srgb(0.2, 0.5, 1.0),
            max_display_points: 500,
        },
    ));

    // Moon (orbiting earth) - Closer and lighter for more stable orbit
    // Position relative to earth, velocity is earth's velocity + orbital velocity around earth
    let moon_offset = Vec3::new(0.20, 0.0, 0.0); // Even closer to earth
    let moon_position = earth_position + moon_offset;
    let moon_orbital_velocity = bevy_gravity::calculate_orbital_velocity_vector(
        &config,
        &earth_mass,
        moon_offset,
        orbit_axis,
    );
    // Reduce moon's orbital velocity slightly to account for sun's influence
    let moon_velocity = earth_velocity + moon_orbital_velocity * 0.75;

    let moon_mesh = meshes.add(Sphere::new(0.035)); // Even smaller moon
    commands.spawn((
        Mesh3d(moon_mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 1.0, 0.3), // Green
            ..default()
        })),
        Transform::from_translation(moon_position),
        Mass::from_kg(1.0e23), // Much lighter moon
        CelestialBody { velocity: moon_velocity },
        PathPrediction {
            display_path: true,
            path_color: Color::srgb(0.2, 1.0, 0.3), // Green path
            max_display_points: 500,
        },
        Moon, // Tag the moon for velocity controls
    ));

    // Light
    commands.spawn((
        PointLight {
            intensity: 1500.0,
            ..default()
        },
        Transform::from_xyz(4.0, 5.0, 4.0),
    ));
}

fn spawn_controls_ui(mut commands: Commands) {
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
                "Moon Velocity:",
                "Up / W: Increase moon velocity",
                "Down / S: Decrease moon velocity",
                "",
                "Time Controls:",
                "+ / =: Increase time speed",
                "- / _: Decrease time speed",
                "0: Reset to normal speed",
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

fn moon_velocity_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut moon_query: Query<&mut CelestialBody, With<Moon>>,
) {
    for mut moon_body in moon_query.iter_mut() {
        let velocity_change = 0.005; // 0.5% increments for precision

        if keyboard.just_pressed(KeyCode::ArrowUp) || keyboard.just_pressed(KeyCode::KeyW) {
            moon_body.velocity *= 1.0 + velocity_change;
            println!("Moon velocity increased: {:.4}", moon_body.velocity.length());
        }
        if keyboard.just_pressed(KeyCode::ArrowDown) || keyboard.just_pressed(KeyCode::KeyS) {
            moon_body.velocity *= 1.0 - velocity_change;
            println!("Moon velocity decreased: {:.4}", moon_body.velocity.length());
        }
    }
}

fn time_scale_controls(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut time_scale: ResMut<TimeScale>,
) {
    if keyboard.just_pressed(KeyCode::Equal) || keyboard.just_pressed(KeyCode::NumpadAdd) {
        time_scale.0 *= 1.5;
        println!("Time scale: {:.1}x", time_scale.0);
    }
    if keyboard.just_pressed(KeyCode::Minus) || keyboard.just_pressed(KeyCode::NumpadSubtract) {
        time_scale.0 /= 1.5;
        println!("Time scale: {:.1}x", time_scale.0);
    }
    if keyboard.just_pressed(KeyCode::Digit0) || keyboard.just_pressed(KeyCode::Numpad0) {
        time_scale.0 = 1.0;
        println!("Time scale: {:.1}x", time_scale.0);
    }
}

fn update_time_scale(
    time_scale: Res<TimeScale>,
    mut time: ResMut<Time<Virtual>>,
) {
    time.set_relative_speed(time_scale.0);
}

fn toggle_controls_panel(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut panel_query: Query<&mut Visibility, With<ControlsPanel>>,
) {
    if keyboard.just_pressed(KeyCode::F1) {
        for mut visibility in panel_query.iter_mut() {
            *visibility = match *visibility {
                Visibility::Visible => Visibility::Hidden,
                _ => Visibility::Visible,
            };
        }
    }
}
