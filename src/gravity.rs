use crate::*;
use bevy::prelude::*;
pub struct CelestialBodyPlugin;

// The actual value is 0.00000000006672 m^3/kg/sec^2
const GRAVITY: f32 = 0.0000001;
const DEFAULT_MASS: f32 = 1000.0;

impl Plugin for CelestialBodyPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CelestialBody>()
            .register_type::<Mass>()
            .add_system(update_velocity)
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
            Some(mass) => mass.mass,
            None => DEFAULT_MASS,
        };

        for (other_entity, other_mass, other_transform) in &masses {
            if entity != other_entity {
                let our_body_transform = transform.translation();
                let other_body_transform = other_transform.translation();
                let distance = our_body_transform.distance(other_body_transform);
                let direction = our_body_transform - other_body_transform;
                let force = direction * GRAVITY * ((our_mass * other_mass.mass) / distance.powi(2));
                let acceleration = force / our_mass;
                current_velocity += acceleration * time.delta_seconds();
            }
        }
        body.velocity = current_velocity;
    }
}

fn update_position(mut bodies: Query<(&CelestialBody, &mut Transform)>, time: Res<Time>) {
    for (body, mut transform) in &mut bodies {
        let new_transform = transform.translation + body.velocity * time.delta_seconds();
        transform.translation -= (body.velocity * time.delta_seconds());
    }
}
