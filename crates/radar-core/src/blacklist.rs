//! 自定义黑名单: the user's own list, kept apart from 小本本's tags and from the blacklist contact group of the game.
//! A player gets here by hand (from a local battle's record) or by the automatic rule when a battle's roster is read:
//! his rating (`Player::score`) is below the level the user chose. It has its own file and lock, so importing,
//! dropping or merging 小本本's tags never changes it. The switch turns both the rule and the roster marks off; the
//! entries stay.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

pub const FILE: &str = "blacklist.json";
/// The most levels below can name: `rating::PR_CUTS.len()`.
pub const LEVELS: u8 = crate::rating::PR_CUTS.len() as u8;

/// Who put him on the list.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Manual,
    Auto,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    /// Unix seconds.
    pub at: u64,
    pub source: Source,
    /// His 评分 when the automatic rule added him; None for one added by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Blacklist {
    /// Off: no automatic adds and no marks on the roster; the entries stay.
    pub enabled: bool,
    /// Auto-blacklist players whose rating is under the floor of level `below` (`1..=7`): 2 means under
    /// `PR_CUTS[1]` (1100, the start of 平均水平). 0: no automatic adds.
    pub below: u8,
    pub people: BTreeMap<String, Entry>,
}

impl Default for Blacklist {
    fn default() -> Self {
        Self { enabled: false, below: 2, people: BTreeMap::new() }
    }
}

impl Blacklist {
    /// None of it there yet: no entries, off. One that cannot be read is an error, so that nothing writes over it.
    pub fn read(dir: &Path) -> std::io::Result<Blacklist> {
        match std::fs::read(dir.join(FILE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Blacklist::default()),
            read => Blacklist::parse(&read?),
        }
    }

    /// Held across a read, change and write of `blacklist.json` (the window, an import): changes take turns.
    pub fn lock(dir: &Path) -> std::io::Result<std::fs::File> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("blacklist.lock");
        if !crate::own::absent(&path) && !crate::own::file(&path) {
            return Err(std::io::Error::new(ErrorKind::InvalidInput, format!("{} 不是普通文件", path.display())));
        }
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path)?;
        file.lock()?;
        Ok(file)
    }

    pub fn parse(bytes: &[u8]) -> std::io::Result<Blacklist> {
        let mut list: Blacklist = serde_json::from_slice(bytes).map_err(|e| std::io::Error::new(ErrorKind::InvalidData, e))?;
        list.below = list.below.min(LEVELS);
        Ok(list)
    }

    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        crate::cache::replace(&dir.join(FILE), serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)
    }

    /// The lowest rating at which a player is no longer put on by the automatic rule. None when it is off
    /// (`below == 0`) or names no level.
    pub fn threshold(&self) -> Option<f64> {
        self.below.checked_sub(1).and_then(|i| crate::rating::PR_CUTS.get(usize::from(i))).copied()
    }

    pub fn get(&self, account: &str) -> Option<&Entry> {
        self.people.get(account)
    }

    /// On the list and switched on: what the roster marks.
    pub fn active(&self, account: &str) -> bool {
        self.enabled && self.people.contains_key(account)
    }

    /// Everyone listed, the last added first.
    pub fn recent(&self) -> Vec<(&str, &Entry)> {
        let mut all: Vec<_> = self.people.iter().map(|(a, e)| (a.as_str(), e)).collect();
        all.sort_by(|a, b| b.1.at.cmp(&a.1.at).then(a.0.cmp(b.0)));
        all
    }

    /// Puts someone on by hand (or the automatic rule). Existing entries stay as they are: a manual add never
    /// rewrites an automatic one, and the rule never overwrites what the user did. Bots and invalid ids are not
    /// listed. Returns whether someone new came in.
    pub fn add(&mut self, account: &str, name: &str, source: Source, rating: Option<f64>, now: u64) -> bool {
        if !valid(account) || self.people.contains_key(account) {
            return false;
        }
        let rating = rating.filter(|r| r.is_finite()).filter(|_| source == Source::Auto);
        self.people.insert(account.to_string(), Entry { name: name.to_string(), at: now, source, rating });
        true
    }

    pub fn remove(&mut self, account: &str) -> bool {
        self.people.remove(account).is_some()
    }

    /// The automatic rule: when switched on, adds every candidate rated strictly under `below`'s floor that is not
    /// already on the list. Candidates are `(account, name, rating)`; one without a rating (hidden, not found, not
    /// read yet) is left alone. Returns the accounts it added.
    pub fn auto(&mut self, candidates: &[(String, String, Option<f64>)], now: u64) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let Some(cut) = self.threshold() else { return Vec::new() };
        let mut added = Vec::new();
        for (account, name, rating) in candidates {
            let Some(rating) = rating.filter(|r| r.is_finite()) else { continue };
            if rating >= cut || self.people.contains_key(account) {
                continue;
            }
            if self.add(account, name, Source::Auto, Some(rating), now) {
                added.push(account.clone());
            }
        }
        added
    }

    /// A backup's list comes in: entries that are not here are added whole, an empty name here is filled from the
    /// backup's. The switch and level are this machine's. Returns how many people changed.
    pub fn merge(&mut self, theirs: Blacklist) -> usize {
        let mut changed = 0;
        for (account, their) in theirs.people {
            match self.people.get_mut(&account) {
                None => {
                    self.people.insert(account, their);
                    changed += 1;
                }
                Some(mine) if mine.name.is_empty() && !their.name.is_empty() => {
                    mine.name = their.name;
                    changed += 1;
                }
                Some(_) => {}
            }
        }
        changed
    }
}

/// A real player's account id: a positive number. Game bots and the placeholder rows are never listed.
fn valid(account: &str) -> bool {
    account.parse::<u64>().is_ok_and(|n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidates(rows: &[(&str, &str, Option<f64>)]) -> Vec<(String, String, Option<f64>)> {
        rows.iter().map(|(a, n, r)| (a.to_string(), n.to_string(), *r)).collect()
    }

    #[test]
    fn off_by_default_and_the_level_decides_who_is_under_it() {
        let mut n = Blacklist::default();
        assert!(!n.enabled);
        assert_eq!((n.below, n.threshold()), (2, Some(1100.0)));
        assert!(n.auto(&candidates(&[("1", "a", Some(900.0))]), 10).is_empty(), "off: nothing");
        n.enabled = true;
        let added = n.auto(&candidates(&[("1", "a", Some(1099.9)), ("2", "b", Some(1100.0)), ("3", "c", None), ("4", "d", Some(2000.0))]), 10);
        assert_eq!(added, ["1"]);
        let e = n.get("1").unwrap();
        assert_eq!((e.name.as_str(), e.source, e.rating, e.at), ("a", Source::Auto, Some(1099.9), 10));
        assert!(!n.auto(&candidates(&[("1", "a", Some(100.0))]), 11).contains(&"1".to_string()), "already listed");
        // a lower level takes everyone under its floor; 0 (or beyond the cuts) takes nobody
        n.below = 7;
        assert_eq!(n.auto(&candidates(&[("2", "b", Some(1100.0)), ("5", "e", Some(2449.0)), ("6", "f", Some(2450.0))]), 12), ["2", "5"]);
        n.below = 0;
        assert_eq!(n.threshold(), None);
        assert!(n.auto(&candidates(&[("7", "g", Some(1.0))]), 13).is_empty());
        n.below = 200;
        assert_eq!(Blacklist::parse(&serde_json::to_vec(&n).unwrap()).unwrap().below, LEVELS, "a hand-edited level is clamped");
    }

    #[test]
    fn adding_by_hand_never_rewrites_the_rule_and_the_rule_leaves_manual_entries_alone() {
        let mut n = Blacklist { enabled: true, ..Blacklist::default() };
        assert!(n.add("1", "a", Source::Manual, Some(90.0), 10));
        assert!(!n.add("1", "changed", Source::Auto, Some(20.0), 20), "already listed");
        let e = n.get("1").unwrap();
        assert_eq!((e.name.as_str(), e.source, e.rating, e.at), ("a", Source::Manual, None, 10));
        // a player the rule adds keeps his rating; a manual add has none
        n.below = 3;
        assert_eq!(n.auto(&candidates(&[("2", "b", Some(1200.0))]), 20), ["2"]);
        assert_eq!((n.get("2").unwrap().source, n.get("2").unwrap().rating), (Source::Auto, Some(1200.0)));
        assert!(!n.add("0", "bot", Source::Manual, None, 1) && !n.add("-4", "bot", Source::Manual, None, 1) && !n.add("x", "bot", Source::Manual, None, 1));
        assert!(n.remove("2") && !n.remove("2"));
        assert_eq!(n.recent().iter().map(|r| r.0).collect::<Vec<_>>(), ["1"]);
    }

    #[test]
    fn a_file_round_trips_and_a_bad_one_is_an_error() {
        let dir = std::env::temp_dir().join(format!("potato-radar-blacklist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Blacklist::read(&dir).unwrap(), Blacklist::default());
        let mut n = Blacklist { enabled: true, below: 4, ..Blacklist::default() };
        n.add("1", "a", Source::Manual, None, 10);
        n.add("2", "b", Source::Auto, Some(900.0), 20);
        n.write(&dir).unwrap();
        assert_eq!(Blacklist::read(&dir).unwrap(), n);
        // a file from before some field came in: the defaults fill it
        std::fs::write(dir.join(FILE), r#"{"people":{"1":{"name":"a","tags":[]}}}"#).unwrap();
        let old = Blacklist::read(&dir).unwrap();
        assert_eq!((old.enabled, old.below, old.get("1").unwrap().source), (false, 2, Source::Manual));
        std::fs::write(dir.join(FILE), "{ half").unwrap();
        assert_eq!(Blacklist::read(&dir).unwrap_err().kind(), ErrorKind::InvalidData);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backup_brings_missing_people_and_keeps_this_machines_switch() {
        let mut mine = Blacklist { enabled: true, below: 3, ..Blacklist::default() };
        mine.add("1", "a", Source::Manual, None, 10);
        let mut theirs = Blacklist { enabled: false, below: 7, ..Blacklist::default() };
        theirs.add("1", "other", Source::Auto, Some(10.0), 20);
        theirs.add("2", "b", Source::Auto, Some(900.0), 20);
        assert_eq!(mine.merge(theirs.clone()), 1);
        assert_eq!((mine.enabled, mine.below), (true, 3), "settings are this machine's");
        assert_eq!((mine.get("1").unwrap().name.as_str(), mine.get("1").unwrap().source), ("a", Source::Manual));
        assert_eq!((mine.get("2").unwrap().name.as_str(), mine.get("2").unwrap().rating), ("b", Some(900.0)));
        assert_eq!(mine.merge(theirs), 0);
    }

    #[test]
    fn active_needs_both_the_switch_and_a_listed_account() {
        let mut n = Blacklist { enabled: true, ..Blacklist::default() };
        n.add("1", "a", Source::Manual, None, 1);
        assert!(n.active("1") && !n.active("2"));
        n.enabled = false;
        assert!(!n.active("1") && n.get("1").is_some(), "switching off keeps the list");
    }

    #[cfg(windows)]
    #[test]
    fn lock_refuses_junction_at_blacklist_lock() {
        let dir = std::env::temp_dir().join(format!("potato-radar-blacklist-lock-junc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (outside, data) = (dir.join("outside"), dir.join("data"));
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        crate::own::junction(&data.join("blacklist.lock"), &outside).unwrap();
        assert_eq!(Blacklist::lock(&data).unwrap_err().kind(), ErrorKind::InvalidInput);
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
