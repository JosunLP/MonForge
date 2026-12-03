//! `monforge build`: the build pipeline of concept §15.1.
//!
//! Every step of the pipeline is reported, including the ones that need
//! an external environment (Xcode, Android SDK, signing keys). Nothing is
//! silently skipped: the build report states what was done and what is
//! left to the developer.

use monforge_content::{CONTENT_FILES, ContentPack, ProjectConfig, strings_language};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Platform family a build is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Target {
    /// Windows, macOS or Linux (the host the CLI runs on).
    Desktop,
    Android,
    Ios,
}

/// Options of one build.
pub struct BuildOptions {
    pub project: PathBuf,
    pub target: Target,
    pub out: PathBuf,
    pub release: bool,
    /// Skip compiling Rust code (steps 6, 9, 10 are reported as skipped).
    pub no_compile: bool,
}

#[derive(Clone, Copy)]
enum Status {
    Done,
    Skipped,
    External,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Skipped => "skipped",
            Status::External => "external",
        }
    }
}

struct Report {
    steps: Vec<Value>,
}

impl Report {
    fn step(&mut self, n: u8, name: &str, status: Status, detail: impl Into<String>) {
        let detail = detail.into();
        println!("[{n:>2}/10] {name:<22} {:<8} {detail}", status.as_str());
        self.steps.push(json!({
            "step": n,
            "name": name,
            "status": status.as_str(),
            "detail": detail,
        }));
    }
}

/// 64-bit FNV-1a, for integrity checks of the resource pack.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs the pipeline and writes `build-report.json` into the output.
pub fn build(opts: &BuildOptions) -> Result<(), String> {
    let mut report = Report { steps: Vec::new() };

    // 1. Project configuration.
    let cfg =
        ProjectConfig::load(&opts.project.join("monforge.toml")).map_err(|e| e.to_string())?;
    let problems = cfg.validate();
    if !problems.is_empty() {
        for d in &problems {
            println!("{d}");
        }
        return Err(format!("{} configuration problem(s)", problems.len()));
    }
    let profile = cfg
        .rule_profile()
        .ok_or_else(|| format!("unknown rule profile `{}`", cfg.rules.profile))?;
    report.step(
        1,
        "configuration",
        Status::Done,
        format!("{} ({})", cfg.game.id, cfg.rules.profile),
    );

    // 2. Modules: the SDK has no module system yet (concept §17).
    report.step(
        2,
        "modules",
        Status::Skipped,
        "no module system yet; nothing to resolve",
    );

    // 3. Content validation.
    let content_dir = opts.project.join(&cfg.content.dir);
    let pack = ContentPack::load_dir(&content_dir).map_err(|e| e.to_string())?;
    let mut diagnostics = pack.validate(&profile);
    if let Some(world) = &cfg.world {
        diagnostics.extend(pack.validate_start(world));
    }
    if let Some(l10n) = &cfg.localization {
        diagnostics.extend(pack.validate_strings(&l10n.languages));
    }
    if !diagnostics.is_empty() {
        for d in &diagnostics {
            println!("{d}");
        }
        return Err(format!("{} content problem(s)", diagnostics.len()));
    }
    report.step(
        3,
        "content",
        Status::Done,
        format!(
            "{} species, {} moves, {} maps",
            pack.species.len(),
            pack.moves.len(),
            pack.maps.len()
        ),
    );

    // 4. Assets: no converters exist yet; the runtime draws without assets.
    report.step(4, "assets", Status::Skipped, "no asset converters yet");

    // 5. Resource pack: manifest and content files with checksums.
    let dist = opts.out.join(&cfg.game.id);
    let project_out = dist.join("project");
    let content_out = project_out.join(&cfg.content.dir);
    if dist.exists() {
        std::fs::remove_dir_all(&dist)
            .map_err(|e| format!("cannot clean `{}`: {e}", dist.display()))?;
    }
    std::fs::create_dir_all(&content_out).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    let mut copy = |from: &Path, rel: &str| -> Result<(), String> {
        let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        std::fs::write(project_out.join(rel), &bytes).map_err(|e| e.to_string())?;
        files.push(json!({
            "path": rel,
            "bytes": bytes.len(),
            "fnv1a64": format!("{:016x}", fnv1a64(&bytes)),
        }));
        Ok(())
    };
    copy(&opts.project.join("monforge.toml"), "monforge.toml")?;
    let mut names: Vec<String> = std::fs::read_dir(&content_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| CONTENT_FILES.contains(&n.as_str()) || strings_language(n).is_some())
        .collect();
    names.sort();
    for name in &names {
        copy(
            &content_dir.join(name),
            &format!("{}/{name}", cfg.content.dir),
        )?;
    }
    let lock = json!({
        "game": cfg.game.id,
        "content_schema": cfg.content.schema,
        "files": files,
    });
    std::fs::write(
        project_out.join("content.lock.json"),
        serde_json::to_string_pretty(&lock).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    report.step(
        5,
        "resource pack",
        Status::Done,
        format!("{} file(s) with checksums", files.len()),
    );

    // 6.–10. depend on the target.
    let profile_flag = if opts.release { "release" } else { "debug" };
    let mut binary = None;
    match opts.target {
        Target::Desktop if opts.no_compile => {
            report.step(6, "compile", Status::Skipped, "--no-compile");
        }
        Target::Desktop => {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let mut cmd = Command::new(cargo);
            cmd.current_dir(workspace_root()).args(["build", "-p", "monforge-desktop"]);
            if opts.release {
                cmd.arg("--release");
            }
            let status = cmd.status().map_err(|e| format!("cannot run cargo: {e}"))?;
            if !status.success() {
                return Err("cargo build failed".into());
            }
            let exe = format!("monforge-play{}", std::env::consts::EXE_SUFFIX);
            binary = Some(workspace_root().join("target").join(profile_flag).join(exe));
            report.step(6, "compile", Status::Done, format!("monforge-desktop ({profile_flag})"));
        }
        Target::Android => report.step(
            6,
            "compile",
            Status::External,
            "cargo ndk -t arm64-v8a -t x86_64 --platform 26 -o apps/mobile/android/jniLibs build -p monforge-mobile --release",
        ),
        Target::Ios => report.step(
            6,
            "compile",
            Status::External,
            "built by the Xcode project (apps/mobile/ios/build-rust.sh) on macOS",
        ),
    }
    match opts.target {
        Target::Desktop => report.step(
            7,
            "native host",
            Status::Skipped,
            "desktop needs no host project",
        ),
        Target::Android => report.step(
            7,
            "native host",
            Status::External,
            "apps/mobile/android/build-apk.sh (needs ANDROID_HOME)",
        ),
        Target::Ios => report.step(
            7,
            "native host",
            Status::External,
            "xcodegen + xcodebuild in apps/mobile/ios (needs Xcode)",
        ),
    }
    report.step(
        8,
        "signing",
        Status::External,
        match opts.target {
            Target::Desktop => "code signing certificates are outside the SDK",
            Target::Android => "set KEYSTORE for build-apk.sh; a debug keystore is used otherwise",
            Target::Ios => "signing identity and provisioning profile in Xcode",
        },
    );
    match (&binary, opts.target) {
        (Some(bin), Target::Desktop) => {
            let name = bin.file_name().expect("binary has a name");
            std::fs::copy(bin, dist.join(name)).map_err(|e| format!("{}: {e}", bin.display()))?;
            let launcher = if cfg!(windows) {
                ("play.cmd", format!("@echo off\r\n\"%~dp0{}\" \"%~dp0project\" %*\r\n", name.to_string_lossy()))
            } else {
                ("play.sh", format!("#!/bin/sh\nHERE=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nexec \"$HERE/{}\" \"$HERE/project\" \"$@\"\n", name.to_string_lossy()))
            };
            std::fs::write(dist.join(launcher.0), launcher.1).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(dist.join(launcher.0), std::fs::Permissions::from_mode(0o755));
            }
            report.step(9, "package", Status::Done, format!("{} + project + {}", name.to_string_lossy(), launcher.0));
        }
        (None, Target::Desktop) => report.step(9, "package", Status::Skipped, "nothing compiled"),
        _ => report.step(
            9,
            "package",
            Status::External,
            "mobile builds embed the example content at compile time; project-specific mobile packages are not supported yet",
        ),
    }
    report.step(
        10,
        "install/start test",
        Status::External,
        "run the CI smoke tests (linux-smoke, android-emulator, ios simulator)",
    );

    let summary = json!({
        "game": cfg.game.id,
        "title": cfg.game.title,
        "rules": cfg.rules.profile,
        "target": format!("{:?}", opts.target).to_lowercase(),
        "profile": profile_flag,
        "steps": report.steps,
    });
    std::fs::write(
        dist.join("build-report.json"),
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("build output: {}", dist.display());
    Ok(())
}
