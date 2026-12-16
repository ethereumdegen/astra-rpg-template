//! One JSON value per line, one response per command. Rendering is optional.
use crate::{
    camera::Rig,
    data::Book,
    editor::Editor,
    game::{Game, Input},
    map::Map,
    menu::{Action, Menu},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    path::PathBuf,
    sync::{Mutex, mpsc},
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    State,
    Menu(Action),
    Editor(Value),
    Step {
        ticks: u32,
        #[serde(default)]
        input: Input,
    },
    Look {
        #[serde(default)]
        motion: Vec2,
        #[serde(default)]
        wheel: f32,
        #[serde(default)]
        focus: bool,
    },
    Shot(String),
    Wait(u32),
    Quit,
}

type Reply = Result<Value, String>;

pub fn edit(editor: &mut Editor, map: &mut Map, book: &Book, cmd: Value) -> Reply {
    if cmd == "save" {
        book.validate_map(map)?;
    }
    editor.apply(map, cmd)
}

fn execute(
    req: Request,
    game: &mut Game,
    map: &mut Map,
    book: &Book,
    editor: Option<&mut Editor>,
) -> Reply {
    match req {
        Request::State => match editor {
            Some(e) => e.apply(map, json!("state")),
            None => Ok(json!(game)),
        },
        Request::Editor(cmd) => edit(editor.ok_or("Start with --editor")?, map, book, cmd),
        Request::Step { ticks, mut input } => {
            if editor.is_some() {
                return Err("Simulation is paused in the editor".into());
            }
            if !(1..=3600).contains(&ticks)
                || !input.movement.is_finite()
                || input.aim.is_some_and(|v| !v.is_finite())
            {
                return Err("Expected 1..3600 ticks and finite input".into());
            }
            for _ in 0..ticks {
                game.tick(map, book, input);
                input.clear_edges();
            }
            Ok(json!(game))
        }
        Request::Look { .. } => Err("Camera control requires --live gameplay".into()),
        Request::Menu(_) => Err("Menu control requires --live gameplay".into()),
        Request::Shot(_) | Request::Wait(_) => {
            Err("Captures and frame waits require --live DIR".into())
        }
        Request::Quit => Ok(json!("bye")),
    }
}

fn parse(line: &str) -> Result<Request, String> {
    serde_json::from_str(line).map_err(|e| e.to_string())
}
fn reply(result: Reply) {
    match result {
        Ok(value) => println!("{{\"ok\":true,\"data\":{value}}}"),
        Err(error) => println!("{}", json!({"ok":false,"error":error})),
    }
}

pub fn headless(
    mut game: Game,
    mut map: Map,
    book: Book,
    mut editor: Option<Editor>,
) -> Result<(), String> {
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let req = parse(&line);
        let quit = matches!(req, Ok(Request::Quit));
        reply(req.and_then(|r| execute(r, &mut game, &mut map, &book, editor.as_mut())));
        if quit {
            break;
        }
    }
    Ok(())
}

#[derive(Resource)]
struct Pipe {
    input: Mutex<mpsc::Receiver<String>>,
    directory: PathBuf,
    capture: Option<PathBuf>,
    wait: u32,
}

pub fn install(app: &mut App, directory: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::sync_channel(32);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    app.insert_resource(Pipe {
        input: Mutex::new(rx),
        directory,
        capture: None,
        wait: 0,
    })
    .add_systems(Update, drive.in_set(crate::Frame));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut pipe: ResMut<Pipe>,
    mut rig: ResMut<Rig>,
    mut menu: ResMut<Menu>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut map: ResMut<Map>,
    book: Res<Book>,
    mut game: ResMut<Game>,
    mut editor: Option<ResMut<Editor>>,
) {
    if pipe.capture.is_some() {
        return;
    }
    if pipe.wait > 0 {
        pipe.wait -= 1;
        if pipe.wait == 0 {
            reply(Ok(json!("ready")));
        }
        return;
    }
    let line = pipe.input.lock().unwrap().try_recv();
    let line = match line {
        Ok(line) => line,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(mpsc::TryRecvError::Disconnected) => {
            exit.write(AppExit::Success);
            return;
        }
    };
    match parse(&line) {
        Ok(Request::Wait(n)) if (1..=3600).contains(&n) => pipe.wait = n,
        Ok(Request::Wait(_)) => reply(Err("Expected 1..3600 frames".into())),
        Ok(Request::Menu(action)) if editor.is_none() => {
            reply(
                menu.apply(action, &mut game, &book, &mut exit)
                    .map(|()| json!(*menu))
                    .map_err(String::from),
            );
        }
        Ok(Request::Step { .. } | Request::Look { .. }) if menu.open() => {
            reply(Err("Resume gameplay first".into()));
        }
        Ok(Request::Look {
            motion,
            wheel,
            focus,
        }) if editor.is_none() => {
            if !motion.is_finite() || !wheel.is_finite() {
                reply(Err("Expected finite camera input".into()));
                return;
            }
            rig.focus = focus;
            rig.steer(motion, 0., wheel, false, 0.);
            reply(Ok(json!({"forward":rig.forward()})));
        }
        Ok(Request::Shot(name)) => {
            if name.is_empty()
                || name.len() > 100
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                reply(Err("Use a short alphanumeric capture name".into()));
                return;
            }
            pipe.capture = Some(pipe.directory.join(format!("{name}.png")));
            commands
                .spawn(Screenshot::primary_window())
                .observe(captured);
        }
        Ok(req) => {
            if matches!(req, Request::Quit) {
                exit.write(AppExit::Success);
            }
            reply(execute(
                req,
                &mut game,
                &mut map,
                &book,
                editor.as_deref_mut(),
            ));
        }
        Err(e) => reply(Err(e)),
    }
}

fn captured(event: On<ScreenshotCaptured>, mut pipe: ResMut<Pipe>) {
    let Some(path) = pipe.capture.take() else {
        return;
    };
    reply(
        event
            .image
            .clone()
            .try_into_dynamic()
            .map_err(|e| e.to_string())
            .and_then(|image| image.into_rgb8().save(&path).map_err(|e| e.to_string()))
            .map(|_| json!({"path":path})),
    );
}
