use crate::map::{Kind, Map, Object, PLAYER_RADIUS};
use bevy::prelude::{Resource, Vec2};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    io::{self, Write},
    mem,
    path::PathBuf,
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    State,
    Catalogue,
    Find(String),
    Select(String),
    Focus(String),
    Place(Object),
    Move(Vec2),
    Rotate(f32),
    Scale(f32),
    Delete,
    Deselect,
    Batch(Vec<Command>),
    Undo,
    Redo,
    Collision(bool),
    View {
        center: Option<Vec2>,
        zoom: Option<f32>,
    },
    Probe(Vec2),
    Save,
}

type Snapshot = (Map, Option<String>);

#[derive(Resource)]
pub struct Editor {
    pub center: Vec2,
    pub zoom: f32,
    pub selected: Option<String>,
    pub collision: bool,
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
    path: PathBuf,
    saved: Map,
    source: Option<String>,
}

impl Editor {
    pub fn new(map: &Map, path: PathBuf) -> Self {
        // Only trust disk bytes if they still describe the map we opened.
        let source = fs::read_to_string(&path)
            .ok()
            .filter(|s| ron::from_str::<Map>(s).is_ok_and(|original| original == *map));
        Self {
            center: Vec2::ZERO,
            zoom: 22.0,
            selected: None,
            collision: false,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            path,
            saved: map.clone(),
            source,
        }
    }

    pub fn dirty(&self, map: &Map) -> bool {
        *map != self.saved
    }

    pub fn apply(&mut self, map: &mut Map, cmd: Value) -> Result<Value, String> {
        let standalone = cmd.is_string();
        let cmd = serde_json::from_value(cmd).map_err(|e| e.to_string())?;
        match cmd {
            Command::Save if !standalone => Err("use the string \"save\"".into()),
            Command::Save => {
                map.validate()?;
                self.save(map)
                    .map_err(|e| format!("{}: {e}", self.path.display()))?;
                Ok(json!({"saved": self.path.to_string_lossy()}))
            }
            Command::Undo | Command::Redo => {
                let (from, to) = if matches!(cmd, Command::Undo) {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                let (previous, selected) = from.pop_back().ok_or("no history in that direction")?;
                to.push_back((
                    mem::replace(map, previous),
                    mem::replace(&mut self.selected, selected),
                ));
                Ok(json!({"selected": self.selected, "dirty": self.dirty(map)}))
            }
            Command::Place(_)
            | Command::Move(_)
            | Command::Rotate(_)
            | Command::Scale(_)
            | Command::Delete
            | Command::Batch(_) => {
                // Validate only the final layout. A batch can replace the Start, for example.
                let before = (map.clone(), self.selected.clone());
                let view = (self.center, self.zoom, self.collision);
                let result = self.execute(map, cmd).and_then(|reply| {
                    map.validate()?;
                    Ok(reply)
                });
                if result.is_err() {
                    (*map, self.selected) = before;
                    (self.center, self.zoom, self.collision) = view;
                } else if before.0 != *map {
                    self.redo.clear();
                    self.undo.push_back(before);
                    if self.undo.len() > 64 {
                        self.undo.pop_front();
                    }
                }
                result
            }
            _ => self.execute(map, cmd),
        }
    }

    fn execute(&mut self, map: &mut Map, cmd: Command) -> Result<Value, String> {
        let focus = matches!(cmd, Command::Focus(_));
        match cmd {
            Command::State => {
                return Ok(json!({
                    "map": map, "dirty": self.dirty(map), "selected": self.selected,
                    "center": self.center, "zoom": self.zoom, "collision": self.collision,
                    "undo": self.undo.len(), "redo": self.redo.len(),
                }));
            }
            Command::Catalogue => return Ok(json!(Kind::ALL)),
            Command::Find(text) => {
                let query = text.to_lowercase();
                let matches = map.objects.iter().filter(|o| {
                    format!("{} {:?} {}", o.id, o.kind, o.key)
                        .to_lowercase()
                        .contains(&query)
                });
                return Ok(json!(matches.collect::<Vec<_>>()));
            }
            Command::Probe(pos) => {
                if !pos.is_finite() {
                    return Err("probe position must be finite".into());
                }
                let blocker = map.blocker(pos, PLAYER_RADIUS).map(|o| &o.id);
                let walkable = map.contains(pos, PLAYER_RADIUS) && blocker.is_none();
                return Ok(json!({"pos": pos, "walkable": walkable, "blocker": blocker}));
            }
            Command::Collision(enabled) => {
                self.collision = enabled;
                return Ok(json!({"collision": enabled}));
            }
            Command::View { center, zoom } => {
                if center.is_none() && zoom.is_none() {
                    return Err("view requires center or zoom".into());
                }
                let center = center.unwrap_or(self.center);
                let zoom = zoom.unwrap_or(self.zoom);
                if !center.is_finite() || !zoom.is_finite() || zoom <= 0.0 {
                    return Err("expected finite center and positive finite zoom".into());
                }
                self.center = center;
                self.zoom = zoom;
                return Ok(json!({"center": center, "zoom": zoom}));
            }
            Command::Select(id) | Command::Focus(id) => {
                let o = map
                    .get(&id)
                    .ok_or_else(|| format!("unknown object: {id}"))?;
                if focus {
                    self.center = o.pos;
                }
                self.selected = Some(id);
            }
            Command::Deselect => self.selected = None,
            Command::Place(mut o) => {
                if o.id.is_empty() {
                    let stem = format!("{:?}", o.kind).to_lowercase();
                    let mut n = 1;
                    o.id = format!("{stem}_{n}");
                    while map.get(&o.id).is_some() {
                        n += 1;
                        o.id = format!("{stem}_{n}");
                    }
                } else if map.get(&o.id).is_some() {
                    return Err(format!("duplicate object id: {}", o.id));
                }
                self.selected = Some(o.id.clone());
                map.objects.push(o);
            }
            Command::Move(_) | Command::Rotate(_) | Command::Scale(_) | Command::Delete => {
                let id = self.selected.as_deref().ok_or("select an object first")?;
                let i = map
                    .objects
                    .iter()
                    .position(|o| o.id == id)
                    .ok_or("selection not found")?;
                match cmd {
                    Command::Move(pos) => map.objects[i].pos = pos,
                    Command::Rotate(delta) => map.objects[i].yaw += delta,
                    Command::Scale(scale) => map.objects[i].scale = scale,
                    Command::Delete => {
                        map.objects.remove(i);
                        self.selected = None;
                    }
                    _ => unreachable!(),
                }
            }
            Command::Batch(commands) => {
                let mut replies = Vec::with_capacity(commands.len());
                for (i, command) in commands.into_iter().enumerate() {
                    replies.push(
                        self.execute(map, command)
                            .map_err(|e| format!("batch[{i}]: {e}"))?,
                    );
                }
                return Ok(Value::Array(replies));
            }
            Command::Save | Command::Undo | Command::Redo => {
                return Err("save, undo and redo must be standalone commands".into());
            }
        }
        let object = self.selected.as_deref().and_then(|id| map.get(id));
        Ok(json!({"selected": self.selected, "object": object}))
    }

    fn save(&mut self, map: &Map) -> io::Result<()> {
        let pretty = ron::ser::PrettyConfig::new().depth_limit(2);
        let mut text = ron::ser::to_string_pretty(map, pretty).map_err(io::Error::other)?;
        text.push('\n');

        // An exclusive sibling file serializes editor saves and keeps rename atomic.
        let tmp = self.path.with_added_extension("tmp");
        let mut file = fs::File::create_new(&tmp)?;
        let write = || -> io::Result<()> {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            let current = match fs::read_to_string(&self.path) {
                Ok(s) => Some(s),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            if current != self.source {
                return Err(io::Error::other(
                    "map changed on disk; reload before saving",
                ));
            }
            fs::rename(&tmp, &self.path)
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        self.saved.clone_from(map);
        self.source = Some(text);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Map {
        ron::from_str(
            r#"(name:"Test",half_size:8.0,objects:[
            (id:"home",kind:Start,pos:(0.0,0.0)),
        ])"#,
        )
        .unwrap()
    }

    #[test]
    fn batch_replaces_start_in_one_step_and_failure_preserves_redo() {
        let mut map = sample();
        let mut editor = Editor::new(&map, PathBuf::new());
        editor
            .apply(
                &mut map,
                json!({"batch":[
                    {"select":"home"}, "delete", {"place":{"kind":"Start","pos":[3,1]}}
                ]}),
            )
            .unwrap();
        assert_eq!(map.objects[0].pos, Vec2::new(3.0, 1.0));
        editor.apply(&mut map, json!("undo")).unwrap();
        assert!(!editor.dirty(&map));

        let failed = editor.apply(
            &mut map,
            json!({"batch":[
                {"view":{"center":[2,3],"zoom":9}}, {"collision":true},
                {"place":{"kind":"Pine","pos":[1,0],"scale":2}}
            ]}),
        );
        assert!(failed.is_err());
        assert_eq!(map, sample());
        assert_eq!(
            (editor.center, editor.zoom, editor.collision),
            (Vec2::ZERO, 22.0, false)
        );
        assert_eq!(editor.selected, None);
        editor.apply(&mut map, json!("redo")).unwrap();
        assert_eq!(map.objects[0].pos, Vec2::new(3.0, 1.0));
    }

    #[test]
    fn save_round_trips_and_refuses_external_changes() {
        let dir = std::env::temp_dir().join(format!("rpg-map-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("world.ron");
        let mut map = sample();
        let mut editor = Editor::new(&map, path.clone());
        editor
            .apply(&mut map, json!({"place":{"kind":"Rock","pos":[2,3]}}))
            .unwrap();
        editor.apply(&mut map, json!("save")).unwrap();
        assert_eq!(Map::load(&path).unwrap(), map);
        assert!(!editor.dirty(&map));

        let changed = format!(
            "// edited elsewhere\n{}",
            fs::read_to_string(&path).unwrap()
        );
        fs::write(&path, &changed).unwrap();
        editor.apply(&mut map, json!("delete")).unwrap();
        assert!(editor.apply(&mut map, json!("save")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
        assert!(editor.dirty(&map));
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
