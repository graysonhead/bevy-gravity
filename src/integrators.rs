use bevy::prelude::*;
use crate::{CelestialBody, GravityConfig, Mass, Pinned};

/// Minimum distance threshold to prevent division by zero in gravity calculations.
/// Bodies closer than this distance will have zero gravitational force applied.
const MIN_DISTANCE: f32 = 1e-6;

/// Available integration methods for the gravity simulation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect, Default)]
pub enum IntegratorType {
    /// Semi-implicit Euler (also known as Euler-Cromer or Symplectic Euler).
    /// Updates velocity first, then position using the new velocity.
    /// Better energy conservation than standard Euler but can still drift over long timescales.
    #[default]
    SymplecticEuler,

    /// Leapfrog integration (kick-drift-kick form).
    /// Time-reversible and provides excellent long-term energy conservation.
    /// Stores velocities at half-timesteps for better stability.
    Leapfrog,
}

/// Configuration resource for selecting which integration method to use
#[derive(Resource, Reflect, Default, Clone)]
#[reflect(Resource)]
pub struct IntegratorConfig {
    pub method: IntegratorType,
}

impl IntegratorConfig {
    pub fn new(method: IntegratorType) -> Self {
        Self { method }
    }

    pub fn symplectic_euler() -> Self {
        Self::new(IntegratorType::SymplecticEuler)
    }

    pub fn leapfrog() -> Self {
        Self::new(IntegratorType::Leapfrog)
    }
}

/// Trait for integration methods
pub trait Integrator {
    /// Perform a single integration step
    fn integrate_step(
        &self,
        bodies: &mut Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
        masses: &Query<(Entity, &Mass, &GlobalTransform)>,
        pinned_bodies: &Query<Entity, With<Pinned>>,
        config: &GravityConfig,
        dt: f32,
    );
}

/// Reset integrator state. Call this before starting a new simulation to ensure
/// clean initialization of integrators (particularly Leapfrog which needs initialization).
pub fn reset_integrator_state() {
    unsafe {
        // SAFETY: Direct assignment to mutable statics is safe here because this function
        // isn't called concurrently with the integration functions (guaranteed by
        // single-threaded Bevy schedule execution).
        LEAPFROG_FIRST_RUN = true;
        PREDICTION_LEAPFROG_FIRST_RUN = true;
    }
}

// Static flags for Leapfrog initialization
static mut LEAPFROG_FIRST_RUN: bool = true;
static mut PREDICTION_LEAPFROG_FIRST_RUN: bool = true;

/// Symplectic Euler (Euler-Cromer) integrator
pub struct SymplecticEuler;

impl Integrator for SymplecticEuler {
    fn integrate_step(
        &self,
        bodies: &mut Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
        masses: &Query<(Entity, &Mass, &GlobalTransform)>,
        pinned_bodies: &Query<Entity, With<Pinned>>,
        config: &GravityConfig,
        dt: f32,
    ) {
        // IMPORTANT: We must use Transform.translation, not GlobalTransform.translation,
        // for force calculations when TimeScale > 1. This is because GlobalTransform
        // is only updated by transform propagation AFTER all physics steps in a tick complete,
        // so steps 2-N would use stale position data, causing massive energy drift.

        // Collect all body Transform positions upfront to avoid borrow checker issues
        let body_positions: Vec<(Entity, Vec3)> = bodies
            .iter()
            .map(|(entity, _, transform, _)| (entity, transform.translation))
            .collect();

        // Step 1: Update velocities using current positions (skip pinned bodies)
        for (entity, mut body, _transform, _global_transform) in bodies.iter_mut() {
            // Handle pinned bodies: zero velocity and skip gravitational updates
            if pinned_bodies.contains(entity) {
                body.velocity = Vec3::ZERO;
                continue;
            }

            let our_mass = match masses
                .iter()
                .filter(|(iter_entity, ..)| iter_entity == &entity)
                .map(|(_iter_entity, mass, _transform)| mass)
                .collect::<Vec<&Mass>>()
                .pop()
            {
                Some(mass) => mass,
                None => &Mass::default(),
            };

            let our_position = body_positions.iter()
                .find(|(e, _)| e == &entity)
                .map(|(_, pos)| *pos)
                .unwrap_or(Vec3::ZERO);

            for (other_entity, other_mass, _other_transform) in masses.iter() {
                if entity != other_entity {
                    let other_position = body_positions.iter()
                        .find(|(e, _)| e == &other_entity)
                        .map(|(_, pos)| *pos)
                        .unwrap_or(Vec3::ZERO);

                    body.velocity += calculate_velocity_impact_between_positions(
                        config,
                        our_position,
                        our_mass,
                        other_position,
                        other_mass,
                        dt,
                    );
                }
            }
        }

        // Step 2: Update positions using the newly computed velocities
        for (entity, body, mut transform, _global_transform) in bodies.iter_mut() {
            // Skip position updates for pinned bodies
            if pinned_bodies.contains(entity) {
                continue;
            }
            transform.translation += body.velocity * dt;
        }
    }
}

/// Leapfrog integrator (kick-drift form)
///
/// This integrator maintains velocities at half-timesteps v(t - dt/2)
/// and positions at full timesteps x(t), providing time-reversibility
/// and excellent energy conservation.
///
/// Note: The `CelestialBody.velocity` field represents v(t - dt/2) when using
/// this integrator, unlike Symplectic Euler where it represents v(t).
pub struct Leapfrog;

impl Integrator for Leapfrog {
    fn integrate_step(
        &self,
        bodies: &mut Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
        masses: &Query<(Entity, &Mass, &GlobalTransform)>,
        pinned_bodies: &Query<Entity, With<Pinned>>,
        config: &GravityConfig,
        dt: f32,
    ) {
        // Leapfrog requires velocities at half-timesteps v(t-dt/2).
        // On first call, we need to initialize by offsetting v(t) back to v(t-dt/2)

        // Collect positions upfront (same reason as Symplectic Euler)
        let body_positions: Vec<(Entity, Vec3)> = bodies
            .iter()
            .map(|(entity, _, transform, _)| (entity, transform.translation))
            .collect();

        // SAFETY: We access mutable static LEAPFROG_FIRST_RUN to track initialization state.
        // This is safe because Bevy's schedule runs systems sequentially in a single thread,
        // ensuring no concurrent access. The flag is only modified here and in reset_integrator_state().
        unsafe {
            if LEAPFROG_FIRST_RUN {
                // INITIALIZATION: Offset velocities back by half a timestep
                // This converts v(t) to v(t-dt/2) for proper leapfrog
                for (entity, mut body, _transform, _global_transform) in bodies.iter_mut() {
                    if pinned_bodies.contains(entity) {
                        body.velocity = Vec3::ZERO;
                        continue;
                    }

                    let our_mass = match masses
                        .iter()
                        .filter(|(iter_entity, ..)| iter_entity == &entity)
                        .map(|(_iter_entity, mass, _transform)| mass)
                        .collect::<Vec<&Mass>>()
                        .pop()
                    {
                        Some(mass) => mass,
                        None => &Mass::default(),
                    };

                    let our_position = body_positions.iter()
                        .find(|(e, _)| e == &entity)
                        .map(|(_, pos)| *pos)
                        .unwrap_or(Vec3::ZERO);

                    // Apply -dt/2 kick to offset velocity back
                    for (other_entity, other_mass, _other_transform) in masses.iter() {
                        if entity != other_entity {
                            let other_position = body_positions.iter()
                                .find(|(e, _)| e == &other_entity)
                                .map(|(_, pos)| *pos)
                                .unwrap_or(Vec3::ZERO);

                            body.velocity += calculate_velocity_impact_between_positions(
                                config,
                                our_position,
                                our_mass,
                                other_position,
                                other_mass,
                                -dt * 0.5, // Negative half-timestep for initialization
                            );
                        }
                    }
                }

                LEAPFROG_FIRST_RUN = false;
                return; // Don't do the full step on initialization
            }
        }

        // Leapfrog integration: kick-drift
        // Velocities are stored at half-timesteps: v(t - dt/2)
        // Positions are stored at full timesteps: x(t)

        // Kick (full step): v(t - dt/2) -> v(t + dt/2) using a(t)
        for (entity, mut body, _transform, _global_transform) in bodies.iter_mut() {
            if pinned_bodies.contains(entity) {
                body.velocity = Vec3::ZERO;
                continue;
            }

            let our_mass = match masses
                .iter()
                .filter(|(iter_entity, ..)| iter_entity == &entity)
                .map(|(_iter_entity, mass, _transform)| mass)
                .collect::<Vec<&Mass>>()
                .pop()
            {
                Some(mass) => mass,
                None => &Mass::default(),
            };

            let our_position = body_positions.iter()
                .find(|(e, _)| e == &entity)
                .map(|(_, pos)| *pos)
                .unwrap_or(Vec3::ZERO);

            // Calculate acceleration at current position and apply full timestep
            for (other_entity, other_mass, _other_transform) in masses.iter() {
                if entity != other_entity {
                    let other_position = body_positions.iter()
                        .find(|(e, _)| e == &other_entity)
                        .map(|(_, pos)| *pos)
                        .unwrap_or(Vec3::ZERO);

                    body.velocity += calculate_velocity_impact_between_positions(
                        config,
                        our_position,
                        our_mass,
                        other_position,
                        other_mass,
                        dt, // Full timestep for velocity update
                    );
                }
            }
        }

        // Drift (full step): x(t) -> x(t + dt) using v(t + dt/2)
        for (entity, body, mut transform, _global_transform) in bodies.iter_mut() {
            if pinned_bodies.contains(entity) {
                continue;
            }
            transform.translation += body.velocity * dt;
        }

        // After this step:
        // - Position is at x(t + dt)
        // - Velocity is at v(t + dt/2), which is v((t+dt) - dt/2) for the next iteration
    }
}

/// Calculate the change in velocity (delta-v) due to gravitational force from another body
///
/// This computes: Δv = (G * m_other / r²) * direction * dt
///
/// Returns Vec3::ZERO if bodies are too close (distance < MIN_DISTANCE) to prevent division by zero.
pub fn calculate_velocity_impact(
    config: &GravityConfig,
    our_transform: &GlobalTransform,
    our_mass: &Mass,
    other_transform: &GlobalTransform,
    other_mass: &Mass,
    time_step_secs: f32,
) -> Vec3 {
    let our_body_transform = our_transform.translation();
    let other_body_transform = other_transform.translation();
    let distance = our_body_transform.distance(other_body_transform);

    // Prevent division by zero for coincident or very close bodies
    if distance < MIN_DISTANCE {
        return Vec3::ZERO;
    }

    let direction = other_body_transform - our_body_transform;

    // Use the mass values converted to simulation units
    let our_mass_units = config.kg_to_mass_units(our_mass.kg());
    let other_mass_units = config.kg_to_mass_units(other_mass.kg());

    let force_magnitude =
        config.gravitational_constant() * our_mass_units * other_mass_units / distance.powi(2);
    let force = direction.normalize() * force_magnitude;
    let acceleration = force / our_mass_units;
    acceleration * time_step_secs
}

/// Dispatch to the appropriate integrator based on configuration
pub fn perform_integration_step(
    integrator_type: IntegratorType,
    bodies: &mut Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
    masses: &Query<(Entity, &Mass, &GlobalTransform)>,
    pinned_bodies: &Query<Entity, With<Pinned>>,
    config: &GravityConfig,
    dt: f32,
) {
    match integrator_type {
        IntegratorType::SymplecticEuler => {
            SymplecticEuler.integrate_step(bodies, masses, pinned_bodies, config, dt);
        }
        IntegratorType::Leapfrog => {
            Leapfrog.integrate_step(bodies, masses, pinned_bodies, config, dt);
        }
    }
}

/// Simple state representation for path prediction
#[derive(Clone)]
pub struct BodyState {
    pub position: Vec3,
    pub velocity: Vec3,
    pub mass: Mass,
    pub is_pinned: bool,
}

/// Integrate a collection of body states for path prediction
/// This uses the same physics as the main simulation but works on raw state vectors
pub fn integrate_body_states(
    integrator_type: IntegratorType,
    body_states: &mut [BodyState],
    config: &GravityConfig,
    dt: f32,
) {
    match integrator_type {
        IntegratorType::SymplecticEuler => integrate_body_states_symplectic_euler(body_states, config, dt),
        IntegratorType::Leapfrog => integrate_body_states_leapfrog(body_states, config, dt),
    }
}

fn integrate_body_states_symplectic_euler(
    body_states: &mut [BodyState],
    config: &GravityConfig,
    dt: f32,
) {
    // Step 1: Update velocities using current positions
    for i in 0..body_states.len() {
        if body_states[i].is_pinned {
            body_states[i].velocity = Vec3::ZERO;
            continue;
        }

        for j in 0..body_states.len() {
            if i != j {
                let velocity_change = calculate_velocity_impact_between_positions(
                    config,
                    body_states[i].position,
                    &body_states[i].mass,
                    body_states[j].position,
                    &body_states[j].mass,
                    dt,
                );
                body_states[i].velocity += velocity_change;
            }
        }
    }

    // Step 2: Update positions using the newly computed velocities
    for body_state in body_states.iter_mut() {
        if !body_state.is_pinned {
            body_state.position += body_state.velocity * dt;
        }
    }
}

fn integrate_body_states_leapfrog(
    body_states: &mut [BodyState],
    config: &GravityConfig,
    dt: f32,
) {
    // Initialization: Check if this is the first call and offset velocities
    // SAFETY: We access mutable static PREDICTION_LEAPFROG_FIRST_RUN to track initialization state.
    // This is safe because path prediction runs sequentially and this flag is only modified here
    // and in reset_integrator_state().
    unsafe {
        if PREDICTION_LEAPFROG_FIRST_RUN {
            // Initialize by offsetting velocities back by dt/2
            for i in 0..body_states.len() {
                if body_states[i].is_pinned {
                    body_states[i].velocity = Vec3::ZERO;
                    continue;
                }

                for j in 0..body_states.len() {
                    if i != j {
                        let velocity_change = calculate_velocity_impact_between_positions(
                            config,
                            body_states[i].position,
                            &body_states[i].mass,
                            body_states[j].position,
                            &body_states[j].mass,
                            -dt * 0.5, // Negative half timestep for initialization
                        );
                        body_states[i].velocity += velocity_change;
                    }
                }
            }
            PREDICTION_LEAPFROG_FIRST_RUN = false;
            return;
        }
    }

    // Kick (full step): v(t - dt/2) -> v(t + dt/2) using a(t)
    for i in 0..body_states.len() {
        if body_states[i].is_pinned {
            body_states[i].velocity = Vec3::ZERO;
            continue;
        }

        for j in 0..body_states.len() {
            if i != j {
                let velocity_change = calculate_velocity_impact_between_positions(
                    config,
                    body_states[i].position,
                    &body_states[i].mass,
                    body_states[j].position,
                    &body_states[j].mass,
                    dt, // Full timestep
                );
                body_states[i].velocity += velocity_change;
            }
        }
    }

    // Drift (full step): x(t) -> x(t + dt) using v(t + dt/2)
    for body_state in body_states.iter_mut() {
        if !body_state.is_pinned {
            body_state.position += body_state.velocity * dt;
        }
    }
}

/// Calculate velocity impact using raw position vectors (for path prediction)
///
/// Returns Vec3::ZERO if bodies are too close (distance < MIN_DISTANCE) to prevent division by zero.
fn calculate_velocity_impact_between_positions(
    config: &GravityConfig,
    our_position: Vec3,
    our_mass: &Mass,
    other_position: Vec3,
    other_mass: &Mass,
    time_step_secs: f32,
) -> Vec3 {
    let distance = our_position.distance(other_position);

    // Prevent division by zero for coincident or very close bodies
    if distance < MIN_DISTANCE {
        return Vec3::ZERO;
    }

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
