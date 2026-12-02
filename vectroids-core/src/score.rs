//! The top-10 high-score table and its `scores.txt` file (`NAME SCORE` per line).
//!
//! Parsing and formatting are pure (`TryFrom<&str>` / `Display`); only [`HighScores::load`]
//! and [`HighScores::save`] touch the file system, and `GameState::step` never calls them.

use std::{error::Error, fmt, fs, io, path::Path};

/// Entries kept in the table.
pub const MAX_ENTRIES: usize = 10;
/// Longest allowed name (arcade-style initials).
pub const NAME_LEN: usize = 3;

/// Why the score table could not be read, written or updated.
#[derive(Debug)]
pub enum ScoreError {
    /// The file exists but could not be read or written.
    Io(io::Error),
    /// Line `line` (1-based) is not `NAME SCORE`.
    Corrupt {
        /// 1-based line number of the first bad line.
        line: usize,
    },
    /// A name longer than [`NAME_LEN`] characters.
    NameTooLong,
    /// An empty name, or one with characters other than ASCII letters and digits.
    InvalidName(String),
}

impl fmt::Display for ScoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "score file error: {err}"),
            Self::Corrupt { line } => write!(f, "score file is corrupt at line {line}"),
            Self::NameTooLong => write!(f, "names are at most {NAME_LEN} characters"),
            Self::InvalidName(name) => write!(f, "invalid name {name:?}: use letters and digits"),
        }
    }
}

impl Error for ScoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for ScoreError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// One row of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreEntry {
    /// Up to [`NAME_LEN`] letters or digits.
    pub name: String,
    /// Points scored.
    pub score: u32,
}

/// The best [`MAX_ENTRIES`] scores, highest first (ties keep the older entry on top).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HighScores {
    entries: Vec<ScoreEntry>,
}

impl HighScores {
    /// An empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// The rows, highest score first.
    pub fn entries(&self) -> &[ScoreEntry] {
        &self.entries
    }

    /// The best score in the table, or 0 when it is empty.
    pub fn best(&self) -> u32 {
        self.entries.first().map_or(0, |e| e.score)
    }

    /// True if `score` would earn a place in the table.
    pub fn qualifies(&self, score: u32) -> bool {
        score > 0
            && (self.entries.len() < MAX_ENTRIES
                || self.entries.last().is_some_and(|e| score > e.score))
    }

    /// Adds `name` with `score` if it qualifies; returns its 0-based rank, or `None` if it didn't.
    pub fn insert(&mut self, name: &str, score: u32) -> Result<Option<usize>, ScoreError> {
        validate_name(name)?;
        if !self.qualifies(score) {
            return Ok(None);
        }
        let rank = self
            .entries
            .iter()
            .position(|e| e.score < score)
            .unwrap_or(self.entries.len());
        self.entries.insert(
            rank,
            ScoreEntry {
                name: name.to_string(),
                score,
            },
        );
        self.entries.truncate(MAX_ENTRIES);
        Ok(Some(rank))
    }

    /// Reads the table from `path`; a missing file is an empty table, not an error.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ScoreError> {
        match fs::read_to_string(path) {
            Ok(text) => Self::try_from(text.as_str()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::new()),
            Err(err) => Err(err.into()),
        }
    }

    /// Writes the table to `path` in the `NAME SCORE` format.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), ScoreError> {
        fs::write(path, self.to_string())?;
        Ok(())
    }
}

/// Parses `NAME SCORE` lines (blank lines are skipped); keeps the best [`MAX_ENTRIES`].
impl TryFrom<&str> for HighScores {
    type Error = ScoreError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let mut entries = text
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
            .map(|(i, line)| parse_line(line).ok_or(ScoreError::Corrupt { line: i + 1 }))
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(|e| std::cmp::Reverse(e.score)); // stable: file order breaks ties
        entries.truncate(MAX_ENTRIES);
        Ok(Self { entries })
    }
}

impl fmt::Display for HighScores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.entries
            .iter()
            .try_for_each(|e| writeln!(f, "{} {}", e.name, e.score))
    }
}

fn parse_line(line: &str) -> Option<ScoreEntry> {
    let mut parts = line.split_whitespace();
    let (name, score, rest) = (parts.next()?, parts.next()?, parts.next());
    if rest.is_some() || validate_name(name).is_err() {
        return None;
    }
    Some(ScoreEntry {
        name: name.to_string(),
        score: score.parse().ok()?,
    })
}

fn validate_name(name: &str) -> Result<(), ScoreError> {
    if name.chars().count() > NAME_LEN {
        return Err(ScoreError::NameTooLong);
    }
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ScoreError::InvalidName(name.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(&str, u32)]) -> HighScores {
        let mut scores = HighScores::new();
        for &(name, score) in rows {
            scores.insert(name, score).unwrap();
        }
        scores
    }

    #[test]
    fn inserts_keep_the_highest_score_first() {
        let scores = table(&[("BOB", 50), ("ANN", 300), ("CAT", 120)]);
        let order: Vec<u32> = scores.entries().iter().map(|e| e.score).collect();
        assert_eq!(order, [300, 120, 50]);
        assert_eq!(scores.best(), 300);
    }

    #[test]
    fn a_tie_ranks_below_the_older_entry() {
        let mut scores = table(&[("OLD", 100)]);
        assert_eq!(scores.insert("NEW", 100).unwrap(), Some(1));
    }

    #[test]
    fn a_full_table_only_accepts_scores_above_the_last_row() {
        let rows: Vec<(String, u32)> = (1..=10).map(|i| (format!("P{i}"), i * 10)).collect();
        let mut scores = HighScores::new();
        for (name, score) in &rows {
            scores.insert(name, *score).unwrap();
        }
        assert!(!scores.qualifies(10));
        assert_eq!(scores.insert("LOW", 10).unwrap(), None);
        assert_eq!(scores.insert("TOP", 1000).unwrap(), Some(0));
        assert_eq!(scores.entries().len(), MAX_ENTRIES);
        assert_eq!(scores.entries().last().map(|e| e.score), Some(20));
    }

    #[test]
    fn zero_never_qualifies() {
        assert!(!HighScores::new().qualifies(0));
    }

    #[test]
    fn bad_names_are_rejected() {
        let mut scores = HighScores::new();
        assert!(matches!(
            scores.insert("ABCD", 10),
            Err(ScoreError::NameTooLong)
        ));
        assert!(matches!(
            scores.insert("A B", 10),
            Err(ScoreError::InvalidName(_))
        ));
        assert!(matches!(
            scores.insert("", 10),
            Err(ScoreError::InvalidName(_))
        ));
    }

    #[test]
    fn text_round_trips() {
        let scores = table(&[("ANN", 300), ("BOB", 50)]);
        assert_eq!(scores.to_string(), "ANN 300\nBOB 50\n");
        assert_eq!(
            HighScores::try_from(scores.to_string().as_str()).unwrap(),
            scores
        );
    }

    #[test]
    fn parsing_skips_blank_lines_and_sorts() {
        let scores = HighScores::try_from("BOB 50\n\nANN 300\n").unwrap();
        assert_eq!(scores.entries()[0].name, "ANN");
    }

    #[test]
    fn a_bad_line_is_reported_as_corrupt_with_its_number() {
        for (text, line) in [
            ("ANN 300\nBOB lots\n", 2),
            ("ANN\n", 1),
            ("ANN 1 2\n", 1),
            ("\nTOOLONG 5\n", 2),
        ] {
            assert!(
                matches!(HighScores::try_from(text), Err(ScoreError::Corrupt { line: l }) if l == line),
                "{text:?}"
            );
        }
    }

    #[test]
    fn errors_explain_themselves() {
        let err = ScoreError::Corrupt { line: 3 };
        assert_eq!(err.to_string(), "score file is corrupt at line 3");
        let io = ScoreError::from(io::Error::other("disk"));
        assert!(io.source().is_some());
    }

    #[test]
    fn a_missing_file_loads_as_an_empty_table_and_saving_round_trips() {
        let dir = std::env::temp_dir().join(format!("vectroids-score-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scores.txt");
        let _ = fs::remove_file(&path);

        assert_eq!(HighScores::load(&path).unwrap(), HighScores::new());
        let scores = table(&[("ANN", 300)]);
        scores.save(&path).unwrap();
        assert_eq!(HighScores::load(&path).unwrap(), scores);
        fs::remove_dir_all(&dir).unwrap();
    }
}
