//! `monforge build` packs a validated project and reports every step.

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn out_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("monforge-build-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn build_packs_the_example_and_reports_every_step() {
    let out = out_dir("ok");
    for target in ["desktop", "android", "ios"] {
        let status = Command::new(env!("CARGO_BIN_EXE_monforge"))
            .args(["build", "--no-compile", "--target", target, "--out"])
            .arg(&out)
            .arg(root().join("examples/starter-adventure"))
            .status()
            .unwrap();
        assert!(status.success(), "{target}");
        let dist = out.join("org.monforge.starteradventure");
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dist.join("build-report.json")).unwrap())
                .unwrap();
        let steps = report["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 10, "{target}");
        assert_eq!(report["target"], target);
        assert_eq!(steps[2]["status"], "done");
        assert_eq!(steps[4]["status"], "done");
        assert_eq!(steps[7]["status"], "external");
        // The packed project validates on its own.
        let packed = dist.join("project");
        assert!(packed.join("content/species.json").exists());
        assert!(packed.join("content/strings.de.json").exists());
        let lock = std::fs::read_to_string(packed.join("content.lock.json")).unwrap();
        assert!(lock.contains("fnv1a64"));
        let ok = Command::new(env!("CARGO_BIN_EXE_monforge"))
            .arg("validate")
            .arg(&packed)
            .status()
            .unwrap();
        assert!(ok.success());
    }
}

#[test]
fn build_stops_on_invalid_content() {
    let project = out_dir("broken-src");
    std::fs::create_dir_all(project.join("content")).unwrap();
    let manifest = std::fs::read_to_string(root().join("examples/starter-adventure/monforge.toml"))
        .unwrap()
        .replace("[world]", "[ignored_world]");
    let manifest: String = manifest
        .lines()
        .take_while(|l| !l.starts_with("[ignored_world]"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(project.join("monforge.toml"), manifest).unwrap();
    std::fs::write(
        project.join("content/moves.json"),
        r#"[{ "id": "x:m", "name": "m", "type": "normal", "category": "physical", "power": 40, "pp": 0 }]"#,
    )
    .unwrap();
    let out = out_dir("broken");
    let output = Command::new(env!("CARGO_BIN_EXE_monforge"))
        .args(["build", "--no-compile", "--out"])
        .arg(&out)
        .arg(&project)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("problem"));
    assert!(
        !out.join("org.monforge.starteradventure/build-report.json")
            .exists()
    );
}
