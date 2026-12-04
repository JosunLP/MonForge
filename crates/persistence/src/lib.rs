//! # MonForge Persistence
//!
//! Save games are versioned domain data, not runtime memory dumps
//! (concept §13).
//!
//! On disk a save is a JSON envelope:
//!
//! ```json
//! { "format": "monforge-save", "schema_version": 3,
//!   "checksum": "<fnv1a-64 of payload>", "payload": { … } }
//! ```
//!
//! Writing goes to a temporary file which is flushed and synced, the
//! previous save is kept as `.bak`, and the temporary file is then renamed
//! over the target. Loading verifies the checksum, migrates old schema
//! versions and falls back to the backup when the primary file is damaged.

use monforge_battle::Battle;
use monforge_breeding::{Daycare, Egg};
use monforge_domain::{ContentId, Creature, CreatureRegister};
use monforge_rules::{Rng, RuleProfile};
use monforge_world::{BattleOrigin, Direction, GameClock, ScriptRunner};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "monforge-save";
pub const SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    pub name: String,
    pub trainer_id: u32,
    pub money: u32,
    pub map: Option<ContentId>,
    pub position: (i32, i32),
    #[serde(default)]
    pub facing: Direction,
    /// In-game clock.
    #[serde(default)]
    pub clock: GameClock,
    /// The player travels on water.
    #[serde(default)]
    pub surfing: bool,
    /// The player rides a bike.
    #[serde(default)]
    pub cycling: bool,
    /// Steps left on an active repel (concept §8.7).
    #[serde(default)]
    pub repel_steps: u16,
}

/// The complete persisted game state (concept §13.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveGame {
    pub rules: RuleProfile,
    pub content_version: String,
    pub player: PlayerState,
    pub party: Vec<Creature>,
    pub boxes: Vec<Vec<Creature>>,
    /// The selected storage box.
    #[serde(default)]
    pub current_box: usize,
    /// Player-chosen box names (empty: default name).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub box_names: Vec<String>,
    pub inventory: BTreeMap<ContentId, u16>,
    pub flags: BTreeSet<String>,
    pub variables: BTreeMap<String, i64>,
    pub rng: Rng,
    /// An offline battle in progress, resumable exactly.
    pub active_battle: Option<Battle>,
    /// Pending network transaction references (trades etc.).
    pub pending_transactions: Vec<String>,
    /// An event script in progress (e.g. paused by a trainer battle).
    #[serde(default)]
    pub active_script: Option<ScriptRunner>,
    /// Why `active_battle` was started, so its result can be applied.
    #[serde(default)]
    pub battle_origin: Option<BattleOrigin>,
    /// Creatures at the daycare and a waiting egg.
    #[serde(default)]
    pub daycare: Daycare,
    /// Eggs the player carries (counted towards the party size).
    #[serde(default)]
    pub eggs: Vec<Egg>,
    /// The content language the player chose.
    #[serde(default)]
    pub language: Option<String>,
    /// Species seen and caught (older saves start empty; the runtime
    /// records owned creatures on load).
    #[serde(default)]
    pub register: CreatureRegister,
    /// The player's item order in the bag (concept §8.12); items not
    /// listed follow in id order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bag_order: Vec<ContentId>,
    /// Player settings (older saves use the defaults).
    #[serde(default)]
    pub settings: Settings,
    /// Maps with a fly point the player has visited (fly destinations).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub visited: BTreeSet<ContentId>,
    /// Where the player last healed the team by script (return point after
    /// a lost battle and for teleporting; none: the start point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn: Option<(ContentId, monforge_world::Point)>,
}

/// Player settings stored with the save (concept §14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Music volume in percent (0–100).
    #[serde(default = "full_volume")]
    pub music_volume: u8,
    /// Sound effect volume in percent (0–100).
    #[serde(default = "full_volume")]
    pub effects_volume: u8,
}

fn full_volume() -> u8 {
    100
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_volume: 100,
            effects_volume: 100,
        }
    }
}

impl Settings {
    /// The next volume step: 100 → 75 → 50 → 25 → 0 → 100.
    pub fn next_volume(v: u8) -> u8 {
        if v == 0 {
            100
        } else {
            v.saturating_sub(25).min(75)
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("i/o error on `{path}`: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("not a MonForge save file")]
    WrongFormat,
    #[error("save file is corrupted (checksum mismatch)")]
    Corrupted,
    #[error("save schema version {0} is newer than supported ({SCHEMA_VERSION})")]
    TooNew(u32),
    #[error("no migration from schema version {0}")]
    NoMigration(u32),
    #[error("invalid save data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("primary save failed ({primary}); backup failed too ({backup})")]
    BothFailed {
        primary: Box<SaveError>,
        backup: Box<SaveError>,
    },
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    format: String,
    schema_version: u32,
    checksum: String,
    payload: Value,
}

/// 64-bit FNV-1a, used for integrity (not security) checks.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A migration upgrades a payload from `from` to `from + 1`.
pub struct Migration {
    pub from: u32,
    pub apply: fn(Value) -> Result<Value, SaveError>,
}

/// Registered migrations. Schema 1 is the first public schema.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        from: 1,
        apply: v1_to_v2,
    },
    Migration {
        from: 2,
        apply: v2_to_v3,
    },
];

/// Schema 3 adds the facing direction, a running event script and the
/// origin of a running battle. All are optional, so older payloads are
/// valid as they are.
fn v2_to_v3(v: Value) -> Result<Value, SaveError> {
    Ok(v)
}

/// Schema 2 (rules version 2) stores battles by field position to support
/// double battles. A battle saved under rules version 1 cannot be resumed
/// bit-exactly, so it is abandoned; party, bag and progress are kept as
/// they were when the battle started.
fn v1_to_v2(mut v: Value) -> Result<Value, SaveError> {
    let obj = v.as_object_mut().ok_or(SaveError::Corrupted)?;
    obj.insert("active_battle".into(), Value::Null);
    if let Some(rules) = obj.get_mut("rules").and_then(Value::as_object_mut) {
        rules.insert("rules_version".into(), Value::from(2));
    }
    Ok(v)
}

pub fn migrate(
    mut payload: Value,
    mut version: u32,
    migrations: &[Migration],
) -> Result<Value, SaveError> {
    if version > SCHEMA_VERSION {
        return Err(SaveError::TooNew(version));
    }
    while version < SCHEMA_VERSION {
        let m = migrations
            .iter()
            .find(|m| m.from == version)
            .ok_or(SaveError::NoMigration(version))?;
        payload = (m.apply)(payload)?;
        version += 1;
    }
    Ok(payload)
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> SaveError + '_ {
    move |source| SaveError::Io {
        path: path.to_path_buf(),
        source,
    }
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".bak");
    PathBuf::from(p)
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".tmp");
    PathBuf::from(p)
}

/// Serialises a save into its on-disk envelope.
pub fn encode(save: &SaveGame) -> Result<Vec<u8>, SaveError> {
    let payload = serde_json::to_value(save)?;
    let canonical = serde_json::to_vec(&payload)?;
    let env = Envelope {
        format: FORMAT.into(),
        schema_version: SCHEMA_VERSION,
        checksum: format!("{:016x}", fnv1a64(&canonical)),
        payload,
    };
    Ok(serde_json::to_vec_pretty(&env)?)
}

/// Parses, verifies and migrates an on-disk envelope.
pub fn decode(bytes: &[u8]) -> Result<SaveGame, SaveError> {
    decode_with(bytes, MIGRATIONS)
}

pub fn decode_with(bytes: &[u8], migrations: &[Migration]) -> Result<SaveGame, SaveError> {
    let env: Envelope = serde_json::from_slice(bytes).map_err(|_| SaveError::Corrupted)?;
    if env.format != FORMAT {
        return Err(SaveError::WrongFormat);
    }
    let canonical = serde_json::to_vec(&env.payload)?;
    if format!("{:016x}", fnv1a64(&canonical)) != env.checksum {
        return Err(SaveError::Corrupted);
    }
    let payload = migrate(env.payload, env.schema_version, migrations)?;
    Ok(serde_json::from_value(payload)?)
}

/// Writes a save atomically, keeping the previous save as backup.
pub fn write(path: &Path, save: &SaveGame) -> Result<(), SaveError> {
    let bytes = encode(save)?;
    let tmp = tmp_path(path);
    {
        let mut f = std::fs::File::create(&tmp).map_err(io(&tmp))?;
        f.write_all(&bytes).map_err(io(&tmp))?;
        f.sync_all().map_err(io(&tmp))?;
    }
    // Only keep a backup of a save that is itself valid.
    if path.exists() && std::fs::read(path).ok().is_some_and(|b| decode(&b).is_ok()) {
        let bak = backup_path(path);
        std::fs::copy(path, &bak).map_err(io(&bak))?;
    }
    std::fs::rename(&tmp, path).map_err(io(path))?;
    Ok(())
}

/// Loads a save, falling back to the backup if the primary is damaged.
pub fn load(path: &Path) -> Result<SaveGame, SaveError> {
    let primary = std::fs::read(path)
        .map_err(io(path))
        .and_then(|b| decode(&b));
    match primary {
        Ok(save) => Ok(save),
        Err(primary) => {
            let bak = backup_path(path);
            std::fs::read(&bak)
                .map_err(io(&bak))
                .and_then(|b| decode(&b))
                .map_err(|backup| SaveError::BothFailed {
                    primary: Box::new(primary),
                    backup: Box::new(backup),
                })
        }
    }
}

/// Deletes a save and its backup (concept §13). A missing file is fine.
pub fn delete(path: &Path) -> Result<(), SaveError> {
    for p in [path.to_path_buf(), backup_path(path)] {
        match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(&p)(e)),
            _ => {}
        }
    }
    Ok(())
}

/// Copies the save at `from` to `to` (concept §13). The source must load
/// (falling back to its backup); the target is written like any save, so
/// a valid previous target becomes its backup.
pub fn copy(from: &Path, to: &Path) -> Result<(), SaveError> {
    let save = load(from)?;
    write(to, &save)
}

/// Number of save slots a game offers by default (concept §13).
pub const DEFAULT_SLOTS: u8 = 3;

/// The file of save slot `slot` (1-based) next to `base`, which is the
/// file of slot 1. A base named `slot1.<ext>` gives `slot<N>.<ext>`;
/// any other base `<stem>.<ext>` gives `<stem>-<N>.<ext>`.
pub fn slot_path(base: &Path, slot: u8) -> PathBuf {
    if slot <= 1 {
        return base.to_path_buf();
    }
    let stem = base
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match stem.strip_suffix('1') {
        Some("slot") => format!("slot{slot}"),
        _ => format!("{stem}-{slot}"),
    };
    match base.extension() {
        Some(ext) => base.with_file_name(format!("{name}.{}", ext.to_string_lossy())),
        None => base.with_file_name(name),
    }
}

/// What a save-slot menu shows without restoring the save (concept §13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSummary {
    pub player: String,
    pub money: u32,
    pub map: Option<ContentId>,
    /// Species and level of every party member, in order.
    pub party: Vec<(ContentId, u8)>,
    pub eggs: usize,
    pub clock: GameClock,
    /// A battle was running when the save was written.
    pub battle_running: bool,
}

impl SaveGame {
    /// The preview of this save.
    pub fn summary(&self) -> SaveSummary {
        SaveSummary {
            player: self.player.name.clone(),
            money: self.player.money,
            map: self.player.map.clone(),
            party: self
                .party
                .iter()
                .map(|c| (c.species.clone(), c.level))
                .collect(),
            eggs: self.eggs.len(),
            clock: self.player.clock,
            battle_running: self.active_battle.is_some(),
        }
    }
}

/// Loads only the preview of a save (with the same checks and backup
/// fallback as [`load`]).
pub fn peek(path: &Path) -> Result<SaveSummary, SaveError> {
    load(path).map(|s| s.summary())
}

/// Replaces renamed or removed content IDs in a save (concept §14.3):
/// every value or map key equal to an alias source becomes its target,
/// and trainer defeat flags follow their trainer. Bag entries that end
/// up under the same ID are added together.
pub fn apply_aliases(
    save: SaveGame,
    aliases: &BTreeMap<ContentId, ContentId>,
) -> Result<SaveGame, SaveError> {
    if aliases.is_empty() {
        return Ok(save);
    }
    let map: BTreeMap<String, String> = aliases
        .iter()
        .flat_map(|(from, to)| {
            [
                (from.to_string(), to.to_string()),
                (
                    monforge_world::TrainerDef::defeat_flag(from),
                    monforge_world::TrainerDef::defeat_flag(to),
                ),
            ]
        })
        .collect();
    let mut value = serde_json::to_value(save)?;
    rewrite(&mut value, &map);
    Ok(serde_json::from_value(value)?)
}

fn rewrite(value: &mut Value, map: &BTreeMap<String, String>) {
    match value {
        Value::String(s) => {
            if let Some(to) = map.get(s.as_str()) {
                *s = to.clone();
            }
        }
        Value::Array(items) => {
            for v in items.iter_mut() {
                rewrite(v, map);
            }
        }
        Value::Object(fields) => {
            let old = std::mem::take(fields);
            for (key, mut v) in old {
                rewrite(&mut v, map);
                let key = map.get(&key).cloned().unwrap_or(key);
                match (fields.get_mut(&key), &v) {
                    (Some(Value::Number(a)), Value::Number(b)) => {
                        let sum = a.as_u64().unwrap_or(0) + b.as_u64().unwrap_or(0);
                        *a = sum.into();
                    }
                    (Some(_), _) => {}
                    (None, _) => {
                        fields.insert(key, v);
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use monforge_rules::{Compatibility, Edition};

    fn sample() -> SaveGame {
        SaveGame {
            rules: RuleProfile::new(Edition::XY, Compatibility::Modernized),
            content_version: "0.1.0".into(),
            player: PlayerState {
                name: "Player".into(),
                trainer_id: 12345,
                money: 3000,
                map: None,
                position: (4, 7),
                facing: Direction::Down,
                clock: GameClock::default(),
                surfing: false,
                cycling: false,
                repel_steps: 0,
            },
            party: vec![],
            boxes: vec![vec![]; 2],
            current_box: 0,
            box_names: Vec::new(),
            inventory: BTreeMap::from([(ContentId::new("demo:potion").unwrap(), 3)]),
            flags: BTreeSet::from(["starter_received".to_string()]),
            variables: BTreeMap::new(),
            rng: Rng::from_seed(1),
            active_battle: None,
            pending_transactions: vec![],
            active_script: None,
            battle_origin: None,
            daycare: Daycare::default(),
            eggs: Vec::new(),
            language: None,
            register: Default::default(),
            visited: Default::default(),
            respawn: None,
            bag_order: Vec::new(),
            settings: Settings::default(),
        }
    }

    #[test]
    fn slot_paths_follow_the_base_name() {
        let base = Path::new("/saves/slot1.sav");
        assert_eq!(slot_path(base, 1), base);
        assert_eq!(slot_path(base, 3), Path::new("/saves/slot3.sav"));
        assert_eq!(
            slot_path(Path::new("/x/game.sav"), 2),
            Path::new("/x/game-2.sav")
        );
        assert_eq!(slot_path(Path::new("/x/game"), 2), Path::new("/x/game-2"));
    }

    #[test]
    fn slots_can_be_copied_and_deleted() {
        let dir = tempdir("copy");
        let one = dir.join("slot1.sav");
        let two = slot_path(&one, 2);
        let mut save = sample();
        save.player.money = 1234;
        write(&one, &save).unwrap();
        // Copying to an empty slot, then over it again (keeps a backup).
        copy(&one, &two).unwrap();
        assert_eq!(load(&two).unwrap().player.money, 1234);
        save.player.money = 99;
        write(&one, &save).unwrap();
        copy(&one, &two).unwrap();
        assert_eq!(load(&two).unwrap().player.money, 99);
        assert!(backup_path(&two).exists());
        // Deleting removes the save and its backup; repeating is fine.
        delete(&two).unwrap();
        assert!(!two.exists() && !backup_path(&two).exists());
        delete(&two).unwrap();
        assert!(load(&two).is_err());
        // A missing source cannot be copied.
        assert!(copy(&slot_path(&one, 3), &two).is_err());
        assert!(!two.exists());
    }

    #[test]
    fn summary_previews_a_written_save() {
        let dir = tempdir("summary");
        let path = slot_path(&dir.join("slot1.sav"), 2);
        let mut save = sample();
        save.player.map = Some(ContentId::new("demo:town").unwrap());
        write(&path, &save).unwrap();
        let summary = peek(&path).unwrap();
        assert_eq!(summary.player, "Player");
        assert_eq!(summary.money, 3000);
        assert_eq!(summary.map, save.player.map);
        assert!(summary.party.is_empty());
        assert!(!summary.battle_running);
        assert!(peek(&dir.join("slot3.sav")).is_err());
    }

    #[test]
    fn aliases_rewrite_ids_keys_and_trainer_flags() {
        let id = |s: &str| ContentId::new(s).unwrap();
        let mut save = sample();
        save.inventory.insert(id("demo:tonic"), 2);
        save.bag_order = vec![id("demo:tonic"), id("demo:potion")];
        save.register.catch(&id("demo:old_pup"));
        save.register.see(&id("demo:pup"));
        save.flags.insert(TrainerDefFlag::flag("demo:old_hiker"));
        save.battle_origin = Some(BattleOrigin::Trainer {
            trainer: id("demo:old_hiker"),
        });
        let aliases = BTreeMap::from([
            (id("demo:potion"), id("demo:tonic")),
            (id("demo:old_hiker"), id("demo:hiker")),
            (id("demo:old_pup"), id("demo:pup")),
        ]);
        let out = apply_aliases(save, &aliases).unwrap();
        assert_eq!(out.inventory, BTreeMap::from([(id("demo:tonic"), 5)]));
        assert_eq!(out.bag_order, vec![id("demo:tonic"), id("demo:tonic")]);
        assert!(out.flags.contains(&TrainerDefFlag::flag("demo:hiker")));
        assert!(!out.flags.contains(&TrainerDefFlag::flag("demo:old_hiker")));
        assert!(out.flags.contains("starter_received"));
        // Register entries follow renamed species and merge.
        assert_eq!(out.register.seen, BTreeSet::from([id("demo:pup")]));
        assert_eq!(out.register.caught, BTreeSet::from([id("demo:pup")]));
        assert_eq!(
            out.battle_origin,
            Some(BattleOrigin::Trainer {
                trainer: id("demo:hiker")
            })
        );
        // Without aliases nothing changes.
        assert_eq!(
            serde_json::to_value(apply_aliases(sample(), &BTreeMap::new()).unwrap()).unwrap(),
            serde_json::to_value(sample()).unwrap()
        );
    }

    struct TrainerDefFlag;
    impl TrainerDefFlag {
        fn flag(id: &str) -> String {
            monforge_world::TrainerDef::defeat_flag(&ContentId::new(id).unwrap())
        }
    }

    fn tempdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("monforge-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip() {
        let s = sample();
        assert_eq!(decode(&encode(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn settings_roundtrip_and_default_for_older_saves() {
        let mut s = sample();
        s.settings.music_volume = 25;
        let back = decode(&encode(&s).unwrap()).unwrap();
        assert_eq!(back.settings.music_volume, 25);
        assert_eq!(back.settings.effects_volume, 100);
        // A save written before settings existed.
        let mut v = serde_json::to_value(sample()).unwrap();
        v.as_object_mut().unwrap().remove("settings");
        let old: SaveGame = serde_json::from_value(v).unwrap();
        assert_eq!(old.settings, Settings::default());
        let steps: Vec<u8> = std::iter::successors(Some(100), |v| Some(Settings::next_volume(*v)))
            .take(6)
            .collect();
        assert_eq!(steps, vec![100, 75, 50, 25, 0, 100]);
    }

    #[test]
    fn tampering_is_detected() {
        let bytes = encode(&sample()).unwrap();
        let text = String::from_utf8(bytes).unwrap().replace("3000", "999999");
        assert!(matches!(decode(text.as_bytes()), Err(SaveError::Corrupted)));
    }

    #[test]
    fn falls_back_to_backup() {
        let dir = tempdir("backup");
        let path = dir.join("slot1.sav");
        let mut s = sample();
        write(&path, &s).unwrap();
        s.player.money = 10;
        write(&path, &s).unwrap();
        // Damage the primary file.
        std::fs::write(&path, b"{ truncated").unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.player.money, 3000);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn future_versions_are_rejected() {
        assert!(matches!(
            migrate(Value::Null, SCHEMA_VERSION + 1, MIGRATIONS),
            Err(SaveError::TooNew(_))
        ));
    }

    #[test]
    fn migrations_are_applied_in_order() {
        fn v0_to_v1(mut v: Value) -> Result<Value, SaveError> {
            // Hypothetical v0 stored money at the top level.
            let money = v
                .as_object_mut()
                .and_then(|o| o.remove("money"))
                .unwrap_or(Value::from(0));
            v["player"]["money"] = money;
            Ok(v)
        }
        let migrations = [
            Migration {
                from: 0,
                apply: v0_to_v1,
            },
            Migration {
                from: 1,
                apply: v1_to_v2,
            },
            Migration {
                from: 2,
                apply: v2_to_v3,
            },
        ];
        let mut v1 = serde_json::to_value(sample()).unwrap();
        v1["player"].as_object_mut().unwrap().remove("money");
        v1["money"] = Value::from(77);
        let migrated = migrate(v1, 0, &migrations).unwrap();
        let save: SaveGame = serde_json::from_value(migrated).unwrap();
        assert_eq!(save.player.money, 77);
        assert!(matches!(
            migrate(Value::Null, 0, MIGRATIONS),
            Err(SaveError::NoMigration(0))
        ));
    }

    #[test]
    fn schema_1_saves_drop_their_active_battle() {
        let mut v1 = serde_json::to_value(sample()).unwrap();
        v1["active_battle"] = serde_json::json!({ "legacy": "single battle state" });
        v1["rules"]["rules_version"] = Value::from(1);
        let canonical = serde_json::to_vec(&v1).unwrap();
        let env = serde_json::json!({
            "format": FORMAT,
            "schema_version": 1,
            "checksum": format!("{:016x}", fnv1a64(&canonical)),
            "payload": v1,
        });
        let save = decode(&serde_json::to_vec(&env).unwrap()).unwrap();
        assert_eq!(save.active_battle, None);
        assert_eq!(save.rules.rules_version, 2);
        assert_eq!(save.player.money, 3000);
    }
}
