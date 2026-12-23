//! Gets the leaderboard from the scores feed on masters.com.

use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// This year, or up to a day off around New Year, when there is no golf to show.
pub fn current_year() -> u64 {
    year_of(SystemTime::now())
}

fn year_of(time: SystemTime) -> u64 {
    const AVERAGE_YEAR_SECS: u64 = 31_556_952;
    let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    1970 + since_1970.as_secs() / AVERAGE_YEAR_SECS
}

#[derive(Deserialize)]
struct Feed {
    data: FeedData,
}

#[derive(Deserialize)]
struct FeedData {
    player: Vec<Player>,
}

/// One row of the leaderboard. The feed has many more fields than these.
#[derive(Clone, Deserialize)]
pub struct Player {
    pos: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    display_name: Option<String>,
    display_name2: Option<String>,
    topar: Option<Value>,
    today: Option<Value>,
    thru: Option<Value>,
}

impl Player {
    pub fn pos(&self) -> String {
        self.pos.clone().unwrap_or_else(|| "-".into())
    }

    pub fn name(&self) -> String {
        for name in [&self.display_name2, &self.display_name] {
            if let Some(name) = name.as_ref().filter(|n| !n.is_empty()) {
                return name.clone();
            }
        }
        let first = self.first_name.as_deref().unwrap_or("");
        let last = self.last_name.as_deref().unwrap_or("Unknown");
        match first.chars().next() {
            Some(initial) => format!("{initial} {last}"),
            None => last.to_string(),
        }
    }

    pub fn to_par(&self) -> String {
        text(&self.topar)
    }

    pub fn today(&self) -> String {
        text(&self.today)
    }

    pub fn thru(&self) -> String {
        text(&self.thru)
    }
}

fn text(value: &Option<Value>) -> String {
    match value {
        None => "-".into(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// Downloads the leaderboard. The error is a message to show in the window.
pub fn fetch(year: u64) -> Result<Vec<Player>, String> {
    let url = format!("https://www.masters.com/en_US/scores/feeds/{year}/scores.json");
    let (status, body) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("MastersOverlay/1.0")
        .build()
        .and_then(|c| c.get(url).send())
        .and_then(|r| Ok((r.status(), r.text()?)))
        .map_err(|_| "Can't reach masters.com.\nTrying again every minute.")?;
    read_response(year, status, &body)
}

fn read_response(year: u64, status: StatusCode, body: &str) -> Result<Vec<Player>, String> {
    // A year with no feed, such as next year's before it is set up, answers 404.
    let no_scores = || {
        Err(format!(
            "No {year} scores on masters.com.\nThe tournament is in early April."
        ))
    };
    if status == StatusCode::NOT_FOUND {
        return no_scores();
    }
    if !status.is_success() {
        return Err(format!(
            "masters.com answered with an error ({}).\nTrying again every minute.",
            status.as_u16()
        ));
    }
    match serde_json::from_str::<Feed>(body) {
        Ok(feed) if feed.data.player.is_empty() => no_scores(),
        Ok(feed) => Ok(feed.data.player),
        Err(_) => Err("The scores feed has changed and\nthis version can't read it.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The shape of the real feed, with made-up players and most fields left out.
    const FEED: &str = r#"{
        "fileEpoch": "1776034947",
        "data": {
            "currentRound": "0001",
            "player": [
                {"id": "1", "display_name": "WHITFIELD", "display_name2": "Whitfield",
                 "first_name": "Owen", "last_name": "Whitfield", "pos": "1", "status": "F",
                 "topar": "-9", "today": "-4", "thru": "F", "round1": {"total": 67}},
                {"id": "2", "display_name": "LINDQVIST, A.", "display_name2": "Lindqvist, A.",
                 "first_name": "Åsa", "last_name": "Lindqvist", "pos": "T2", "status": "A",
                 "topar": "E", "today": "+2", "thru": "14"},
                {"id": "3", "display_name": "MARSH", "display_name2": "Marsh",
                 "first_name": "Theo", "last_name": "Marsh", "pos": "", "status": "C",
                 "topar": "+7", "today": "", "thru": ""}
            ]
        }
    }"#;

    fn player(json: &str) -> Player {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn reads_the_table_from_the_feed() {
        let rows: Vec<_> = read_response(2026, StatusCode::OK, FEED)
            .unwrap()
            .iter()
            .map(|p| [p.pos(), p.name(), p.to_par(), p.today(), p.thru()])
            .collect();
        assert_eq!(
            rows,
            [
                ["1", "Whitfield", "-9", "-4", "F"],
                ["T2", "Lindqvist, A.", "E", "+2", "14"],
                ["", "Marsh", "+7", "", ""],
            ]
        );
    }

    #[test]
    fn accepts_numbers_and_missing_scores() {
        let p = player(r#"{"topar": -3, "today": 0}"#);
        assert_eq!([p.to_par(), p.today(), p.thru()], ["-3", "0", "-"]);
        assert_eq!([p.pos(), p.name()], ["-", "Unknown"]);
    }

    #[test]
    fn builds_a_name_when_the_feed_has_no_display_name() {
        let name = |json| player(json).name();
        assert_eq!(
            name(r#"{"first_name": "Åsa", "last_name": "Lind"}"#),
            "Å Lind"
        );
        assert_eq!(name(r#"{"first_name": "", "last_name": "Lind"}"#), "Lind");
        assert_eq!(name(r#"{"display_name": "LIND"}"#), "LIND");
    }

    #[test]
    fn explains_why_there_are_no_scores() {
        let message = |status, body| {
            read_response(2027, StatusCode::from_u16(status).unwrap(), body)
                .err()
                .unwrap()
        };
        let empty = r#"{"data": {"player": []}}"#;
        assert!(message(404, "<!DOCTYPE html>").starts_with("No 2027 scores"));
        assert!(message(200, empty).starts_with("No 2027 scores"));
        assert!(message(503, "").contains("503"));
        for body in ["", "<!DOCTYPE html>", "{}", r#"{"data": {}}"#] {
            assert!(message(200, body).contains("has changed"), "{body}");
        }
    }

    #[test]
    fn works_out_the_year() {
        let year = |secs| year_of(UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(year(0), 1970);
        assert_eq!(year(1_775_692_800), 2026); // 9 April 2026
        assert_eq!(year(1_807_142_400), 2027); // 8 April 2027
        assert_eq!(year(1_838_592_000), 2028); // 6 April 2028
    }
}
