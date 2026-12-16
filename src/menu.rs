use crate::{data::Book, game::Game};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const COLUMNS: usize = 5;
pub const PAGE: usize = COLUMNS * 2;

#[derive(Resource, PartialEq, Eq, Default, Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Menu {
    #[default]
    Playing,
    Pause,
    Pack(usize),
    ConfirmQuit,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Resume,
    Pause,
    Inventory,
    Select(usize),
    Use,
    Quit,
    Confirm,
}

impl Menu {
    pub fn open(self) -> bool {
        self != Self::Playing
    }

    // Button clicks, the keyboard and live captures all use the same actions.
    pub fn apply(
        &mut self,
        action: Action,
        game: &mut Game,
        book: &Book,
        exit: &mut MessageWriter<AppExit>,
    ) -> Result<(), &'static str> {
        *self = match action {
            Action::Pause => Self::Pause,
            Action::Resume => Self::Playing,
            Action::Inventory if game.hp > 0. => Self::Pack(0),
            Action::Select(i) if matches!(self, Self::Pack(_)) && i < game.carried().count() => {
                Self::Pack(i)
            }
            Action::Use => {
                let Self::Pack(i) = *self else {
                    return Err("Open inventory first");
                };
                let (id, _) = game.carried().nth(i).ok_or("Empty slot")?;
                let (id, _) = book.items.get_key_value(id).unwrap();
                game.use_item(book, id)?;
                Self::Pack(i.min(game.carried().count().saturating_sub(1)))
            }
            Action::Quit if *self == Self::Pause => Self::ConfirmQuit,
            Action::Confirm if *self == Self::ConfirmQuit => {
                exit.write(AppExit::Success);
                return Ok(());
            }
            _ => return Err("Action unavailable"),
        };
        Ok(())
    }
}

pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    mut menu: ResMut<Menu>,
    mut game: ResMut<Game>,
    book: Res<Book>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    if !window.focused {
        return;
    }
    let action = match *menu {
        Menu::Playing | Menu::ConfirmQuit if keys.just_pressed(Escape) => Action::Pause,
        _ if keys.just_pressed(Escape) => Action::Resume,
        Menu::ConfirmQuit if keys.just_pressed(Enter) => Action::Confirm,
        Menu::ConfirmQuit => return,
        Menu::Pack(_) if keys.any_just_pressed([KeyC, KeyI]) => Action::Resume,
        _ if keys.any_just_pressed([KeyC, KeyI]) => Action::Inventory,
        Menu::Pause if keys.just_pressed(KeyQ) => Action::Quit,
        Menu::Pack(_) if keys.just_pressed(Enter) => Action::Use,
        Menu::Pack(i) if keys.just_pressed(ArrowLeft) => Action::Select(i.saturating_sub(1)),
        Menu::Pack(i) if keys.just_pressed(ArrowRight) => Action::Select(i + 1),
        Menu::Pack(i) if keys.just_pressed(ArrowDown) => Action::Select(i + COLUMNS),
        Menu::Pack(i) if keys.just_pressed(ArrowUp) => Action::Select(i.saturating_sub(COLUMNS)),
        Menu::Pack(_) if keys.just_pressed(KeyP) => Action::Pause,
        _ => return,
    };
    let _ = menu.apply(action, &mut game, &book, &mut exit);
}
