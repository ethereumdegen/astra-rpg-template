//! Sample the simulation clocks, not render time. Layers work in joint-local space.
use crate::game::Game;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bone {
    Hips,
    Spine,
    Head,
    SwordArm,
    FreeArm,
    LeftLeg,
    RightLeg,
    Scarf,
}
use Bone::*;

pub(super) const BONES: [Bone; 8] = [
    Hips, Spine, Head, SwordArm, FreeArm, LeftLeg, RightLeg, Scarf,
];

pub(super) fn parent(bone: Bone) -> Option<Bone> {
    match bone {
        Hips => None,
        Spine | LeftLeg | RightLeg => Some(Hips),
        Head | SwordArm | FreeArm | Scarf => Some(Spine),
    }
}

pub(super) fn pivot(bone: Bone) -> Vec3 {
    match bone {
        Hips => Vec3::new(0., 0.72, 0.),
        Spine => Vec3::new(0., 0.82, 0.),
        Head => Vec3::new(0., 1.26, 0.),
        SwordArm => Vec3::new(-0.51, 1.15, 0.),
        FreeArm => Vec3::new(0.51, 1.15, 0.),
        LeftLeg => Vec3::new(0.21, 0.64, 0.),
        RightLeg => Vec3::new(-0.21, 0.64, 0.),
        Scarf => Vec3::new(0., 1.13, -0.43),
    }
}

type Pose = [Transform; 8];

enum Mask {
    Lower,
    Upper,
    Full,
}

impl Mask {
    fn blend(&self, pose: &mut Pose, weight: f32, sample: impl Fn(Bone) -> Transform) {
        let weight = weight.clamp(0., 1.);
        if weight == 0. {
            return;
        }
        for (bone, joint) in BONES.into_iter().zip(pose) {
            // Hips belong to locomotion: rotating them would move both feet.
            let lower = matches!(bone, Hips | LeftLeg | RightLeg);
            if matches!((self, lower), (Self::Upper, true) | (Self::Lower, false)) {
                continue;
            }
            let target = sample(bone);
            if weight == 1. {
                *joint = target;
            } else {
                joint.translation = joint.translation.lerp(target.translation, weight);
                joint.rotation = joint.rotation.slerp(target.rotation, weight);
            }
        }
    }
}

// Angles in radians. Negative pitch lifts a resting arm toward +Z.
fn turn(pitch: f32, yaw: f32, roll: f32) -> Transform {
    Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll))
}

fn local(dir: Vec2, facing: Vec2) -> Vec2 {
    Vec2::new(dir.perp_dot(facing), dir.dot(facing))
}

fn locomotion(game: &Game, pose: &mut Pose) {
    let speed = game.velocity.length();
    let pace = (speed / 8.).min(1.);
    let dir = local(game.velocity.normalize_or_zero(), game.facing);
    let (step, lift) = game.stride.sin_cos();
    let reach = step * pace;
    let crouch = if game.crouching { 1. } else { 0. };
    let breath = (game.elapsed * 2.6).sin();
    Mask::Lower.blend(pose, 1., |bone| match bone {
        Hips => turn(0., -reach * dir.y * 0.14, 0.).with_translation(Vec3::new(
            0.045 * lift * pace,
            0.07 * lift * lift * pace - 0.14 * crouch,
            -0.09 * crouch,
        )),
        LeftLeg | RightLeg => {
            let side = if bone == LeftLeg { 1. } else { -1. };
            let pitch = -0.78 * reach * dir.y - 0.48 * crouch;
            let spread = 0.06 + 0.38 * crouch + 0.35 * reach * dir.x;
            turn(pitch, 0., spread * side)
                .with_translation(Vec3::Y * (0.1 * pace * (lift * side).max(0.)))
        }
        _ => unreachable!(),
    });
    let lean = 0.05 + 0.32 * crouch + 0.2 * pace * dir.y;
    let twist = 0.28 * reach * dir.y;
    let flutter = (game.stride - 0.8).sin() * pace;
    Mask::Upper.blend(pose, 1., |bone| match bone {
        Spine => turn(lean - 0.045 * breath, twist, -0.17 * pace * dir.x)
            .with_translation(Vec3::Y * (0.022 * breath)),
        Head => turn(-0.8 * lean + 0.025 * breath, -0.6 * twist, 0.),
        SwordArm => turn(-0.22 - 0.32 * reach * dir.y - 0.06 * breath, -0.16, -0.14),
        FreeArm => turn(0.55 * reach * dir.y - 0.08, 0., 0.15 + 0.05 * breath),
        Scarf => turn(
            0.16 + 0.92 * pace + 0.17 * flutter,
            0.,
            0.13 * breath - 0.25 * flutter - 0.5 * pace * dir.x,
        ),
        _ => unreachable!(),
    });
}

fn actions(game: &Game, pose: &mut Pose) {
    Mask::Full.blend(pose, game.height * 3., |bone| match bone {
        Hips => turn(0., -0.2, 0.),
        Spine => turn(0.24, 0.3, 0.),
        Head => turn(-0.2, 0., 0.),
        LeftLeg => turn(-0.94, 0., 0.15),
        RightLeg => turn(0.62, 0., -0.14),
        SwordArm => turn(-0.18, -0.3, -0.65),
        FreeArm => turn(-1.05, 0., 0.75),
        Scarf => turn(1.25, 0., 0.3),
    });
    if game.drink > 0. {
        let weight = ((0.55 - game.drink) / 0.16).min(game.drink / 0.18);
        Mask::Upper.blend(pose, weight, |bone| match bone {
            Spine => turn(-0.12, 0.15, 0.),
            Head => turn(-0.38, 0.12, 0.),
            FreeArm => turn(-1.96, -0.9, -0.12),
            SwordArm => turn(0.12, -0.3, -0.22),
            Scarf => turn(0.32, 0., 0.),
            _ => unreachable!(),
        });
    }
    if game.swing > 0. {
        // Draw back, sweep across the body, then release to the current stride.
        let t = 0.28 - game.swing;
        let cut = ((t - 0.045) / 0.14).clamp(0., 1.);
        let weight = (t / 0.045).min(game.swing / 0.095);
        Mask::Upper.blend(pose, weight, |bone| match bone {
            Spine => turn(0.06 + 0.18 * cut, -0.65 + 1.38 * cut, -0.1),
            Head => turn(-0.1, 0.5 - 1.1 * cut, 0.),
            SwordArm => turn(-0.72 + 0.65 * cut, -0.72 + 1.8 * cut, -0.35 + 0.5 * cut),
            FreeArm => turn(-0.6 + 1.3 * cut, 0., 0.45),
            Scarf => turn(0.6, 0., 0.25 - 0.85 * cut),
            _ => unreachable!(),
        });
    } else if let Some((_, _, remaining)) = game.beam {
        Mask::Upper.blend(pose, remaining / 0.09, |bone| match bone {
            Spine => turn(0.12, -0.4, 0.),
            Head => turn(-0.12, 0.4, 0.),
            FreeArm => turn(-1.62, 0.28, 0.),
            SwordArm => turn(0.15, -0.28, -0.4),
            Scarf => turn(0.8, 0., -0.35),
            _ => unreachable!(),
        });
    }
    Mask::Upper.blend(pose, game.hit / 0.18, |bone| match bone {
        Spine => turn(-0.48, 0.26, -0.23),
        Head => turn(0.44, -0.2, 0.12),
        SwordArm => turn(-0.65, -0.24, -0.48),
        FreeArm => turn(-0.86, 0., 0.37),
        Scarf => turn(0.78, 0., 0.3),
        _ => unreachable!(),
    });
    if game.dodge > 0. {
        // Duck into the travel direction even when the camera locks our facing.
        let dir = local(game.dodge_dir, game.facing);
        let weight = ((0.25 - game.dodge) / 0.05).min(game.dodge / 0.09);
        Mask::Full.blend(pose, weight, |bone| match bone {
            Hips => Transform::from_xyz(0., -0.22, 0.),
            Spine => turn(0.32 + 0.66 * dir.y, 0., -0.83 * dir.x),
            Head => turn(0.19, 0., 0.),
            LeftLeg => turn(-0.88 * dir.y, 0., 0.65 + 0.35 * dir.x),
            RightLeg => turn(0.88 * dir.y, 0., -0.65 + 0.35 * dir.x),
            SwordArm => turn(-0.8, -0.4, -0.42),
            FreeArm => turn(-1.2, 0., 0.5),
            Scarf => turn(1.38, 0., -0.8 * dir.x),
        });
    }
}

pub(super) fn pose(game: &Game) -> [Transform; 8] {
    let mut pose = [Transform::IDENTITY; 8];
    if game.hp <= 0. {
        Mask::Full.blend(&mut pose, 1., |bone| match bone {
            Hips => turn(-FRAC_PI_2, 0., 0.).with_translation(Vec3::NEG_Y * 0.41),
            Head => turn(0., -0.55, 0.),
            SwordArm => turn(0., -0.75, -1.18),
            FreeArm => turn(0., 0., 0.68),
            LeftLeg => turn(0., 0., 0.28),
            RightLeg => turn(0., 0., -0.17),
            Spine | Scarf => Transform::IDENTITY,
        });
    } else {
        locomotion(game, &mut pose);
        actions(game, &mut pose);
    }
    // Add the bind offsets once, after blending the animated deltas.
    for (bone, joint) in BONES.into_iter().zip(&mut pose) {
        joint.translation += pivot(bone) - parent(bone).map_or(Vec3::ZERO, pivot);
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_layer_preserves_moving_legs_and_their_parent() {
        let stride = turn(0.7, 0.1, 0.).with_translation(Vec3::Y * 0.08);
        let mut pose = [stride; 8];
        let attack = turn(-1.1, 0.6, 0.).with_translation(Vec3::X);
        for weight in [0.5, 1.] {
            Mask::Upper.blend(&mut pose, weight, |_| attack);
            for bone in [Hips, LeftLeg, RightLeg] {
                assert_eq!(pose[bone as usize], stride);
            }
        }
        assert_eq!(pose[SwordArm as usize], attack);
    }
}
