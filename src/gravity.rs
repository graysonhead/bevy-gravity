use crate::*;
use bevy::prelude::*;
use bevy_prototype_debug_lines::DebugLines;
pub struct CelestialBodyPlugin;

// The actual value is 0.00000000006672 m^3/kg/sec^2
const GRAVITY: f32 = 0.0000001;
const DEFAULT_MASS: f32 = 1000.0;

impl Plugin for CelestialBodyPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CelestialBody>()
            .register_type::<Mass>()
            .add_system(update_velocity)
            .add_system(predict_paths)
            .add_system(update_position);
    }
}

#[derive(Reflect, Component, Default)]
#[reflect(Component)]
pub struct CelestialBody {
    pub velocity: Vec3,
}

#[derive(Reflect, Component, Default)]
#[reflect(Component)]
pub struct Mass {
    pub mass: f32,
}

fn update_velocity(
    mut bodies: Query<(Entity, &mut CelestialBody, &GlobalTransform)>,
    masses: Query<(Entity, &Mass, &GlobalTransform)>,
    time: Res<Time>,
) {
    for (entity, mut body, transform) in &mut bodies {
        let mut current_velocity = body.velocity;
        let our_mass = match &masses
            .iter()
            .filter(|(iter_entity, ..)| iter_entity == &entity)
            .map(|(iter_entity, mass, transform)| mass)
            .collect::<Vec<&Mass>>()
            .pop()
        {
            Some(mass) => mass,
            None => &Mass { mass: DEFAULT_MASS },
        };

        for (other_entity, other_mass, other_transform) in &masses {
            if entity != other_entity {
                current_velocity += calculate_velocity_impact(
                    transform,
                    our_mass,
                    other_transform,
                    other_mass,
                    time.delta_seconds(),
                );
            }
        }
        body.velocity = current_velocity;
    }
}

fn calculate_velocity_impact(
    our_transform: &GlobalTransform,
    our_mass: &Mass,
    other_transform: &GlobalTransform,
    other_mass: &Mass,
    time_step_secs: f32,
) -> Vec3 {
    let our_body_transform = our_transform.translation();
    let other_body_transform = other_transform.translation();
    let distance = our_body_transform.distance(other_body_transform);
    let direction = our_body_transform - other_body_transform;
    let force = direction * GRAVITY * ((our_mass.mass * other_mass.mass) / distance.powi(2));
    let acceleration = force / our_mass.mass;
    acceleration * time_step_secs
}

struct LocationState<'a> {
    entity: Entity,
    mass: &'a Mass,
    body: &'a CelestialBody,
    transform: GlobalTransform,
    velocity: Vec3,
}

fn predict_paths(
    massed_bodies: Query<(Entity, &Mass, &CelestialBody, &GlobalTransform)>,
    mut lines: ResMut<DebugLines>,
) {
    //For now, this only works for massed bodies
    let mut current_positions: Vec<LocationState> = Vec::new();
    for (entity, mass, body, transform) in &massed_bodies {
        current_positions.push(LocationState {
            entity,
            mass,
            body,
            transform: *transform,
            velocity: body.velocity,
        });
    }
    for time_step in (0..10000).map(|x| x as f64 * 0.01) {
        current_positions = current_positions
            .iter()
            .map(|body| {
                let mut current_velocity = body.velocity;
                for other_body in &current_positions {
                    if body.entity != other_body.entity {
                        let acceleration = calculate_velocity_impact(
                            &body.transform,
                            body.mass,
                            &other_body.transform,
                            other_body.mass,
                            time_step as f32,
                        );
                        current_velocity += acceleration;
                    }
                }
                let updated_translation =
                    body.transform.translation() - current_velocity * time_step as f32;
                lines.line(body.transform.translation(), updated_translation, 0.0);
                let new_transform = GlobalTransform::from_translation(updated_translation);
                LocationState {
                    entity: body.entity,
                    mass: body.mass,
                    body: body.body,
                    transform: new_transform,
                    velocity: current_velocity,
                }
            })
            .collect();
    }
}

fn update_position(
    mut bodies: Query<(&CelestialBody, &mut Transform)>,
    mut lines: ResMut<DebugLines>,
    time: Res<Time>,
) {
    for (body, mut transform) in &mut bodies {
        let line_staring_point = transform.translation;
        let new_transform = transform.translation + body.velocity * time.delta_seconds();
        transform.translation -= body.velocity * time.delta_seconds();
        lines.line(line_staring_point, new_transform, 100.0);
    }
}
