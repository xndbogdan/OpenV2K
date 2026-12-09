//! Retail's pause list (0x4D0768) draws the world every paused pass with the
//! frame's time: its draw words go on, and the ground's infection motion
//! (FUN_00433530) keeps moving, so its 128-word refill can fall under the
//! menu. The pass whose menu switches back to play draws nothing. Volcano,
//! paused at frame 80, resumed by Return at 200.

use std::path::Path;
use std::process::Command;

fn words_between(mut state: u32, end: u32) -> u32 {
    (0..5000)
        .find(|_| {
            let found = state == end;
            state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
            found
        })
        .expect("the random stream reaches the next frame's state")
}

#[v2k_test_support::retail_test]
fn the_pause_draws_the_world_each_pass_and_the_resume_pass_draws_nothing() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pause_draws_the_world");
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(dir.join("start.json"), r#"{"level": 43}"#).unwrap();
    std::fs::write(
        dir.join("keys.json"),
        r#"[{"frame": 80, "key": "Escape", "pressed": true},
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
        .args(["--fixed-step-micros", "20000", "--frames", "240"])
        .arg("--event-log")
        .arg(&events)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let frames: Vec<(String, u32)> = std::fs::read_to_string(&events)
        .unwrap()
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|row| row["ev"] == "frame")
        .map(|row| {
            (
                row["state"].as_str().unwrap().to_owned(),
                u32::from_str_radix(row["rng"].as_str().unwrap(), 16).unwrap(),
            )
        })
        .collect();
    let words: Vec<(&str, u32)> = frames
        .windows(2)
        .map(|pair| (pair[1].0.as_str(), words_between(pair[0].1, pair[1].1)))
        .collect();
    let paused: Vec<u32> = words
        .iter()
        .filter(|(state, _)| *state == "paused")
        .skip(1)
        .map(|&(_, count)| count)
        .collect();
    let drawn = paused[0];
    assert!(drawn > 0, "the paused world draws its words: {paused:?}");
    assert!(
        paused.contains(&(drawn + 128)),
        "the infection refill falls under the menu: {paused:?}"
    );
    let resume = words
        .windows(2)
        .position(|pair| pair[0].0 == "paused" && pair[1].0 == "playing")
        .expect("Return resumes play")
        + 1;
    assert_eq!(words[resume].1, 0, "the resume pass draws nothing");
}
