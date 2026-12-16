//! One tick has the same meaning on screen, in tests and over the JSONL pipe.
use crate::{
    data::{Book, Effect},
    map::{Kind, Map, Object, PLAYER_RADIUS},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

pub const HZ: f64 = 60.;
const DT: f32 = 1. / HZ as f32;

#[derive(Default, Clone, Copy, Resource, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub movement: Vec2,
    pub aim: Option<Vec2>,
    pub attack: bool,
    pub cast: bool,
    pub dodge: bool,
    pub sprint: bool,
    pub crouch: bool,
    pub jump: bool,
    pub heal: bool,
    pub interact: bool,
}

impl Input {
    pub fn clear_edges(&mut self) {
        self.dodge = false;
        self.jump = false;
        self.heal = false;
        self.interact = false;
    }
}

#[derive(Serialize)]
pub struct Foe {
    pub key: String,
    pub pos: Vec2,
    pub facing: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub scale: f32,
    pub reach: f32,
    pub windup: f32,
    pub hit: f32,
    recovery: f32,
}

#[derive(PartialEq, Eq, Serialize, Debug, Clone, Copy)]
pub enum Stage {
    Active,
    Done,
}

#[derive(Resource, Serialize)]
pub struct Game {
    pub pos: Vec2,
    pub facing: Vec2,
    pub hp: f32,
    pub stamina: f32,
    pub height: f32,
    pub crouching: bool,
    vertical_speed: f32,
    pub dodge_dir: Vec2,
    pub velocity: Vec2,
    pub elapsed: f32,
    pub stride: f32,
    pub drink: f32,
    pub foes: Vec<Foe>,
    pub swing: f32,
    pub dodge: f32,
    pub hit: f32,
    pub beam: Option<(Vec2, Vec2, f32)>,
    pub cooldown: f32,
    pub inventory: BTreeMap<String, u32>,
    pub equipped: Option<String>,
    pub journal: BTreeMap<String, Stage>,
    pub notice: String,
    checkpoint: Vec2,
    recovery: f32,
    regen_delay: f32,
    message_time: f32,
}

fn spawns(map: &Map, book: &Book) -> Vec<Foe> {
    map.objects
        .iter()
        .filter(|o| o.kind == Kind::Enemy)
        .map(|o| {
            let e = &book.enemies[&o.key];
            Foe {
                key: o.key.clone(),
                pos: o.pos,
                facing: Vec2::new(o.yaw.sin(), o.yaw.cos()),
                hp: e.health,
                max_hp: e.health,
                reach: e.reach,
                scale: o.scale,
                windup: 0.,
                hit: 0.,
                recovery: 0.,
            }
        })
        .collect()
}

fn decay(timer: &mut f32) {
    *timer = (*timer - DT).max(0.);
}

fn slide(map: &Map, pos: &mut Vec2, delta: Vec2) {
    for step in [Vec2::X * delta.x, Vec2::Y * delta.y] {
        if step != Vec2::ZERO && map.walkable(*pos + step, PLAYER_RADIUS) {
            *pos += step;
        }
    }
}

fn clear_line(map: &Map, a: Vec2, b: Vec2) -> bool {
    let ab = b - a;
    let len2 = ab.length_squared().max(f32::EPSILON);
    map.objects.iter().all(|o| {
        let r = o.radius();
        if r == 0. {
            return true;
        }
        let t = ((o.pos - a).dot(ab) / len2).clamp(0., 1.);
        (a + t * ab).distance_squared(o.pos) >= r * r
    })
}

impl Game {
    pub fn new(map: &Map, book: &Book) -> Self {
        let start = map
            .objects
            .iter()
            .find(|o| o.kind == Kind::Start)
            .expect("validated start");
        let p = &book.player;
        Self {
            pos: start.pos,
            facing: Vec2::new(start.yaw.sin(), start.yaw.cos()),
            checkpoint: start.pos,
            hp: p.health,
            stamina: p.stamina,
            height: 0.,
            vertical_speed: 0.,
            crouching: false,
            dodge_dir: Vec2::ZERO,
            velocity: Vec2::ZERO,
            elapsed: 0.,
            stride: 0.,
            drink: 0.,
            foes: spawns(map, book),
            swing: 0.,
            dodge: 0.,
            hit: 0.,
            beam: None,
            cooldown: 0.,
            recovery: 0.,
            regen_delay: 0.,
            message_time: 0.,
            notice: String::new(),
            journal: default(),
            inventory: {
                let mut items = p.supplies.clone();
                items.insert(p.consumable.clone(), p.charges);
                items
            },
            equipped: None,
        }
    }

    pub fn count(&self, id: &str) -> u32 {
        self.inventory.get(id).copied().unwrap_or(0)
    }

    pub fn carried(&self) -> impl Iterator<Item = (&str, u32)> {
        self.inventory
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(id, n)| (id.as_str(), *n))
    }

    pub fn damage(&self, book: &Book) -> f32 {
        let bonus = match &self.equipped {
            Some(id) => match book.items[id].effect {
                Effect::Strength(value) => value,
                _ => 0.,
            },
            None => 0.,
        };
        book.player.melee_damage + bonus
    }

    fn consume(&mut self, id: &str) {
        let n = self.inventory.get_mut(id).unwrap();
        *n -= 1;
        if *n == 0 && self.equipped.as_deref() == Some(id) {
            self.equipped = None;
        }
    }

    pub fn item_action(&self, book: &Book, id: &str) -> Result<&'static str, &'static str> {
        if self.hp <= 0. || self.count(id) == 0 {
            return Err("Item unavailable");
        }
        match book.items[id].effect {
            Effect::Material => Err("Quest item"),
            Effect::Heal(_) if self.dodge > 0. => Err("Dodging"),
            Effect::Heal(_) if self.hp >= book.player.health => Err("Full health"),
            Effect::Heal(_) => Ok("Drink"),
            Effect::Strength(_) if self.equipped.as_deref() == Some(id) => Ok("Unequip"),
            Effect::Strength(_) => Ok("Equip"),
        }
    }

    pub fn use_item(&mut self, book: &Book, id: &str) -> Result<(), &'static str> {
        self.item_action(book, id)?;
        let item = &book.items[id];
        match item.effect {
            Effect::Material => unreachable!(),
            Effect::Heal(amount) => {
                self.consume(id);
                self.hp = (self.hp + amount).min(book.player.health);
                self.drink = 0.55;
                self.say(format!("Used {}", item.name));
            }
            Effect::Strength(_) => {
                self.equipped = (self.equipped.as_deref() != Some(id)).then(|| id.to_owned());
            }
        }
        Ok(())
    }

    pub fn nearby<'a>(&self, map: &'a Map) -> Option<&'a Object> {
        map.objects
            .iter()
            .filter(|o| {
                matches!(o.kind, Kind::Guide | Kind::Shrine)
                    && self.pos.distance_squared(o.pos) <= 2.6 * 2.6
                    && clear_line(map, self.pos, o.pos)
            })
            .min_by(|a, b| {
                self.pos
                    .distance_squared(a.pos)
                    .total_cmp(&self.pos.distance_squared(b.pos))
            })
    }

    fn say(&mut self, text: String) {
        self.notice = text;
        self.message_time = 3.5;
    }

    fn rest(&mut self, map: &Map, book: &Book) {
        let p = &book.player;
        self.pos = self.checkpoint;
        self.hp = p.health;
        self.stamina = p.stamina;
        self.height = 0.;
        self.vertical_speed = 0.;
        self.crouching = false;
        self.foes = spawns(map, book);
        self.inventory
            .entry(p.consumable.clone())
            .and_modify(|n| *n = (*n).max(p.charges))
            .or_insert(p.charges);
        self.swing = 0.;
        self.hit = 0.;
        self.drink = 0.;
        self.velocity = Vec2::ZERO;
        self.stride = 0.;
        self.dodge = 0.;
        self.cooldown = 0.;
        self.beam = None;
        self.recovery = 0.;
        self.regen_delay = 0.;
    }

    fn interact(&mut self, map: &Map, book: &Book) {
        let Some(obj) = self.nearby(map) else { return };
        if obj.kind == Kind::Shrine {
            self.checkpoint = obj.pos;
            self.rest(map, book);
            self.say("Rested   /   Checkpoint set. Enemies have returned.".into());
            return;
        }
        let q = &book.quests[&obj.key];
        match self.journal.get(&obj.key) {
            None => {
                self.journal.insert(obj.key.clone(), Stage::Active);
                self.say(format!("Accepted   /   {}", q.title));
            }
            Some(Stage::Active) if self.count(&q.required) > 0 => {
                self.consume(&q.required);
                *self.inventory.entry(q.reward.clone()).or_default() += 1;
                if self.equipped.is_none()
                    && matches!(book.items[&q.reward].effect, Effect::Strength(_))
                {
                    self.equipped = Some(q.reward.clone());
                }
                self.journal.insert(obj.key.clone(), Stage::Done);
                self.say(format!("{}  + {}", q.thanks, book.items[&q.reward].name));
            }
            Some(Stage::Active) => self.say(q.request.clone()),
            Some(Stage::Done) => self.say(q.thanks.clone()),
        }
    }

    fn spend(&mut self, cost: f32) {
        self.stamina -= cost;
        self.regen_delay = 0.55;
    }

    fn strike(&mut self, map: &Map, book: &Book, aim: Option<Vec2>, cast: bool) {
        let p = &book.player;
        let spell = &book.spells[&p.spell];
        let range = if cast { spell.range } else { 2.5 };
        // An explicit aim locks the attack cone to the character's heading.
        let target = self
            .foes
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                let delta = f.pos - self.pos;
                f.hp > 0.
                    && delta.length_squared() <= range * range
                    && aim.is_none_or(|dir| {
                        dir.dot(delta.normalize_or_zero()) >= if cast { 0.9 } else { 0.259 }
                    })
                    && clear_line(map, self.pos, f.pos)
            })
            .min_by(|(_, a), (_, b)| {
                self.pos
                    .distance_squared(a.pos)
                    .total_cmp(&self.pos.distance_squared(b.pos))
            })
            .map(|(i, _)| i);
        if let Some(i) = target
            && aim.is_none()
        {
            self.facing = (self.foes[i].pos - self.pos)
                .try_normalize()
                .unwrap_or(self.facing);
        }
        if cast && target.is_none() {
            return;
        }
        let damage = if cast {
            self.spend(spell.cost);
            self.cooldown = spell.cooldown;
            self.recovery = 0.32;
            self.beam = Some((self.pos, self.foes[target.unwrap()].pos, 0.2));
            spell.damage
        } else {
            self.spend(p.swing_cost);
            self.swing = 0.28;
            self.recovery = 0.48;
            self.damage(book)
        };
        for (i, f) in self.foes.iter_mut().enumerate() {
            let delta = f.pos - self.pos;
            if f.hp <= 0.
                || if cast {
                    Some(i) != target
                } else {
                    delta.length_squared() > range * range
                        || delta.dot(self.facing) < 0.259 * delta.length()
                        || !clear_line(map, self.pos, f.pos)
                }
            {
                continue;
            }
            f.hit = 0.18;
            f.hp = (f.hp - damage).max(0.);
            if f.hp == 0. {
                let enemy = &book.enemies[&f.key];
                *self.inventory.entry(enemy.loot.clone()).or_default() += 1;
                self.notice = format!(
                    "{} defeated   /   + {}",
                    enemy.name, book.items[&enemy.loot].name
                );
                self.message_time = 2.4;
            }
        }
    }

    fn monsters(&mut self, map: &Map, book: &Book) {
        for f in &mut self.foes {
            if f.hp <= 0. {
                continue;
            }
            let e = &book.enemies[&f.key];
            decay(&mut f.hit);
            decay(&mut f.recovery);
            let delta = self.pos - f.pos;
            let dist = delta.length();
            if f.windup > 0. {
                decay(&mut f.windup);
                if f.windup == 0. {
                    f.recovery = e.recovery;
                    if dist <= f.reach
                        && self.dodge == 0.
                        && self.hit == 0.
                        && clear_line(map, f.pos, self.pos)
                    {
                        self.hp = (self.hp - e.damage).max(0.);
                        self.hit = 0.18;
                    }
                }
            } else if dist < e.aggro && f.recovery == 0. {
                f.facing = delta.normalize_or_zero();
                if dist <= f.reach * 0.82 && clear_line(map, f.pos, self.pos) {
                    f.windup = e.windup;
                } else {
                    slide(map, &mut f.pos, f.facing * e.speed * DT);
                }
            }
        }
    }

    pub fn tick(&mut self, map: &Map, book: &Book, input: Input) {
        if self.hp <= 0. {
            if input.interact {
                self.rest(map, book);
                self.say("Back at the checkpoint".into());
            }
            return;
        }
        self.elapsed += DT;
        for t in [
            &mut self.drink,
            &mut self.hit,
            &mut self.swing,
            &mut self.dodge,
            &mut self.recovery,
            &mut self.cooldown,
            &mut self.regen_delay,
            &mut self.message_time,
        ] {
            decay(t);
        }
        if self.message_time == 0. {
            self.notice.clear();
        }
        if let Some((_, _, t)) = &mut self.beam {
            decay(t);
            if *t == 0. {
                self.beam = None;
            }
        }
        let p = &book.player;
        if self.regen_delay == 0. {
            self.stamina = (self.stamina + 30. * DT).min(p.stamina);
        }
        let dir = input.movement.clamp_length_max(1.);
        let aim = input.aim.and_then(Vec2::try_normalize);
        if self.swing == 0. {
            self.facing = aim.or_else(|| dir.try_normalize()).unwrap_or(self.facing);
        }
        self.crouching = input.crouch && self.height == 0. && self.dodge == 0.;
        if self.dodge == 0. {
            if input.interact {
                self.interact(map, book);
            }
            if input.heal {
                let _ = self.use_item(book, &p.consumable);
            }
            if input.dodge && self.stamina >= p.dodge_cost && self.swing == 0. && self.height == 0.
            {
                self.dodge_dir = dir.try_normalize().unwrap_or(-self.facing);
                self.crouching = false;
                self.spend(p.dodge_cost);
                self.dodge = 0.25;
            } else if input.jump && self.height == 0. && self.stamina >= 10. {
                self.crouching = false;
                self.spend(10.);
                self.vertical_speed = 5.;
            } else if self.recovery == 0. {
                if input.cast && self.cooldown == 0. && self.stamina >= book.spells[&p.spell].cost {
                    self.strike(map, book, aim, true);
                } else if input.attack && self.stamina >= p.swing_cost {
                    self.strike(map, book, aim, false);
                }
            }
        }
        if self.height > 0. || self.vertical_speed > 0. {
            self.vertical_speed -= 13. * DT;
            self.height = (self.height + self.vertical_speed * DT).max(0.);
            if self.height == 0. {
                self.vertical_speed = 0.;
            }
        }
        let velocity = if self.dodge > 0. {
            self.dodge_dir * 13.
        } else if self.swing > 0. {
            dir * p.speed * 0.35
        } else if self.crouching {
            dir * p.speed * 0.5
        } else if input.sprint && dir != Vec2::ZERO && self.stamina >= 1. {
            self.spend(14. * DT);
            dir * p.speed * 1.6
        } else {
            dir * p.speed
        };
        let before = self.pos;
        slide(map, &mut self.pos, velocity * DT);
        let delta = self.pos - before;
        self.velocity = delta / DT;
        if self.dodge == 0. && self.height == 0. {
            self.stride = (self.stride + delta.length() * 2.8) % std::f32::consts::TAU;
        }
        self.monsters(map, book);
    }
}
