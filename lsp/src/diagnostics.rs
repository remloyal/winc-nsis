use std::path::Path;
use std::sync::LazyLock;

use lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range};
use regex::Regex;

static WARNING_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
	Regex::new(r"warning(?:\s+\d+)?:\s*(?<message>.*?) \((?<file>.*?):(?<line>\d+)\)").unwrap()
});

static ERROR_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
	Regex::new(
		r#"(?s)(?<message>.*?)\r?\n.*(?:E|e)rror in script:? "(?<file>.*?)" on line (?<line>\d+)"#,
	)
	.unwrap()
});

/// Only keep diagnostics for `file_path`: makensis also reports warnings and
/// errors from included headers, whose line numbers do not belong to this file.
pub fn parse_warnings(stdout: &str, file_path: &str) -> Vec<Diagnostic> {
	stdout
		.lines()
		.filter_map(|line| {
			let caps = WARNING_PATTERN.captures(line)?;
			if !same_file(&caps["file"], file_path) {
				return None;
			}
			Some(make_diagnostic(
				&caps["message"],
				caps["line"].parse::<u32>().unwrap_or(1).saturating_sub(1),
				DiagnosticSeverity::WARNING,
			))
		})
		.collect()
}

pub fn parse_error(stderr: &str, file_path: &str) -> Option<Diagnostic> {
	let caps = ERROR_PATTERN.captures(stderr)?;
	if !same_file(&caps["file"], file_path) {
		return None;
	}
	Some(make_diagnostic(
		caps["message"].trim(),
		caps["line"].parse::<u32>().unwrap_or(1).saturating_sub(1),
		DiagnosticSeverity::ERROR,
	))
}

fn same_file(reported: &str, expected: &str) -> bool {
	crate::paths::path_key(Path::new(reported)) == crate::paths::path_key(Path::new(expected))
}

fn make_diagnostic(message: &str, line: u32, severity: DiagnosticSeverity) -> Diagnostic {
	let pos = Position::new(line, 0);
	Diagnostic {
		range: Range::new(pos, pos),
		severity: Some(severity),
		source: Some("makensis".into()),
		message: message.to_string(),
		..Default::default()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_warning() {
		let stdout =
			"warning 6000: unknown variable/constant \"NOPE\" detected, ignoring (test.nsi:5)";
		let warnings = parse_warnings(stdout, "test.nsi");
		assert_eq!(warnings.len(), 1);
		assert_eq!(warnings[0].range.start.line, 4);
		assert_eq!(
			warnings[0].message,
			"unknown variable/constant \"NOPE\" detected, ignoring"
		);
	}

	#[test]
	fn parses_numbered_and_unnumbered_warnings() {
		let stdout = "warning: old style (test.nsi:1)\nwarning 6000: new style (test.nsi:2)";
		assert_eq!(parse_warnings(stdout, "test.nsi").len(), 2);
	}

	#[test]
	fn ignores_diagnostics_from_other_files() {
		let stdout = "warning 6000: from header (other.nsh:5)";
		assert!(parse_warnings(stdout, "test.nsi").is_empty());

		let stderr = "Invalid command: Bogus\nError in script \"other.nsh\" on line 10 -- aborting creation process";
		assert!(parse_error(stderr, "test.nsi").is_none());
	}

	#[test]
	fn parses_error() {
		let stderr = "Invalid command: Bogus\nError in script \"test.nsi\" on line 10 -- aborting creation process";
		let err = parse_error(stderr, "test.nsi").unwrap();
		assert_eq!(err.range.start.line, 9);
		assert_eq!(err.message, "Invalid command: Bogus");
	}

	#[test]
	fn no_error_on_empty() {
		assert!(parse_error("", "test.nsi").is_none());
	}

	#[test]
	fn no_warnings_on_empty() {
		assert!(parse_warnings("", "test.nsi").is_empty());
	}
}
