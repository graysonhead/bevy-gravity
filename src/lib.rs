use bevy::prelude::*;
use bevy::time::{Fixed, Time};
use uom::si::mass::kilogram;
use uom::si::length::{meter, kilometer, astronomical_unit};
use uom::si::time::second;

pub mod path_prediction;
pub use path_prediction::{PathPrediction, PredictedPath, PathPredictionConfig, PathVisualization};

pub struct CelestialBodyPlugin {
    pub config: GravityConfig,
}

impl Default for CelestialBodyPlugin {
    fn default() -> Self {
        Self {
            config: GravityConfig::planetary(),
        }
    }
}

/// Configuration for the gravity simulation that defines the scale and units.
///
/// # Scale and Precision Considerations
///
/// The choice of scale fundamentally affects floating-point precision and the range
/// of scenarios your simulation can handle accurately. f32 provides ~7 decimal digits
/// of precision, so the precision of your simulation depends on the magnitude of numbers.
///
/// ## Precision Formula
/// At distance D (in Bevy units), the precision is approximately: `D * 1.2e-7`
///
/// ## Scale Trade-offs
///
/// ### Large Scale (1 unit = 1000+ km)
/// - ✅ **Great for**: Solar system mechanics, interplanetary travel
/// - ✅ **Precision at Earth-Sun distance (150,000 units)**: ~18 km
/// - ❌ **Poor for**: Surface operations, ship-to-ship combat
/// - ❌ **Precision at 100 km altitude (0.1 units)**: ~1.2e-8 units = 1.2 cm
///
/// ### Medium Scale (1 unit = 1-100 km)
/// - ✅ **Good for**: Planetary systems, orbital mechanics around planets
/// - ✅ **Precision at Moon distance (384 units)**: ~46 meters
/// - ⚠️ **Okay for**: High-altitude atmospheric flight
/// - ❌ **Poor for**: Surface landing, precision maneuvers
///
/// ### Small Scale (1 unit = 1-1000 meters)
/// - ✅ **Great for**: Surface operations, ship combat, atmospheric flight
/// - ✅ **Precision at 10 km distance**: ~1.2 mm
/// - ❌ **Poor for**: Orbital mechanics (Earth orbit = 6.4 million units)
/// - ❌ **Floating-point overflow risk**: Large orbital distances
///
/// ## Multi-Scale Applications
///
/// For games spanning multiple scales, consider:
/// 1. **Scene transitions**: Switch GravityConfig when transitioning between space/surface
/// 2. **Hierarchical coordinates**: Use different scales for different regions
/// 3. **Level-of-detail**: Use different precision for nearby vs distant objects
///
#[derive(Debug, Clone, Resource)]
pub struct GravityConfig {
    /// Length scale defining how real-world distances map to game coordinates.
    ///
    /// Examples:
    /// - `Length::from_meters(1.0)`: 1 Bevy unit = 1 meter (surface scale)
    /// - `Length::from_kilometers(1.0)`: 1 Bevy unit = 1 km (regional scale)
    /// - `Length::from_au(0.01)`: 1 Bevy unit = 0.01 AU (solar system scale)
    pub length_scale: Length,

    /// Mass scale allowing scaling masses to avoid very large/small numbers.
    ///
    /// Examples:
    /// - `Mass::from_kg(1.0)`: Mass values represent kilograms directly
    /// - `Mass::earth()`: Mass values represent Earth masses
    /// - `Mass::from_kg(1.989e30)`: Mass values represent Solar masses
    pub mass_scale: Mass,

}

impl GravityConfig {
    /// Configuration optimized for solar system simulations.
    ///
    /// Scale: 1 Bevy unit = 0.01 AU ≈ 1.5 million km
    ///
    /// **Best for**:
    /// - Interplanetary travel
    /// - Solar system overviews
    /// - Asteroid belt navigation
    ///
    /// **Precision**:
    /// - At Earth-Sun distance (100 units): ~12 km
    /// - At Jupiter distance (520 units): ~62 km
    /// - Unsuitable for planetary surface operations
    ///
    /// **Masses**: Earth = 1.0, Sun = 333,000, Jupiter = 318
    pub fn solar_system() -> Self {
        Self {
            length_scale: Length::from_au(0.01),     // 0.01 AU per unit
            mass_scale: Mass::earth(),               // Earth masses
        }
    }

    /// Configuration optimized for planetary system simulations (Earth-Moon scale).
    ///
    /// Scale: 1 Bevy unit = 1000 km
    ///
    /// **Best for**:
    /// - Earth-Moon system
    /// - High planetary orbits
    /// - Interplanetary spacecraft near planets
    ///
    /// **Precision**:
    /// - At Moon distance (384 units): ~46 meters
    /// - At geostationary orbit (36 units): ~4.3 meters
    /// - At 1000 km altitude (1 unit): ~0.12 meters
    ///
    /// **Masses**: Earth = 1.0, Moon = 0.012, ISS = 6.9e-20
    pub fn planetary() -> Self {
        Self {
            length_scale: Length::from_kilometers(1000.0), // 1000 km per unit
            mass_scale: Mass::earth(),                      // Earth masses
        }
    }

    /// Configuration optimized for atmospheric and near-surface operations.
    ///
    /// Scale: 1 Bevy unit = 1 km
    ///
    /// **Best for**:
    /// - Atmospheric flight
    /// - Low Earth orbit (LEO)
    /// - Regional spacecraft operations
    /// - Large-scale surface operations
    ///
    /// **Precision**:
    /// - At 400 km (ISS altitude): ~48 meters
    /// - At 100 km (Kármán line): ~12 meters
    /// - At 10 km altitude: ~1.2 meters
    ///
    /// **Masses**: Large spacecraft = 1e-18, Space station = 1e-15
    pub fn atmospheric() -> Self {
        Self {
            length_scale: Length::from_kilometers(1.0),    // 1 km per unit
            mass_scale: Mass::earth(),                      // Earth masses
        }
    }

    /// Configuration optimized for surface operations and small-scale physics.
    ///
    /// Scale: 1 Bevy unit = 1 meter
    ///
    /// **Best for**:
    /// - Surface landings
    /// - Ship-to-ship combat
    /// - Detailed spacecraft maneuvering
    /// - Walking/driving on planetary surfaces
    ///
    /// **Precision**:
    /// - At 10 km distance: ~1.2 mm
    /// - At 1 km distance: ~0.12 mm
    /// - Excellent precision for all surface operations
    ///
    /// **Limitation**: Orbital mechanics become unwieldy (LEO = 400,000+ units)
    ///
    /// **Masses**: Human = 70, Spacecraft = 1e6, Planet = 5.972e24
    pub fn surface() -> Self {
        Self {
            length_scale: Length::from_meters(1.0),         // 1 meter per unit
            mass_scale: Mass::from_kg(1.0),                 // 1 kg per unit
        }
    }

    /// Get the effective gravitational constant for this scale configuration.
    ///
    /// The gravitational constant is scaled according to the unit conversions:
    /// G_effective = G_real * (mass_scale) / (length_scale³)
    pub fn gravitational_constant(&self) -> f32 {
        const G_SI: f32 = 6.674e-11; // m³/(kg⋅s²)

        // Scale conversions for space and mass units
        G_SI * self.mass_scale.kg() / self.length_scale.meters().powi(3)
    }

    /// Convert a real-world distance (in meters) to Bevy units.
    pub fn meters_to_units(&self, meters: f32) -> f32 {
        meters / self.length_scale.meters()
    }

    /// Convert Bevy units to real-world distance (in meters).
    pub fn units_to_meters(&self, units: f32) -> f32 {
        units * self.length_scale.meters()
    }

    /// Convert a real-world mass (in kg) to simulation mass units.
    pub fn kg_to_mass_units(&self, kg: f32) -> f32 {
        kg / self.mass_scale.kg()
    }

    /// Convert simulation mass units to real-world mass (in kg).
    pub fn mass_units_to_kg(&self, mass_units: f32) -> f32 {
        mass_units * self.mass_scale.kg()
    }
}

/// Calculate the orbital velocity needed for a stable circular orbit
///
/// # Parameters
/// * `config` - The gravity configuration defining the simulation scale
/// * `central_mass` - Mass of the central body being orbited (type-safe Mass)
/// * `orbital_radius` - Distance from the center of the central body to the orbiting body (type-safe Length)
///
/// # Returns
/// The speed needed for a circular orbit at the given radius (in simulation units per simulation time)
///
/// # Formula
/// v = √(G × M / r) where G is the effective gravitational constant
/// The result is directly in simulation units per simulation time step
pub fn calculate_orbital_velocity(
    config: &GravityConfig,
    central_mass: &Mass,
    orbital_radius: &Length,
) -> f32 {
    let mass_in_simulation_units = config.kg_to_mass_units(central_mass.kg());
    let radius_in_units = config.meters_to_units(orbital_radius.meters());

    // Calculate velocity using the effective gravitational constant
    // This automatically accounts for the time scale through the G calculation
    (config.gravitational_constant() * mass_in_simulation_units / radius_in_units).sqrt()
}

/// Calculate the orbital velocity vector for a stable circular orbit
///
/// # Parameters
/// * `config` - The gravity configuration defining the simulation scale
/// * `central_mass` - Mass of the central body being orbited (type-safe Mass)
/// * `orbital_position` - Position vector of the orbiting body relative to the central body (in Bevy units)
/// * `orbit_axis` - The axis around which the orbit should occur (normalized vector)
///
/// # Returns
/// A velocity vector that will create a circular orbit in the plane perpendicular to orbit_axis
pub fn calculate_orbital_velocity_vector(
    config: &GravityConfig,
    central_mass: &Mass,
    orbital_position: Vec3,
    orbit_axis: Vec3,
) -> Vec3 {
    let orbital_radius_bevy_units = orbital_position.length();
    let orbital_radius_meters = config.units_to_meters(orbital_radius_bevy_units);
    let orbital_radius = Length::from_meters(orbital_radius_meters);
    let orbital_speed = calculate_orbital_velocity(config, central_mass, &orbital_radius);

    // Get a vector perpendicular to both the position and the orbit axis
    // This gives us the tangent direction for the orbit
    let tangent_direction = orbital_position.cross(orbit_axis).normalize();

    tangent_direction * orbital_speed
}

/// Pin a celestial body, making it immune to gravitational forces.
/// Pinned bodies will have their velocity zeroed and remain stationary.
pub fn pin_body(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).insert(Pinned);
}

/// Unpin a celestial body, allowing it to be affected by gravitational forces again.
pub fn unpin_body(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).remove::<Pinned>();
}

/// Simple body data for energy calculations
#[derive(Debug, Clone)]
pub struct BodyData {
    pub mass_kg: f32,
    pub velocity_sim_units: Vec3,
    pub position_sim_units: Vec3,
}

/// Calculate kinetic energy for a single body in Joules
pub fn calculate_body_kinetic_energy(config: &GravityConfig, body: &BodyData) -> f32 {
    let velocity_magnitude_sim = body.velocity_sim_units.length();

    // Convert velocity from simulation units to meters per second
    // Since time scale is handled at the physics timestep level,
    // velocities are stored as real simulation units per second
    let velocity_ms = config.units_to_meters(velocity_magnitude_sim);
    0.5 * body.mass_kg * velocity_ms.powi(2)
}

/// Calculate kinetic energy for a collection of bodies in Joules
pub fn calculate_kinetic_energy_from_bodies(config: &GravityConfig, bodies: &[BodyData]) -> f32 {
    bodies.iter()
        .map(|body| calculate_body_kinetic_energy(config, body))
        .sum()
}

/// Calculate gravitational potential energy between two bodies in Joules
pub fn calculate_pairwise_potential_energy(config: &GravityConfig, body1: &BodyData, body2: &BodyData) -> f32 {
    let distance_sim = body1.position_sim_units.distance(body2.position_sim_units);
    let distance_meters = config.units_to_meters(distance_sim);

    // PE = -G * m1 * m2 / r (in Joules)
    const G_SI: f32 = 6.67430e-11; // m³/(kg⋅s²)
    -G_SI * body1.mass_kg * body2.mass_kg / distance_meters
}

/// Calculate total gravitational potential energy for a collection of bodies in Joules
pub fn calculate_potential_energy_from_bodies(config: &GravityConfig, bodies: &[BodyData]) -> f32 {
    let mut total_potential = 0.0;

    // Calculate pairwise potential energies (avoiding double counting)
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            total_potential += calculate_pairwise_potential_energy(config, &bodies[i], &bodies[j]);
        }
    }

    total_potential
}

/// Calculate total mechanical energy (kinetic + potential) for a collection of bodies in Joules
pub fn calculate_total_energy_from_bodies(config: &GravityConfig, bodies: &[BodyData]) -> f32 {
    let kinetic = calculate_kinetic_energy_from_bodies(config, bodies);
    let potential = calculate_potential_energy_from_bodies(config, bodies);
    kinetic + potential
}

/// Calculate the total kinetic energy of all celestial bodies in the system
pub fn calculate_total_kinetic_energy(
    config: &GravityConfig,
    bodies: &Query<(&CelestialBody, &Mass)>,
) -> f32 {
    let body_data: Vec<BodyData> = bodies.iter()
        .map(|(body, mass)| BodyData {
            mass_kg: mass.kg(),
            velocity_sim_units: body.velocity,
            position_sim_units: Vec3::ZERO, // Not needed for kinetic energy
        })
        .collect();
    calculate_kinetic_energy_from_bodies(config, &body_data)
}

/// Calculate the total gravitational potential energy of all celestial bodies in the system
pub fn calculate_total_potential_energy(
    config: &GravityConfig,
    bodies: &Query<(Entity, &Mass, &GlobalTransform)>,
) -> f32 {
    let body_data: Vec<BodyData> = bodies.iter()
        .map(|(_, mass, transform)| BodyData {
            mass_kg: mass.kg(),
            velocity_sim_units: Vec3::ZERO, // Not needed for potential energy
            position_sim_units: transform.translation(),
        })
        .collect();
    calculate_potential_energy_from_bodies(config, &body_data)
}

/// Calculate the total mechanical energy (kinetic + potential) of all celestial bodies in the system
pub fn calculate_total_energy(
    config: &GravityConfig,
    bodies_with_velocity: &Query<(&CelestialBody, &Mass)>,
    bodies_with_position: &Query<(Entity, &Mass, &GlobalTransform)>,
) -> f32 {
    let kinetic = calculate_total_kinetic_energy(config, bodies_with_velocity);
    let potential = calculate_total_potential_energy(config, bodies_with_position);
    kinetic + potential
}

/// Helper function to extract BodyData from all celestial bodies in a Bevy world
pub fn extract_all_body_data_from_world(world: &mut World) -> Vec<BodyData> {
    let mut query = world.query::<(&CelestialBody, &Mass, &GlobalTransform)>();
    query.iter(world)
        .map(|(body, mass, transform)| BodyData {
            mass_kg: mass.kg(),
            velocity_sim_units: body.velocity,
            position_sim_units: transform.translation(),
        })
        .collect()
}

/// Helper function to extract BodyData from specific entities (useful for tests)
pub fn extract_body_data_from_entities(
    world: &World,
    entities: &[Entity],
) -> Vec<BodyData> {
    entities.iter()
        .map(|&entity| {
            let transform = world.get::<GlobalTransform>(entity).unwrap();
            let body = world.get::<CelestialBody>(entity).unwrap();
            let mass = world.get::<Mass>(entity).unwrap();

            BodyData {
                mass_kg: mass.kg(),
                velocity_sim_units: body.velocity,
                position_sim_units: transform.translation(),
            }
        })
        .collect()
}

/// Resource for controlling simulation time scaling.
///
/// Supports both time acceleration (for interplanetary travel) and deceleration
/// (for precision maneuvers) while maintaining physics accuracy through multi-stepping.
#[derive(Resource, Debug, Clone)]
pub struct TimeScale {
    /// Current time multiplier (1.0 = normal speed, 2.0 = 2x speed, 0.5 = half speed)
    pub scale: f32,
    /// Whether the simulation is currently paused
    pub paused: bool,
    /// Accumulated fractional steps for sub-1x speeds
    pub step_accumulator: f32,
    /// Maximum allowed time scale to prevent performance issues
    pub max_scale: f32,
    /// Minimum allowed time scale
    pub min_scale: f32,
}

impl Default for TimeScale {
    fn default() -> Self {
        Self {
            scale: 1.0,
            paused: false,
            step_accumulator: 0.0,
            max_scale: 1000.0,
            min_scale: 0.1,
        }
    }
}

impl TimeScale {
    /// Create a new TimeScale with custom limits
    pub fn new(min_scale: f32, max_scale: f32) -> Self {
        Self {
            min_scale,
            max_scale,
            ..Default::default()
        }
    }

    /// Get the effective time scale (0.0 if paused)
    pub fn effective_scale(&self) -> f32 {
        if self.paused {
            0.0
        } else {
            self.scale
        }
    }

    /// Set the time scale, clamping to valid range
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.clamp(self.min_scale, self.max_scale);
        self.step_accumulator = 0.0; // Reset accumulator when scale changes
    }

    /// Pause the simulation
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resume the simulation
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Toggle pause state
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// Reset to normal speed
    pub fn reset(&mut self) {
        self.scale = 1.0;
        self.paused = false;
        self.step_accumulator = 0.0;
    }

    /// Calculate how many physics steps to run this frame
    pub fn calculate_physics_steps(&mut self) -> u32 {
        let effective_scale = self.effective_scale();

        if effective_scale <= 0.0 {
            return 0; // Paused
        }

        if effective_scale >= 1.0 {
            // For speeds >= 1x, run multiple steps per frame
            effective_scale.floor() as u32
        } else {
            // For speeds < 1x, accumulate fractional steps
            self.step_accumulator += effective_scale;
            if self.step_accumulator >= 1.0 {
                self.step_accumulator -= 1.0;
                1
            } else {
                0
            }
        }
    }

    /// Get a human-readable representation of the current speed
    pub fn speed_display(&self) -> String {
        if self.paused {
            "Paused".to_string()
        } else if self.scale >= 1.0 {
            format!("{:.0}x", self.scale)
        } else {
            format!("{:.1}x", self.scale)
        }
    }

    /// Common time scale presets for easy stepping
    pub const PRESET_SCALES: &'static [f32] = &[
        0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 50.0, 100.0, 1000.0
    ];

    /// Step to the next higher preset scale
    pub fn step_up(&mut self) {
        for &preset in Self::PRESET_SCALES {
            if preset > self.scale && preset <= self.max_scale {
                self.set_scale(preset);
                return;
            }
        }
    }

    /// Step to the next lower preset scale
    pub fn step_down(&mut self) {
        for &preset in Self::PRESET_SCALES.iter().rev() {
            if preset < self.scale && preset >= self.min_scale {
                self.set_scale(preset);
                return;
            }
        }
    }
}

impl Plugin for CelestialBodyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.config.clone())
            .insert_resource(PathPredictionConfig::default())
            .insert_resource(TimeScale::default())
            .register_type::<CelestialBody>()
            .register_type::<Mass>()
            .register_type::<Length>()
            .register_type::<TimeInterval>()
            .register_type::<Pinned>()
            .register_type::<PathPrediction>()
            .add_systems(FixedUpdate, update_physics)
            .add_systems(Update, (
                path_prediction::predict_paths,
                path_prediction::update_path_visualizations,
                path_prediction::cleanup_path_visualizations,
            ).chain());
    }
}

#[derive(Reflect, Component, Default)]
#[reflect(Component)]
pub struct CelestialBody {
    pub velocity: Vec3,
}

/// Marker component for bodies that should remain fixed in position.
/// Pinned bodies are immune to gravitational forces but still exert gravitational influence on other bodies.
#[derive(Reflect, Component, Default)]
#[reflect(Component)]
pub struct Pinned;


/// Mass component with type-safe units that supports Bevy reflection.
///
/// This wraps the UOM Mass type to provide compile-time unit safety while
/// maintaining compatibility with Bevy's reflection system.
#[derive(Component, Reflect, Clone, Debug)]
#[reflect(Component)]
pub struct Mass {
    /// Raw mass value in kilograms (for reflection/serialization)
    pub kilograms: f32,
    /// Type-safe mass quantity (ignored by reflection to avoid UOM issues)
    #[reflect(ignore)]
    #[allow(dead_code)]
    inner: uom::si::f32::Mass,
}

impl Mass {
    /// Create a new Mass from a UOM Mass quantity
    pub fn new(mass: uom::si::f32::Mass) -> Self {
        Self {
            kilograms: mass.get::<kilogram>(),
            inner: mass,
        }
    }

    /// Create a new Mass from kilograms
    pub fn from_kg(kg: f32) -> Self {
        let mass = uom::si::f32::Mass::new::<kilogram>(kg);
        Self::new(mass)
    }

    /// Create a Mass representing Earth's mass (5.972e24 kg)
    pub fn earth() -> Self {
        Self::from_kg(5.972e24)
    }

    /// Create a Mass representing the Moon's mass (7.342e22 kg)
    pub fn moon() -> Self {
        Self::from_kg(7.342e22)
    }

    /// Get the mass as a UOM Mass quantity
    pub fn as_mass(&self) -> uom::si::f32::Mass {
        uom::si::f32::Mass::new::<kilogram>(self.kilograms)
    }

    /// Get the mass value in kilograms
    pub fn kg(&self) -> f32 {
        self.kilograms
    }
}

impl Default for Mass {
    fn default() -> Self {
        Self::from_kg(1000.0) // Default 1000 kg
    }
}

/// Length component with type-safe units that supports Bevy reflection.
///
/// This wraps the UOM Length type to provide compile-time unit safety while
/// maintaining compatibility with Bevy's reflection system.
#[derive(Component, Reflect, Clone, Debug)]
#[reflect(Component)]
pub struct Length {
    /// Raw length value in meters (for reflection/serialization)
    pub meters: f32,
    /// Type-safe length quantity (ignored by reflection to avoid UOM issues)
    #[reflect(ignore)]
    #[allow(dead_code)]
    inner: uom::si::f32::Length,
}

impl Length {
    /// Create a new Length from a UOM Length quantity
    pub fn new(length: uom::si::f32::Length) -> Self {
        Self {
            meters: length.get::<meter>(),
            inner: length,
        }
    }

    /// Create a new Length from meters
    pub fn from_meters(m: f32) -> Self {
        let length = uom::si::f32::Length::new::<meter>(m);
        Self::new(length)
    }

    /// Create a new Length from kilometers
    pub fn from_kilometers(km: f32) -> Self {
        let length = uom::si::f32::Length::new::<kilometer>(km);
        Self::new(length)
    }

    /// Create a new Length from astronomical units
    pub fn from_au(au: f32) -> Self {
        let length = uom::si::f32::Length::new::<astronomical_unit>(au);
        Self::new(length)
    }

    /// Get the length as a UOM Length quantity
    pub fn as_length(&self) -> uom::si::f32::Length {
        uom::si::f32::Length::new::<meter>(self.meters)
    }

    /// Get the length value in meters
    pub fn meters(&self) -> f32 {
        self.meters
    }

    /// Get the length value in kilometers
    pub fn kilometers(&self) -> f32 {
        self.as_length().get::<kilometer>()
    }

    /// Get the length value in astronomical units
    pub fn au(&self) -> f32 {
        self.as_length().get::<astronomical_unit>()
    }
}

impl Default for Length {
    fn default() -> Self {
        Self::from_meters(1000.0) // Default 1000 meters
    }
}

/// Time component with type-safe units
#[derive(Component, Reflect, Clone, Debug)]
#[reflect(Component)]
pub struct TimeInterval {
    /// Raw time value in seconds (for reflection/serialization)
    pub seconds: f32,
    /// Type-safe time quantity (ignored by reflection to avoid UOM issues)
    #[reflect(ignore)]
    #[allow(dead_code)]
    inner: uom::si::f32::Time,
}

impl TimeInterval {
    /// Create a new TimeInterval from a UOM Time quantity
    pub fn new(time: uom::si::f32::Time) -> Self {
        Self {
            seconds: time.get::<second>(),
            inner: time,
        }
    }

    /// Create a new TimeInterval from seconds
    pub fn from_seconds(s: f32) -> Self {
        let time = uom::si::f32::Time::new::<second>(s);
        Self::new(time)
    }

    /// Get the time as a UOM Time quantity
    pub fn as_time(&self) -> uom::si::f32::Time {
        uom::si::f32::Time::new::<second>(self.seconds)
    }

    /// Get the time value in seconds
    pub fn seconds(&self) -> f32 {
        self.seconds
    }
}

impl Default for TimeInterval {
    fn default() -> Self {
        Self::from_seconds(1.0 / 60.0) // Default 60Hz
    }
}

/// Semi-implicit Euler integration: update velocity first, then position using the new velocity
/// This provides much better energy conservation than standard Euler integration
fn update_physics(
    mut bodies: Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
    masses: Query<(Entity, &Mass, &GlobalTransform)>,
    pinned_bodies: Query<Entity, With<Pinned>>,
    time: Res<Time<Fixed>>,
    config: Res<GravityConfig>,
    mut time_scale: ResMut<TimeScale>,
) {
    // Calculate how many physics steps to run this frame based on time scale
    let steps_to_run = time_scale.calculate_physics_steps();

    if steps_to_run == 0 {
        return; // Paused or no steps needed this frame
    }

    // Use fixed timestep for all calculations to maintain determinism
    let dt = time.delta_secs();

    // Run multiple physics steps for time acceleration
    for _step in 0..steps_to_run {
        perform_single_physics_step(&mut bodies, &masses, &pinned_bodies, &config, dt);
    }
}

/// Perform a single physics integration step
///
/// This function is separated out so we can call it multiple times per frame
/// for time acceleration while keeping the same timestep for accuracy.
fn perform_single_physics_step(
    bodies: &mut Query<(Entity, &mut CelestialBody, &mut Transform, &GlobalTransform)>,
    masses: &Query<(Entity, &Mass, &GlobalTransform)>,
    pinned_bodies: &Query<Entity, With<Pinned>>,
    config: &GravityConfig,
    dt: f32,
) {
    // Step 1: Update velocities using current positions (skip pinned bodies)
    for (entity, mut body, _transform, global_transform) in bodies.iter_mut() {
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

        for (other_entity, other_mass, other_transform) in masses.iter() {
            if entity != other_entity {
                body.velocity += calculate_velocity_impact(
                    config,
                    global_transform,
                    our_mass,
                    other_transform,
                    other_mass,
                    dt,
                );
            }
        }
    }

    // Step 2: Update positions using the newly computed velocities (key difference from regular Euler)
    for (entity, body, mut transform, _global_transform) in bodies.iter_mut() {
        // Skip position updates for pinned bodies
        if pinned_bodies.contains(entity) {
            continue;
        }
        transform.translation += body.velocity * dt;
    }
}

fn calculate_velocity_impact(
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


#[cfg(test)]
mod tests {
    use super::*;
    use uom::si::mass::kilogram;

    #[test]
    fn test_mass_struct_real_world_objects() {
        // Test Basketball (official weight: 567-650g, using 600g)
        let basketball_kg = 0.6;
        let basketball = Mass::from_kg(basketball_kg);

        assert!(
            (basketball.kg() - basketball_kg).abs() < 1e-6,
            "Basketball mass should be {} kg, got {}",
            basketball_kg,
            basketball.kg()
        );
        assert!(
            (basketball.kilograms - basketball_kg).abs() < 1e-6,
            "Basketball kilograms field should be {} kg, got {}",
            basketball_kg,
            basketball.kilograms
        );

        // Verify UOM integration works
        let basketball_uom = basketball.as_mass();
        assert!(
            (basketball_uom.get::<kilogram>() - basketball_kg).abs() < 1e-6,
            "Basketball UOM mass should be {} kg, got {}",
            basketball_kg,
            basketball_uom.get::<kilogram>()
        );

        // Test The Moon (7.342 × 10^22 kg)
        let moon_kg = 7.342e22;
        let moon = Mass::from_kg(moon_kg);

        assert!(
            (moon.kg() - moon_kg).abs() < 1e15, // Allow some floating point error for large numbers
            "Moon mass should be {} kg, got {}",
            moon_kg,
            moon.kg()
        );
        assert!(
            (moon.kilograms - moon_kg).abs() < 1e15,
            "Moon kilograms field should be {} kg, got {}",
            moon_kg,
            moon.kilograms
        );

        let moon_uom = moon.as_mass();
        assert!(
            (moon_uom.get::<kilogram>() - moon_kg).abs() < 1e15,
            "Moon UOM mass should be {} kg, got {}",
            moon_kg,
            moon_uom.get::<kilogram>()
        );

        // Test The Sun (1.989 × 10^30 kg)
        let sun_kg = 1.989e30;
        let sun = Mass::from_kg(sun_kg);

        assert!(
            (sun.kg() - sun_kg).abs() < 1e23, // Allow significant floating point error for very large numbers
            "Sun mass should be {} kg, got {}",
            sun_kg,
            sun.kg()
        );
        assert!(
            (sun.kilograms - sun_kg).abs() < 1e23,
            "Sun kilograms field should be {} kg, got {}",
            sun_kg,
            sun.kilograms
        );

        let sun_uom = sun.as_mass();
        assert!(
            (sun_uom.get::<kilogram>() - sun_kg).abs() < 1e23,
            "Sun UOM mass should be {} kg, got {}",
            sun_kg,
            sun_uom.get::<kilogram>()
        );
    }

    #[test]
    fn test_mass_struct_uom_creation() {
        // Test creating Mass from UOM Mass quantities
        let test_kg = 1000.0;
        let uom_mass = uom::si::f32::Mass::new::<kilogram>(test_kg);
        let mass_struct = Mass::new(uom_mass);

        assert!(
            (mass_struct.kg() - test_kg).abs() < 1e-6,
            "Mass from UOM should be {} kg, got {}",
            test_kg,
            mass_struct.kg()
        );
        assert!(
            (mass_struct.kilograms - test_kg).abs() < 1e-6,
            "Mass kilograms field should be {} kg, got {}",
            test_kg,
            mass_struct.kilograms
        );

        // Verify round-trip conversion
        let retrieved_uom = mass_struct.as_mass();
        assert!(
            (retrieved_uom.get::<kilogram>() - test_kg).abs() < 1e-6,
            "Round-trip UOM conversion should preserve {} kg, got {}",
            test_kg,
            retrieved_uom.get::<kilogram>()
        );
    }

    #[test]
    fn test_mass_struct_default() {
        let default_mass = Mass::default();

        assert!(
            (default_mass.kg() - 1000.0).abs() < 1e-6,
            "Default mass should be 1000 kg, got {}",
            default_mass.kg()
        );
        assert!(
            (default_mass.kilograms - 1000.0).abs() < 1e-6,
            "Default mass kilograms field should be 1000 kg, got {}",
            default_mass.kilograms
        );
    }

    #[test]
    fn test_mass_struct_reflection_compatibility() {
        // Test that the Mass struct works with Bevy's reflection system
        let mass = Mass::from_kg(500.0);

        // The kilograms field should be directly accessible (for reflection)
        assert!(
            (mass.kilograms - 500.0).abs() < 1e-6,
            "Reflection-accessible kilograms field should be 500.0, got {}",
            mass.kilograms
        );

        // The UOM methods should still work
        assert!(
            (mass.kg() - 500.0).abs() < 1e-6,
            "UOM kg() method should return 500.0, got {}",
            mass.kg()
        );
    }

    #[test]
    fn test_orbital_velocity_calculation() {
        let config = GravityConfig::planetary();
        let central_mass = Mass::from_kg(10_000_000.0);
        let orbital_radius = Length::from_kilometers(3000.0); // 3 Bevy units = 3000 km

        let velocity = calculate_orbital_velocity(&config, &central_mass, &orbital_radius);

        // The velocity will depend on our new scaled gravitational constant
        // Just verify it's a reasonable positive value for now
        assert!(
            velocity > 0.0,
            "Orbital velocity should be positive, got {}",
            velocity
        );
        assert!(
            velocity < 1000.0,
            "Orbital velocity should be reasonable, got {}",
            velocity
        );
    }

    #[test]
    fn test_orbital_velocity_vector_direction() {
        let config = GravityConfig::planetary();
        let central_mass = Mass::from_kg(1_000_000.0);
        let position = Vec3::new(2.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        let velocity =
            calculate_orbital_velocity_vector(&config, &central_mass, position, orbit_axis);

        // Velocity should be perpendicular to position
        let dot_product = position.normalize().dot(velocity.normalize());
        assert!(
            dot_product.abs() < 0.001,
            "Velocity should be perpendicular to position, dot product: {}",
            dot_product
        );

        // For position on +X axis and orbit around Y axis, velocity should be in +Z direction
        assert!(
            velocity.z > 0.0,
            "Expected positive Z velocity, got {}",
            velocity.z
        );
        assert!(
            velocity.x.abs() < 0.001,
            "Expected zero X velocity, got {}",
            velocity.x
        );
        assert!(
            velocity.y.abs() < 0.001,
            "Expected zero Y velocity, got {}",
            velocity.y
        );
    }

    #[test]
    fn test_bevy_orbital_stability() {
        use bevy::time::TimeUpdateStrategy;

        // Set up test configuration matching two_bodies example exactly
        let test_config = GravityConfig {
            length_scale: Length::from_kilometers(1000.0), // 1000 km per unit
            mass_scale: Mass::earth(),                      // Earth masses
        };

        // Use Earth and Moon masses like in the two_bodies example
        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();
        let initial_position = Vec3::new(3.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        // Create a Bevy app with just the necessary components
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin) // Need this to sync Transform -> GlobalTransform
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0), // 60 FPS fixed timestep
            ));
        let initial_velocity = calculate_orbital_velocity_vector(
            &test_config,
            &central_mass,
            initial_position,
            orbit_axis,
        );

        // Spawn the celestial bodies in the Bevy world
        let central_body = app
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

        let orbiting_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(initial_position),
                GlobalTransform::default(),
                orbiting_mass.clone(),
                CelestialBody {
                    velocity: initial_velocity,
                },
                Name::new("Orbiting Body"),
            ))
            .id();

        // Calculate expected orbital period using the same config
        let orbital_radius = initial_position.length();
        let central_mass_units = test_config.kg_to_mass_units(central_mass.kg());
        let orbital_period = 2.0
            * std::f32::consts::PI
            * (orbital_radius.powi(3)
                / (test_config.gravitational_constant() * central_mass_units))
                .sqrt();
        let steps_per_orbit = (orbital_period * 60.0) as usize; // 60 FPS
        let max_steps = 2000; // Safety limit to prevent infinite loops

        let mut min_distance = f32::INFINITY;
        let mut max_distance: f32 = 0.0;
        let mut step = 0;
        let mut crossed_to_other_side = false;
        let mut max_z_reached = false;

        // Run the simulation until we detect half an orbit
        while step < max_steps && !crossed_to_other_side {
            app.update();

            // Get the current positions of both bodies
            let world = app.world();
            if let (Some(orbiting_transform), Some(central_transform)) = (
                world.get::<GlobalTransform>(orbiting_body),
                world.get::<GlobalTransform>(central_body),
            ) {
                let orbiting_pos = orbiting_transform.translation();
                let central_pos = central_transform.translation();
                let current_distance = (orbiting_pos - central_pos).length(); // Distance between bodies
                min_distance = min_distance.min(current_distance);
                max_distance = max_distance.max(current_distance);

                // Detect half orbit completion by watching Z coordinate of orbiting body relative to central body
                let relative_position = orbiting_pos - central_pos;
                if step > 10 {
                    // Skip first few steps to avoid initial noise
                    if relative_position.z < -0.01 && max_z_reached {
                        // We've crossed to the negative Z side after reaching positive Z
                        crossed_to_other_side = true;
                        println!("Half orbit completed at step {}: Orbiting {:?}, Central {:?}, Distance {:.6}",
                            step, orbiting_pos, central_pos, current_distance);
                    } else if relative_position.z > 0.5 {
                        // We've reached significant positive Z
                        max_z_reached = true;
                    }
                }

                // Print debug info at the beginning and key moments
                if step < 5 || step % 100 == 0 || crossed_to_other_side {
                    println!(
                        "Step {}: Orbiting {:?}, Central {:?}, Distance {:.6}",
                        step, orbiting_pos, central_pos, current_distance
                    );
                }
            }
            step += 1;
        }

        println!("Bevy simulation results:");
        println!(
            "Predicted full orbital period: {:.3}s ({} steps)",
            orbital_period, steps_per_orbit
        );
        println!(
            "Actual simulation ran for {} steps (half orbit: {})",
            step, crossed_to_other_side
        );
        println!("Initial distance: {:.6}", orbital_radius);
        println!("Periapsis (closest): {:.6}", min_distance);
        println!("Apoapsis (farthest): {:.6}", max_distance);

        // Calculate eccentricity
        let eccentricity = (max_distance - min_distance) / (max_distance + min_distance);
        println!("Eccentricity: {:.6}", eccentricity);

        // For a circular orbit, eccentricity should be very low
        let eccentricity_tolerance = 0.1; // Allow 10% eccentricity to start
        assert!(
            eccentricity < eccentricity_tolerance,
            "Orbit is too eccentric: eccentricity {:.6} exceeds tolerance {:.6}. Periapsis: {:.6}, Apoapsis: {:.6}",
            eccentricity,
            eccentricity_tolerance,
            min_distance,
            max_distance
        );

        // The average distance should be close to the initial orbital radius
        let average_distance = (min_distance + max_distance) / 2.0;
        let radius_deviation = (average_distance - orbital_radius).abs() / orbital_radius;

        assert!(
            radius_deviation < 0.2, // Allow 20% deviation for now
            "Average orbital radius {:.6} deviates too much from expected {:.6} (deviation: {:.1}%)",
            average_distance,
            orbital_radius,
            radius_deviation * 100.0
        );
    }

    #[test]
    fn test_energy_conservation() {
        use bevy::time::TimeUpdateStrategy;

        // Set up test configuration matching our working two_bodies example
        let test_config = GravityConfig {
            length_scale: Length::from_kilometers(1000.0), // 1000 km per unit
            mass_scale: Mass::earth(),                      // Earth masses
        };

        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();
        let initial_position = Vec3::new(3.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        // Calculate orbital velocity
        let initial_velocity = calculate_orbital_velocity_vector(
            &test_config,
            &central_mass,
            initial_position,
            orbit_axis,
        );

        // Create Bevy app
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0), // 60 FPS
            ));

        // Spawn the bodies
        let central_body = app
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

        let orbiting_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(initial_position),
                GlobalTransform::default(),
                orbiting_mass.clone(),
                CelestialBody {
                    velocity: initial_velocity,
                },
                Name::new("Orbiting Body"),
            ))
            .id();

        // Helper function to calculate system energy using centralized functions
        let calculate_energy = |world: &World| -> f32 {
            let body_data = extract_body_data_from_entities(world, &[central_body, orbiting_body]);
            calculate_total_energy_from_bodies(&test_config, &body_data)
        };

        // Run simulation and track energy
        let mut energy_samples = Vec::new();
        let max_steps = 10000; 
        for step in 0..max_steps {
            app.update();

            // Sample energy every 10 steps
            if step % 10 == 0 {
                let world = app.world();
                let total_energy = calculate_energy(world);
                energy_samples.push(total_energy);

                if step < 50 || step % 100 == 0 {
                    println!("Step {}: Total Energy = {:.3e} J", step, total_energy);
                }
            }
        }

        // Analyze energy conservation
        let initial_energy = energy_samples[0];
        let final_energy = *energy_samples.last().unwrap();
        let min_energy = energy_samples.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        let max_energy = energy_samples
            .iter()
            .fold(f32::NEG_INFINITY, |a, &b| a.max(b));

        let energy_drift = ((final_energy - initial_energy) / initial_energy).abs();
        let energy_variation = ((max_energy - min_energy) / initial_energy.abs()).abs();

        println!("Energy Conservation Analysis:");
        println!("Initial energy: {:.6e} J", initial_energy);
        println!("Final energy:   {:.6e} J", final_energy);
        println!(
            "Energy drift:   {:.6}% ({:.3e} J)",
            energy_drift * 100.0,
            final_energy - initial_energy
        );
        println!(
            "Energy variation: {:.6}% (range: {:.3e} J)",
            energy_variation * 100.0,
            max_energy - min_energy
        );

        // Energy should be conserved within reasonable numerical precision
        // Allow 5% drift for Symplectic Euler integration over many timesteps
        let energy_drift_tolerance = 0.05;
        assert!(
            energy_drift < energy_drift_tolerance,
            "Energy drift {:.6}% exceeds {:.1}% tolerance. Initial: {:.6e}, Final: {:.6e}",
            energy_drift * 100.0,
            energy_drift_tolerance * 100.0,
            initial_energy,
            final_energy
        );

        // Total energy variation should also be reasonable
        assert!(
            energy_variation < 0.06,
            "Energy variation {:.6}% exceeds 6% tolerance. Range: {:.6e} J",
            energy_variation * 100.0,
            max_energy - min_energy
        );

        println!("✅ Energy conservation test passed!");
    }

    #[test]
    fn test_pinned_body_stays_stationary() {
        use bevy::time::TimeUpdateStrategy;

        let test_config = GravityConfig::planetary();
        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();

        // Create a Bevy app with pinning
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Spawn a pinned central body and an orbiting body
        let central_position = Vec3::new(1.0, 2.0, 3.0); // Non-zero position to test
        let central_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(central_position),
                GlobalTransform::default(),
                central_mass.clone(),
                CelestialBody {
                    velocity: Vec3::new(5.0, 10.0, 15.0),
                }, // Non-zero velocity to test
                Pinned, // This body is pinned!
                Name::new("Pinned Central Body"),
            ))
            .id();

        let orbital_position = Vec3::new(5.0, 2.0, 3.0);
        let orbital_velocity = Vec3::new(0.0, 0.0, 1.0);
        let orbiting_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(orbital_position),
                GlobalTransform::default(),
                orbiting_mass.clone(),
                CelestialBody {
                    velocity: orbital_velocity,
                },
                Name::new("Orbiting Body"),
            ))
            .id();

        // Run the simulation for several steps
        for step in 0..100 {
            app.update();

            // Check that the pinned body hasn't moved and has zero velocity
            let world = app.world();
            if let (Some(central_transform), Some(central_body_comp)) = (
                world.get::<GlobalTransform>(central_body),
                world.get::<CelestialBody>(central_body),
            ) {
                let current_position = central_transform.translation();
                let current_velocity = central_body_comp.velocity;

                // Position should remain exactly the same
                assert!(
                    (current_position - central_position).length() < 1e-6,
                    "Step {}: Pinned body moved from {:?} to {:?}",
                    step,
                    central_position,
                    current_position
                );

                // Velocity should be exactly zero (after the first physics update)
                if step > 0 {
                    assert!(
                        current_velocity.length() < 1e-6,
                        "Step {}: Pinned body has non-zero velocity: {:?}",
                        step,
                        current_velocity
                    );
                }
            }

            // Verify the orbiting body is still moving (to ensure physics are working)
            if step > 10 {
                // Skip first few frames
                let world = app.world();
                if let Some(orbiting_body_comp) = world.get::<CelestialBody>(orbiting_body) {
                    assert!(
                        orbiting_body_comp.velocity.length() > 0.1,
                        "Step {}: Orbiting body should still be moving, velocity: {:?}",
                        step,
                        orbiting_body_comp.velocity
                    );
                }
            }
        }

        println!("✅ Pinned body test passed!");
    }

    #[test]
    fn test_pinned_body_still_exerts_gravity() {
        use bevy::time::TimeUpdateStrategy;

        let test_config = GravityConfig::planetary();
        let central_mass = Mass::earth();
        let test_mass = Mass::from_kg(1e20);

        // Create a Bevy app
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(TransformPlugin)
            .add_plugins(CelestialBodyPlugin {
                config: test_config.clone(),
            })
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1.0 / 60.0),
            ));

        // Spawn a pinned massive body at origin
        let _pinned_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::ZERO),
                GlobalTransform::default(),
                central_mass.clone(),
                CelestialBody {
                    velocity: Vec3::ZERO,
                },
                Pinned,
                Name::new("Pinned Massive Body"),
            ))
            .id();

        // Spawn a test body that should be attracted to the pinned body
        let initial_position = Vec3::new(2.0, 0.0, 0.0); // Closer for stronger gravity
        let test_body = app
            .world_mut()
            .spawn((
                Transform::from_translation(initial_position),
                GlobalTransform::default(),
                test_mass.clone(),
                CelestialBody {
                    velocity: Vec3::ZERO,
                }, // Start from rest
                Name::new("Test Body"),
            ))
            .id();

        // Run simulation and verify the test body is attracted toward the pinned body
        let mut initial_distance = None;
        let mut final_distance = None;

        for step in 0..200 { // More steps to see movement
            app.update();

            let world = app.world();
            if let Some(test_transform) = world.get::<GlobalTransform>(test_body) {
                let current_position = test_transform.translation();
                let distance = current_position.distance(Vec3::ZERO);

                if step == 0 {
                    initial_distance = Some(distance);
                }
                if step == 199 {
                    final_distance = Some(distance);
                }

            }
        }

        let initial_dist = initial_distance.unwrap();
        let final_dist = final_distance.unwrap();

        // The test body should have moved closer to the pinned body due to gravity
        assert!(
            final_dist < initial_dist,
            "Test body should be attracted to pinned body. Initial distance: {:.6}, Final distance: {:.6}",
            initial_dist, final_dist
        );

        // Should have moved a reasonable amount (not too little, not too much)
        let distance_change = initial_dist - final_dist;
        assert!(
            distance_change > 0.0005, // Reduced tolerance for small movements
            "Test body didn't move enough toward pinned body. Distance change: {:.6}",
            distance_change
        );

        println!("✅ Pinned body gravity test passed!");
    }

    #[test]
    fn test_pin_unpin_helper_functions() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(CelestialBodyPlugin::default());

        // Spawn a body without pinning
        let entity = app
            .world_mut()
            .spawn((
                Transform::default(),
                Mass::default(),
                CelestialBody::default(),
                Name::new("Test Body"),
            ))
            .id();

        // Initially should not be pinned
        assert!(app.world().get::<Pinned>(entity).is_none());

        // Pin the body
        pin_body(&mut app.world_mut().commands(), entity);
        app.update(); // Process commands

        // Should now be pinned
        assert!(app.world().get::<Pinned>(entity).is_some());

        // Unpin the body
        unpin_body(&mut app.world_mut().commands(), entity);
        app.update(); // Process commands

        // Should no longer be pinned
        assert!(app.world().get::<Pinned>(entity).is_none());

        println!("✅ Pin/unpin helper functions test passed!");
    }

    #[test]
    fn test_energy_calculation_consistency() {
        use bevy::time::TimeUpdateStrategy;

        // Test that total energy remains the same with simplified config
        let central_mass = Mass::earth();
        let orbiting_mass = Mass::moon();
        let initial_position = Vec3::new(3.0, 0.0, 0.0);
        let orbit_axis = Vec3::Y;

        // Helper function to calculate system energy with standard config
        let calculate_system_energy = || -> f32 {
            let test_config = GravityConfig {
                length_scale: Length::from_kilometers(1000.0),
                mass_scale: Mass::earth(),
            };

            let initial_velocity = calculate_orbital_velocity_vector(
                &test_config,
                &central_mass,
                initial_position,
                orbit_axis,
            );

            // Create Bevy app
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .add_plugins(TransformPlugin)
                .add_plugins(CelestialBodyPlugin {
                    config: test_config.clone(),
                })
                .insert_resource(TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_secs_f32(1.0 / 60.0),
                ));

            // Spawn bodies
            let central_body = app
                .world_mut()
                .spawn((
                    Transform::from_translation(Vec3::ZERO),
                    GlobalTransform::default(),
                    central_mass.clone(),
                    CelestialBody {
                        velocity: Vec3::ZERO,
                    },
                    Pinned,
                    Name::new("Central Body"),
                ))
                .id();

            let orbiting_body = app
                .world_mut()
                .spawn((
                    Transform::from_translation(initial_position),
                    GlobalTransform::default(),
                    orbiting_mass.clone(),
                    CelestialBody {
                        velocity: initial_velocity,
                    },
                    Name::new("Orbiting Body"),
                ))
                .id();

            // Run one physics step to get stabilized values
            app.update();

            // Calculate energy using centralized functions
            let world = app.world();
            let body_data = extract_body_data_from_entities(world, &[central_body, orbiting_body]);
            calculate_total_energy_from_bodies(&test_config, &body_data)
        };

        // Test that the system energy calculation is consistent
        let energy = calculate_system_energy();

        // Calculate orbital velocity with the standard config
        let test_config = GravityConfig {
            length_scale: Length::from_kilometers(1000.0),
            mass_scale: Mass::earth(),
        };
        let orbital_radius_length = Length::from_meters(test_config.units_to_meters(initial_position.length()));
        let orbital_velocity = calculate_orbital_velocity(&test_config, &central_mass, &orbital_radius_length);

        println!("Standard config: Total energy = {:.3e} J, Orbital velocity = {:.6} sim units/s",
                 energy, orbital_velocity);

        // Verify energy is negative (bound system) and reasonable
        assert!(
            energy < 0.0,
            "Total energy should be negative for bound system, got {:.3e} J",
            energy
        );

        assert!(
            energy.abs() > 1e20,
            "Total energy magnitude should be reasonable for Earth-Moon system, got {:.3e} J",
            energy
        );

        println!("✅ Energy calculation consistency test passed!");
    }

    #[test]
    fn test_kinetic_energy_calculation_isolation() {
        // Test the kinetic energy calculation with simplified config
        let mass_kg = 7.342e22; // Moon mass
        let velocity_sim_units = Vec3::new(1.0, 0.0, 0.0); // 1 sim unit/s velocity

        let config = GravityConfig {
            length_scale: Length::from_kilometers(1000.0), // 1000 km per unit
            mass_scale: Mass::earth(),
        };

        let body = BodyData {
            mass_kg,
            velocity_sim_units,
            position_sim_units: Vec3::ZERO, // Not needed for kinetic energy
        };

        let kinetic_energy = calculate_body_kinetic_energy(&config, &body);

        // Calculate what we expect it to be
        let velocity_magnitude_sim = velocity_sim_units.length(); // 1.0
        let velocity_ms = config.units_to_meters(velocity_magnitude_sim); // Convert to m/s
        let manual_ke = 0.5 * mass_kg * velocity_ms.powi(2);

        println!("Standard config: velocity_sim = {}, velocity_ms = {:.6}, KE = {:.3e} J (manual: {:.3e})",
                 velocity_magnitude_sim, velocity_ms, kinetic_energy, manual_ke);

        // Verify the calculated and manual values match
        let relative_error = ((kinetic_energy - manual_ke) / manual_ke).abs();
        assert!(
            relative_error < 1e-6,
            "Kinetic energy calculation mismatch: calculated {:.3e}, manual {:.3e}, error {:.2e}",
            kinetic_energy, manual_ke, relative_error
        );
    }
}
