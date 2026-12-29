//! Path and `file:` URI conversion for the Winc fork.
//!
//! `lsp-types` 0.97 re-exports `fluent_uri::Uri` rather than `url::Url`, which
//! has no `from_file_path`/`to_file_path`. Everything that crosses between the
//! filesystem and an LSP `Uri` goes through this module so Windows drive
//! letters, verbatim prefixes and percent-encoding are handled in one place.

use std::path::{Path, PathBuf};

use lsp_types::Uri;

/// Percent-decode a URI path segment into a string.
pub fn percent_decode(input: &str) -> String {
	let bytes = input.as_bytes();
	let mut out = Vec::with_capacity(bytes.len());
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'%'
			&& i + 2 < bytes.len()
			&& let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
			&& let Ok(byte) = u8::from_str_radix(hex, 16)
		{
			out.push(byte);
			i += 3;
			continue;
		}
		out.push(bytes[i]);
		i += 1;
	}
	String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encode everything outside the URI path safe set.
fn percent_encode_path(input: &str) -> String {
	const HEX: &[u8; 16] = b"0123456789ABCDEF";
	let mut out = String::with_capacity(input.len());
	for &b in input.as_bytes() {
		if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/' | b':') {
			out.push(b as char);
		} else {
			out.push('%');
			out.push(HEX[(b >> 4) as usize] as char);
			out.push(HEX[(b & 0x0f) as usize] as char);
		}
	}
	out
}

/// Turn a `file:` URI into a filesystem path.
pub fn uri_to_path(uri: &Uri) -> Option<PathBuf> {
	uri_to_path_str(uri.as_str())
}

/// Turn a `file:` URI string into a filesystem path.
pub fn uri_to_path_str(uri: &str) -> Option<PathBuf> {
	let rest = uri.strip_prefix("file://")?;
	let rest = rest
		.strip_prefix("localhost")
		.filter(|r| r.starts_with('/'))
		.unwrap_or(rest);
	let decoded = percent_decode(rest);

	#[cfg(windows)]
	{
		// `file:///D:/dir/file.nsi` decodes to `/D:/dir/file.nsi`.
		let bytes = decoded.as_bytes();
		if bytes.len() >= 3
			&& bytes[0] == b'/'
			&& bytes[1].is_ascii_alphabetic()
			&& bytes[2] == b':'
		{
			return Some(PathBuf::from(decoded[1..].replace('/', "\\")));
		}
		// Standard UNC form: `file://server/share/file.nsi`.
		if !decoded.starts_with('/') && !decoded.is_empty() {
			return Some(PathBuf::from(format!(
				"\\\\{}",
				decoded.replace('/', "\\")
			)));
		}
		Some(PathBuf::from(decoded.replace('/', "\\")))
	}
	#[cfg(not(windows))]
	{
		if !decoded.starts_with('/') && !decoded.is_empty() {
			return None;
		}
		Some(PathBuf::from(decoded))
	}
}

/// Strip a Windows `\\?\` verbatim prefix, returning a URI-friendly path with
/// forward slashes.
fn clean_path_string(path: &Path) -> String {
	let raw = path.to_string_lossy().replace('\\', "/");
	if let Some(rest) = raw.strip_prefix("//?/UNC/") {
		return format!("//{rest}");
	}
	if let Some(rest) = raw.strip_prefix("//?/") {
		return rest.to_string();
	}
	raw
}

/// Convert a filesystem path to a `file:` URI.
pub fn path_to_uri(path: &Path) -> Option<Uri> {
	let absolute = std::path::absolute(path).ok()?;
	let mut cleaned = clean_path_string(&absolute);
	if cfg!(windows) && !cleaned.starts_with('/') {
		cleaned.insert(0, '/');
	}
	let encoded = percent_encode_path(&cleaned);
	let uri = if let Some(unc) = encoded.strip_prefix("//") {
		format!("file://{unc}")
	} else {
		format!("file://{encoded}")
	};
	uri.parse().ok()
}

/// Canonical, case-folded key for comparing paths on Windows.
pub fn path_key(path: &Path) -> String {
	let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| {
		std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
	});
	let cleaned = clean_path_string(&resolved);
	if cfg!(windows) {
		cleaned.to_lowercase()
	} else {
		cleaned
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn percent_decode_decodes_utf8_and_spaces() {
		assert_eq!(percent_decode("Modern%20UI%202"), "Modern UI 2");
		assert_eq!(percent_decode("%E4%B8%AD%E6%96%87.nsh"), "中文.nsh");
	}

	#[test]
	fn percent_decode_leaves_malformed_sequences_alone() {
		assert_eq!(percent_decode("a%2"), "a%2");
		assert_eq!(percent_decode("a%ZZ"), "a%ZZ");
		assert_eq!(percent_decode("a%中"), "a%中");
	}

	#[test]
	fn uri_to_path_rejects_non_file() {
		assert!(uri_to_path_str("https://example.com/a.nsi").is_none());
	}

	#[cfg(windows)]
	#[test]
	fn uri_to_path_windows_drive_with_spaces() {
		let decoded = uri_to_path_str(
			"file:///D:/project/nsis_build/NSIS/Contrib/Modern%20UI%202/Welcome.nsh",
		)
		.unwrap();
		assert_eq!(
			decoded.to_string_lossy(),
			"D:\\project\\nsis_build\\NSIS\\Contrib\\Modern UI 2\\Welcome.nsh"
		);
	}

	#[cfg(windows)]
	#[test]
	fn uri_to_path_accepts_localhost_authority() {
		let decoded = uri_to_path_str("file://localhost/D:/a%20b/c.nsi").unwrap();
		assert_eq!(decoded.to_string_lossy(), "D:\\a b\\c.nsi");
	}

	#[test]
	fn path_to_uri_roundtrips_a_temp_file_with_spaces() {
		let dir = std::env::temp_dir().join(format!("winc-nsis-paths-{}", std::process::id()));
		let _ = std::fs::create_dir_all(&dir);
		let file = dir.join("a b.nsi");
		std::fs::write(&file, "Section").unwrap();

		let uri = path_to_uri(&file).unwrap();
		assert!(uri.as_str().starts_with("file://"));
		assert!(uri.as_str().contains("a%20b.nsi"), "uri was {}", uri.as_str());
		let back = uri_to_path(&uri).unwrap();
		assert_eq!(path_key(&back), path_key(&file));

		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn path_key_ignores_case_on_windows() {
		let dir = std::env::temp_dir().join(format!("winc-nsis-key-{}", std::process::id()));
		let _ = std::fs::create_dir_all(&dir);
		let upper = dir.join("Header.NSH");
		let lower = dir.join("header.nsh");
		std::fs::write(&upper, "!define X 1").unwrap();
		let key_upper = path_key(&upper);
		let key_lower = path_key(&lower);
		if cfg!(windows) || lower.exists() {
			assert_eq!(key_upper, key_lower);
		} else {
			assert_ne!(key_upper, key_lower);
		}
		let _ = std::fs::remove_dir_all(&dir);
	}
}
