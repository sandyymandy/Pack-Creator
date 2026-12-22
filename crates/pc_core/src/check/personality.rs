//! A personality file: `{ "taste": { "calm": 2 }, "kinks": { "romantic": 2 }, "traits": { "possessive": 1.5 } }`. It leans how a girl's likes, kinks and traits are rolled.

use super::values::unknown_key;
use crate::diagnostics::Sink;
use crate::json_ast::Node;
use crate::reference::{nearest, Reference};

const KEYS: [&str; 3] = ["taste", "kinks", "traits"];

pub fn check(sink: &mut Sink, root: &Node, reference: &Reference) {
    let Some(members) = root.as_object() else {
        sink.error("wrong-type", format!("A personality file must be an object ({{ ... }}), not {}.", root.describe()), root.start, root.end);
        return;
    };

    for member in members {
        match member.key.as_str() {
            "taste" => leanings(sink, &member.value, "taste", &reference.taste_tags, "a taste tag"),
            "kinks" => leanings(sink, &member.value, "kinks", &reference.kinks, "a kink"),
            "traits" => odds(sink, &member.value, &reference.person_traits),
            _ => unknown_key(sink, member, KEYS, "a personality"),
        }
    }
}

/// An object of ids to leanings, -2 to 2 (a leaning outside that is cut back to it by the game).
fn leanings(sink: &mut Sink, node: &Node, what: &str, known: &[String], noun: &str) {
    let Some(entries) = node.as_object() else {
        sink.error("wrong-type", format!("\"{what}\" must be an object with one entry for each id, such as {{ \"{}\": 2 }}.", known.first().map(String::as_str).unwrap_or("calm")), node.start, node.end);
        return;
    };

    for entry in entries {
        if !known.is_empty() && !known.contains(&entry.key) {
            unknown_id(sink, &entry.key, known, noun, entry.key_start, entry.key_end);
        }

        match entry.value.as_f64() {
            Some(value) if value.fract() != 0.0 => sink.error("wrong-type", format!("The leaning for \"{}\" must be a whole number, -2 to 2.", entry.key), entry.value.start, entry.value.end),
            Some(value) if !(-2.0..=2.0).contains(&value) => sink.warn("out-of-range", format!("The leaning for \"{}\" is {value}: the game cuts it back to -2 to 2.", entry.key), entry.value.start, entry.value.end),
            Some(_) => {}
            None => sink.error("wrong-type", format!("The leaning for \"{}\" must be a number, -2 to 2.", entry.key), entry.value.start, entry.value.end),
        }
    }
}

/// An object of trait ids to odds: 1 is as usual, 2 twice as likely, 0 never.
fn odds(sink: &mut Sink, node: &Node, known: &[String]) {
    let Some(entries) = node.as_object() else {
        sink.error("wrong-type", "\"traits\" must be an object with one entry for each trait, such as { \"possessive\": 1.5 }.", node.start, node.end);
        return;
    };

    for entry in entries {
        if !known.is_empty() && !known.contains(&entry.key) {
            unknown_id(sink, &entry.key, known, "a trait", entry.key_start, entry.key_end);
        }

        match entry.value.as_f64() {
            Some(value) if value < 0.0 => sink.warn("out-of-range", format!("The odds for \"{}\" are {value}: the game raises them to 0, which means never.", entry.key), entry.value.start, entry.value.end),
            Some(_) => {}
            None => sink.error("wrong-type", format!("The odds for \"{}\" must be a number: 1 is as usual, 0 is never.", entry.key), entry.value.start, entry.value.end),
        }
    }
}

fn unknown_id(sink: &mut Sink, id: &str, known: &[String], noun: &str, start: usize, end: usize) {
    let fix = nearest(id, known.iter().map(String::as_str));
    let message = format!("\"{id}\" is not {noun}.{} The game has: {}.", fix.as_ref().map(|f| format!(" Did you mean \"{f}\"?")).unwrap_or_default(), known.join(", "));

    match fix {
        Some(fix) => sink.error_with_fix("unknown-id", message, start, end, format!("Change to \"{fix}\""), super::values::quoted(&fix)),
        None => sink.error("unknown-id", message, start, end),
    }
}

#[cfg(test)]
mod tests {
    use crate::check::{check_text, PackFacts};
    use crate::reference::Reference;

    fn codes(text: &str) -> Vec<String> {
        check_text("data/x/personalities/p.json", text, &Reference::builtin(), &PackFacts::default()).into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn a_good_personality_is_clean() {
        assert_eq!(codes(r#"{ "taste": { "calm": 2, "bold": -2 }, "kinks": { "romantic": 2 }, "traits": { "possessive": 1.5, "lazy": 0 } }"#), Vec::<String>::new());
        assert_eq!(codes("{}"), Vec::<String>::new());
    }

    #[test]
    fn each_mistake_is_found() {
        assert_eq!(codes(r#"{ "tastes": {} }"#), vec!["unknown-field"]);
        assert_eq!(codes(r#"{ "taste": { "calmm": 1 } }"#), vec!["unknown-id"]);
        assert_eq!(codes(r#"{ "kinks": { "romantic": 5 } }"#), vec!["out-of-range"]);
        assert_eq!(codes(r#"{ "kinks": { "romantic": 1.5 } }"#), vec!["wrong-type"]);
        assert_eq!(codes(r#"{ "traits": { "posessive": 1 } }"#), vec!["unknown-id"]);
        assert_eq!(codes(r#"{ "traits": { "lazy": -1 } }"#), vec!["out-of-range"]);
        assert_eq!(codes(r#"{ "kinks": [] }"#), vec!["wrong-type"]);
    }
}
