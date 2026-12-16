use crate::{
    data::Book,
    editor::Editor,
    game::{Game, Input},
    harness,
    map::{Kind, Map},
};
use KeyCode::*;
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*};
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
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut input: ResMut<Input>,
    game: Res<Game>,
    mut paused: ResMut<Paused>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(Escape) {
        paused.0 = !paused.0;
    }
    if paused.0 {
        *input = default();
        if keys.just_pressed(KeyQ) {
            exit.write(AppExit::Success);
        }
        return;
    }
    input.movement = axes(&keys, false) + axes(&keys, true);
    let left = mouse.pressed(MouseButton::Left);
    let right = mouse.pressed(MouseButton::Right);
    input.aim = if left || right {
        ground(&window, *camera).map(|p| p - game.pos)
    } else {
        None
    };
    input.attack |= left || keys.pressed(KeyJ);
    input.cast |= right || keys.pressed(KeyK);
    input.dodge |= keys.just_pressed(Space);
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
