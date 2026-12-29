//! Locating `makensis.exe` and the NSIS include directory.
//!
//! The Winc plugin passes its `makensisPath` setting through `--makensis`.
//! Upstream nsis-lsp only checked that value against the server's working
//! directory and otherwise looked on `PATH`; here relative paths are resolved
//! against the workspace roots and open document folders, project-local
//! `NSIS\makensis.exe` layouts are found automatically, and the include
//! directory is derived from the compiler.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Toolchain {
	pub makensis: Option<PathBuf>,
	pub nsis_dir: Option<PathBuf>,
}

impl Toolchain {
	pub fn makensis_string(&self) -> Option<String> {
		self.makensis
			.as_ref()
			.map(|p| p.to_string_lossy().into_owned())
	}
}

/// Explicit toolchain locations from the command line and LSP settings.
#[derive(Debug, Clone, Default)]
pub struct ToolchainInput {
	pub cli_makensis: String,
	pub cli_nsis_dir: String,
	pub setting_makensis: String,
	pub setting_dir: String,
}

/// Resolve the NSIS toolchain.
///
/// `cli_makensis` and `cli_nsis_dir` come from command-line flags (the Winc
/// plugin setting), `setting_*` from LSP settings. Empty values are treated as
/// unset. `roots` are workspace folders and `extra_dirs` are directories of
/// open documents.
pub fn resolve_toolchain(
	input: &ToolchainInput,
	roots: &[PathBuf],
	extra_dirs: &[PathBuf],
) -> Toolchain {
	let mut search_bases = Vec::new();
	search_bases.extend(roots.iter().cloned());
	search_bases.extend(extra_dirs.iter().cloned());
	if let Ok(cwd) = std::env::current_dir() {
		search_bases.push(cwd);
	}

	if !input.cli_nsis_dir.trim().is_empty()
		&& let Some(found) = explicit_dir(&input.cli_nsis_dir, &search_bases)
	{
		return found;
	}
	if !input.cli_makensis.trim().is_empty()
		&& let Some(found) = explicit_path(&input.cli_makensis, &search_bases)
	{
		return found;
	}
	if !input.setting_dir.trim().is_empty()
		&& let Some(found) = explicit_dir(&input.setting_dir, &search_bases)
	{
		return found;
	}
	if !input.setting_makensis.trim().is_empty()
		&& let Some(found) = explicit_path(&input.setting_makensis, &search_bases)
	{
		return found;
	}

	auto_detect(&search_bases)
}

fn file_toolchain(exe: PathBuf) -> Toolchain {
	let nsis_dir = nsis_dir_from_exe(&exe);
	Toolchain {
		makensis: Some(simplify(&exe)),
		nsis_dir,
	}
}

fn dir_toolchain(dir: PathBuf) -> Toolchain {
	let makensis = find_makensis_in_dir(&dir);
	Toolchain {
		makensis,
		nsis_dir: Some(simplify(&dir)),
	}
}

fn nsis_dir_from_exe(exe: &Path) -> Option<PathBuf> {
	let parent = simplify(exe.parent()?).to_path_buf();
	if parent.join("Include").is_dir() {
		return Some(parent);
	}
	if parent
		.file_name()
		.is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"))
	{
		if let Some(prefix) = parent.parent() {
			let prefix = simplify(prefix);
			// Unix 安装布局，例如 /usr/bin/makensis -> /usr/share/nsis。
			let share = prefix.join("share").join("nsis");
			if share.join("Include").is_dir() {
				return Some(share);
			}
			if prefix.join("Include").is_dir() {
				return Some(prefix);
			}
			return Some(prefix);
		}
	}
	Some(parent)
}

fn find_makensis_in_dir(dir: &Path) -> Option<PathBuf> {
	let names: &[&str] = if cfg!(windows) {
		&["makensis.exe", r"Bin\makensis.exe", "makensis", "Bin/makensis"]
	} else {
		&["makensis", "bin/makensis", "makensis.exe", "Bin/makensis.exe"]
	};
	names
		.iter()
		.map(|rel| dir.join(rel))
		.find(|p| p.is_file())
		.map(|p| simplify(&p))
}

fn expand_env_placeholders(value: &str) -> String {
	let mut current = value.to_string();
	for _ in 0..8 {
		let mut out = String::with_capacity(current.len());
		let bytes = current.as_bytes();
		let mut i = 0;
		let mut changed = false;
		while i < bytes.len() {
			let rest = &current[i..];
			if let Some(after) = rest.strip_prefix('%') {
				if let Some(end) = after.find('%')
					&& end > 0
					&& let Ok(val) = std::env::var(&after[..end])
				{
					out.push_str(&val);
					i += end + 2;
					changed = true;
					continue;
				}
			}
			if let Some(after) = rest.strip_prefix("${")
				&& let Some(end) = after.find('}')
				&& end > 0
				&& let Ok(val) = std::env::var(&after[..end])
			{
				out.push_str(&val);
				i += end + 3;
				changed = true;
				continue;
			}
			let ch = rest.chars().next().expect("non-empty rest");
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

fn cleanup_value(value: &str) -> String {
	let trimmed = value.trim();
	let unquoted = if trimmed.len() >= 2
		&& ((trimmed.starts_with('"') && trimmed.ends_with('"'))
			|| (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
	{
		&trimmed[1..trimmed.len() - 1]
	} else {
		trimmed
	};
	expand_env_placeholders(unquoted)
}

fn candidate_paths(value: &str, bases: &[PathBuf]) -> Vec<PathBuf> {
	let value = cleanup_value(value);
	if value.is_empty() {
		return Vec::new();
	}
	let value = if cfg!(windows) {
		value
	} else {
		value.replace('\\', "/")
	};
	let raw = PathBuf::from(&value);
	if raw.is_absolute() {
		return vec![raw];
	}
	let mut out = Vec::new();
	for base in bases {
		let candidate = base.join(&raw);
		if !out.contains(&candidate) {
			out.push(candidate);
		}
	}
	out.push(raw);
	out
}

fn explicit_path(value: &str, bases: &[PathBuf]) -> Option<Toolchain> {
	for candidate in candidate_paths(value, bases) {
		if candidate.is_file() {
			return Some(file_toolchain(candidate));
		}
		if candidate.is_dir() {
			return Some(dir_toolchain(candidate));
		}
	}
	None
}

fn explicit_dir(value: &str, bases: &[PathBuf]) -> Option<Toolchain> {
	for candidate in candidate_paths(value, bases) {
		if candidate.is_dir() {
			return Some(dir_toolchain(candidate));
		}
		if candidate.is_file() {
			return Some(file_toolchain(candidate));
		}
	}
	None
}

fn auto_detect(bases: &[PathBuf]) -> Toolchain {
	// 1. Project-local NSIS layouts, searched from open documents and workspace
	// roots upward. This finds `<project>\NSIS\makensis.exe` first.
	let names: &[&str] = &[
		r"NSIS\makensis.exe",
		r"NSIS\Bin\makensis.exe",
		r"NSIS\makensis",
		r"NSIS\Bin\makensis",
		"NSIS/makensis.exe",
		"NSIS/bin/makensis.exe",
		"NSIS/makensis",
		"NSIS/bin/makensis",
		"makensis.exe",
		r"Bin\makensis.exe",
		"bin/makensis.exe",
		"makensis",
		"bin/makensis",
	];
	for base in bases {
		for dir in base.ancestors().take(8) {
			for rel in names {
				let candidate = dir.join(rel);
				if candidate.is_file() {
					return file_toolchain(candidate);
				}
			}
			// A directory that looks like an NSIS root, even when the compiler
			// itself is missing.
			let nsis_dir = dir.join("NSIS");
			if nsis_dir.join("Include").is_dir() {
				return dir_toolchain(nsis_dir);
			}
			if dir.join("Include").is_dir()
				&& (dir.join("makensis.exe").is_file() || dir.join("Bin").is_dir())
			{
				return dir_toolchain(dir.to_path_buf());
			}
		}
	}

	// 2. Environment variables.
	for key in ["NSIS_MAKENSIS", "MAKENSIS"] {
		if let Ok(value) = std::env::var(key)
			&& !value.trim().is_empty()
			&& let Some(found) = explicit_path(&value, bases)
		{
			return found;
		}
	}
	for key in ["NSISDIR", "NSIS_DIR"] {
		if let Ok(value) = std::env::var(key)
			&& !value.trim().is_empty()
			&& let Some(found) = explicit_dir(&value, bases)
		{
			return found;
		}
	}

	// 3. Conventional Windows install locations.
	#[cfg(windows)]
	{
		let mut standard = Vec::new();
		if let Ok(pf) = std::env::var("ProgramFiles(x86)") {
			standard.push(PathBuf::from(pf).join("NSIS"));
		}
		if let Ok(pf) = std::env::var("ProgramFiles") {
			standard.push(PathBuf::from(pf).join("NSIS"));
		}
		if let Ok(local) = std::env::var("LOCALAPPDATA") {
			standard.push(PathBuf::from(local).join("Programs").join("NSIS"));
		}
		for dir in standard {
			if dir.is_dir()
				&& let Some(found) = Some(dir_toolchain(dir)).filter(|t| t.makensis.is_some())
			{
				return found;
			}
		}
	}

	// 4. PATH.
	if let Some(path) = crate::compiler::find_makensis("") {
		if let Some(found) = explicit_path(&path, bases) {
			return found;
		}
	}
	Toolchain::default()
}

fn simplify(path: &Path) -> PathBuf {
	let raw = path.to_string_lossy();
	if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
		return PathBuf::from(format!(r"\\{rest}"));
	}
	if let Some(rest) = raw.strip_prefix(r"\\?\") {
		return PathBuf::from(rest);
	}
	path.to_path_buf()
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;

	fn temp_dir(label: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!(
			"winc-nsis-env-{label}-{}-{}",
			std::process::id(),
			std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.unwrap()
				.as_nanos()
		));
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn explicit_relative_path_resolves_against_root() {
		let root = temp_dir("relative");
		let nsis = root.join("NSIS");
		fs::create_dir_all(nsis.join("Include")).unwrap();
		let exe = nsis.join(if cfg!(windows) { "makensis.exe" } else { "makensis" });
		fs::write(&exe, b"").unwrap();

		let toolchain = resolve_toolchain(
			&ToolchainInput {
				cli_makensis: r"NSIS\makensis.exe".into(),
				..Default::default()
			},
			std::slice::from_ref(&root),
			&[],
		);
		assert_eq!(
			toolchain.makensis.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&exe))
		);
		assert_eq!(
			toolchain.nsis_dir.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&nsis))
		);
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn explicit_directory_finds_compiler_inside() {
		let root = temp_dir("dir");
		let nsis = root.join("custom-nsis");
		fs::create_dir_all(nsis.join("Include")).unwrap();
		let exe = nsis.join(if cfg!(windows) { "makensis.exe" } else { "makensis" });
		fs::write(&exe, b"").unwrap();

		let toolchain = resolve_toolchain(
			&ToolchainInput {
				cli_makensis: nsis.to_string_lossy().into_owned(),
				..Default::default()
			},
			&[],
			&[root.clone()],
		);
		assert_eq!(
			toolchain.makensis.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&exe))
		);
		assert_eq!(
			toolchain.nsis_dir.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&nsis))
		);
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn auto_detect_finds_project_local_nsis_layout() {
		let root = temp_dir("auto");
		let nsis = root.join("NSIS");
		fs::create_dir_all(nsis.join("Include")).unwrap();
		let exe = nsis.join(if cfg!(windows) { "makensis.exe" } else { "makensis" });
		fs::write(&exe, b"").unwrap();

		let toolchain = resolve_toolchain(
			&ToolchainInput::default(),
			std::slice::from_ref(&root),
			&[],
		);
		assert_eq!(
			toolchain.makensis.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&exe))
		);
		assert_eq!(
			toolchain.nsis_dir.as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&nsis))
		);
		let _ = fs::remove_dir_all(&root);
	}

	#[test]
	fn nsis_dir_detects_share_layout_under_prefix() {
		let root = temp_dir("share");
		let bin = root.join("bin");
		fs::create_dir_all(&bin).unwrap();
		let exe = bin.join(if cfg!(windows) { "makensis.exe" } else { "makensis" });
		fs::write(&exe, b"").unwrap();
		let share = root.join("share").join("nsis");
		fs::create_dir_all(share.join("Include")).unwrap();

		assert_eq!(
			nsis_dir_from_exe(&exe).as_deref().map(normalize_for_eq),
			Some(normalize_for_eq(&share))
		);
		let _ = fs::remove_dir_all(&root);
	}

	fn normalize_for_eq(path: &Path) -> PathBuf {
		let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
		let text = simplify(&canonical);
		if cfg!(windows) {
			PathBuf::from(text.to_string_lossy().to_lowercase())
		} else {
			text
		}
	}
}
