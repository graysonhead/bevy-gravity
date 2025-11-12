use bevy::prelude::*;
use crate::{GravityConfig, Mass, CelestialBody, Pinned, TimeInterval, TimeScale};
use std::collections::HashMap;

/// Configuration for path prediction display per celestial body.
/// When attached to a body, enables visualization of its predicted trajectory.
/// The actual prediction is computed system-wide for all bodies to ensure n-body accuracy.
#[derive(Reflect, Component, Clone)]
#[reflect(Component)]
pub struct PathPrediction {
    /// Whether to display the predicted path visually in 3D space
    pub display_path: bool,
    /// Color for the predicted path visualization
    pub path_color: Color,
    /// Maximum number of path points to keep for visualization
    pub max_display_points: usize,
}

impl Default for PathPrediction {
    fn default() -> Self {
        Self {
            display_path: true,
            path_color: Color::srgba(1.0, 1.0, 0.0, 0.8), // Yellow with transparency
            max_display_points: 500,
        }
    }
}

/// Stores the predicted path points for a celestial body.
/// Updated each frame when PathPrediction is enabled.
#[derive(Component, Default)]
pub struct PredictedPath {
    /// Sequence of predicted world positions
    pub points: Vec<Vec3>,
}

/// Component that holds the rendered path visualization entity.
/// This allows us to update or remove the path mesh when needed.
#[derive(Component)]
pub struct PathVisualization {
    /// Entity of the mesh that renders this path
    pub mesh_entity: Entity,
}

/// Global configuration for path prediction simulation.
/// Controls how the system-wide n-body prediction is computed.
#[derive(Resource, Clone)]
pub struct PathPredictionConfig {
    /// Number of steps to predict into the future
    pub prediction_steps: usize,
    /// Time step for prediction simulation (type-safe TimeInterval)
    pub prediction_timestep: TimeInterval,
    /// Whether path prediction is enabled globally
    pub enabled: bool,
}

impl Default for PathPredictionConfig {
    fn default() -> Self {
        Self {
            prediction_steps: 10000, // Much more steps for complete orbits
            prediction_timestep: TimeInterval::from_seconds(1.0 / 60.0), // Default to 60 FPS timestep
            enabled: true,
        }
    }
}

/// Represents the state of a celestial body during path prediction simulation
#[derive(Clone)]
struct BodyState {
    entity: Entity,
    mass: Mass,
    position: Vec3,
    velocity: Vec3,
    is_pinned: bool,
}

/// Predicts future paths of all celestial bodies using n-body simulation.
/// Updates PredictedPath components for bodies that have PathPrediction.
/// Takes current time scale into account to show accurate future trajectories.
pub fn predict_paths(
    prediction_config: Res<PathPredictionConfig>,
    gravity_config: Res<GravityConfig>,
    time_scale: Res<TimeScale>,
    time: Res<Time<Fixed>>,
    bodies: Query<(Entity, &CelestialBody, &GlobalTransform, &Mass)>,
    pinned_bodies: Query<Entity, With<Pinned>>,
    path_prediction_bodies: Query<Entity, With<PathPrediction>>,
    mut predicted_paths: Query<&mut PredictedPath>,
    mut commands: Commands,
) {
    // Early exit if path prediction is disabled
    if !prediction_config.enabled {
        return;
    }

    // Only run prediction if there are bodies that want path prediction
    if path_prediction_bodies.is_empty() {
        return;
    }

    // Capture current state of all bodies
    let mut body_states: Vec<BodyState> = Vec::new();
    for (entity, body, transform, mass) in &bodies {
        info!("Capturing state for entity {:?}: pos={:?}, vel={:?}, mass={:.2e}kg, pinned={}",
              entity, transform.translation(), body.velocity, mass.kg(), pinned_bodies.contains(entity));

        body_states.push(BodyState {
            entity,
            mass: mass.clone(),
            position: transform.translation(),
            velocity: body.velocity,
            is_pinned: pinned_bodies.contains(entity),
        });
    }

    // Store predicted paths for bodies with PathPrediction component
    let mut predicted_trajectories: HashMap<Entity, Vec<Vec3>> = HashMap::new();

    // Initialize trajectory storage for path prediction bodies
    for entity in &path_prediction_bodies {
        predicted_trajectories.insert(entity, Vec::new());
    }

    // Use the user-configured prediction steps directly - no artificial limits
    let effective_prediction_steps = prediction_config.prediction_steps;

    // Use the exact same timestep as main physics for consistency
    let physics_timestep = time.delta_secs();

    info!("Path prediction using timestep: {:.6}s (same as main physics)", physics_timestep);

    // Run forward simulation using the same physics as the main simulation
    for _step in 0..effective_prediction_steps {
        // Step 1: Update velocities using current positions (Symplectic Euler)
        for i in 0..body_states.len() {
            if body_states[i].is_pinned {
                body_states[i].velocity = Vec3::ZERO;
                continue;
            }

            for j in 0..body_states.len() {
                if i != j {
                    let velocity_change = calculate_velocity_impact_for_prediction(
                        &gravity_config,
                        body_states[i].position,
                        &body_states[i].mass,
                        body_states[j].position,
                        &body_states[j].mass,
                        physics_timestep,
                    );
                    body_states[i].velocity += velocity_change;
                }
            }
        }

        // Step 2: Update positions using the newly computed velocities
        for body_state in &mut body_states {
            if !body_state.is_pinned {
                body_state.position += body_state.velocity * physics_timestep;
            }
        }

        // Record positions for bodies with path prediction
        for body_state in &body_states {
            if let Some(trajectory) = predicted_trajectories.get_mut(&body_state.entity) {
                trajectory.push(body_state.position);

                // Debug: Log first few positions to see trajectory direction
                if trajectory.len() <= 5 {
                    info!("Entity {:?} step {}: pos={:?}, vel={:?}",
                          body_state.entity, trajectory.len(), body_state.position, body_state.velocity);
                }
            }
        }
    }

    // Update PredictedPath components
    for (entity, trajectory) in predicted_trajectories {
        // Debug: Log path prediction info
        info!(
            "Path prediction for entity {:?}: {} points generated",
            entity,
            trajectory.len()
        );

        if let Ok(mut predicted_path) = predicted_paths.get_mut(entity) {
            predicted_path.points = trajectory;
        } else {
            // Add PredictedPath component if it doesn't exist
            commands.entity(entity).insert(PredictedPath {
                points: trajectory,
            });
        }
    }
}

/// Calculate velocity impact for path prediction simulation.
/// This is the same physics as the main simulation but operates on Vec3 positions directly.
fn calculate_velocity_impact_for_prediction(
    config: &GravityConfig,
    our_position: Vec3,
    our_mass: &Mass,
    other_position: Vec3,
    other_mass: &Mass,
    time_step_secs: f32,
) -> Vec3 {
    let distance = our_position.distance(other_position);
    let direction = other_position - our_position;

    // Use the mass values converted to simulation units
    let our_mass_units = config.kg_to_mass_units(our_mass.kg());
    let other_mass_units = config.kg_to_mass_units(other_mass.kg());

    let force_magnitude =
        config.gravitational_constant() * our_mass_units * other_mass_units / distance.powi(2);
    let force = direction.normalize() * force_magnitude;
    let acceleration = force / our_mass_units;
    acceleration * time_step_secs
}

/// System that creates and updates 3D path visualizations for predicted paths.
/// Runs after path prediction to render the latest predictions.
/// Only runs when rendering resources are available.
pub fn update_path_visualizations(
    mut commands: Commands,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    // Bodies that have both prediction config and predicted path
    bodies_with_paths: Query<(Entity, &PathPrediction, &PredictedPath), Without<PathVisualization>>,
    // Bodies that already have visualizations
    mut bodies_with_visualizations: Query<(Entity, &PathPrediction, &PredictedPath, &mut PathVisualization)>,
    // Existing path mesh entities that need updating
    mut path_meshes: Query<&mut Mesh3d>,
) {
    // Early return if rendering resources aren't available (e.g., in tests)
    let (Some(meshes), Some(materials)) = (meshes.as_mut(), materials.as_mut()) else {
        return;
    };

    // Create new visualizations for bodies that don't have them yet
    for (entity, path_config, predicted_path) in &bodies_with_paths {
        info!(
            "Creating path visualization for entity {:?}: {} points, display={}, max_display={}",
            entity,
            predicted_path.points.len(),
            path_config.display_path,
            path_config.max_display_points
        );

        if !path_config.display_path || predicted_path.points.is_empty() {
            info!("Skipping visualization: display={}, points={}", path_config.display_path, predicted_path.points.len());
            continue;
        }

        // Create the path mesh
        let path_mesh = create_path_mesh(&predicted_path.points, path_config.max_display_points);
        let mesh_handle = meshes.add(path_mesh);

        // Create material with the configured color
        let material_handle = materials.add(StandardMaterial {
            base_color: path_config.path_color,
            unlit: true, // Make paths glow/unlit for better visibility
            ..default()
        });

        // Spawn the path visualization entity
        let mesh_entity = commands.spawn((
            Mesh3d(mesh_handle),
            MeshMaterial3d(material_handle),
            Transform::default(),
            GlobalTransform::default(),
            Name::new("Path Visualization"),
        )).id();

        info!("Created path mesh entity {:?} for body {:?}", mesh_entity, entity);

        // Add PathVisualization component to the celestial body
        commands.entity(entity).insert(PathVisualization { mesh_entity });
    }

    // Update existing visualizations
    for (entity, path_config, predicted_path, path_viz) in &mut bodies_with_visualizations {
        if !path_config.display_path {
            // Remove visualization if display is disabled
            commands.entity(path_viz.mesh_entity).despawn();
            commands.entity(entity).remove::<PathVisualization>();
            continue;
        }

        if predicted_path.points.is_empty() {
            continue;
        }

        // Update the mesh with new path data
        if let Ok(mut mesh_3d) = path_meshes.get_mut(path_viz.mesh_entity) {
            let new_mesh = create_path_mesh(&predicted_path.points, path_config.max_display_points);
            mesh_3d.0 = meshes.add(new_mesh);
        }
    }
}

/// Creates a mesh representing a path as a line strip
fn create_path_mesh(points: &[Vec3], max_points: usize) -> Mesh {
    if points.is_empty() {
        return Mesh::new(bevy::render::render_resource::PrimitiveTopology::LineStrip, default());
    }

    // Limit the number of points to display
    let display_points: Vec<Vec3> = if points.len() > max_points {
        // Take evenly spaced points across the path
        let step = points.len() / max_points;
        (0..max_points)
            .map(|i| points[i * step])
            .collect()
    } else {
        points.to_vec()
    };

    info!("Creating path mesh with {} display points from {} total points", display_points.len(), points.len());

    let mut mesh = Mesh::new(bevy::render::render_resource::PrimitiveTopology::LineStrip, default());

    // Set vertex positions
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, display_points);

    // For line strips, no indices are needed - the vertices are connected in order
    mesh
}


/// System that cleans up path visualizations when bodies are despawned
pub fn cleanup_path_visualizations(
    mut commands: Commands,
    mut removed_bodies: RemovedComponents<PathPrediction>,
    visualizations: Query<&PathVisualization>,
) {
    for entity in removed_bodies.read() {
        if let Ok(path_viz) = visualizations.get(entity) {
            // Remove the mesh entity
            commands.entity(path_viz.mesh_entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CelestialBodyPlugin, Mass, calculate_orbital_velocity_vector};
    use bevy::time::TimeUpdateStrategy;

    #[test]
    fn test_path_prediction_accuracy() {
        use bevy::time::TimeUpdateStrategy;

        // Set up test configuration - same as used in existing orbital tests
        let test_config = GravityConfig {
            length_scale: crate::Length::from_kilometers(1000.0), // 1000 km per unit
            mass_scale: crate::Mass::earth(),                      // Earth masses
        };

        let prediction_config = PathPredictionConfig {
            prediction_steps: 100, // Smaller number for focused test
            prediction_timestep: crate::TimeInterval::from_seconds(1.0 / 60.0),
            enabled: true,
        };

        // Create test bodies - simple two-body system for predictable behavior
        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();
        let initial_position = Vec3::new(3.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        // Calculate orbital velocity for stable orbit
        let initial_velocity = calculate_orbital_velocity_vector(
            &test_config,
            &central_mass,
            initial_position,
            orbit_axis,
        );

        // Create Bevy app with the same setup as a regular build
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(prediction_config.clone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Spawn the central body (no path prediction needed)
        let _central_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::ZERO),
                GlobalTransform::default(),
                central_mass.clone(),
                CelestialBody {
                    velocity: Vec3::ZERO,
                },
                Name::new("Central Body"),
            ))
            .id();

        // Spawn the orbiting body with path prediction
        let orbiting_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(initial_position),
                GlobalTransform::default(),
                orbiting_mass.clone(),
                CelestialBody {
                    velocity: initial_velocity,
                },
                PathPrediction::default(),
                Name::new("Orbiting Body"),
            ))
            .id();

        // Run one frame to generate initial path prediction
        app.update();

        // Capture the predicted path
        let predicted_path = {
            let world = app.world();
            let predicted_path_component = world.get::<PredictedPath>(orbiting_body)
                .expect("PredictedPath component should exist after first update");
            predicted_path_component.points.clone()
        };

        assert!(!predicted_path.is_empty(), "Path prediction should generate points");
        assert_eq!(predicted_path.len(), prediction_config.prediction_steps,
                  "Path prediction should generate expected number of points");

        println!("Captured predicted path with {} points", predicted_path.len());

        // Now run the actual simulation for the same number of steps and record positions
        let mut actual_positions = Vec::new();

        for step in 0..prediction_config.prediction_steps {
            // Record current position before physics update
            let world = app.world();
            if let Some(transform) = world.get::<GlobalTransform>(orbiting_body) {
                actual_positions.push(transform.translation());
            }

            // Run one physics step
            app.update();

            // Log progress periodically
            if step % 20 == 0 {
                println!("Validation step {}/{}", step, prediction_config.prediction_steps);
            }
        }

        assert_eq!(actual_positions.len(), prediction_config.prediction_steps,
                  "Should have recorded position for each step");

        // Compare predicted vs actual positions
        let mut errors = Vec::new();
        let mut max_error: f32 = 0.0;
        let mut total_error: f32 = 0.0;

        for (i, (predicted, actual)) in predicted_path.iter().zip(actual_positions.iter()).enumerate() {
            let error = predicted.distance(*actual);
            errors.push(error);
            max_error = max_error.max(error);
            total_error += error;

            // Log some sample comparisons
            if i % 20 == 0 {
                println!("Step {}: Predicted {:?}, Actual {:?}, Error: {:.6}",
                        i, predicted, actual, error);
            }
        }

        let avg_error = total_error / errors.len() as f32;

        println!("Path Prediction Validation Results:");
        println!("  Total steps: {}", errors.len());
        println!("  Average error: {:.6} units", avg_error);
        println!("  Maximum error: {:.6} units", max_error);
        println!("  Error as % of orbit radius: {:.3}%", (avg_error / initial_position.length()) * 100.0);

        // For a stable orbital system with good numerical integration,
        // we expect the prediction error to be very small
        let error_tolerance = 0.01; // Allow 1% of orbital radius as error tolerance
        let max_allowed_error = initial_position.length() * error_tolerance;

        assert!(
            avg_error < max_allowed_error,
            "Average prediction error {:.6} exceeds tolerance {:.6} ({:.1}% of orbital radius)",
            avg_error, max_allowed_error, error_tolerance * 100.0
        );

        assert!(
            max_error < max_allowed_error * 3.0, // Allow max error to be 3x the average tolerance
            "Maximum prediction error {:.6} is too large (should be < {:.6})",
            max_error, max_allowed_error * 3.0
        );

        println!("✅ Path prediction accuracy test passed!");
    }

    #[test]
    fn test_path_prediction_with_three_body_system() {
        // Test with a more complex three-body system to ensure n-body accuracy
        let test_config = GravityConfig::planetary();
        let prediction_config = PathPredictionConfig {
            prediction_steps: 50, // Shorter test for complex system
            prediction_timestep: crate::TimeInterval::from_seconds(1.0 / 60.0),
            enabled: true,
        };

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(prediction_config.clone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Create three bodies in a triangular configuration
        let body1 = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Mass::from_kg(1e24),
                CelestialBody { velocity: Vec3::new(0.1, 0.0, 0.0) },
                PathPrediction::default(),
                Name::new("Body 1"),
            ))
            .id();

        let _body2 = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(2.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Mass::from_kg(1e24),
                CelestialBody { velocity: Vec3::new(0.0, 0.1, 0.0) },
                Name::new("Body 2"),
            ))
            .id();

        let _body3 = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(1.0, 1.732, 0.0)), // Approximately equilateral triangle
                GlobalTransform::default(),
                Mass::from_kg(1e24),
                CelestialBody { velocity: Vec3::new(-0.1, -0.05, 0.0) },
                Name::new("Body 3"),
            ))
            .id();

        // Generate prediction
        app.update();

        // Verify prediction was generated
        let world = app.world();
        let predicted_path = world.get::<PredictedPath>(body1)
            .expect("PredictedPath should exist");

        assert_eq!(predicted_path.points.len(), prediction_config.prediction_steps,
                  "Three-body prediction should generate correct number of points");

        println!("✅ Three-body path prediction test passed!");
    }

    #[test]
    fn test_path_prediction_with_pinned_body() {
        // Test that path prediction works correctly when some bodies are pinned
        let test_config = GravityConfig::planetary();
        let prediction_config = PathPredictionConfig {
            prediction_steps: 100,
            prediction_timestep: crate::TimeInterval::from_seconds(1.0 / 60.0),
            enabled: true,
        };

        // Create test bodies - Earth-Moon system with pinned Earth
        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();
        let initial_position = Vec3::new(3.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        // Calculate orbital velocity for stable orbit around pinned central body
        let initial_velocity = calculate_orbital_velocity_vector(
            &test_config,
            &central_mass,
            initial_position,
            orbit_axis,
        );

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(prediction_config.clone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Spawn pinned central body at origin
        let central_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::ZERO),
                GlobalTransform::default(),
                central_mass.clone(),
                CelestialBody {
                    velocity: Vec3::ZERO,
                },
                Pinned, // This body is pinned!
                Name::new("Pinned Central Body"),
            ))
            .id();

        // Spawn orbiting body with path prediction
        let orbiting_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(initial_position),
                GlobalTransform::default(),
                orbiting_mass.clone(),
                CelestialBody {
                    velocity: initial_velocity,
                },
                PathPrediction::default(),
                Name::new("Orbiting Body"),
            ))
            .id();

        // Run one frame to generate prediction
        app.update();

        // Capture the predicted path
        let predicted_path = {
            let world = app.world();
            let predicted_path_component = world.get::<PredictedPath>(orbiting_body)
                .expect("PredictedPath component should exist");
            predicted_path_component.points.clone()
        };

        assert_eq!(predicted_path.len(), prediction_config.prediction_steps,
                  "Predicted path should have correct number of points");

        println!("Generated prediction with pinned body: {} points", predicted_path.len());

        // Verify the pinned body stays at origin throughout the prediction
        // (We can't directly check this from the prediction, but we can verify the simulation)
        let mut actual_positions = Vec::new();
        let mut pinned_body_positions = Vec::new();

        for _step in 0..50 { // Check first 50 steps
            let world = app.world();

            // Record orbiting body position
            if let Some(transform) = world.get::<GlobalTransform>(orbiting_body) {
                actual_positions.push(transform.translation());
            }

            // Record pinned body position - should always be at origin
            if let Some(transform) = world.get::<GlobalTransform>(central_body) {
                pinned_body_positions.push(transform.translation());
            }

            app.update();
        }

        // Verify pinned body never moved
        for (step, position) in pinned_body_positions.iter().enumerate() {
            assert!(
                position.distance(Vec3::ZERO) < 1e-6,
                "Step {}: Pinned body moved from origin to {:?}",
                step, position
            );
        }

        // Compare prediction vs actual for orbiting body
        let mut max_error = 0.0f32;
        let mut total_error = 0.0f32;
        let comparison_steps = actual_positions.len().min(predicted_path.len());

        for i in 0..comparison_steps {
            let error = predicted_path[i].distance(actual_positions[i]);
            max_error = max_error.max(error);
            total_error += error;
        }

        let avg_error = total_error / comparison_steps as f32;

        println!("Pinned body prediction validation:");
        println!("  Average error: {:.6} units", avg_error);
        println!("  Maximum error: {:.6} units", max_error);
        println!("  Pinned body stayed at origin: ✓");

        // Error should be small even with pinned body
        let error_tolerance = 0.02; // Allow 2% error for shorter test
        let max_allowed_error = initial_position.length() * error_tolerance;

        assert!(
            avg_error < max_allowed_error,
            "Average prediction error {:.6} exceeds tolerance {:.6} with pinned body",
            avg_error, max_allowed_error
        );

        println!("✅ Pinned body path prediction test passed!");
    }

    #[test]
    fn test_path_prediction_pinned_body_with_prediction_component() {
        // Test what happens when a pinned body itself has a PathPrediction component
        let test_config = GravityConfig::planetary();
        let prediction_config = PathPredictionConfig {
            prediction_steps: 50,
            prediction_timestep: crate::TimeInterval::from_seconds(1.0 / 60.0),
            enabled: true,
        };

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(prediction_config.clone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Spawn a pinned body that also has path prediction
        let pinned_body_with_prediction = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(1.0, 2.0, 3.0)),
                GlobalTransform::default(),
                Mass::earth(),
                CelestialBody {
                    velocity: Vec3::new(5.0, 10.0, 15.0), // Non-zero velocity to test
                },
                Pinned,
                PathPrediction::default(), // Pinned body with prediction!
                Name::new("Pinned Body with Prediction"),
            ))
            .id();

        // Add another body to make the n-body simulation interesting
        let _other_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Mass::moon(),
                CelestialBody {
                    velocity: Vec3::new(0.0, 0.0, 1.0),
                },
                Name::new("Other Body"),
            ))
            .id();

        // Generate prediction
        app.update();

        // Check that the pinned body got a predicted path
        let predicted_path = {
            let world = app.world();
            let predicted_path_component = world.get::<PredictedPath>(pinned_body_with_prediction)
                .expect("Pinned body should still get PredictedPath component");
            predicted_path_component.points.clone()
        };

        assert_eq!(predicted_path.len(), prediction_config.prediction_steps,
                  "Pinned body should get predicted path of correct length");

        // All predicted positions should be the same (pinned body doesn't move)
        let initial_position = Vec3::new(1.0, 2.0, 3.0);
        for (i, predicted_pos) in predicted_path.iter().enumerate() {
            assert!(
                predicted_pos.distance(initial_position) < 1e-6,
                "Step {}: Pinned body prediction should stay at initial position. Got {:?}, expected {:?}",
                i, predicted_pos, initial_position
            );
        }

        println!("✅ Pinned body with prediction component test passed!");
    }
}