//! Retail re-attaches the in-play key set on resume (0x494500 -> 0x471DE0) and
//! marks every record whose key is already down active, so a key held through
//! the pause steers again from the first frame. Right is held from frame 20,
//! Escape opens the pause at 80, Return resumes at 200; the heading must move
//! again once the world plays.

use std::path::Path;
use std::process::Command;

#[v2k_test_support::retail_test]
fn a_steering_key_held_through_the_pause_still_steers_after_it() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("key_held_through_pause");
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(dir.join("start.json"), r#"{"level": 13}"#).unwrap();
    std::fs::write(
        dir.join("keys.json"),
        r#"[{"frame": 20, "key": "Right", "pressed": true},
            {"frame": 80, "key": "Escape", "pressed": true},
            {"frame": 82, "key": "Escape", "pressed": false},
            {"frame": 200, "key": "Return", "pressed": true},
            {"frame": 202, "key": "Return", "pressed": false}]"#,
    )
    .unwrap();
    let events = dir.join("events.jsonl");
    let _ = std::fs::remove_file(&events);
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
        .args(["--fixed-step-micros", "20000", "--frames", "420"])
        .arg("--event-log")
        .arg(&events)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = std::fs::read_to_string(&events).unwrap();
    let mut state_at = std::collections::BTreeMap::new();
    let mut heading_at = std::collections::BTreeMap::new();
    for line in log.lines().skip(1) {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let frame = row["frame"].as_u64().unwrap_or(0);
        match row["ev"].as_str() {
            Some("frame") => {
                state_at.insert(frame, row["state"].as_str().unwrap_or("").to_string());
            }
            Some("player") => {
                heading_at.insert(frame, row["heading"].as_i64().unwrap());
            }
            _ => {}
        }
    }
    assert_eq!(state_at[&100], "paused", "Escape opens the pause");
    let resumed = (200..420)
        .find(|frame| state_at[frame] == "playing")
        .expect("Return resumes the world");
    let headings: Vec<_> = (resumed + 5..420)
        .filter_map(|frame| heading_at.get(&frame).copied())
        .collect();
    assert!(
        headings.windows(2).any(|pair| pair[0] != pair[1]),
        "Right is still held, so the heading must keep turning after the resume: {headings:?}"
    );
}
