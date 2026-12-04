//! The craft parked beside a Level 1 native: the native leaves Wander and
//! walks into the craft. Its pair with the craft runs the native's own task
//! contact hooks and moves both bodies, rather than stopping the pair.

use std::path::Path;
use std::process::Command;

#[v2k_test_support::retail_test]
fn the_craft_touches_a_native_out_of_wander_without_a_stop() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("craft_touches_native");
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(
        dir.join("start.json"),
        r#"{"level": 13, "position": [-26800, -100, -27136], "heading": 0}"#,
    )
    .unwrap();
    // Space skips Level 1's opening.
    std::fs::write(
        dir.join("keys.json"),
        r#"[{"frame": 30, "key": "Space", "pressed": true},
            {"frame": 32, "key": "Space", "pressed": false}]"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_v2k-game"))
        .arg("--data-dir")
        .arg(v2k_test_support::retail_dir())
        .arg("--settings")
        .arg(&settings)
        .arg("--start")
        .arg(dir.join("start.json"))
        .arg("--input-replay")
        .arg(dir.join("keys.json"))
        .args(["--hidden", "--renderer", "software"])
        .args(["--fixed-step-micros", "20000", "--frames", "160"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    for stop in ["stopped before its visit", "blocked", "held"] {
        assert!(!stderr.contains(stop), "{stop}: {stderr}");
    }
}
