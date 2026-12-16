use crate::{Frame, editor::Editor, game::Game};
use bevy::{camera::ScalingMode, prelude::*};
use std::f32::consts::{PI, TAU};

const SKY: Color = Color::srgb(0.69, 0.84, 0.89);

pub fn plugin(app: &mut App) {
    let facing = app.world().resource::<Game>().facing;
    app.insert_resource(Rig::new(facing))
        .add_systems(Startup, spawn)
        .add_systems(Update, follow.after(Frame));
}

/// Heading is clockwise from north. Free look moves the lens, not the steering axes.
#[derive(Resource)]
pub struct Rig {
    yaw: f32,
    pitch: f32,
    orbit: f32,
    distance: f32,
    pub focus: bool,
}

impl Rig {
    pub fn new(facing: Vec2) -> Self {
        Self {
            yaw: facing.x.atan2(-facing.y),
            pitch: -0.32,
            orbit: 0.,
            distance: 6.4,
            focus: false,
        }
    }

    pub fn steer(&mut self, motion: Vec2, turn: f32, wheel: f32, free: bool, dt: f32) {
        let sensitivity = if self.focus { 0.0014 } else { 0.0025 };
        self.yaw += turn * 2.5 * dt;
        if free {
            self.orbit = (self.orbit + motion.x * sensitivity + PI).rem_euclid(TAU) - PI;
        } else {
            self.yaw += motion.x * sensitivity;
            self.orbit *= (-16. * dt).exp();
        }
        self.yaw %= TAU;
        self.pitch = (self.pitch - motion.y * sensitivity).clamp(-1.32, 1.2);
        self.distance = (self.distance - wheel * 0.75).clamp(0., 10.);
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), -self.yaw.cos())
    }

    pub fn movement(&self, axes: Vec2) -> Vec2 {
        let forward = self.forward();
        forward.perp() * axes.x - forward * axes.y
    }

    fn pose(&self, eye: Vec3, distance: f32) -> Transform {
        let rotation = Quat::from_euler(EulerRot::YXZ, -self.yaw - self.orbit, self.pitch, 0.);
        let shoulder = (distance / 3.).min(1.);
        let offset = rotation * Vec3::new(0.92 * shoulder, 0.07 * distance, distance);
        // Looking up must shorten the boom rather than put the lens below ground.
        let fraction = if eye.y + offset.y < 0.25 {
            (eye.y - 0.25) / -offset.y
        } else {
            1.
        };
        Transform::from_translation(eye + offset * fraction).with_rotation(rotation)
    }
}

fn spawn(mut commands: Commands, editor: Option<Res<Editor>>) {
    if editor.is_some() {
        commands.spawn((
            Camera3d::default(),
            Projection::from(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: 1.,
                },
                ..OrthographicProjection::default_3d()
            }),
        ));
    } else {
        commands.spawn((
            Camera3d::default(),
            Camera {
                clear_color: ClearColorConfig::Custom(SKY),
                ..default()
            },
            DistanceFog {
                color: SKY,
                falloff: FogFalloff::Linear {
                    start: 14.,
                    end: 38.,
                },
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                fov: 1.,
                near: 0.06,
                ..default()
            }),
        ));
    }
}

pub fn follow(
    game: Res<Game>,
    editor: Option<Res<Editor>>,
    rig: Res<Rig>,
    time: Res<Time>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut boom: Local<Option<f32>>,
) {
    let (mut pose, mut projection) = camera.into_inner();
    if let Some(e) = editor {
        let target = Vec3::new(e.center.x, 0., e.center.y);
        *pose = Transform::from_translation(target + Vec3::new(0., 22., 16.))
            .looking_at(target, Vec3::Y);
        if let Projection::Orthographic(p) = &mut *projection {
            p.scale = e.zoom;
        }
        return;
    }
    let blend = 1. - (-15. * time.delta_secs()).exp();
    let target = if game.hp <= 0. {
        rig.distance.max(5.)
    } else if rig.distance < 1. {
        0.
    } else {
        rig.distance
    };
    let distance = boom.get_or_insert(target);
    *distance += (target - *distance) * blend;
    let height = if game.crouching { 1.05 } else { 1.65 };
    let eye = Vec3::new(game.pos.x, height + game.height, game.pos.y);
    *pose = rig.pose(eye, *distance);
    if let Projection::Perspective(p) = &mut *projection {
        let fov = if rig.focus { 0.7 } else { 1. };
        p.fov += (fov - p.fov) * blend;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_turn_and_free_look_keep_strafe_perpendicular() {
        let mut rig = Rig::new(Vec2::NEG_Y);
        rig.steer(Vec2::X * (PI / 0.005), 0., 0., false, 0.);
        assert!(rig.movement(Vec2::NEG_Y).abs_diff_eq(Vec2::X, 0.0001));
        assert!(rig.movement(Vec2::X).abs_diff_eq(Vec2::Y, 0.0001));
        rig.steer(Vec2::X * (PI / 0.005), 0., 0., true, 0.);
        assert!(rig.forward().abs_diff_eq(Vec2::X, 0.0001));
        assert!(rig.pose(Vec3::Y, 5.).forward().z > 0.9);
    }

    #[test]
    fn looking_up_cannot_drive_the_lens_underground() {
        let mut rig = Rig::new(Vec2::NEG_Y);
        rig.steer(Vec2::new(0., -2000.), 0., -20., false, 0.);
        let eye = Vec3::Y * 1.05;
        assert!(rig.pose(eye, rig.distance).translation.y >= 0.249);
        rig.steer(Vec2::ZERO, 0., 20., false, 0.);
        assert_eq!(rig.pose(eye, rig.distance).translation, eye);
    }
}
