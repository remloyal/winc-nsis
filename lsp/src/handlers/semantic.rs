//! Full-document semantic tokens for NSIS symbols.
//!
//! Winc supports LSP semantic tokens in addition to its limn grammars. NSIS
//! has no type system, so the useful semantic layer is the set of user
//! declared symbols: functions, macros/defines, variables, sections and
//! labels, together with their references in the same document.

use std::collections::HashSet;

use lsp_types::{
	Range, SemanticToken, SemanticTokens, SemanticTokensFullOptions, SemanticTokensLegend,
	SemanticTokensOptions, SemanticTokensParams, SemanticTokensServerCapabilities,
	SemanticTokenModifier, SemanticTokenType, WorkDoneProgressOptions,
};

use crate::symbols::{self, NsisSymbolKind, SymbolDef};
use crate::workspace::Workspace;

const FUNCTION: u32 = 0;
const MACRO: u32 = 1;
const VARIABLE: u32 = 2;
const NAMESPACE: u32 = 3;

pub fn server_capabilities() -> SemanticTokensServerCapabilities {
	SemanticTokensServerCapabilities::SemanticTokensOptions(SemanticTokensOptions {
		work_done_progress_options: WorkDoneProgressOptions::default(),
		legend: SemanticTokensLegend {
			token_types: vec![
				SemanticTokenType::FUNCTION,
				SemanticTokenType::MACRO,
				SemanticTokenType::VARIABLE,
				SemanticTokenType::NAMESPACE,
			],
			token_modifiers: vec![
				SemanticTokenModifier::DECLARATION,
				SemanticTokenModifier::DEFINITION,
			],
		},
		range: Some(false),
		full: Some(SemanticTokensFullOptions::Bool(true)),
	})
}

fn token_type(kind: NsisSymbolKind) -> u32 {
	match kind {
		NsisSymbolKind::Function => FUNCTION,
		NsisSymbolKind::Macro | NsisSymbolKind::Define => MACRO,
		NsisSymbolKind::Variable => VARIABLE,
		NsisSymbolKind::Section | NsisSymbolKind::Label => NAMESPACE,
	}
}

pub fn handle_semantic_tokens_full(
	workspace: &Workspace,
	params: SemanticTokensParams,
) -> Option<SemanticTokens> {
	let doc = workspace.document(&params.text_document.uri)?;
	let mut entries: Vec<(u32, u32, u32, u32)> = Vec::new();
	let mut seen: HashSet<(u32, u32, u32, u32)> = HashSet::new();
	collect_symbols(&doc.text, doc.index.roots(), &mut entries, &mut seen);
	entries.sort_by_key(|(line, start, _, _)| (*line, *start));

	let mut data = Vec::with_capacity(entries.len());
	let mut previous_line = 0;
	let mut previous_start = 0;
	for (line, start, length, token_type) in entries {
		let delta_line = line - previous_line;
		let delta_start = if delta_line == 0 {
			start.saturating_sub(previous_start)
		} else {
			start
		};
		data.push(SemanticToken {
			delta_line,
			delta_start,
			length,
			token_type,
			token_modifiers_bitset: 0,
		});
		previous_line = line;
		previous_start = start;
	}
	Some(SemanticTokens {
		result_id: None,
		data,
	})
}

fn collect_symbols(
	text: &str,
	symbols: &[SymbolDef],
	entries: &mut Vec<(u32, u32, u32, u32)>,
	seen: &mut HashSet<(u32, u32, u32, u32)>,
) {
	for symbol in symbols {
		let token_type = token_type(symbol.kind);
		push_range(&symbol.selection_range, token_type, entries, seen);
		for range in symbols::find_references(text, &symbol.name, symbol.kind) {
			push_range(&range, token_type, entries, seen);
		}
		collect_symbols(text, &symbol.children, entries, seen);
	}
}

fn push_range(
	range: &Range,
	token_type: u32,
	entries: &mut Vec<(u32, u32, u32, u32)>,
	seen: &mut HashSet<(u32, u32, u32, u32)>,
) {
	if range.start.line != range.end.line {
		return;
	}
	let length = range.end.character.saturating_sub(range.start.character);
	if length == 0 {
		return;
	}
	let entry = (range.start.line, range.start.character, length, token_type);
	if seen.insert(entry) {
		entries.push(entry);
	}
}

#[cfg(test)]
mod tests {
	use lsp_types::{SemanticTokensParams, TextDocumentIdentifier};

	use super::*;
	use crate::testing::{uri, workspace_with};

	#[test]
	fn semantic_tokens_cover_declarations_and_references() {
		let text = "Function Foo\n  Call Foo\nFunctionEnd\nVar myVar\nSection main\n  DetailPrint \"$myVar\"\nSectionEnd\n";
		let workspace = workspace_with(&[(crate::testing::A_URI, text)]);
		let params = SemanticTokensParams {
			text_document: TextDocumentIdentifier {
				uri: uri(crate::testing::A_URI),
			},
			work_done_progress_params: Default::default(),
			partial_result_params: Default::default(),
		};
		let tokens = handle_semantic_tokens_full(&workspace, params).unwrap();
		assert!(!tokens.data.is_empty());
		let mut line = 0;
		let mut start = 0;
		let mut decoded = Vec::new();
		for token in &tokens.data {
			line += token.delta_line;
			start = if token.delta_line == 0 {
				start + token.delta_start
			} else {
				token.delta_start
			};
			decoded.push((line, start, token.length, token.token_type));
		}
		// Declaration Foo line 0 and the call on line 1 share the function type.
		assert!(decoded.contains(&(0, 9, 3, FUNCTION)), "{decoded:?}");
		assert!(decoded.contains(&(1, 7, 3, FUNCTION)), "{decoded:?}");
		// Variable declaration and its use in the string.
		assert!(decoded.iter().any(|(_, _, _, t)| *t == VARIABLE));
		assert!(decoded.iter().any(|(_, _, _, t)| *t == NAMESPACE));
	}

	#[test]
	fn semantic_tokens_are_sorted_and_valid() {
		let text = "Var b\nVar a\nFunction F\nFunctionEnd\n";
		let workspace = workspace_with(&[(crate::testing::A_URI, text)]);
		let params = SemanticTokensParams {
			text_document: TextDocumentIdentifier {
				uri: uri(crate::testing::A_URI),
			},
			work_done_progress_params: Default::default(),
			partial_result_params: Default::default(),
		};
		let tokens = handle_semantic_tokens_full(&workspace, params).unwrap();
		assert!(!tokens.data.is_empty());
		let mut previous: Option<(u32, u32)> = None;
		let mut line = 0;
		let mut start = 0;
		for token in &tokens.data {
			assert!(token.length > 0);
			line += token.delta_line;
			start = if token.delta_line == 0 {
				start + token.delta_start
			} else {
				token.delta_start
			};
			let current = (line, start);
			if let Some(previous) = previous {
				assert!(previous <= current);
			}
			previous = Some(current);
		}
		assert!(line > 0);
	}
}
