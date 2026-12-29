//! Reading `!include` directives and loading the included NSIS headers.
//!
//! Upstream nsis-lsp only knows the documents the editor opened. NSIS projects
//! keep their macros and defines in headers under `NSIS\Include` and
//! `NSIS\Contrib`; this module follows `!include` recursively so those headers
//! can participate in go-to-definition and find-references, and records where
//! each include path sits so Go to Definition can open the referenced file.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use lsp_types::{Position, Range, Uri};

use crate::context::CodeScan;
use crate::paths::{path_key, path_to_uri, uri_to_path};
use crate::position::byte_to_utf16_offset;

const MAX_INCLUDE_DEPTH: usize = 32;
const MAX_INCLUDED_FILES: usize = 1024;
const MAX_INCLUDE_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// A resolved `!include` directive in a document.
#[derive(Debug, Clone)]
pub struct IncludeLink {
	/// Range from the start of `!include` through the end of the path token
	/// (including quotes). A cursor anywhere inside it jumps to the file.
	pub range: Range,
	pub target: Uri,
}

/// Everything learned from scanning the open documents and their include tree.
#[derive(Debug, Default)]
pub struct Closure {
	/// Synthetic documents (included files not open in the editor): URI text -> content.
	pub docs: HashMap<String, String>,
	/// Per document URI, the resolved `!include` directives.
	pub links: HashMap<String, Vec<IncludeLink>>,
	/// Per document URI, the URIs of directly included documents in order.
	pub edges: HashMap<String, Vec<String>>,
}

/// Follow `!include` directives starting from every client document.
pub fn scan_client_documents(
	client_docs: &[(Uri, String)],
	nsis_dir: Option<&Path>,
	roots: &[PathBuf],
) -> Closure {
	let mut client_by_key: HashMap<String, (Uri, String)> = HashMap::new();
	for (uri, text) in client_docs {
		if let Some(path) = uri_to_path(uri) {
			client_by_key.insert(path_key(&path), (uri.clone(), text.clone()));
		}
	}
	let nsis_dir = nsis_dir.map(|p| strip_verbatim(p));
	let mut scanner = Scanner {
		client_by_key,
		nsis_dir,
		roots: roots.iter().map(|p| strip_verbatim(p)).collect(),
		out: Closure::default(),
	};

	let mut sorted: Vec<&(Uri, String)> = client_docs.iter().collect();
	sorted.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
	for (uri, text) in sorted {
		let path = uri_to_path(uri);
		let mut state = RootState::default();
		scanner.scan_document(uri, path.as_deref(), text, 0, &mut state);
	}
	scanner.out
}

#[derive(Default)]
struct RootState {
	defines: HashMap<String, String>,
	include_dirs: Vec<PathBuf>,
	visiting: HashSet<String>,
	visited: HashSet<String>,
}

struct Scanner {
	client_by_key: HashMap<String, (Uri, String)>,
	nsis_dir: Option<PathBuf>,
	roots: Vec<PathBuf>,
	out: Closure,
}

impl Scanner {
	fn scan_document(
		&mut self,
		uri: &Uri,
		path: Option<&Path>,
		text: &str,
		depth: usize,
		state: &mut RootState,
	) {
		if depth > MAX_INCLUDE_DEPTH {
			return;
		}
		let doc_key = path
			.map(path_key)
			.unwrap_or_else(|| format!("uri:{}", uri.as_str()));
		if state.visiting.contains(&doc_key) || state.visited.contains(&doc_key) {
			return;
		}
		if self.out.docs.len() >= MAX_INCLUDED_FILES {
			return;
		}
		state.visited.insert(doc_key.clone());
		state.visiting.insert(doc_key.clone());

		let uri_str = uri.as_str().to_string();
		let path_buf = path.map(|p| strip_verbatim(p));
		let file_dir = path_buf.as_deref().and_then(|p| p.parent()).map(Path::to_path_buf);
		let mut links: Vec<IncludeLink> = Vec::new();
		let mut edge_list: Vec<String> = Vec::new();
		let mut edge_seen: HashSet<String> = HashSet::new();

		let mut code_scan = CodeScan::new();
		for (index, line) in text.lines().enumerate() {
			let line_no = index as u32;
			let code = code_scan.code_of(line);
			let Some((keyword, keyword_start)) = directive_at(&code) else {
				continue;
			};
			match keyword {
				Keyword::Include => {
					let Some(token) = parse_path_token(&code, keyword_start + 8, true) else {
						continue;
					};
					let range = Range::new(
						position_of(line_no, line, keyword_start),
						position_of(line_no, line, token.end),
					);
					let expanded = self.expand_defines(
						&token.content,
						state,
						file_dir.as_deref(),
						path_buf.as_deref(),
					);
					let Some(target) = self.resolve_include_path(
						&expanded,
						file_dir.as_deref(),
						state,
					) else {
						continue;
					};
					let key = path_key(&target);
					let target_uri = if let Some((client_uri, _)) = self.client_by_key.get(&key) {
						client_uri.clone()
					} else {
						let Some(uri) = path_to_uri(&target) else {
							continue;
						};
						uri
					};
					let target_uri_str = target_uri.as_str().to_string();

					links.push(IncludeLink {
						range,
						target: target_uri.clone(),
					});
					if edge_seen.insert(target_uri_str.clone()) {
						edge_list.push(target_uri_str.clone());
					}

					if depth >= MAX_INCLUDE_DEPTH
						|| state.visiting.contains(&key)
						|| state.visited.contains(&key)
					{
						continue;
					}
					if let Some((client_uri, client_text)) = self.client_by_key.get(&key).cloned() {
						self.scan_document(
							&client_uri,
							Some(&target),
							&client_text,
							depth + 1,
							state,
						);
					} else if let Some(existing) = self.out.docs.get(&target_uri_str).cloned() {
						self.scan_document(
							&target_uri,
							Some(&target),
							&existing,
							depth + 1,
							state,
						);
					} else if let Some(content) = read_script(&target) {
						self.out.docs.insert(target_uri_str.clone(), content.clone());
						self.scan_document(
							&target_uri,
							Some(&target),
							&content,
							depth + 1,
							state,
						);
					}
				}
				Keyword::Define => {
					if let Some(def) = parse_define(&code, keyword_start + 7) {
						let key = def.name.to_ascii_lowercase();
						if !(def.ifndef && state.defines.contains_key(&key)) {
							state.defines.insert(key, def.value);
						}
					}
				}
				Keyword::Undef => {
					if let Some(token) = next_token(&code, keyword_start + 6) {
						let name = code[token.0..token.1].to_ascii_lowercase();
						state.defines.remove(&name);
					}
				}
				Keyword::AddIncludeDir => {
					let Some(token) = parse_path_token(&code, keyword_start + 14, false) else {
						continue;
					};
					let expanded = self.expand_defines(
						&token.content,
						state,
						file_dir.as_deref(),
						path_buf.as_deref(),
					);
					if let Some(dir) = self.resolve_directory(
						&expanded,
						file_dir.as_deref(),
						state,
					) && !state.include_dirs.contains(&dir)
					{
						state.include_dirs.push(dir);
					}
				}
			}
		}

		self.out.links.insert(uri_str.clone(), links);
		self.out.edges.insert(uri_str, edge_list);
		state.visiting.remove(&doc_key);
	}

	fn expand_defines(
		&self,
		input: &str,
		state: &RootState,
		file_dir: Option<&Path>,
		current_file: Option<&Path>,
	) -> String {
		let mut current = input.to_string();
		for _ in 0..16 {
			let mut out = String::with_capacity(current.len());
			let bytes = current.as_bytes();
			let mut i = 0;
			let mut changed = false;
			while i < bytes.len() {
				if bytes[i] == b'$' {
					let rest = &current[i..];
					if let Some(after) = rest.strip_prefix("${")
						&& let Some(end) = after.find('}')
					{
						let name = &after[..end];
						if let Some(value) = self.lookup_define(name, state, file_dir, current_file) {
							out.push_str(&value);
							i += 2 + end + 1;
							changed = true;
							continue;
						}
					} else if let Some(after) = rest.strip_prefix('$') {
						let end = after
							.bytes()
							.position(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
							.unwrap_or(after.len());
						if end > 0 {
							let name = &after[..end];
							if let Some(value) =
								self.lookup_define(name, state, file_dir, current_file)
							{
								out.push_str(&value);
								i += 1 + end;
								changed = true;
								continue;
							}
						}
					}
				}
				let ch = rest_char(&current, i);
				out.push(ch);
				i += ch.len_utf8();
			}
			if !changed {
				break;
			}
			current = out;
		}
		current
	}

	fn lookup_define(
		&self,
		name: &str,
		state: &RootState,
		file_dir: Option<&Path>,
		current_file: Option<&Path>,
	) -> Option<String> {
		if name.is_empty() {
			return None;
		}
		let upper = name.to_ascii_uppercase();
		match upper.as_str() {
			"NSISDIR" => self
				.nsis_dir
				.as_ref()
				.map(|p| p.to_string_lossy().into_owned()),
			"__FILEDIR__" => file_dir.map(|p| p.to_string_lossy().into_owned()),
			"__FILE__" => current_file.map(|p| p.to_string_lossy().into_owned()),
			_ => state.defines.get(&name.to_ascii_lowercase()).cloned(),
		}
	}

	fn resolve_include_path(
		&self,
		expanded: &str,
		file_dir: Option<&Path>,
		state: &RootState,
	) -> Option<PathBuf> {
		let value = expanded.trim();
		if value.is_empty() || value.contains("${") || value.contains("$(") {
			return None;
		}
		let raw = strip_quotes(value);
		if raw.is_empty() {
			return None;
		}
		let raw = PathBuf::from(native_separators(raw));
		let mut candidates: Vec<PathBuf> = Vec::new();
		if raw.is_absolute() {
			candidates.push(raw);
		} else {
			if let Some(dir) = file_dir {
				candidates.push(dir.join(&raw));
			}
			for dir in &state.include_dirs {
				candidates.push(dir.join(&raw));
			}
			if let Some(nsis) = &self.nsis_dir {
				candidates.push(nsis.join("Include").join(&raw));
				candidates.push(nsis.join(&raw));
				candidates.push(nsis.join("Contrib").join(&raw));
			}
			for root in &self.roots {
				candidates.push(root.join(&raw));
			}
		}
		candidates
			.into_iter()
			.find(|p| p.is_file())
			.map(|p| normalize(&p))
	}

	fn resolve_directory(
		&self,
		expanded: &str,
		file_dir: Option<&Path>,
		_state: &RootState,
	) -> Option<PathBuf> {
		let value = expanded.trim();
		if value.is_empty() || value.contains("${") {
			return None;
		}
		let raw = PathBuf::from(native_separators(strip_quotes(value)));
		let mut candidates = Vec::new();
		if raw.is_absolute() {
			candidates.push(raw);
		} else {
			if let Some(dir) = file_dir {
				candidates.push(dir.join(&raw));
			}
			if let Some(nsis) = &self.nsis_dir {
				candidates.push(nsis.join(&raw));
				candidates.push(nsis.join("Include").join(&raw));
			}
			for root in &self.roots {
				candidates.push(root.join(&raw));
			}
		}
		candidates
			.into_iter()
			.find(|p| p.is_dir())
			.map(|p| normalize(&p))
	}
}

fn rest_char(text: &str, index: usize) -> char {
	text[index..].chars().next().expect("index is in bounds")
}

/// NSIS 脚本里的路径习惯用反斜杠；在 Unix 上转成系统分隔符再查文件。
fn native_separators(path: &str) -> String {
	if cfg!(windows) {
		path.to_string()
	} else {
		path.replace('\\', "/")
	}
}

fn read_script(path: &Path) -> Option<String> {
	let metadata = fs::metadata(path).ok()?;
	if metadata.len() > MAX_INCLUDE_FILE_BYTES {
		return None;
	}
	let bytes = fs::read(path).ok()?;
	let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
	match std::str::from_utf8(bytes) {
		Ok(text) => Some(text.to_string()),
		Err(_) => {
			let (decoded, _, _) = encoding_rs::GBK.decode(bytes);
			Some(decoded.into_owned())
		}
	}
}

fn normalize(path: &Path) -> PathBuf {
	let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
	strip_verbatim(&canonical)
}

fn strip_verbatim(path: &Path) -> PathBuf {
	let raw = path.to_string_lossy();
	if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
		return PathBuf::from(format!(r"\\{rest}"));
	}
	if let Some(rest) = raw.strip_prefix(r"\\?\") {
		return PathBuf::from(rest);
	}
	path.to_path_buf()
}

fn position_of(line_no: u32, line: &str, byte_offset: usize) -> Position {
	Position::new(
		line_no,
		byte_to_utf16_offset(line, byte_offset.min(line.len())),
	)
}

fn strip_quotes(value: &str) -> &str {
	let trimmed = value.trim();
	if trimmed.len() >= 2 {
		let first = trimmed.as_bytes()[0];
		let last = trimmed.as_bytes()[trimmed.len() - 1];
		if first == last && matches!(first, b'"' | b'\'' | b'`') {
			return &trimmed[1..trimmed.len() - 1];
		}
	}
	trimmed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keyword {
	Include,
	Define,
	Undef,
	AddIncludeDir,
}

fn directive_at(code: &str) -> Option<(Keyword, usize)> {
	let start = code.len() - code.trim_start().len();
	let rest = &code[start..];
	let entries = [
		("!include", Keyword::Include),
		("!define", Keyword::Define),
		("!undef", Keyword::Undef),
		("!addincludedir", Keyword::AddIncludeDir),
	];
	for (keyword, kind) in entries {
		// Use `get` rather than a byte range: `rest` may start with a
		// multi-byte character, and slicing inside it would panic.
		if rest
			.get(..keyword.len())
			.is_some_and(|head| head.eq_ignore_ascii_case(keyword))
			&& rest
				.as_bytes()
				.get(keyword.len())
				.is_none_or(|b| b.is_ascii_whitespace())
		{
			return Some((kind, start));
		}
	}
	None
}

struct PathToken {
	content: String,
	end: usize,
}

fn next_token(code: &str, start: usize) -> Option<(usize, usize)> {
	let bytes = code.as_bytes();
	let mut pos = start;
	while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
		pos += 1;
	}
	if pos >= bytes.len() {
		return None;
	}
	let begin = pos;
	while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
		pos += 1;
	}
	Some((begin, pos))
}

fn parse_path_token(code: &str, start: usize, skip_flags: bool) -> Option<PathToken> {
	let bytes = code.as_bytes();
	let mut pos = start;
	loop {
		while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
			pos += 1;
		}
		if pos >= bytes.len() {
			return None;
		}
		if skip_flags && bytes[pos] == b'/' {
			let Some((begin, end)) = next_token(code, pos) else {
				return None;
			};
			let token = &code[begin..end];
			let is_flag = token.len() > 1
				&& !token[1..].contains('/')
				&& (token[1..].eq_ignore_ascii_case("NONFATAL")
					|| token[1..].to_ascii_uppercase().starts_with("CHARSET=")
					|| token[1..].eq_ignore_ascii_case("CHARSET"));
			if is_flag {
				pos = end;
				continue;
			}
			return parse_path_from(code, begin);
		}
		return parse_path_from(code, pos);
	}
}

fn parse_path_from(code: &str, start: usize) -> Option<PathToken> {
	let rest = &code[start..];
	let first = rest.chars().next()?;
	let len = code.len();
	if matches!(first, '"' | '\'' | '`') {
		let mut pos = start + first.len_utf8();
		let content_start = pos;
		while pos < len {
			let ch = code[pos..].chars().next()?;
			if ch == '$' {
				let after = &code[pos + ch.len_utf8()..];
				if let Some(next) = after.chars().next()
					&& next == '\\'
				{
					let after_slash = &after[next.len_utf8()..];
					pos += ch.len_utf8() + next.len_utf8();
					if let Some(escaped) = after_slash.chars().next() {
						pos += escaped.len_utf8();
					}
					continue;
				}
				if let Some(next) = after.chars().next()
					&& next == '$'
				{
					pos += ch.len_utf8() + next.len_utf8();
					continue;
				}
			}
			if ch == first {
				return Some(PathToken {
					content: code[content_start..pos].to_string(),
					end: pos + ch.len_utf8(),
				});
			}
			pos += ch.len_utf8();
		}
		return Some(PathToken {
			content: code[content_start..].to_string(),
			end: len,
		});
	}
	let mut end = start;
	while end < len {
		let ch = code[end..].chars().next()?;
		if ch.is_whitespace() {
			break;
		}
		end += ch.len_utf8();
	}
	Some(PathToken {
		content: code[start..end].to_string(),
		end,
	})
}

struct DefineSpec {
	name: String,
	value: String,
	ifndef: bool,
}

fn parse_define(code: &str, start: usize) -> Option<DefineSpec> {
	let bytes = code.as_bytes();
	let mut pos = start;
	let mut ifndef = false;
	loop {
		while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
			pos += 1;
		}
		if pos >= bytes.len() {
			return None;
		}
		let begin = pos;
		while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
			pos += 1;
		}
		let token = &code[begin..pos];
		if token.starts_with('/') {
			if token[1..].eq_ignore_ascii_case("ifndef") {
				ifndef = true;
			}
			continue;
		}
		let name = token.to_string();
		let rest = code[pos..].trim();
		let value = strip_quotes(rest).to_string();
		return Some(DefineSpec {
			name,
			value,
			ifndef,
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!(
			"winc-nsis-includes-{name}-{}-{}",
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

	fn uri(path: &Path) -> Uri {
		path_to_uri(path).unwrap()
	}

	#[test]
	fn follows_relative_and_nsis_include_chains() {
		let root = temp_dir("chain");
		let nsis = root.join("NSIS");
		write(
			&nsis.join("Include").join("A.nsh"),
			"!macro A_MACRO\n!include \"sub\\B.nsh\"\n!macroend\n",
		);
		write(
			&nsis.join("Include").join("sub").join("B.nsh"),
			"!define B_VALUE 1\n",
		);
		write(
			&nsis.join("Contrib").join("Modern UI 2").join("Pages").join("Welcome.nsh"),
			"!macro MUI_PAGE_WELCOME\n!macroend\n",
		);
		let build = root.join("build.nsi");
		let build_text = "!define INC \"A.nsh\"\n!include /NONFATAL \"${INC}\" ; comment\n!include \"${NSISDIR}\\Contrib\\Modern UI 2\\Pages\\Welcome.nsh\"\n";
		write(&build, build_text);

		let closure = scan_client_documents(
			&[(uri(&build), build_text.to_string())],
			Some(&nsis),
			std::slice::from_ref(&root),
		);

		let build_key = build_uri(&build);
		let build_uris = &closure.edges[build_key.as_str()];
		let a_uri = path_to_uri(&nsis.join("Include").join("A.nsh")).unwrap();
		let welcome_uri = path_to_uri(
			&nsis
				.join("Contrib")
				.join("Modern UI 2")
				.join("Pages")
				.join("Welcome.nsh"),
		)
		.unwrap();
		assert_eq!(build_uris.len(), 2);
		assert!(build_uris.contains(&a_uri.as_str().to_string()));
		assert!(build_uris.contains(&welcome_uri.as_str().to_string()));

		let a_key = a_uri.as_str().to_string();
		let b_uri = path_to_uri(&nsis.join("Include").join("sub").join("B.nsh")).unwrap();
		let a_edges = closure.edges.get(&a_key).expect("A.nsh was scanned");
		assert_eq!(a_edges, &vec![b_uri.as_str().to_string()]);
		assert!(closure.docs.contains_key(&a_key));
		assert!(closure.docs.contains_key(welcome_uri.as_str()));
		let links = &closure.links[build_uri(&build).as_str()];
		assert_eq!(links.len(), 2);
		assert_eq!(links[0].range.start, Position::new(1, 0));

		let _ = fs::remove_dir_all(&root);
	}

	fn build_uri(path: &Path) -> Uri {
		path_to_uri(path).unwrap()
	}

	#[test]
	fn ignores_comments_and_string_prose() {
		let root = temp_dir("comments");
		let nsis = root.join("NSIS");
		write(&nsis.join("Include").join("Real.nsh"), "!define REAL 1\n");
		write(&nsis.join("Include").join("Fake.nsh"), "!define FAKE 1\n");
		let build = root.join("build.nsi");
		let text = "; !include \"Fake.nsh\"\n/* !include \"Fake.nsh\" */\n!include \"Real.nsh\"\n";
		let closure = scan_client_documents(
			&[(uri(&build), text.to_string())],
			Some(&nsis),
			std::slice::from_ref(&root),
		);
		let links = &closure.links[build_uri(&build).as_str()];
		assert_eq!(links.len(), 1);
		assert_eq!(
			links[0].target,
			path_to_uri(&nsis.join("Include").join("Real.nsh")).unwrap()
		);
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn handles_include_cycles() {
		let root = temp_dir("cycle");
		let nsis = root.join("NSIS");
		write(&nsis.join("Include").join("A.nsh"), "!include \"B.nsh\"\n");
		write(&nsis.join("Include").join("B.nsh"), "!include \"A.nsh\"\n");
		let build = root.join("build.nsi");
		let text = "!include \"A.nsh\"\n";
		let closure = scan_client_documents(
			&[(uri(&build), text.to_string())],
			Some(&nsis),
			std::slice::from_ref(&root),
		);
		assert_eq!(closure.docs.len(), 2);
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn decodes_gbk_headers() {
		let root = temp_dir("gbk");
		let nsis = root.join("NSIS");
		let header = nsis.join("Include").join("Chinese.nsh");
		fs::create_dir_all(header.parent().unwrap()).unwrap();
		let (encoded, _, _) = encoding_rs::GBK.encode("; 中文注释\n!define ZH 1\n");
		fs::write(&header, &encoded[..]).unwrap();
		let build = root.join("build.nsi");
		let text = "!include \"Chinese.nsh\"\n";
		let closure = scan_client_documents(
			&[(uri(&build), text.to_string())],
			Some(&nsis),
			std::slice::from_ref(&root),
		);
		let header_uri = path_to_uri(&header).unwrap();
		let content = &closure.docs[header_uri.as_str()];
		assert!(content.contains("中文注释"));
		assert!(content.contains("!define ZH 1"));
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn non_ascii_lines_do_not_panic() {
		let root = temp_dir("non-ascii");
		let build = root.join("build.nsi");
		let text = "中文标签:\n";
		write(&build, text);
		let closure = scan_client_documents(
			&[(uri(&build), text.to_string())],
			None,
			std::slice::from_ref(&root),
		);
		assert!(closure.links[build_uri(&build).as_str()].is_empty());
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn addincludedir_is_used_for_later_includes() {
		let root = temp_dir("adddir");
		let extra = root.join("headers");
		write(&extra.join("Extra.nsh"), "!define EXTRA 1\n");
		let build = root.join("build.nsi");
		let text = "!addincludedir \"headers\"\n!include \"Extra.nsh\"\n";
		let closure = scan_client_documents(
			&[(uri(&build), text.to_string())],
			None,
			std::slice::from_ref(&root),
		);
		let links = &closure.links[build_uri(&build).as_str()];
		assert_eq!(links.len(), 1);
		assert_eq!(links[0].target, path_to_uri(&extra.join("Extra.nsh")).unwrap());
		let _ = fs::remove_dir_all(&root);
	}
}
