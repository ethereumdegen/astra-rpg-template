use super::*;
use crate::{
    data::{Effect, Item},
    menu::{Action, COLUMNS, PAGE},
};
use bevy::{
    picking::hover::Hovered,
    ui::Pressed,
    ui_widgets::{Activate, Button, observe},
};

const SLATE: Color = Color::srgb(0.073, 0.132, 0.175);
const FAINT: Color = Color::srgb(0.60, 0.72, 0.78);
const MINT: Color = Color::srgb(0.42, 0.91, 0.77);
const LINE: Color = Color::srgb(0.23, 0.31, 0.34);

#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) struct Accent(bool);

fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

fn interactive(action: Action, accent: bool) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Accent(accent),
        BackgroundColor(SLATE),
        BorderColor::all(LINE),
        observe(
            move |_: On<Activate>,
                  mut menu: ResMut<Menu>,
                  mut game: ResMut<Game>,
                  book: Res<Book>,
                  mut exit: MessageWriter<AppExit>| {
                let _ = menu.apply(action, &mut game, &book, &mut exit);
            },
        ),
    )
}

pub(super) fn highlight(
    mut buttons: Query<(
        &Hovered,
        Has<Pressed>,
        &Accent,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for (hover, pressed, accent, mut bg, mut border) in &mut buttons {
        let (fill, edge) = if pressed {
            (BRASS, GOLD)
        } else if hover.get() {
            (Color::srgb(0.17, 0.31, 0.34), IVORY)
        } else if accent.0 {
            (Color::srgb(0.10, 0.24, 0.26), GOLD)
        } else {
            (SLATE, LINE)
        };
        bg.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(edge));
    }
}

fn button(parent: &mut ChildSpawnerCommands, label: &str, key: &str, action: Action) {
    let primary = matches!(action, Action::Use | Action::Resume);
    parent
        .spawn((
            interactive(action, primary),
            Node {
                justify_content: JustifyContent::SpaceBetween,
                height: px(45),
                border: UiRect::all(px(1)),
                padding: UiRect::horizontal(px(16)),
                ..row(20.)
            },
        ))
        .with_children(|b| {
            b.spawn(text(label, 17., IVORY));
            if !key.is_empty() {
                b.spawn(text(key, 13., if primary { GOLD } else { FAINT }));
            }
        });
}

// Rebuild on a navigation or item action, not on every render frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut commands: Commands,
    menu: Res<Menu>,
    game: Res<Game>,
    book: Res<Book>,
    map: Res<Map>,
    server: Res<AssetServer>,
    mut hud: Single<&mut Visibility, With<PlayHud>>,
    old: Query<Entity, With<Panel>>,
) {
    if !menu.is_changed() {
        return;
    }
    for id in &old {
        commands.entity(id).despawn();
    }
    hud.set_if_neq(if menu.open() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    let title = match *menu {
        Menu::Playing => return,
        Menu::Pause => "Paused",
        Menu::Pack(_) => "Character & inventory",
        Menu::ConfirmQuit => "Leave the pass?",
    };
    commands
        .spawn((
            Panel,
            Node {
                height: percent(100),
                ..centered()
            },
            BackgroundColor(Color::srgba(0.009, 0.022, 0.041, 0.74)),
        ))
        .with_children(|veil| {
            veil.spawn((
                Node {
                    width: px(882),
                    border: UiRect::all(px(1)),
                    ..column(0.)
                },
                BackgroundColor(Color::srgb(0.029, 0.082, 0.125)),
                BorderColor::all(BRASS),
            ))
            .with_children(|panel| {
                panel
                    .spawn((
                        ImageNode::new(server.load("ui/pass.png")),
                        Node {
                            width: px(880),
                            height: px(150),
                            justify_content: JustifyContent::Center,
                            border: UiRect::bottom(px(1)),
                            ..column(6.)
                        },
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|header| {
                        let inset = Node {
                            margin: UiRect::left(px(34)),
                            ..default()
                        };
                        header.spawn((text(map.name.to_uppercase(), 14., GOLD), inset.clone()));
                        header.spawn((text(title, 36., IVORY), inset));
                    });
                panel
                    .spawn(Node {
                        padding: UiRect::axes(px(34), px(26)),
                        column_gap: px(34),
                        ..default()
                    })
                    .with_children(|body| match *menu {
                        Menu::Pause => pause(body, &game, &map, &book),
                        Menu::Pack(index) => {
                            character(body, &game, &book, &server);
                            inventory(body, &game, &book, &server, index);
                        }
                        Menu::ConfirmQuit => {
                            body.spawn(Node {
                                flex_grow: 1.,
                                justify_content: JustifyContent::Center,
                                ..column(5.)
                            })
                            .with_children(|c| {
                                c.spawn(text("End this adventure?", 23., GOLD));
                                c.spawn(text("Your progress lasts only for this run.", 17., IVORY));
                            });
                            body.spawn(Node {
                                width: px(260),
                                ..column(10.)
                            })
                            .with_children(|nav| {
                                button(nav, "Stay", "ESC", Action::Pause);
                                button(nav, "Quit game", "ENTER", Action::Confirm);
                            });
                        }
                        Menu::Playing => unreachable!(),
                    });
            });
        });
}

fn pause(body: &mut ChildSpawnerCommands, game: &Game, map: &Map, book: &Book) {
    body.spawn(Node {
        width: px(307),
        ..column(10.)
    })
    .with_children(|nav| {
        button(nav, "Resume", "ESC", Action::Resume);
        if game.hp > 0. {
            button(nav, "Character & inventory", "C  /  I", Action::Inventory);
        }
        button(nav, "Quit game", "Q", Action::Quit);
        let (quest, task) = objective(game, map, book);
        nav.spawn((
            Node {
                margin: UiRect::top(px(12)),
                border: UiRect::left(px(2)),
                padding: UiRect::horizontal(px(16)),
                ..column(4.)
            },
            BorderColor::all(BRASS),
        ))
        .with_children(|log| {
            log.spawn(text("JOURNAL", 13., FAINT));
            log.spawn(text(quest, 21., GOLD));
            log.spawn(text(task, 16., IVORY));
        });
    });
    for (heading, rows) in [
        (
            "Movement",
            [
                ("Move", "WASD"),
                ("Sprint", "Shift"),
                ("Crouch", "Ctrl"),
                ("Jump", "Space"),
                ("Dodge", "Alt"),
                ("Zoom", "Wheel"),
                ("Free look", "Middle"),
            ],
        ),
        (
            "Actions",
            [
                ("Look", "Mouse"),
                ("Focus", "RMB"),
                ("Strike", "LMB / J"),
                ("Cast", "1 / K"),
                ("Heal", "R"),
                ("Interact", "E"),
                ("Turn", "Arrows"),
            ],
        ),
    ] {
        body.spawn(Node {
            width: px(218),
            ..column(8.)
        })
        .with_children(|col| {
            col.spawn(text(heading, 23., GOLD));
            for (label, key) in rows {
                col.spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        height: px(29),
                        border: UiRect::bottom(px(1)),
                        ..row(0.)
                    },
                    BorderColor::all(LINE),
                ))
                .with_children(|line| {
                    line.spawn(text(label, 16., IVORY));
                    line.spawn(text(key, 14., MINT));
                });
            }
        });
    }
}

fn character(body: &mut ChildSpawnerCommands, game: &Game, book: &Book, server: &AssetServer) {
    let p = &book.player;
    body.spawn(Node {
        width: px(307),
        ..column(13.)
    })
    .with_children(|left| {
        left.spawn(row(15.)).with_children(|hero| {
            hero.spawn((ImageNode::new(server.load("ui/wanderer.png")), square(74.)));
            hero.spawn(column(3.)).with_children(|identity| {
                identity.spawn(text("Wanderer", 26., IVORY));
                identity.spawn(text("CHARACTER", 13., GOLD));
            });
        });
        for (label, value, max, tint) in [
            ("Health", game.hp, p.health, Color::srgb(0.86, 0.23, 0.24)),
            ("Stamina", game.stamina, p.stamina, MINT),
        ] {
            left.spawn(column(4.)).with_children(|bar| {
                bar.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..row(0.)
                })
                .with_children(|line| {
                    line.spawn(text(label, 16., IVORY));
                    line.spawn(text(format!("{value:.0} / {max:.0}"), 14., IVORY));
                });
                bar.spawn((
                    Node {
                        height: px(5),
                        ..default()
                    },
                    BackgroundColor(LINE),
                ))
                .with_child((
                    Node {
                        width: percent(100. * value / max),
                        ..default()
                    },
                    BackgroundColor(tint),
                ));
            });
        }
        let spell = &book.spells[&p.spell];
        let belt = game
            .equipped
            .as_ref()
            .map(|id| book.items[id].name.as_str())
            .unwrap_or("Empty");
        for (label, value) in [
            ("Strike", format!("{} damage", game.damage(book))),
            (&spell.name, format!("{} damage", spell.damage)),
            ("Waist", belt.to_owned()),
        ] {
            left.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..row(0.)
            })
            .with_children(|line| {
                line.spawn(text(label, 16., FAINT));
                line.spawn(text(value, 16., GOLD));
            });
        }
        left.spawn(Node {
            flex_grow: 1.,
            ..default()
        });
        button(left, "Pause menu", "P", Action::Pause);
        button(left, "Resume", "ESC", Action::Resume);
    });
}

fn icon(item: &Item, server: &AssetServer) -> ImageNode {
    let name = if item.icon.is_empty() {
        match item.effect {
            Effect::Heal(_) => "tea",
            Effect::Material => "bell",
            Effect::Strength(_) => "wrap",
        }
    } else {
        &item.icon
    };
    ImageNode::new(server.load(format!("ui/{name}.png")))
}

fn inventory(
    body: &mut ChildSpawnerCommands,
    game: &Game,
    book: &Book,
    server: &AssetServer,
    index: usize,
) {
    let count = game.carried().count();
    let first = index / PAGE * PAGE;
    let mut items = game.carried().skip(first);
    body.spawn(Node {
        width: px(471),
        ..column(12.)
    })
    .with_children(|pack| {
        pack.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..row(0.)
        })
        .with_children(|header| {
            header.spawn(text("Inventory", 24., GOLD));
            header.spawn(text("ARROWS   /   SELECT", 13., FAINT));
        });
        for line in 0..PAGE / COLUMNS {
            pack.spawn(row(12.)).with_children(|grid| {
                for col in 0..COLUMNS {
                    let i = first + line * COLUMNS + col;
                    let node = Node {
                        border: UiRect::all(px(1)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..square(82.)
                    };
                    let Some((id, n)) = items.next() else {
                        grid.spawn((node, BackgroundColor(INK), BorderColor::all(LINE)));
                        continue;
                    };
                    grid.spawn((node, interactive(Action::Select(i), i == index)))
                        .with_children(|tile| {
                            tile.spawn((icon(&book.items[id], server), square(66.)));
                            if n > 1 {
                                tile.spawn((
                                    text(n.to_string(), 17., IVORY),
                                    Node {
                                        right: px(4),
                                        bottom: px(2),
                                        ..layer()
                                    },
                                ));
                            }
                            if game.equipped.as_deref() == Some(id) {
                                tile.spawn((
                                    text("WORN", 12., MINT),
                                    Node {
                                        bottom: px(0),
                                        padding: UiRect::horizontal(px(6)),
                                        ..layer()
                                    },
                                    BackgroundColor(INK),
                                ));
                            }
                        });
                }
            });
        }
        if count > PAGE {
            pack.spawn(row(16.)).with_children(|nav| {
                if first > 0 {
                    button(nav, "Previous", "", Action::Select(first - 1));
                }
                if first + PAGE < count {
                    button(nav, "Next", "", Action::Select(first + PAGE));
                }
            });
        }
        let Some((id, _)) = game.carried().nth(index) else {
            pack.spawn(text("Your pack is empty.", 17., FAINT));
            return;
        };
        let item = &book.items[id];
        let info = match item.effect {
            Effect::Heal(n) => format!("Restore {n} health"),
            Effect::Strength(n) => format!("Waist    /    +{n} strike"),
            Effect::Material => "Material".to_owned(),
        };
        pack.spawn((
            Node {
                border: UiRect::top(px(1)),
                padding: UiRect::top(px(12)),
                justify_content: JustifyContent::SpaceBetween,
                ..row(8.)
            },
            BorderColor::all(LINE),
        ))
        .with_children(|line| {
            line.spawn(text(&item.name, 22., IVORY));
            line.spawn(text(info, 15., MINT));
        });
        pack.spawn((
            text(&item.description, 16., FAINT),
            Node {
                min_height: px(44),
                ..default()
            },
        ));
        match game.item_action(book, id) {
            Ok(label) => button(pack, label, "ENTER", Action::Use),
            Err(reason) => {
                pack.spawn((
                    Node {
                        height: px(45),
                        justify_content: JustifyContent::Center,
                        ..row(0.)
                    },
                    BackgroundColor(SLATE),
                ))
                .with_child(text(reason, 16., FAINT));
            }
        }
    });
}
