//! Problems the person has chosen to ignore: a problem that is a fact of the pack and not a mistake (two girls who share a skeleton and differ a little, a clip kept on purpose). A
//! rule names the kind of problem (its code), and optionally one file and one message, so a single problem, a kind of problem in one file, or a kind everywhere can be set aside.
//! The rules are kept in the project's own folder (`.packcreator/ignored.json`) and everything that reports problems leaves the ignored ones out.

use crate::diagnostics::Diagnostic;
use crate::error::{Error, Result};
use crate::project::META_DIR;
use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "ignored.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    /// The kind of problem (`clip-name`).
    pub code: String,
    /// Only in this file (relative to the pack), or in every file.
    #[serde(default)]
    pub file: Option<String>,
    /// Only this message, or every message of the kind.
    #[serde(default)]
    pub message: Option<String>,
}

impl Rule {
    pub fn matches(&self, d: &Diagnostic) -> bool {
        self.code == d.code && self.file.as_ref().map_or(true, |f| *f == d.file) && self.message.as_ref().map_or(true, |m| *m == d.message)
    }
}

pub fn load(root: &Path) -> Vec<Rule> {
    std::fs::read_to_string(root.join(META_DIR).join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(root: &Path, rules: &[Rule]) -> Result<()> {
    let dir = root.join(META_DIR);

    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;

    let path = dir.join(FILE);

    std::fs::write(&path, serde_json::to_string_pretty(rules).unwrap_or_default() + "\n").map_err(|e| Error::io(&path, e))
}

/// Starts ignoring a problem (nothing is added twice).
pub fn add(root: &Path, rule: Rule) -> Result<()> {
    let mut rules = load(root);

    if !rules.contains(&rule) {
        rules.push(rule);
        save(root, &rules)?;
    }

    Ok(())
}

/// Stops ignoring the rule at this place in the list.
pub fn remove(root: &Path, index: usize) -> Result<()> {
    let mut rules = load(root);

    if index < rules.len() {
        rules.remove(index);
        save(root, &rules)?;
    }

    Ok(())
}

/// The problems without the ignored ones.
pub fn filter(root: &Path, problems: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let rules = load(root);

    if rules.is_empty() {
        return problems;
    }

    problems.into_iter().filter(|d| !rules.iter().any(|r| r.matches(d))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::{file_level, Severity};

    #[test]
    fn ignored_problems_are_left_out_until_the_rule_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let one = file_level(Severity::Warning, "clip-name", "a", "x/one.json");
        let two = file_level(Severity::Warning, "clip-name", "b", "x/two.json");
        let other = file_level(Severity::Error, "syntax", "a", "x/one.json");
        let all = || vec![one.clone(), two.clone(), other.clone()];

        assert_eq!(filter(dir.path(), all()).len(), 3);

        /* One problem. */
        add(dir.path(), Rule { code: "clip-name".into(), file: Some("x/one.json".into()), message: Some("a".into()) }).unwrap();
        add(dir.path(), Rule { code: "clip-name".into(), file: Some("x/one.json".into()), message: Some("a".into()) }).unwrap();
        assert_eq!(load(dir.path()).len(), 1);
        assert_eq!(filter(dir.path(), all()).iter().map(|d| d.file.as_str()).collect::<Vec<_>>(), vec!["x/two.json", "x/one.json"]);

        /* A kind everywhere. */
        add(dir.path(), Rule { code: "clip-name".into(), file: None, message: None }).unwrap();
        assert_eq!(filter(dir.path(), all()).len(), 1);

        remove(dir.path(), 1).unwrap();
        remove(dir.path(), 0).unwrap();
        assert_eq!(filter(dir.path(), all()).len(), 3);
    }
}
