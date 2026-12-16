use crate::{
    Frame,
    data::Book,
    editor::Editor,
    game::{Game, Stage},
    input::{Paused, Tools},
    map::{Kind, Map},
};
use bevy::prelude::*;

const INK: Color = Color::srgba(0.035, 0.072, 0.097, 0.91);
const GOLD: Color = Color::srgb(1., 0.83, 0.51);
const PALE: Color = Color::srgb(0.87, 0.95, 0.91);

#[derive(Component)]
enum Label {
    Heading,
    Task,
    Prompt,
    Keys,
}
#[derive(Component)]
struct Gauge(bool);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, refresh.after(Frame));
}

fn setup(mut commands: Commands, editor: Option<Res<Editor>>) {
    let edit = editor.is_some();
    let help = if edit {
        "WASD pan  /  wheel zoom  /  [ ] brush  /  P place  /  click select  /  RMB move  /  C collision\nArrows nudge  /  Q E turn  /  - + size  /  F focus  /  Del remove  /  Ctrl Z Y undo redo  /  Ctrl S save"
    } else {
        "WASD move    J / LMB strike    K / RMB cast    Space dodge    R heal    E interact    Esc pause"
    };
    for (label, top, right, color, size) in [
        (Label::Heading, true, false, GOLD, 17.),
        (Label::Task, true, true, PALE, 16.),
        (Label::Prompt, false, false, GOLD, 17.),
        (Label::Keys, false, true, PALE, 14.),
    ] {
        let centered = !top;
        let narrow = if edit { 44. } else { 39. };
        let outer = Node {
            position_type: PositionType::Absolute,
            top: if top { px(20) } else { Val::Auto },
            bottom: if top {
                Val::Auto
            } else if right {
                px(16)
            } else {
                px(if edit { 93 } else { 72 })
            },
            left: if centered {
                px(0)
            } else if !right {
                px(20)
            } else {
                Val::Auto
            },
            right: if centered {
                px(0)
            } else if right {
                px(20)
            } else {
                Val::Auto
            },
            justify_content: JustifyContent::Center,
            max_width: percent(if centered { 100. } else { narrow }),
            ..default()
        };
        let mut panel = commands.spawn(outer);
        panel.with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::axes(px(15), px(10)),
                    row_gap: px(6),
                    max_width: percent(100.),
                    ..default()
                },
                BackgroundColor(INK),
            ))
            .with_children(|body| {
                let keys = matches!(label, Label::Keys);
                let heading = matches!(label, Label::Heading);
                let mut text = body.spawn((
                    Text::new(if keys { help } else { "" }),
                    TextColor(color),
                    TextFont::from_font_size(size),
                    TextLayout::justify(if centered {
                        Justify::Center
                    } else {
                        Justify::Left
                    }),
                ));
                if !keys {
                    text.insert(label);
                }
                if heading && !edit {
                    for (health, tint) in [
                        (true, Color::srgb(0.94, 0.32, 0.26)),
                        (false, Color::srgb(0.4, 0.88, 0.69)),
                    ] {
                        body.spawn((
                            Node {
                                width: percent(100.),
                                height: px(if health { 8 } else { 5 }),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.19, 0.25, 0.28)),
                        ))
                        .with_child((
                            Gauge(health),
                            Node {
                                height: percent(100.),
                                ..default()
                            },
                            BackgroundColor(tint),
                        ));
                    }
                }
            });
        });
    }
}

fn objective(game: &Game, map: &Map, book: &Book) -> String {
    let guide = map
        .objects
        .iter()
        .filter(|o| o.kind == Kind::Guide)
        .min_by_key(|o| match game.journal.get(&o.key) {
            Some(Stage::Active) => 0,
            None => 1,
            Some(Stage::Done) => 2,
        });
    let Some(guide) = guide else {
        return map.name.clone();
    };
    let q = &book.quests[&guide.key];
    match game.journal.get(&guide.key) {
        None => format!("{}\nTalk to the {}", map.name, q.guide),
        Some(Stage::Active) if game.count(&q.required) > 0 => {
            format!("{}\nReturn to the {}", q.title, q.guide)
        }
        Some(Stage::Active) => format!("{}\n{}", q.title, q.request),
        Some(Stage::Done) => format!(
            "Complete   /   {}\nReward: {}",
            q.title, book.items[&q.reward].name
        ),
    }
}

fn prompt(game: &Game, map: &Map, book: &Book) -> String {
    if game.hp <= 0. {
        return "You fell   /   E  Return to checkpoint".into();
    }
    if !game.notice.is_empty() {
        return game.notice.clone();
    }
    match game.nearby(map) {
        Some(o) if o.kind == Kind::Shrine => "E   /   Rest and set checkpoint".into(),
        Some(o) => format!("E   /   Talk to the {}", book.quests[&o.key].guide),
        None => format!(
            "{}   /   {}",
            map.name, book.spells[&book.player.spell].name
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn refresh(
    game: Res<Game>,
    book: Res<Book>,
    map: Res<Map>,
    editor: Option<Res<Editor>>,
    tools: Option<Res<Tools>>,
    paused: Option<Res<Paused>>,
    mut labels: Query<(&Label, &mut Text)>,
    mut gauges: Query<(&Gauge, &mut Node)>,
    time: Res<Time>,
    mut last: Local<f32>,
) {
    // Avoid relayout at simulation frequency, even when resources change every tick.
    if !map.is_changed()
        && !editor.as_ref().is_some_and(|e| e.is_changed())
        && !tools.as_ref().is_some_and(|t| t.is_changed())
        && !paused.as_ref().is_some_and(|p| p.is_changed())
        && (editor.is_some() || time.elapsed_secs() - *last < 0.075)
    {
        return;
    }
    *last = time.elapsed_secs();
    let p = &book.player;
    for (Gauge(health), mut bar) in &mut gauges {
        let fraction = if *health {
            game.hp / p.health
        } else {
            game.stamina / p.stamina
        };
        let width = percent(100. * fraction);
        if bar.width != width {
            bar.width = width;
        }
    }
    for (label, mut text) in &mut labels {
        let next = if let (Some(e), Some(t)) = (&editor, &tools) {
            match label {
                Label::Heading => format!(
                    "MAP   /   {}{}\nBrush: {:?}   /   Collision: {}",
                    map.name,
                    if e.dirty(&map) { " *" } else { "" },
                    t.brush(),
                    if e.collision { "on" } else { "off" }
                ),
                Label::Task => match e.selected.as_deref().and_then(|id| map.get(id)) {
                    Some(o) => format!(
                        "{}   /   {:?} {}\n({:.2}, {:.2})   {:.0} deg   x{:.2}",
                        o.id,
                        o.kind,
                        o.key,
                        o.pos.x,
                        o.pos.y,
                        o.yaw.to_degrees(),
                        o.scale
                    ),
                    None => format!(
                        "{} objects   /   {:.1} m\nCenter: {:.1}, {:.1}",
                        map.objects.len(),
                        e.zoom,
                        e.center.x,
                        e.center.y
                    ),
                },
                Label::Prompt => {
                    if t.status.is_empty() {
                        "Select at the base of a model   /   Tab clears".into()
                    } else {
                        t.status.clone()
                    }
                }
                Label::Keys => continue,
            }
        } else {
            match label {
                Label::Heading => format!(
                    "HP {:3.0}   STA {:3.0}   {} x{}\n{}   /   {}",
                    game.hp,
                    game.stamina,
                    book.items[&p.consumable].name,
                    game.count(&p.consumable),
                    book.spells[&p.spell].name,
                    if game.cooldown > 0. {
                        "charging"
                    } else {
                        "ready"
                    }
                ),
                Label::Task => objective(&game, &map, &book),
                Label::Prompt if paused.as_ref().is_some_and(|p| p.0) => {
                    "Paused   /   Esc resume   /   Q quit".into()
                }
                Label::Prompt => prompt(&game, &map, &book),
                Label::Keys => continue,
            }
        };
        if text.0 != next {
            text.0 = next;
        }
    }
}
