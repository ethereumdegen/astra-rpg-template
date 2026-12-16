mod panels;

use crate::{
    Frame,
    data::Book,
    editor::Editor,
    game::{Game, Stage},
    input::Tools,
    map::{Kind, Map},
    menu::Menu,
};
use bevy::prelude::*;

const INK: Color = Color::srgba(0.025, 0.045, 0.065, 0.88);
const GOLD: Color = Color::srgb(1., 0.82, 0.48);
const BRASS: Color = Color::srgb(0.68, 0.48, 0.24);
const IVORY: Color = Color::srgb(1., 0.965, 0.86);

#[derive(Component)]
enum Label {
    Health,
    Stamina,
    Heading,
    Title,
    Task,
    Prompt,
    Count,
    Recharge,
    Notice,
}
#[derive(Component)]
enum Meter {
    Health,
    Stamina,
    Spell,
}
#[derive(Component)]
struct Veil;
#[derive(Component)]
struct PlayHud;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            resize,
            refresh.after(Frame).after(crate::camera::follow),
            panels::draw.after(Frame),
            panels::highlight,
        ),
    );
}

fn resize(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let factor = (window.width() / 1200.)
        .min(window.height() / 680.)
        .clamp(0.55, 1.65);
    if scale.0 != factor {
        scale.0 = factor;
    }
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font: if size >= 20. {
                FontSource::serif()
            } else {
                FontSource::sans_serif()
            },
            font_size: FontSize::Px(size),
            weight: FontWeight(if size >= 20. || size <= 14. { 700 } else { 500 }),
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::splat(1.),
            color: Color::BLACK.with_alpha(0.8),
        },
    )
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}
fn layer() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}
fn centered() -> Node {
    Node {
        width: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..layer()
    }
}
fn square(side: f32) -> Node {
    Node {
        width: px(side),
        height: px(side),
        flex_shrink: 0.,
        ..default()
    }
}
fn plate() -> impl Bundle {
    (BackgroundColor(INK), BorderColor::all(BRASS))
}
fn fade() -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_right(vec![
        ColorStop::auto(INK),
        ColorStop::auto(INK.with_alpha(0.68)),
        ColorStop::auto(INK.with_alpha(0.50)),
    ]))
}

fn setup(
    mut commands: Commands,
    editor: Option<Res<Editor>>,
    server: Res<AssetServer>,
    book: Res<Book>,
    map: Res<Map>,
) {
    if editor.is_some() {
        editor_hud(&mut commands);
        return;
    }
    let p = &book.player;
    commands
        .spawn((
            PlayHud,
            Node {
                width: percent(100),
                height: percent(100),
                ..layer()
            },
        ))
        .with_children(|commands| {
            // Player portrait with two independent resource tracks.
            commands
                .spawn(Node {
                    top: px(22),
                    left: px(24),
                    ..layer()
                })
                .with_children(|root| {
                    root.spawn((
                        Node {
                            margin: UiRect::top(px(6)),
                            padding: UiRect {
                                left: px(75),
                                right: px(16),
                                top: px(7),
                                bottom: px(9),
                            },
                            ..column(4.)
                        },
                        fade(),
                    ))
                    .with_children(|frame| {
                        frame.spawn(text("Wanderer", 20., GOLD));
                        for (meter, label, h, tint) in [
                            (
                                Meter::Health,
                                Label::Health,
                                17,
                                Color::srgb(0.86, 0.18, 0.18),
                            ),
                            (
                                Meter::Stamina,
                                Label::Stamina,
                                13,
                                Color::srgb(0.11, 0.68, 0.5),
                            ),
                        ] {
                            frame
                                .spawn((
                                    Node {
                                        width: px(210),
                                        height: px(h),
                                        border: UiRect::all(px(1)),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    plate(),
                                ))
                                .with_children(|track| {
                                    track.spawn((
                                        meter,
                                        Node {
                                            height: percent(100),
                                            width: percent(100),
                                            ..default()
                                        },
                                        BackgroundGradient::from(LinearGradient::to_bottom(vec![
                                            ColorStop::auto(tint.lighter(0.15)),
                                            ColorStop::auto(tint),
                                            ColorStop::auto(tint.darker(0.12)),
                                        ])),
                                    ));
                                    track.spawn((
                                        label,
                                        text("", 12., IVORY),
                                        Node {
                                            right: px(6),
                                            ..layer()
                                        },
                                    ));
                                });
                        }
                    });
                    root.spawn((
                        ImageNode::new(server.load("ui/wanderer.png")),
                        Node {
                            left: px(-6),
                            top: px(4),
                            position_type: PositionType::Absolute,
                            ..square(80.)
                        },
                    ));
                });

            commands
                .spawn(Node {
                    top: px(18),
                    ..centered()
                })
                .with_children(|root| {
                    root.spawn((
                        Node {
                            padding: UiRect::axes(px(25), px(6)),
                            align_items: AlignItems::Center,
                            border: UiRect::bottom(px(1)),
                            ..column(1.)
                        },
                        plate(),
                    ))
                    .with_children(|rose| {
                        rose.spawn(text(&map.name, 20., IVORY));
                        rose.spawn((Label::Heading, text("", 13., GOLD)));
                    });
                });
            commands
                .spawn((
                    Node {
                        top: px(28),
                        right: px(24),
                        width: px(286),
                        padding: UiRect::axes(px(16), px(11)),
                        border: UiRect::left(px(3)),
                        position_type: PositionType::Absolute,
                        ..column(4.)
                    },
                    fade(),
                    BorderColor::all(GOLD),
                ))
                .with_children(|tracker| {
                    tracker.spawn((Label::Title, text("", 21., GOLD)));
                    tracker.spawn((Label::Task, text("", 16., IVORY)));
                });

            // Only contextual information belongs near the reticle. Empty text has no panel.
            commands
                .spawn(Node {
                    top: percent(50),
                    height: px(0),
                    ..centered()
                })
                .with_child((
                    Node {
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::MAX,
                        ..square(6.)
                    },
                    BackgroundColor(IVORY),
                    BorderColor::all(INK),
                ));
            for (label, top, bottom, size, tint) in [
                (Label::Notice, percent(18), Val::Auto, 19., GOLD),
                (Label::Prompt, Val::Auto, px(112), 18., IVORY),
            ] {
                commands
                    .spawn(Node {
                        top,
                        bottom,
                        ..centered()
                    })
                    .with_child((
                        label,
                        text("", size, tint),
                        Node {
                            padding: UiRect::axes(px(16), px(6)),
                            border: UiRect::bottom(px(1)),
                            ..default()
                        },
                        plate(),
                    ));
            }
            commands
                .spawn(Node {
                    bottom: px(20),
                    column_gap: px(8),
                    ..centered()
                })
                .with_children(|belt| {
                    for (icon, key, name) in [
                        ("strike", "LMB", "Strike"),
                        ("pulse", "1", book.spells[&p.spell].name.as_str()),
                        ("step", "ALT", "Dodge"),
                        ("tea", "R", book.items[&p.consumable].name.as_str()),
                    ] {
                        belt.spawn((
                            Node {
                                align_items: AlignItems::Center,
                                padding: UiRect::all(px(4)),
                                min_width: px(68),
                                border: UiRect::all(px(1)),
                                ..column(3.)
                            },
                            plate(),
                        ))
                        .with_children(|slot| {
                            slot.spawn((
                                ImageNode::new(server.load(format!("ui/{icon}.png"))),
                                square(52.),
                            ))
                            .with_children(|art| {
                                if icon == "pulse" {
                                    art.spawn((
                                        Meter::Spell,
                                        Node {
                                            width: percent(100),
                                            bottom: px(0),
                                            ..layer()
                                        },
                                        BackgroundColor(INK.with_alpha(0.74)),
                                    ));
                                    art.spawn((
                                        Label::Recharge,
                                        text("", 17., IVORY),
                                        Node {
                                            top: px(13),
                                            ..centered()
                                        },
                                        TextLayout::justify(Justify::Center),
                                    ));
                                }
                                if icon == "tea" {
                                    art.spawn((
                                        Label::Count,
                                        text("", 15., GOLD),
                                        Node {
                                            right: px(3),
                                            bottom: px(2),
                                            ..layer()
                                        },
                                    ));
                                }
                                art.spawn((
                                    text(key, 12., IVORY),
                                    Node {
                                        top: px(-5),
                                        left: px(-6),
                                        padding: UiRect::axes(px(4), px(1)),
                                        border: UiRect::all(px(1)),
                                        ..layer()
                                    },
                                    plate(),
                                ));
                            });
                            slot.spawn(text(name, 13., IVORY));
                        });
                    }
                });
            commands.spawn((
                text("C   /   I     Character & inventory", 13., IVORY),
                Node {
                    right: px(24),
                    bottom: px(22),
                    padding: UiRect::axes(px(11), px(6)),
                    ..layer()
                },
                fade(),
            ));
            commands
                .spawn((
                    Veil,
                    Visibility::Hidden,
                    Node {
                        height: percent(100),
                        flex_direction: FlexDirection::Column,
                        ..centered()
                    },
                    BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.7)),
                ))
                .with_children(|veil| {
                    veil.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            border: UiRect::axes(px(0), px(2)),
                            padding: UiRect::axes(px(46), px(24)),
                            ..column(16.)
                        },
                        plate(),
                    ))
                    .with_children(|card| {
                        card.spawn(text("You fell", 42., GOLD));
                        card.spawn((
                            text("[ E ]    Return to your checkpoint", 17., IVORY),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
                });
        });
}

fn editor_hud(commands: &mut Commands) {
    for right in [false, true] {
        commands
            .spawn((
                Node {
                    top: px(20),
                    left: if right { Val::Auto } else { px(20) },
                    right: if right { px(20) } else { Val::Auto },
                    position_type: PositionType::Absolute,
                    border: UiRect::left(px(2)),
                    padding: UiRect::axes(px(15), px(10)),
                    ..column(4.)
                },
                plate(),
            ))
            .with_children(|panel| {
                panel.spawn(text(
                    if right { "Selection" } else { "World editor" },
                    20.,
                    GOLD,
                ));
                panel.spawn((
                    if right { Label::Task } else { Label::Title },
                    text("", 16., IVORY),
                ));
            });
    }
    commands.spawn(Node{bottom:px(18),..centered()}).with_children(|root|{
        root.spawn((Node{align_items:AlignItems::Center,border:UiRect::top(px(1)),padding:UiRect::axes(px(18),px(9)),..column(6.)},plate())).with_children(|panel|{
            panel.spawn((Label::Prompt,text("",16.,GOLD)));
            panel.spawn((text("WASD pan     Wheel zoom     [ ] brush     P place     Click select     RMB move     C collision\nArrows nudge     Q E turn     - + size     F focus     Del remove     Ctrl Z / Y undo / redo     Ctrl S save",14.,IVORY),TextLayout::justify(Justify::Center)));
        });
    });
}

fn bearing(v: Vec2) -> (&'static str, i32) {
    let degrees = v.x.atan2(-v.y).to_degrees().rem_euclid(360.);
    let direction =
        ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((degrees / 45.).round() as usize) % 8];
    (direction, degrees.round() as i32 % 360)
}

fn objective<'a>(game: &Game, map: &Map, book: &'a Book) -> (&'a str, String) {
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
        return ("Exploration", map.name.clone());
    };
    let q = &book.quests[&guide.key];
    let delta = guide.pos - game.pos;
    let task = match game.journal.get(&guide.key) {
        None => format!(
            "Talk to the {}   ·   {} {:.0} m",
            q.guide,
            bearing(delta).0,
            delta.length()
        ),
        Some(Stage::Active) if game.count(&q.required) > 0 => format!(
            "Return to the {}   ·   {} {:.0} m",
            q.guide,
            bearing(delta).0,
            delta.length()
        ),
        Some(Stage::Active) => q.request.clone(),
        Some(Stage::Done) => format!("Completed   ·   {}", book.items[&q.reward].name),
    };
    (&q.title, task)
}

fn prompt(game: &Game, map: &Map, book: &Book) -> String {
    match game.nearby(map) {
        Some(o) if o.kind == Kind::Shrine => "[ E ]    Rest at shrine".into(),
        Some(o) => {
            let q = &book.quests[&o.key];
            if game.journal.get(&o.key) == Some(&Stage::Active) && game.count(&q.required) > 0 {
                format!("[ E ]    Deliver {}", book.items[&q.required].name)
            } else {
                format!("[ E ]    Speak to the {}", q.guide)
            }
        }
        None => String::new(),
    }
}

fn editor_text(label: &Label, e: &Editor, t: &Tools, map: &Map) -> String {
    match label {
        Label::Title => format!(
            "{}{}\nBrush: {:?}   ·   Collision: {}",
            map.name,
            if e.dirty(map) { " *" } else { "" },
            t.brush(),
            if e.collision { "on" } else { "off" }
        ),
        Label::Task => match e.selected.as_deref().and_then(|id| map.get(id)) {
            Some(o) => format!(
                "{}   ·   {:?} {}\n({:.2}, {:.2})   {:.0}°   x{:.2}",
                o.id,
                o.kind,
                o.key,
                o.pos.x,
                o.pos.y,
                o.yaw.to_degrees(),
                o.scale
            ),
            None => format!(
                "{} objects   ·   {:.1} m\nCenter: {:.1}, {:.1}",
                map.objects.len(),
                e.zoom,
                e.center.x,
                e.center.y
            ),
        },
        Label::Prompt if t.status.is_empty() => {
            "Select at the base of a model   ·   Tab clears".into()
        }
        Label::Prompt => t.status.clone(),
        _ => unreachable!(),
    }
}

#[allow(clippy::too_many_arguments)]
fn refresh(
    game: Res<Game>,
    book: Res<Book>,
    map: Res<Map>,
    editor: Option<Res<Editor>>,
    tools: Option<Res<Tools>>,
    menu: Res<Menu>,
    camera: Single<&Transform, With<Camera3d>>,
    mut labels: Query<(&Label, &mut Text, &mut Node)>,
    mut meters: Query<(&Meter, &mut Node), Without<Label>>,
    mut veil: Query<&mut Visibility, With<Veil>>,
    time: Res<Time>,
    mut last: Local<f32>,
) {
    if let (Some(e), Some(t)) = (&editor, &tools) {
        if map.is_changed() || e.is_changed() || t.is_changed() {
            for (label, mut text, _) in &mut labels {
                let next = editor_text(label, e, t, &map);
                if text.0 != next {
                    text.0 = next;
                }
            }
        }
        return;
    }
    if menu.open() {
        return;
    }
    let p = &book.player;
    let spell = &book.spells[&p.spell];
    for (meter, mut node) in &mut meters {
        let (value, vertical) = match meter {
            Meter::Health => (game.hp / p.health, false),
            Meter::Stamina => (game.stamina / p.stamina, false),
            Meter::Spell => (game.cooldown / spell.cooldown, true),
        };
        let size = percent(value * 100.);
        let dimension = if vertical {
            &mut node.height
        } else {
            &mut node.width
        };
        if *dimension != size {
            *dimension = size;
        }
    }
    if let Ok(mut panel) = veil.single_mut() {
        panel.set_if_neq(if game.hp <= 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !map.is_changed() && !menu.is_changed() && time.elapsed_secs() - *last < 0.06 {
        return;
    }
    *last = time.elapsed_secs();
    let (title, task) = objective(&game, &map, &book);
    for (label, mut text, mut node) in &mut labels {
        let next = match label {
            Label::Health => format!("{:.0} / {:.0}", game.hp, p.health),
            Label::Stamina => format!("{:.0} / {:.0}", game.stamina, p.stamina),
            Label::Heading => {
                let (dir, degree) = bearing(camera.forward().xz());
                format!("—   {dir}    {degree:03}°   —")
            }
            Label::Title => title.to_owned(),
            Label::Task => task.clone(),
            Label::Count => game.count(&p.consumable).to_string(),
            Label::Recharge if game.cooldown > 0. => format!("{:.1}", game.cooldown),
            Label::Recharge => String::new(),
            Label::Prompt => prompt(&game, &map, &book),
            Label::Notice => game.notice.clone(),
        };
        let display = if next.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != next {
            text.0 = next;
        }
    }
}
