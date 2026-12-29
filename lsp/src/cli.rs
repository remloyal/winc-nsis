use clap::Parser;

// The server speaks LSP over stdio. `--stdio` is accepted for clients that
// always pass it, and `--makensis` / `--nsis-dir` let the Winc plugin pass the
// path from its own setting. Settings still arrive through LSP
// initializationOptions / workspace/didChangeConfiguration.
//
// Note: use `//` and not `///` here. Doc comments become clap's `long_about`,
// which would put these implementation notes into user-facing `--help` output.
#[derive(Debug, Default, Parser)]
#[command(name = env!("CARGO_PKG_NAME"), version, about = env!("CARGO_PKG_DESCRIPTION"))]
pub struct Cli {
	/// Accepted for compatibility; the server always uses stdio.
	#[arg(long)]
	pub stdio: bool,
	/// Path to makensis.exe, or to the NSIS installation directory.
	#[arg(long, num_args = 0..=1, default_missing_value = "", default_value = "")]
	pub makensis: String,
	/// NSIS installation directory (containing Include and makensis.exe).
	#[arg(long, num_args = 0..=1, default_missing_value = "", default_value = "")]
	pub nsis_dir: String,
}

#[cfg(test)]
mod tests {
	use super::*;
	use clap::CommandFactory;

	#[test]
	fn cli_definition_is_valid() {
		Cli::command().debug_assert();
	}

	#[test]
	fn cli_accepts_winc_arguments() {
		let cli = Cli::try_parse_from([
			"winc-nsis-lsp",
			"--stdio",
			"--makensis",
			r"NSIS\makensis.exe",
		])
		.unwrap();
		assert!(cli.stdio);
		assert_eq!(cli.makensis, r"NSIS\makensis.exe");
		assert!(cli.nsis_dir.is_empty());
	}

	#[test]
	fn cli_accepts_empty_makensis_value() {
		let cli = Cli::try_parse_from(["winc-nsis-lsp", "--stdio", "--makensis", ""]).unwrap();
		assert_eq!(cli.makensis, "");
	}

	#[test]
	fn cli_accepts_makensis_without_value() {
		let cli = Cli::try_parse_from(["winc-nsis-lsp", "--stdio", "--makensis"]).unwrap();
		assert_eq!(cli.makensis, "");
	}

	#[test]
	fn cli_accepts_makensis_before_another_flag() {
		let cli = Cli::try_parse_from(["winc-nsis-lsp", "--makensis", "--stdio"]).unwrap();
		assert!(cli.stdio);
		assert_eq!(cli.makensis, "");
	}
}
