//! Rendering is a projection of the map and game, never a source of simulation state.
mod models;

use crate::{
    camera,
    data::Book,
    editor::Editor,
    game::{Game, Stage},
    map::{Kind, Map},
};
use bevy::{light::CascadeShadowConfigBuilder, prelude::*};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (place, animate, markers).chain().after(camera::follow),
    );
}

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn at(pos: Vec2, y: f32) -> Vec3 {
    Vec3::new(pos.x, y, pos.y)
}

#[derive(Resource)]
struct Art {
    meshes: Vec<(Kind, Handle<Mesh>)>,
    lit: Handle<StandardMaterial>,
    flash: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
}

#[derive(Component)]
enum Actor {
    Player,
    Enemy(usize),
}

#[derive(Component)]
struct Occluder {
    width: f32,
    height: f32,
}

fn setup(
    mut commands: Commands,
    map: Res<Map>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut config: ResMut<GizmoConfigStore>,
) {
    commands.insert_resource(ClearColor(rgb(0x253840)));
    commands.insert_resource(GlobalAmbientLight {
        color: rgb(0xc9ddff),
        brightness: 540.,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: rgb(0xffe7bf),
            illuminance: 7200.,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-6., 9., 4.).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 54.,
            ..default()
        }
        .build(),
    ));
    // Keep editor handles and gameplay cues visible through the canopy.
    let (lines, _) = config.config_mut::<DefaultGizmoConfigGroup>();
    lines.depth_bias = -1.;
    lines.line.width = 2.6;
    let lit = materials.add(StandardMaterial {
        perceptual_roughness: 0.94,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(models::ground(map.half_size))),
        MeshMaterial3d(lit.clone()),
    ));
    commands.insert_resource(Art {
        meshes: Kind::ALL
            .into_iter()
            .map(|k| (k, meshes.add(models::model(k))))
            .collect(),
        lit,
        flash: materials.add(StandardMaterial {
            emissive: LinearRgba::new(2., 0.6, 0.3, 1.),
            ..default()
        }),
        faded: materials.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., 0.23),
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
}

// Editor indices double as reusable display slots: even a drag only moves a transform.
fn place(
    mut commands: Commands,
    map: Res<Map>,
    editor: Option<Res<Editor>>,
    art: Res<Art>,
    mut slots: Local<Vec<Entity>>,
    mut placed: Query<(&mut Mesh3d, &mut Transform)>,
) {
    if !map.is_changed() {
        return;
    }
    let mut foe = 0;
    for (index, obj) in map.objects.iter().enumerate() {
        let transform = Transform::from_translation(at(obj.pos, 0.))
            .with_rotation(Quat::from_rotation_y(obj.yaw))
            .with_scale(Vec3::splat(obj.scale));
        let mesh = &art
            .meshes
            .iter()
            .find(|(kind, _)| *kind == obj.kind)
            .unwrap()
            .1;
        if let Some(&id) = slots.get(index) {
            let (mut model, mut pose) = placed.get_mut(id).unwrap();
            if model.0 != *mesh {
                model.0 = mesh.clone();
            }
            pose.set_if_neq(transform);
            continue;
        }
        let mut entity = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(art.lit.clone()),
            transform,
        ));
        slots.push(entity.id());
        if editor.is_some() {
            continue;
        }
        match obj.kind {
            Kind::Start => {
                entity.insert(Actor::Player);
            }
            Kind::Enemy => {
                entity.insert(Actor::Enemy(foe));
                foe += 1;
            }
            Kind::Pine | Kind::Arch | Kind::Shrine | Kind::Guide | Kind::Pillar | Kind::Rock => {
                let (width, height) = match obj.kind {
                    Kind::Pine => (1.4, 4.3),
                    Kind::Arch => (2.1, 4.),
                    Kind::Rock => (1., 1.),
                    _ => (1., 2.5),
                };
                entity.insert(Occluder {
                    width: width * obj.scale,
                    height: height * obj.scale,
                });
            }
            _ => {}
        }
    }
    while slots.len() > map.objects.len() {
        commands.entity(slots.pop().unwrap()).despawn();
    }
}

#[allow(clippy::too_many_arguments)]
fn animate(
    game: Res<Game>,
    art: Res<Art>,
    time: Res<Time>,
    book: Res<Book>,
    mut lines: Gizmos,
    camera: Single<&Transform, (With<Camera3d>, Without<Actor>)>,
    mut actors: Query<(
        &Actor,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
    mut scenery: Query<
        (&Occluder, &Transform, &mut MeshMaterial3d<StandardMaterial>),
        Without<Actor>,
    >,
) {
    // Fade props that intersect the sightline, regardless of orbit or zoom.
    let pivot = at(
        game.pos,
        game.height + if game.crouching { 0.7 } else { 1. },
    );
    let arm = camera.translation - pivot;
    let span = arm.xz().length_squared().max(f32::EPSILON);
    for (prop, pose, mut material) in &mut scenery {
        let delta = pose.translation - pivot;
        let t = (delta.xz().dot(arm.xz()) / span).clamp(0., 1.);
        let covers = delta.xz().distance_squared(arm.xz() * t) < prop.width * prop.width
            && pivot.y + arm.y * t < prop.height + 0.2;
        let target = if covers { &art.faded } else { &art.lit };
        if material.0 != *target {
            material.0 = target.clone();
        }
    }
    for (actor, mut pose, mut material, mut visibility) in &mut actors {
        let (pos, facing, scale, hit, crouch) = match actor {
            Actor::Player => {
                player_effects(&mut lines, &game);
                visibility.set_if_neq(if arm.length_squared() < 1.15 && game.hp > 0. {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
                let crouch = if game.hp <= 0. {
                    0.72
                } else if game.crouching {
                    0.36
                } else {
                    game.dodge * 2.
                };
                (game.pos, game.facing, 1., game.hit, crouch)
            }
            Actor::Enemy(i) => {
                let foe = &game.foes[*i];
                visibility.set_if_neq(if foe.hp > 0. {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                if foe.hp <= 0. {
                    continue;
                }
                let right = camera.rotation * Vec3::X;
                let center = at(foe.pos, 2.65 * foe.scale);
                let depth = camera.forward().dot(center - camera.translation).max(0.);
                let full = right * (depth * 0.12).min(1.6);
                let left = center - full * 0.5;
                let fill = full * (foe.hp / foe.max_hp);
                for y in [-0.002, 0., 0.002] {
                    let start = left + camera.rotation * Vec3::Y * (y * depth);
                    lines.line(start, start + fill, rgb(0xff5752));
                    lines.line(start + fill, start + full + right * 0.04, rgb(0x321e2a));
                }
                let mut crouch = 0.;
                if foe.windup > 0. {
                    let progress = 1. - foe.windup / book.enemies[&foe.key].windup;
                    ring(&mut lines, foe.pos, foe.reach, rgb(0xff261a));
                    ring(&mut lines, foe.pos, foe.reach * progress, rgb(0xff8757));
                    crouch = 0.25 * progress;
                }
                (foe.pos, foe.facing, foe.scale, foe.hit, crouch)
            }
        };
        let target = if hit > 0. { &art.flash } else { &art.lit };
        if material.0 != *target {
            material.0 = target.clone();
        }
        let moving = pos != pose.translation.xz();
        let bob = if matches!(actor, Actor::Player) && game.height > 0. {
            game.height
        } else if moving {
            (time.elapsed_secs() * 14.).sin().abs() * 0.09
        } else {
            0.
        };
        pose.set_if_neq(Transform {
            translation: at(pos, bob),
            rotation: Quat::from_rotation_y(facing.x.atan2(facing.y)),
            scale: Vec3::new(1., 1. - crouch, 1.) * scale,
        });
    }
}

fn player_effects(lines: &mut Gizmos, game: &Game) {
    if game.hp <= 0. {
        return;
    }
    let pos = game.pos;
    if game.dodge > 0. {
        ring(lines, pos, 0.5 + 2. * game.dodge, rgb(0xb9faff));
    }
    if game.swing > 0. {
        let centre = at(pos, 0.68 + game.height);
        for (r, color) in [(2.5, 0xfff8d2), (2.4, 0xffb34e)] {
            lines.linestrip(
                (0..=30).map(|i| {
                    let angle = ((i as f32 - 15.) * 5.).to_radians();
                    centre + at(Vec2::from_angle(angle).rotate(game.facing), 0.) * r
                }),
                rgb(color).with_alpha(game.swing / 0.28),
            );
        }
    }
    if let Some((from, to, timer)) = game.beam {
        let a = at(from, 1.2 + game.height);
        let b = at(to, 1.2);
        lines.line(a, b, Color::WHITE);
        for side in [-1., 1.] {
            lines.linestrip(
                (0..=12).map(|i| {
                    let t = i as f32 / 12.;
                    a.lerp(b, t) + Vec3::Y * (TAU * t * 2.).sin() * timer * side
                }),
                rgb(0x53faff),
            );
        }
    }
}

fn ring(lines: &mut Gizmos, p: Vec2, radius: f32, color: Color) {
    lines.circle(
        Isometry3d::new(at(p, 0.08), Quat::from_rotation_x(FRAC_PI_2)),
        radius,
        color,
    );
}

fn markers(
    mut lines: Gizmos,
    map: Res<Map>,
    editor: Option<Res<Editor>>,
    game: Res<Game>,
    camera: Single<&Transform, With<Camera3d>>,
) {
    for o in &map.objects {
        if o.kind == Kind::Guide && game.journal.get(&o.key) != Some(&Stage::Done) {
            let centre = at(o.pos, 3.35 * o.scale);
            let size = ((centre - camera.translation).length() * 0.065).min(1.);
            let up = camera.rotation * Vec3::Y * size;
            let right = camera.rotation * Vec3::X * size;
            let gold = rgb(0xffdb37);
            for x in [-0.035, 0., 0.035] {
                let p = centre + x * right;
                lines.line(p + up * 0.32, p - up * 0.09, gold);
                lines.line(p - up * 0.19, p - up * 0.3, gold);
            }
            lines.linestrip(
                [
                    up * 0.52,
                    right * 0.37,
                    -up * 0.52,
                    -right * 0.37,
                    up * 0.52,
                ]
                .map(|d| centre + d),
                gold,
            );
        }
        let Some(editor) = editor.as_ref() else {
            continue;
        };
        if editor.collision && o.radius() > 0. {
            ring(&mut lines, o.pos, o.radius(), rgb(0xff654b));
        }
        if editor.selected.as_deref() == Some(o.id.as_str()) {
            let color = rgb(0x76ffff);
            let radius = o.radius().max(o.scale * 0.72) + 0.22;
            ring(&mut lines, o.pos, radius, color);
            let origin = at(o.pos, 0.08);
            let forward = Vec3::new(o.yaw.sin(), 0., o.yaw.cos());
            lines.arrow(origin, origin + forward * (radius + 0.5), color);
        }
    }
}
