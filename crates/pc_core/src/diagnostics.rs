//! What the checks report: a problem, where it is, and when there is an obvious repair, the repair.

use crate::json_ast::LineIndex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// A repair the editor can offer: replace the problem's range with `replacement`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuickFix {
    pub title: String,
    pub replacement: String,
    /// The repair is certain (a length worked out from the file it describes, a capital letter that must be lower case): "fix all" applies it without asking. A guess (the nearest of
    /// several words) or a change that has to be made in another file too is not safe, and is only applied when the person picks it.
    #[serde(default)]
    pub safe: bool,
}

impl QuickFix {
    /// A repair offered to the person, never applied by "fix all".
    pub fn new(title: impl Into<String>, replacement: String) -> Self {
        QuickFix { title: title.into(), replacement, safe: false }
    }

    /// A certain repair, applied by "fix all".
    pub fn safe(title: impl Into<String>, replacement: String) -> Self {
        QuickFix { title: title.into(), replacement, safe: true }
    }
}

/// A repair that is not a change of the text: the name of what the program does (`stamp-skeleton-id`) for the file the problem is in, and what the button says.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FixAction {
    pub id: String,
    pub title: String,
    /// "Fix all" makes it. A repair that deletes something, or that the person may not want, is only made when picked.
    #[serde(default)]
    pub bulk: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// A short stable name for the kind of problem (`unknown-field`), for filtering and for tests.
    pub code: String,
    pub message: String,
    /// The file, relative to the pack root with `/`.
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
    pub fix: Option<QuickFix>,
    /// A repair that changes a whole file (a skeleton id written into a model) rather than a range of its text.
    #[serde(default)]
    pub action: Option<FixAction>,
    /// A short plain name for the kind of problem ("Unknown setting"), and what to do about it. Filled in once the problems are collected (`explain::fill`).
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub help: Option<String>,
}

/// Collects the problems of one file.
pub struct Sink<'a> {
    file: &'a str,
    index: LineIndex<'a>,
    pub items: Vec<Diagnostic>,
}

impl<'a> Sink<'a> {
    pub fn new(file: &'a str, text: &'a str) -> Self {
        Sink { file, index: LineIndex::new(text), items: Vec::new() }
    }

    pub fn report(&mut self, severity: Severity, code: &str, message: impl Into<String>, start: usize, end: usize, fix: Option<QuickFix>) {
        let (line, column) = self.index.position(start);
        let (end_line, end_column) = self.index.position(end.max(start));

        self.items.push(Diagnostic {
            severity,
            code: code.to_string(),
            message: message.into(),
            file: self.file.to_string(),
            line,
            column,
            end_line,
            end_column: if end_line == line && end_column == column { end_column + 1 } else { end_column },
            fix,
            action: None,
            title: String::new(),
            help: None,
        });
    }

    pub fn error(&mut self, code: &str, message: impl Into<String>, start: usize, end: usize) {
        self.report(Severity::Error, code, message, start, end, None);
    }

    pub fn warn(&mut self, code: &str, message: impl Into<String>, start: usize, end: usize) {
        self.report(Severity::Warning, code, message, start, end, None);
    }

    pub fn info(&mut self, code: &str, message: impl Into<String>, start: usize, end: usize) {
        self.report(Severity::Info, code, message, start, end, None);
    }

    /// A warning with a repair: the range is replaced by `replacement`.
    pub fn warn_with_fix(&mut self, code: &str, message: impl Into<String>, start: usize, end: usize, title: impl Into<String>, replacement: String) {
        self.report(Severity::Warning, code, message, start, end, Some(QuickFix::new(title, replacement)));
    }

    /// A problem with a certain repair, which "fix all" applies: the range is replaced by `replacement`.
    pub fn report_safe_fix(&mut self, severity: Severity, code: &str, message: impl Into<String>, start: usize, end: usize, title: impl Into<String>, replacement: String) {
        self.report(severity, code, message, start, end, Some(QuickFix::safe(title, replacement)));
    }

    /// An error with a repair: the range is replaced by `replacement` (written as it appears in the file, quotes included).
    pub fn error_with_fix(&mut self, code: &str, message: impl Into<String>, start: usize, end: usize, title: impl Into<String>, replacement: String) {
        self.report(Severity::Error, code, message, start, end, Some(QuickFix::new(title, replacement)));
    }
}

/// A file-level problem with a repair the program can make for the whole file.
pub fn file_level_fixed(severity: Severity, code: &str, message: impl Into<String>, file: &str, action: &str, title: &str) -> Diagnostic {
    let mut diagnostic = file_level(severity, code, message, file);

    diagnostic.action = Some(FixAction { id: action.to_string(), title: title.to_string(), bulk: true });
    diagnostic
}

/// A file-level problem with a repair that is only made when the person picks it (it deletes something, or changes who may play), never by "fix all".
pub fn file_level_offered(severity: Severity, code: &str, message: impl Into<String>, file: &str, action: &str, title: &str) -> Diagnostic {
    let mut diagnostic = file_level(severity, code, message, file);

    diagnostic.action = Some(FixAction { id: action.to_string(), title: title.to_string(), bulk: false });
    diagnostic
}

/// A problem that belongs to a whole file or to the pack, with no place in a text (a missing file).
pub fn file_level(severity: Severity, code: &str, message: impl Into<String>, file: &str) -> Diagnostic {
    Diagnostic { severity, code: code.to_string(), message: message.into(), file: file.to_string(), line: 1, column: 1, end_line: 1, end_column: 2, fix: None, action: None, title: String::new(), help: None }
}
