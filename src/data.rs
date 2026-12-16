//! File stems are stable IDs. The simulation never opens files or depends on directory order.
use crate::map::{Kind, Map};
use bevy::prelude::Resource;
use serde::{Deserialize, de::DeserializeOwned};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    pub health: f32,
    pub stamina: f32,
    pub speed: f32,
    pub melee_damage: f32,
    pub swing_cost: f32,
    pub dodge_cost: f32,
    pub spell: String,
    pub consumable: String,
    pub charges: u32,
    #[serde(default)]
    pub supplies: BTreeMap<String, u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spell {
    pub name: String,
    pub damage: f32,
    pub range: f32,
    pub cost: f32,
    pub cooldown: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub name: String,
    pub health: f32,
    pub damage: f32,
    pub speed: f32,
    pub aggro: f32,
    pub reach: f32,
    pub windup: f32,
    pub recovery: f32,
    pub loot: String,
}

#[derive(Deserialize)]
pub enum Effect {
    Material,
    Heal(f32),
    Strength(f32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub effect: Effect,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quest {
    pub title: String,
    pub guide: String,
    pub request: String,
    pub required: String,
    pub reward: String,
    pub thanks: String,
}

type Registry<T> = BTreeMap<String, T>;

#[derive(Resource)]
pub struct Book {
    pub player: Player,
    pub spells: Registry<Spell>,
    pub enemies: Registry<Enemy>,
    pub items: Registry<Item>,
    pub quests: Registry<Quest>,
}

fn parse<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn load<T: DeserializeOwned>(root: &Path, folder: &str, kind: &str) -> Result<Registry<T>, String> {
    let dir = root.join(folder);
    let suffix = format!(".{kind}.ron");
    let mut entries = Registry::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let file = entry.file_name();
        if let Some(id) = file.to_str().and_then(|f| f.strip_suffix(&suffix)) {
            if id.is_empty() {
                return Err(format!("Missing id in {}", entry.path().display()));
            }
            entries.insert(id.to_owned(), parse(&entry.path())?);
        }
    }
    Ok(entries)
}

fn positive(id: &str, numbers: &[f32]) -> Result<(), String> {
    if numbers.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err(format!("{id}: stats must be finite and positive"));
    }
    Ok(())
}

impl Book {
    pub fn load(root: &Path) -> Result<Self, String> {
        let book = Self {
            player: parse(&root.join("player.ron"))?,
            spells: load(root, "spells", "spell")?,
            items: load(root, "items", "item")?,
            quests: load(root, "quests", "quest")?,
            enemies: load(root, "enemies", "enemy")?,
        };
        book.validate()?;
        Ok(book)
    }

    fn validate(&self) -> Result<(), String> {
        let p = &self.player;
        positive(
            "player",
            &[
                p.health,
                p.stamina,
                p.speed,
                p.melee_damage,
                p.swing_cost,
                p.dodge_cost,
            ],
        )?;
        let spell = self
            .spells
            .get(&p.spell)
            .ok_or_else(|| format!("Unknown spell {}", p.spell))?;
        if [p.swing_cost, p.dodge_cost, spell.cost]
            .into_iter()
            .any(|cost| cost > p.stamina)
        {
            return Err("An action costs more than maximum stamina".into());
        }
        if !matches!(
            self.items.get(&p.consumable).map(|i| &i.effect),
            Some(Effect::Heal(_))
        ) {
            return Err(format!("{}: expected healing item", p.consumable));
        }
        for (id, count) in &p.supplies {
            if !self.items.contains_key(id) || *count == 0 || id == &p.consumable {
                return Err(format!("Invalid starting supply: {id}"));
            }
        }
        for (id, i) in &self.items {
            if let Effect::Heal(n) | Effect::Strength(n) = i.effect {
                positive(id, &[n])?;
            }
        }
        for (id, s) in &self.spells {
            positive(id, &[s.damage, s.cost, s.cooldown, s.range])?;
        }
        for (id, e) in &self.enemies {
            positive(
                id,
                &[
                    e.health, e.damage, e.aggro, e.speed, e.reach, e.windup, e.recovery,
                ],
            )?;
            if !self.items.contains_key(&e.loot) {
                return Err(format!("{id}: unknown loot {}", e.loot));
            }
        }
        for (id, q) in &self.quests {
            for key in [&q.required, &q.reward] {
                if !self.items.contains_key(key) {
                    return Err(format!("{id}: unknown item {key}"));
                }
            }
        }
        Ok(())
    }

    pub fn validate_map(&self, map: &Map) -> Result<(), String> {
        for obj in &map.objects {
            let key = &obj.key;
            match obj.kind {
                Kind::Enemy if !self.enemies.contains_key(key) => {
                    return Err(format!("{}: unknown enemy {key}", obj.id));
                }
                Kind::Guide => {
                    let q = self
                        .quests
                        .get(key)
                        .ok_or_else(|| format!("{}: unknown quest {key}", obj.id))?;
                    if !map.objects.iter().any(|o| {
                        o.kind == Kind::Enemy
                            && self
                                .enemies
                                .get(&o.key)
                                .is_some_and(|e| e.loot == q.required)
                    }) {
                        return Err(format!("{key}: no enemy drops {}", q.required));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
