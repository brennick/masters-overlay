//! Gets the leaderboard from the scores feed on masters.com.

use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const API_URL: &str = "https://www.masters.com/en_US/scores/feeds/2026/scores.json";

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
pub fn fetch() -> Result<Vec<Player>, String> {
    let body = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("MastersOverlay/1.0")
        .build()
        .and_then(|c| c.get(API_URL).send())
        .and_then(|r| r.text())
        .map_err(|e| format!("Fetch error: {e}"))?;
    parse(&body)
}

fn parse(body: &str) -> Result<Vec<Player>, String> {
    serde_json::from_str::<Feed>(body)
        .map(|feed| feed.data.player)
        .map_err(|e| format!("Could not read the scores feed: {e}"))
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
        let rows: Vec<_> = parse(FEED)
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
    fn rejects_anything_that_is_not_the_feed() {
        for body in ["", "<!DOCTYPE html>", "{}", r#"{"data": {}}"#] {
            assert!(parse(body).is_err(), "{body}");
        }
    }
}
