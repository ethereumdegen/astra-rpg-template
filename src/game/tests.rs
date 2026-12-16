use super::*;
use std::path::Path;

fn sample() -> (Map, Book, Game) {
    let map = Map::load(Path::new("assets/maps/pass.ron")).unwrap();
    let book = Book::load(Path::new("assets/data")).unwrap();
    book.validate_map(&map).unwrap();
    let game = Game::new(&map, &book);
    (map, book, game)
}

#[test]
fn loot_before_acceptance_is_valid_but_reward_is_not_repeatable() {
    let (map, book, mut g) = sample();
    let talk = Input {
        interact: true,
        ..default()
    };
    let home = g.pos;
    let keeper = g.foes.iter().position(|f| f.key == "keeper").unwrap();
    g.pos = g.foes[keeper].pos + Vec2::Y * 1.8;
    g.tick(
        &map,
        &book,
        Input {
            cast: true,
            ..default()
        },
    );
    assert!(g.beam.is_some());
    for _ in 0..100 {
        g.tick(
            &map,
            &book,
            Input {
                attack: true,
                ..default()
            },
        );
    }
    assert_eq!(g.count("bell"), 1);
    g.pos = home;
    g.tick(&map, &book, talk);
    assert_eq!(g.journal["delivery"], Stage::Active);
    g.tick(&map, &book, talk);
    g.tick(&map, &book, talk);
    assert_eq!(g.journal["delivery"], Stage::Done);
    assert_eq!(g.count("bell"), 0);
    assert_eq!(g.count("sash"), 1);
    assert_eq!(g.damage(&book), book.player.melee_damage + 12.);
    g.use_item(&book, "wrap").unwrap();
    assert_eq!(g.damage(&book), book.player.melee_damage + 4.);
    g.use_item(&book, "wrap").unwrap();
    assert_eq!(g.damage(&book), book.player.melee_damage);
}

#[test]
fn pack_and_hotkey_share_healing_and_cannot_spend_empty_stacks() {
    let (map, book, mut g) = sample();
    assert!(g.use_item(&book, "tea").is_err());
    assert!(g.use_item(&book, "sash").is_err());
    g.hp = 1.;
    g.use_item(&book, "tea").unwrap();
    assert_eq!(g.hp, 46.);
    g.tick(
        &map,
        &book,
        Input {
            heal: true,
            ..default()
        },
    );
    assert_eq!(g.hp, 91.);
    assert!(g.use_item(&book, "tea").is_err());
    assert!(!g.carried().any(|(id, _)| id == "tea"));
    assert_eq!(g.hp, 91.);
}

#[test]
fn dodge_protects_on_impact_and_death_returns_to_shrine_with_journal() {
    let (map, book, mut g) = sample();
    let interact = Input {
        interact: true,
        ..default()
    };
    g.tick(&map, &book, interact);
    let shrine = map.get("spring").unwrap().pos;
    g.pos = shrine;
    g.tick(&map, &book, interact);
    g.pos = g.foes[0].pos + Vec2::Y;
    g.foes[0].windup = DT;
    g.tick(
        &map,
        &book,
        Input {
            dodge: true,
            ..default()
        },
    );
    assert_eq!(g.hp, book.player.health);
    assert!(g.stamina < book.player.stamina);
    for _ in 0..800 {
        g.tick(&map, &book, default());
    }
    assert_eq!(g.hp, 0.);
    g.tick(&map, &book, interact);
    assert_eq!(g.hp, book.player.health);
    assert_eq!(g.pos, shrine);
    assert_eq!(g.journal["delivery"], Stage::Active);
}

#[test]
fn strafe_and_backstep_do_not_turn_the_character_or_redirect_a_dodge() {
    let (map, book, mut g) = sample();
    let start = g.pos;
    let mut input = Input {
        movement: Vec2::X,
        aim: Some(Vec2::NEG_Y),
        ..default()
    };
    g.tick(&map, &book, input);
    assert!(g.pos.x > start.x);
    assert_eq!(g.facing, Vec2::NEG_Y);
    input.movement = Vec2::ZERO;
    input.dodge = true;
    g.tick(&map, &book, input);
    let after = g.pos;
    assert!(after.y > start.y);
    assert_eq!(g.facing, Vec2::NEG_Y);
    input.clear_edges();
    input.aim = Some(Vec2::X);
    g.tick(&map, &book, input);
    assert!(g.pos.y > after.y);
    assert_eq!(g.pos.x, after.x);
}

#[test]
fn sprint_spends_stamina_and_jump_requires_landing_before_repeating() {
    let (map, book, mut g) = sample();
    let mut input = Input {
        movement: Vec2::NEG_Y,
        sprint: true,
        ..default()
    };
    let start = g.pos;
    g.tick(&map, &book, input);
    assert!(start.y - g.pos.y > book.player.speed * DT);
    assert!(g.stamina < book.player.stamina);
    input.crouch = true;
    let previous = g.pos;
    g.tick(&map, &book, input);
    assert!(g.crouching && previous.y - g.pos.y < book.player.speed * DT);
    let jump = Input {
        jump: true,
        ..default()
    };
    g.tick(&map, &book, jump);
    assert!(g.height > 0. && !g.crouching);
    let stamina = g.stamina;
    g.tick(&map, &book, jump);
    assert_eq!(g.stamina, stamina);
    for _ in 0..60 {
        g.tick(&map, &book, default());
    }
    assert_eq!(g.height, 0.);
}

#[test]
fn obstacle_blocks_movement_and_targeting() {
    let (mut map, book, mut g) = sample();
    let mut rock = map
        .objects
        .iter()
        .find(|o| o.kind == Kind::Rock)
        .unwrap()
        .clone();
    rock.scale = 1.;
    rock.pos = g.pos - Vec2::Y * 2.;
    rock.id = "boulder".into();
    map.objects.push(rock);
    g.foes[0].pos = g.pos - Vec2::Y * 4.;
    let start = g.pos;
    for _ in 0..60 {
        g.tick(
            &map,
            &book,
            Input {
                movement: Vec2::NEG_Y,
                cast: true,
                ..default()
            },
        );
    }
    assert!(g.pos.y < start.y && g.pos.y >= start.y - 0.75);
    assert_eq!(g.foes[0].hp, g.foes[0].max_hp);
    assert_eq!(g.stamina, book.player.stamina);
}
