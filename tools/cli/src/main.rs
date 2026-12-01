//! `monforge` — project management, validation and headless simulation
//! (concept §4, §15.1).

use clap::{Parser, Subcommand};
use monforge_battle::{
    Battle, BattleEvent, BattleKind,
    ai::{AiPolicy, choose_action, choose_replacement},
};
use monforge_content::{ContentPack, ProjectConfig};
use monforge_domain::{ContentId, Dex};
use monforge_rules::{Edition, Rng, factory::generate};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "monforge", version, about = "MonForge command line tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the available rule profiles.
    Profiles,
    /// Validate project configuration and content.
    Validate {
        /// Project directory containing monforge.toml.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Create a new project skeleton.
    New {
        /// Target directory (must not exist).
        dir: PathBuf,
        /// Rule profile id, e.g. gen6-xy.
        #[arg(long, default_value = "gen6-xy")]
        profile: String,
    },
    /// Run a headless AI-vs-AI battle between two species.
    Battle {
        #[arg(default_value = ".")]
        project: PathBuf,
        /// Species of side A.
        #[arg(long)]
        a: String,
        /// Species of side B.
        #[arg(long)]
        b: String,
        #[arg(long, default_value_t = 20)]
        level: u8,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Print events as JSON lines.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Profiles => {
            for e in Edition::ALL {
                println!(
                    "{:<10} generation {}  ({e:?})",
                    e.profile_id(),
                    e.generation().number()
                );
            }
            Ok(())
        }
        Command::Validate { project } => validate(&project),
        Command::New { dir, profile } => scaffold(&dir, &profile),
        Command::Battle {
            project,
            a,
            b,
            level,
            seed,
            json,
        } => battle(&project, &a, &b, level, seed, json),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn load_project(project: &Path) -> Result<(ProjectConfig, ContentPack), String> {
    let cfg = ProjectConfig::load(&project.join("monforge.toml")).map_err(|e| e.to_string())?;
    let pack = ContentPack::load_dir(&project.join(&cfg.content.dir)).map_err(|e| e.to_string())?;
    Ok((cfg, pack))
}

fn validate(project: &Path) -> Result<(), String> {
    let (cfg, pack) = load_project(project)?;
    let mut diagnostics = cfg.validate();
    if let Some(profile) = cfg.rule_profile() {
        diagnostics.extend(pack.validate(&profile));
    }
    for d in &diagnostics {
        println!("{d}");
    }
    if diagnostics.is_empty() {
        println!(
            "ok: `{}` — {} species, {} moves, profile {}",
            cfg.game.title,
            pack.species.len(),
            pack.moves.len(),
            cfg.rules.profile
        );
        Ok(())
    } else {
        Err(format!("{} problem(s) found", diagnostics.len()))
    }
}

fn scaffold(dir: &Path, profile: &str) -> Result<(), String> {
    profile.parse::<Edition>().map_err(|e| e.to_string())?;
    if dir.exists() {
        return Err(format!("`{}` already exists", dir.display()));
    }
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("game")
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let content = dir.join("content");
    std::fs::create_dir_all(&content).map_err(|e| e.to_string())?;
    let toml = format!(
        r#"[game]
id = "org.example.{name}"
title = "{name}"

[rules]
profile = "{profile}"
compatibility = "edition-accurate"

[presentation]
profile = "advanced-pixel"
logical_resolution = [384, 216]

[platforms]
enabled = ["windows", "macos", "linux", "android", "ios"]

[features]

[mobile]
orientation = "landscape"
touch_controls = true
"#
    );
    let write =
        |p: PathBuf, s: &str| std::fs::write(&p, s).map_err(|e| format!("{}: {e}", p.display()));
    write(dir.join("monforge.toml"), &toml)?;
    write(
        content.join("moves.json"),
        r#"[
  { "id": "game:tackle", "name": "move.tackle", "type": "normal", "category": "physical",
    "power": 40, "accuracy": 100, "pp": 35, "makes_contact": true }
]
"#,
    )?;
    write(
        content.join("species.json"),
        r#"[
  { "id": "game:firstling", "name": "species.firstling", "types": ["normal"],
    "base_stats": { "hp": 45, "attack": 50, "defense": 45, "sp_attack": 45, "sp_defense": 45, "speed": 50 },
    "growth_rate": "medium_fast", "base_exp": 60, "catch_rate": 190, "female_eighths": 4,
    "learnset": [[1, "game:tackle"]] }
]
"#,
    )?;
    println!("created project in {}", dir.display());
    Ok(())
}

fn battle(
    project: &Path,
    a: &str,
    b: &str,
    level: u8,
    seed: u64,
    json: bool,
) -> Result<(), String> {
    let (cfg, pack) = load_project(project)?;
    let profile = cfg.rule_profile().ok_or("invalid rule profile")?;
    let diagnostics = pack.validate(&profile);
    if !diagnostics.is_empty() {
        return Err(format!(
            "content has {} problem(s); run `monforge validate`",
            diagnostics.len()
        ));
    }
    let mut rng = Rng::from_seed(seed);
    let mut make = |s: &str| -> Result<_, String> {
        let id = ContentId::new(s).map_err(|e| e.to_string())?;
        generate(&profile, &pack, &id, level, &mut rng).map_err(|e| e.to_string())
    };
    let (ca, cb) = (make(a)?, make(b)?);
    let (mut battle, mut events) = Battle::new(
        profile,
        &pack,
        BattleKind::Trainer,
        [("A".into(), vec![ca]), ("B".into(), vec![cb])],
        seed,
    )
    .map_err(|e| e.to_string())?;
    let mut ai_rng = rng.fork();
    let print = |events: &[BattleEvent], battle: &Battle| {
        for e in events {
            if json {
                println!("{}", serde_json::to_string(e).unwrap_or_default());
            } else {
                println!("{}", describe(e, battle, &pack));
            }
        }
    };
    print(&events, &battle);
    while !battle.is_over() && battle.turn < 1000 {
        for side in [0, 1] {
            if battle.needs_replacement(side)
                && let Some(r) = choose_replacement(&battle, side)
            {
                events = battle.replace(side, r).map_err(|e| e.to_string())?;
                print(&events, &battle);
            }
        }
        let actions =
            [0, 1].map(|s| choose_action(&battle, &pack, s, AiPolicy::Greedy, &mut ai_rng));
        let [Some(x), Some(y)] = actions else { break };
        events = battle.play_turn(&pack, [x, y]).map_err(|e| e.to_string())?;
        print(&events, &battle);
    }
    Ok(())
}

fn describe(e: &BattleEvent, battle: &Battle, dex: &dyn Dex) -> String {
    let who = |side: u8| {
        let c = battle.active(side);
        let name = dex
            .species(&c.creature.species)
            .map_or(c.creature.species.name(), |s| {
                s.name.trim_start_matches("species.")
            });
        format!("{}'s {name}", battle.side(side).name)
    };
    let mv = |id: &ContentId| {
        dex.move_def(id)
            .map_or(id.name(), |m| m.name.trim_start_matches("move."))
            .to_string()
    };
    match e {
        BattleEvent::TurnStarted { turn } => format!("\n— Turn {turn} —"),
        BattleEvent::SwitchedIn {
            side, hp, max_hp, ..
        } => format!("{} enters the battle ({hp}/{max_hp} HP)", who(*side)),
        BattleEvent::MoveUsed { side, move_id } => format!("{} uses {}", who(*side), mv(move_id)),
        BattleEvent::Damaged {
            target,
            amount,
            hp,
            critical,
            effectiveness,
        } => {
            let mut s = format!("  {} takes {amount} damage ({hp} HP left)", who(*target));
            if *critical {
                s.push_str(" — critical hit");
            }
            if effectiveness.is_super_effective() {
                s.push_str(" — super effective");
            } else if effectiveness.is_not_very_effective() {
                s.push_str(" — not very effective");
            }
            s
        }
        BattleEvent::Fainted { side, .. } => format!("  {} fainted!", who(*side)),
        BattleEvent::BattleEnded { outcome } => format!("\nBattle over: {outcome:?}"),
        other => format!("  {other:?}"),
    }
}
