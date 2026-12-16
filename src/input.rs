use crate::{
    camera::Rig,
    data::Book,
    editor::Editor,
    game::{Game, Input},
    harness,
    map::{Kind, Map},
};
use KeyCode::*;
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollPixelsPerLine},
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use serde_json::json;

fn ground(window: &Window, (camera, transform): (&Camera, &GlobalTransform)) -> Option<Vec2> {
    let ray = camera
        .viewport_to_world(transform, window.cursor_position()?)
        .ok()?;
    ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Dir3::Y))
        .map(|pos| pos.xz())
}

fn axes(keys: &ButtonInput<KeyCode>, arrows: bool) -> Vec2 {
    let axis = |a, b| keys.pressed(a) as i8 as f32 - keys.pressed(b) as i8 as f32;
    if arrows {
        Vec2::new(axis(ArrowRight, ArrowLeft), axis(ArrowDown, ArrowUp))
    } else {
        Vec2::new(axis(KeyD, KeyA), axis(KeyS, KeyW))
    }
}

#[derive(Default, Resource)]
pub struct Paused(pub bool);

pub fn play(app: &mut App) {
    app.init_resource::<Input>()
        .init_resource::<Paused>()
        .add_systems(
            RunFixedMainLoop,
            read.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(FixedUpdate, step);
}

#[allow(clippy::too_many_arguments)]
fn read(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    mut cursor: Single<&mut CursorOptions>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    conversion: Res<MouseScrollPixelsPerLine>,
    time: Res<Time>,
    mut rig: ResMut<Rig>,
    mut input: ResMut<Input>,
    mut paused: ResMut<Paused>,
    mut exit: MessageWriter<AppExit>,
) {
    if !window.focused && cursor.grab_mode == CursorGrabMode::Locked {
        paused.0 = true;
    } else if window.focused && keys.just_pressed(Escape) {
        paused.0 = !paused.0;
    }
    let active = window.focused && !paused.0;
    let grabbing = cursor.grab_mode == CursorGrabMode::Locked;
    if active != grabbing {
        cursor.visible = !active;
        cursor.grab_mode = if active {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
    }
    if !active {
        rig.focus = false;
        *input = default();
        if keys.just_pressed(KeyQ) {
            exit.write(AppExit::Success);
        }
        return;
    }
    let arrows = axes(&keys, true);
    rig.focus = mouse.pressed(MouseButton::Right);
    rig.steer(
        if grabbing { motion.delta } else { Vec2::ZERO },
        arrows.x,
        wheel.to_lines(&conversion).delta.y,
        mouse.pressed(MouseButton::Middle),
        time.delta_secs(),
    );
    input.movement = rig.movement(axes(&keys, false) + Vec2::Y * arrows.y);
    input.aim = Some(rig.forward());
    input.attack |= mouse.pressed(MouseButton::Left) || keys.pressed(KeyJ);
    input.cast |= keys.any_pressed([Digit1, KeyK]);
    input.sprint = keys.any_pressed([ShiftLeft, ShiftRight]);
    input.crouch = keys.any_pressed([ControlLeft, ControlRight]);
    input.jump |= keys.just_pressed(Space);
    input.dodge |= keys.any_just_pressed([AltLeft, AltRight]);
    input.heal |= keys.just_pressed(KeyR);
    input.interact |= keys.just_pressed(KeyE);
}

fn step(
    mut input: ResMut<Input>,
    mut game: ResMut<Game>,
    book: Res<Book>,
    map: Res<Map>,
    paused: Res<Paused>,
) {
    if !paused.0 {
        game.tick(&map, &book, *input);
        input.clear_edges();
        input.attack = false;
        input.cast = false;
    }
}

#[cfg(test)]
#[test]
fn turning_strafing_and_losing_focus_use_the_same_input_frame() {
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<MouseScrollPixelsPerLine>()
        .init_resource::<Time>()
        .init_resource::<Paused>()
        .init_resource::<Input>()
        .insert_resource(Rig::new(Vec2::NEG_Y))
        .add_systems(Update, read);
    let window = app
        .world_mut()
        .spawn((
            Window {
                focused: true,
                ..default()
            },
            CursorOptions::default(),
        ))
        .id();
    app.update();
    let world = app.world_mut();
    assert_eq!(
        world.get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::Locked
    );
    world.resource_mut::<AccumulatedMouseMotion>().delta.x = std::f32::consts::FRAC_PI_2 / 0.0025;
    world.resource_mut::<ButtonInput<KeyCode>>().press(KeyD);
    app.update();
    let input = app.world().resource::<Input>();
    assert!(input.aim.unwrap().abs_diff_eq(Vec2::X, 0.001));
    assert!(input.movement.abs_diff_eq(Vec2::Y, 0.001));
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    app.update();
    assert!(app.world().resource::<Paused>().0);
    assert_eq!(app.world().resource::<Input>().movement, Vec2::ZERO);
    assert_eq!(
        app.world().get::<CursorOptions>(window).unwrap().grab_mode,
        CursorGrabMode::None
    );
}

#[derive(Resource, Default)]
pub struct Tools {
    brush: usize,
    pub status: String,
    confirm_exit: bool,
}

impl Tools {
    const BRUSHES: [Kind; 9] = [
        Kind::Pine,
        Kind::Rock,
        Kind::Pillar,
        Kind::Grass,
        Kind::Arch,
        Kind::Path,
        Kind::Shrine,
        Kind::Enemy,
        Kind::Guide,
    ];
    pub fn brush(&self) -> Kind {
        Self::BRUSHES[self.brush]
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut editor: ResMut<Editor>,
    mut tools: ResMut<Tools>,
    mut map: ResMut<Map>,
    book: Res<Book>,
    mut exit: MessageWriter<AppExit>,
) {
    let ctrl = keys.any_pressed([ControlLeft, ControlRight]);
    let shift = keys.any_pressed([ShiftLeft, ShiftRight]);
    if keys.just_pressed(Escape) {
        if !editor.dirty(&map) || tools.confirm_exit {
            exit.write(AppExit::Success);
        } else {
            tools.confirm_exit = true;
            tools.status = "Unsaved changes. Esc again to discard, Ctrl+S to save.".into();
        }
        return;
    }
    if !ctrl {
        let pan = axes(&keys, false) * time.delta_secs() * if shift { 24. } else { 10. };
        if pan != Vec2::ZERO {
            editor.center += pan;
        }
    }
    if wheel.delta.y != 0. {
        editor.zoom = (editor.zoom * 0.88f32.powf(wheel.delta.y.signum())).clamp(5., 60.);
    }
    if keys.just_pressed(BracketLeft) {
        tools.brush = (tools.brush + Tools::BRUSHES.len() - 1) % Tools::BRUSHES.len();
    }
    if keys.just_pressed(BracketRight) {
        tools.brush = (tools.brush + 1) % Tools::BRUSHES.len();
    }
    let selected = editor.selected.as_deref().and_then(|id| map.get(id));
    let cmd = if ctrl && keys.just_pressed(KeyS) {
        json!("save")
    } else if ctrl && keys.just_pressed(KeyZ) {
        json!("undo")
    } else if ctrl && keys.just_pressed(KeyY) {
        json!("redo")
    } else if keys.just_pressed(KeyC) {
        json!({"collision":!editor.collision})
    } else if keys.just_pressed(Tab) {
        json!("deselect")
    } else if keys.just_pressed(Delete) {
        json!("delete")
    } else if mouse.just_pressed(MouseButton::Left)
        || mouse.just_pressed(MouseButton::Right)
        || keys.just_pressed(KeyP)
    {
        let Some(pos) = ground(&window, *camera) else {
            return;
        };
        if mouse.just_pressed(MouseButton::Left) {
            let nearest = map
                .objects
                .iter()
                .filter(|o| o.pos.distance_squared(pos) < 1.5)
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(pos)
                        .total_cmp(&b.pos.distance_squared(pos))
                });
            nearest.map_or(json!("deselect"), |o| json!({"select":o.id}))
        } else if mouse.just_pressed(MouseButton::Right) {
            json!({"move":pos})
        } else {
            let kind = tools.brush();
            let key = match kind {
                Kind::Guide => book.quests.keys().next(),
                Kind::Enemy => book.enemies.keys().next(),
                _ => None,
            };
            json!({"place":{"kind":kind,"pos":pos,"key":key.map(String::as_str).unwrap_or("")}})
        }
    } else if let Some(o) = selected {
        if keys.just_pressed(KeyF) {
            json!({"focus":o.id})
        } else if keys.just_pressed(KeyQ) {
            json!({"rotate":-0.2617994})
        } else if keys.just_pressed(KeyE) {
            json!({"rotate":0.2617994})
        } else if keys.just_pressed(Equal) {
            json!({"scale":o.scale*1.1})
        } else if keys.just_pressed(Minus) {
            json!({"scale":o.scale/1.1})
        } else if keys.any_just_pressed([ArrowUp, ArrowLeft, ArrowDown, ArrowRight]) {
            json!({"move":o.pos+axes(&keys,true)*if shift {1.}else{0.25}})
        } else {
            return;
        }
    } else {
        return;
    };
    tools.confirm_exit = false;
    let save = cmd == "save";
    tools.status = match harness::edit(&mut editor, &mut map, &book, cmd) {
        Ok(_) if save => "Map saved".into(),
        Ok(_) => String::new(),
        Err(e) => e,
    };
}
