//! Inlay hints for resolved `!include` paths.
//!
//! Winc shows inlay hints from language servers when `lsp.inlayHints` is on.
//! For an include path the hint shows where the include resolver found the
//! file, relative to the including script when possible.

use lsp_types::{
	InlayHint, InlayHintLabel, InlayHintParams, InlayHintTooltip, Position,
};

use crate::paths::uri_to_path;
use crate::workspace::Workspace;

pub fn handle_inlay_hints(
	workspace: &Workspace,
	params: InlayHintParams,
) -> Option<Vec<InlayHint>> {
	let uri = &params.text_document.uri;
	workspace.document(uri)?;

	let doc_path = uri_to_path(uri);
	let base = doc_path.as_deref().and_then(|p| p.parent());
	let mut hints = Vec::new();

	for link in workspace.include_links(uri) {
		let line = link.range.start.line;
		if line < params.range.start.line || line > params.range.end.line {
			continue;
		}
		let Some(target) = uri_to_path(&link.target) else {
			continue;
		};
		let display = base
			.and_then(|base| target.strip_prefix(base).ok())
			.map(|path| path.to_string_lossy().into_owned())
			.unwrap_or_else(|| target.to_string_lossy().into_owned());
		hints.push(InlayHint {
			position: Position::new(link.range.end.line, link.range.end.character),
			label: InlayHintLabel::String(format!("→ {display}")),
			kind: None,
			text_edits: None,
			tooltip: Some(InlayHintTooltip::String(format!(
				"解析到 {}",
				target.display()
			))),
			padding_left: Some(true),
			padding_right: None,
			data: None,
		});
	}

	Some(hints)
}

#[cfg(test)]
mod tests {
	use std::fs;
	use std::path::{Path, PathBuf};

	use lsp_types::{InlayHintLabel, InlayHintParams, Position, Range, TextDocumentIdentifier};

	use super::*;
	use crate::paths::path_to_uri;
	use crate::workspace::Workspace;

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!(
			"winc-nsis-inlay-{name}-{}-{}",
			std::process::id(),
			std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.unwrap()
				.as_nanos()
		));
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn write(path: &Path, content: &str) {
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent).unwrap();
		}
		fs::write(path, content).unwrap();
	}

	#[test]
	fn includes_show_relative_target_hint() {
		let root = temp_dir("include");
		let nsis = root.join("NSIS");
		let header = nsis.join("Include").join("Header.nsh");
		write(&header, "!define VALUE 1\n");
		let main = root.join("main.nsi");
		let text = "!include \"Header.nsh\"\nDetailPrint \"x\"\n";
		write(&main, text);
		let main_uri = path_to_uri(&main).unwrap();

		let mut workspace = Workspace::new();
		workspace.open(main_uri.clone(), text.to_string());
		workspace.refresh_includes(Some(&nsis), std::slice::from_ref(&root));

		let params = InlayHintParams {
			text_document: TextDocumentIdentifier { uri: main_uri },
			range: Range::new(Position::new(0, 0), Position::new(2, 0)),
			work_done_progress_params: Default::default(),
		};
		let hints = handle_inlay_hints(&workspace, params).unwrap();
		assert_eq!(hints.len(), 1);
		assert_eq!(hints[0].position.line, 0);
		match &hints[0].label {
			InlayHintLabel::String(label) => {
				let normalized = label.replace('\\', "/");
				assert!(normalized.contains("NSIS/Include/Header.nsh"), "{label}");
			}
			other => panic!("unexpected label: {other:?}"),
		}
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn hints_are_filtered_to_requested_lines() {
		let root = temp_dir("range");
		let nsis = root.join("NSIS");
		write(&nsis.join("Include").join("Header.nsh"), "!define VALUE 1\n");
		let main = root.join("main.nsi");
		let text = "!include \"Header.nsh\"\n!include \"Header.nsh\"\n";
		let main_uri = path_to_uri(&main).unwrap();

		let mut workspace = Workspace::new();
		workspace.open(main_uri.clone(), text.to_string());
		workspace.refresh_includes(Some(&nsis), std::slice::from_ref(&root));

		let params = InlayHintParams {
			text_document: TextDocumentIdentifier { uri: main_uri },
			range: Range::new(Position::new(1, 0), Position::new(1, 100)),
			work_done_progress_params: Default::default(),
		};
		let hints = handle_inlay_hints(&workspace, params).unwrap();
		assert_eq!(hints.len(), 1);
		assert_eq!(hints[0].position.line, 1);
		let _ = fs::remove_dir_all(&root);
	}
}
