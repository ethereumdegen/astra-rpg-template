use bevy::prelude::{Resource, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

pub const PLAYER_RADIUS: f32 = 0.4;

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub name: String,
    pub half_size: f32,
    pub objects: Vec<Object>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    // Only placement commands may omit the id. Maps must have stable ids.
    #[serde(default)]
    pub id: String,
    pub kind: Kind,
    pub pos: Vec2,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default = "unit_scale")]
    pub scale: f32,
    #[serde(default)]
    pub key: String,
}

fn unit_scale() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Start,
    Guide,
    Shrine,
    Enemy,
    Pine,
    Rock,
    Pillar,
    Path,
    Grass,
    Arch,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Start,
        Self::Guide,
        Self::Shrine,
        Self::Enemy,
        Self::Pine,
        Self::Rock,
        Self::Pillar,
        Self::Path,
        Self::Grass,
        Self::Arch,
    ];
}

impl Object {
    pub fn radius(&self) -> f32 {
        self.scale
            * match self.kind {
                Kind::Pine => 0.45,
                Kind::Rock => 0.85,
                Kind::Pillar => 0.55,
                _ => 0.0,
            }
    }
}

impl Map {
    pub fn load(path: &Path) -> Result<Self, String> {
        let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let map: Map = ron::from_str(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        map.validate()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(map)
    }

    pub fn get(&self, id: &str) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn contains(&self, pos: Vec2, radius: f32) -> bool {
        pos.is_finite() && radius >= 0.0 && pos.abs().max_element() <= self.half_size - radius
    }

    pub fn blocker(&self, pos: Vec2, radius: f32) -> Option<&Object> {
        self.objects.iter().find(|o| {
            let solid = o.radius();
            solid > 0.0 && pos.distance_squared(o.pos) < (radius + solid).powi(2)
        })
    }

    pub fn walkable(&self, pos: Vec2, radius: f32) -> bool {
        self.contains(pos, radius) && self.blocker(pos, radius).is_none()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("map name cannot be empty".into());
        }
        if !self.half_size.is_finite() || self.half_size <= PLAYER_RADIUS {
            return Err("half_size must be finite and larger than the player radius".into());
        }
        let mut ids = HashSet::with_capacity(self.objects.len());
        let mut starts = 0;
        for o in &self.objects {
            if o.id.trim().is_empty() || !ids.insert(&o.id) {
                return Err(format!("empty or duplicate object id: {:?}", o.id));
            }
            if !self.contains(o.pos, 0.0) {
                return Err(format!(
                    "{}: position must be finite and inside the map",
                    o.id
                ));
            }
            if !o.yaw.is_finite() || !o.scale.is_finite() || o.scale <= 0.0 {
                return Err(format!(
                    "{}: expected finite yaw and positive finite scale",
                    o.id
                ));
            }
            if o.kind == Kind::Start {
                starts += 1;
            }
        }
        if starts != 1 {
            return Err(format!("expected one Start, found {starts}"));
        }
        for o in &self.objects {
            if matches!(
                o.kind,
                Kind::Start | Kind::Guide | Kind::Shrine | Kind::Enemy
            ) && !self.walkable(o.pos, PLAYER_RADIUS)
            {
                return Err(format!("{}: spawn or interaction point is blocked", o.id));
            }
        }
        Ok(())
    }
}
