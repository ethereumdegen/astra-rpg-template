mod data;
mod editor;
mod game;
mod harness;
mod hud;
mod input;
mod map;
mod view;

use bevy::{camera::ScalingMode, prelude::*};
use data::Book;
use editor::Editor;
use game::Game;
use map::Map;
use std::path::{Path, PathBuf};

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Frame;

const HELP: &str = r#"astra-rpg-template [--editor] [--map FILE] [--check | --headless | --live DIR [--hidden]]
  Default: play assets/maps/pass.ron. Run from the project root.
  --check      Validate RON content and map, then exit
  --editor     Open the map editor instead of playing
  --headless   Read JSONL from stdin without opening a window
  --live DIR   Read JSONL with a rendered window; save PNGs in DIR
  --hidden     Hide the live window (still needs a display)

Play: WASD/arrows move, J/K auto-aim melee/spell, mouse buttons aim manually.
Space dodges, R heals, E talks/rests/respawns, Esc pauses. Progress lasts one run.
Editor: WASD pan, wheel zoom, click at base to select, F focus, Tab clear,
[ ] brush, P place, RMB move, arrows nudge, Q/E rotate, -/+ scale, Del delete,
C collision, Ctrl+Z/Y undo/redo, Ctrl+S save. Esc exits. Start can be moved.

Run from the repository root with Rust and Bevy's native build dependencies:
  cargo run
  cargo run -- --editor
  cargo run -- --headless < examples/play.jsonl
  cargo run -- --headless --editor < examples/survey.jsonl

Agent protocol: one JSON value per line; read one {ok,data} or {ok,error} reply
before the next command. "state" inspects, "quit" or EOF exits without saving.
--live gameplay advances ONLY on step. --live --editor also accepts local edits.
  {"step":{"ticks":60,"input":{"movement":[0,-1],"attack":true}}}
Ticks: 1..3600 at 60 Hz. Optional input: movement and aim are [x,z] directions;
attack/cast hold, dodge/heal/interact trigger once. Omitted controls are idle.
Live only: {"wait":45} warms up rendering, {"shot":"before"} writes before.png.

Wrap editor commands as {"editor":COMMAND}. Coordinates [x,z] in metres; north -Z.
  "catalogue"   {"find":"gate"}    {"focus":"gate"}   {"select":"gate"}
  {"view":{"center":[0,0],"zoom":18}}   {"collision":true}   {"probe":[1,4]}
  {"place":{"kind":"Pine","pos":[3,1]}}   {"move":[3,2]}   {"rotate":0.25}
  {"scale":1.2}   "delete"   "deselect"   "undo"   "redo"   "save"
Place selects; optional id, yaw, scale and key. Rotation adds radians; move
and scale are absolute. {"batch":[...]} is atomic and undoes in one step.
Save writes the entire map including any local edits. Use --map on a copy
to experiment. Do not edit a file externally while a session has unsaved work.

Extend assets/data/{items,spells,enemies,quests} by adding <id>.<type>.ron
files, e.g. berry.item.ron. Enemy and Guide map keys reference enemy and quest
IDs. player.ron sets the starting loadout. Run --check after changing data.
Procedural meshes: src/view/models.rs. Rules: src/game.rs. No API key required."#;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut path = PathBuf::from("assets/maps/pass.ron");
    let (mut editing, mut check, mut headless, mut hidden) = (false, false, false, false);
    let mut live = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--map" => path = args.next().ok_or("Expected --map FILE")?.into(),
            "--editor" => editing = true,
            "--check" => check = true,
            "--headless" => headless = true,
            "--live" => live = Some(PathBuf::from(args.next().ok_or("Expected --live DIR")?)),
            "--hidden" => hidden = true,
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("Unknown argument {arg}\n{HELP}")),
        }
    }
    if check as u8 + headless as u8 + live.is_some() as u8 > 1 || (hidden && live.is_none()) {
        return Err(HELP.into());
    }
    let map = Map::load(&path)?;
    let book = Book::load(Path::new("assets/data"))?;
    book.validate_map(&map)?;
    if check {
        println!(
            "{}: objects={}, enemy types={}, items={}, spells={}, quests={}",
            map.name,
            map.objects.len(),
            book.enemies.len(),
            book.items.len(),
            book.spells.len(),
            book.quests.len()
        );
        return Ok(());
    }
    let game = Game::new(&map, &book);
    let editor = editing.then(|| Editor::new(&map, path));
    if headless {
        return harness::headless(game, map, book, editor);
    }

    let mut app = App::new();
    let window = Window {
        title: format!(
            "{}  /  {}",
            map.name,
            if editing { "Map editor" } else { "Adventure" }
        ),
        resolution: (1280, 720).into(),
        visible: !hidden,
        focused: !hidden,
        ..default()
    };
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    });
    if live.is_some() {
        app.add_plugins(plugins.disable::<bevy::log::LogPlugin>());
    } else {
        app.add_plugins(plugins);
    }
    app.insert_resource(map)
        .insert_resource(book)
        .insert_resource(game)
        .insert_resource(Time::<Fixed>::from_hz(game::HZ))
        .add_systems(Startup, spawn_camera)
        .add_systems(Update, follow.after(Frame))
        .add_plugins((view::plugin, hud::plugin));
    if let Some(editor) = editor {
        app.insert_resource(editor)
            .init_resource::<input::Tools>()
            .add_systems(Update, input::build.in_set(Frame));
    } else if live.is_none() {
        app.add_plugins(input::play);
    }
    if let Some(dir) = live {
        harness::install(&mut app, dir)?;
    }
    match app.run() {
        AppExit::Success => Ok(()),
        exit => Err(format!("Client exited: {exit:?}")),
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 1.,
            },
            scale: 16.,
            ..OrthographicProjection::default_3d()
        }),
    ));
}

fn follow(
    game: Res<Game>,
    editor: Option<Res<Editor>>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let (mut transform, mut projection) = camera.into_inner();
    let (pos, zoom) = editor
        .as_ref()
        .map_or((game.pos - Vec2::Y * 1.2, 15.), |e| (e.center, e.zoom));
    let target = Vec3::new(pos.x, 0., pos.y);
    *transform =
        Transform::from_translation(target + Vec3::new(0., 22., 16.)).looking_at(target, Vec3::Y);
    if let Projection::Orthographic(p) = &mut *projection {
        p.scale = zoom;
    }
}
