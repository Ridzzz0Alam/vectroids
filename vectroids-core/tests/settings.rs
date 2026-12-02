//! File-level tests for the settings: `vectroids.cfg` loading and the
//! `scores.txt` round trip, using real temporary files.

use std::fs;

use vectroids_core::{Config, ConfigError, Difficulty, HighScores, ScoreEntry, ScoreError, config};

/// A unique temp file name per test, so parallel tests cannot collide.
fn temp_file(label: &str) -> String {
    let id = std::process::id();
    format!("vectroids-{id}-{label}.tmp")
}

fn write_temp(label: &str, text: &str) -> String {
    let path = temp_file(label);
    fs::write(&path, text).expect("temp file is writable");
    path
}

#[test]
fn a_saved_config_round_trips_through_the_file() {
    let path = write_temp(
        "cfg-roundtrip",
        "difficulty = 3\nstarfield = false\ncolor_theme = neon\n",
    );
    let (config, error) = config::load(&path);

    assert!(error.is_none(), "{error:?}");
    assert_eq!(config.difficulty, Difficulty::Hard);
    assert!(!config.starfield);

    fs::remove_file(&path).expect("temp file is removable");
}

#[test]
fn a_missing_config_means_silent_defaults() {
    let (config, error) = config::load("no-such-vectroids-cfg.tmp");

    assert!(error.is_none());
    assert_eq!(config, Config::default());
}

#[test]
fn a_corrupt_config_reports_and_falls_back_to_defaults() {
    let path = write_temp("cfg-broken", "difficulty\n");
    let (config, error) = config::load(&path);

    assert_eq!(config, Config::default());
    assert!(
        matches!(error, Some(ConfigError::BadLine { line: 1, .. })),
        "{error:?}"
    );

    fs::remove_file(&path).expect("temp file is removable");
}

#[test]
fn scores_survive_a_save_load_round_trip() {
    let path = temp_file("scores-roundtrip");

    let mut table = HighScores::new();
    let _ = table.insert("AAA", 900);
    let _ = table.insert("ZZZ", 12_345);
    table.save(&path).expect("save works");

    let loaded = HighScores::load(&path).expect("load works");
    assert_eq!(
        loaded.entries(),
        &[
            ScoreEntry {
                name: "ZZZ".to_string(),
                score: 12_345,
            },
            ScoreEntry {
                name: "AAA".to_string(),
                score: 900,
            },
        ]
    );
    assert_eq!(loaded.best(), 12_345);

    fs::remove_file(&path).expect("temp file is removable");
}

#[test]
fn a_corrupt_score_file_is_an_error_with_the_bad_line() {
    let path = write_temp("scores-broken", "AAA 900\nGARBAGE LINE\n");

    let error = HighScores::load(&path).expect_err("a bad record name is corrupt");

    assert!(
        matches!(error, ScoreError::Corrupt { line: 2 },),
        "{error:?}"
    );

    fs::remove_file(&path).expect("temp file is removable");
}

#[test]
fn score_error_messages_name_the_problem() {
    assert!(ScoreError::Corrupt { line: 7 }.to_string().contains('7'));
}
