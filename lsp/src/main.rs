mod cli;
mod client;
mod compiler;
mod context;
mod deprecation;
mod diagnostics;
mod environment;
mod handlers;
mod includes;
mod nsis_data;
mod paths;
mod position;
mod settings;
mod symbols;
mod workspace;

#[cfg(test)]
mod testing;

use std::path::PathBuf;

use lsp_server::{Connection, Message, Notification, Request};
use lsp_types::{
	CodeActionParams, CodeActionProviderCapability, CompletionOptions, CompletionParams,
	DeclarationCapability, DocumentFormattingParams, DocumentSymbolParams, GotoDefinitionParams,
	HoverParams, HoverProviderCapability, ImplementationProviderCapability, InlayHintParams,
	MessageType, OneOf, ReferenceParams, RenameOptions, RenameParams, SemanticTokensParams,
	ServerCapabilities, SignatureHelpOptions, SignatureHelpParams, TextDocumentSyncCapability,
	TextDocumentSyncKind, TextEdit, TypeDefinitionProviderCapability,
	notification::{
		DidChangeConfiguration, DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument,
		DidSaveTextDocument,
	},
	request::{
		CodeActionRequest, Completion, DocumentSymbolRequest, Formatting, GotoDeclaration,
		GotoDefinition, GotoImplementation, GotoTypeDefinition, HoverRequest, InlayHintRequest,
		PrepareRenameRequest, References, Rename, Request as _, SemanticTokensFullRequest,
		SignatureHelpRequest,
	},
};

use cli::Cli;
use client::{Client, Stdio};
use handlers::code_action::handle_code_actions;
use handlers::completion::handle_completion;
use handlers::formatting::{handle_formatting, publish_format_error};
use handlers::hover::handle_hover;
use handlers::inlay::handle_inlay_hints;
use handlers::navigation::{
	handle_goto_declaration, handle_goto_definition, handle_goto_implementation,
	handle_goto_type_definition, handle_references,
};
use handlers::rename::{handle_prepare_rename, handle_rename};
use handlers::semantic::handle_semantic_tokens_full;
use handlers::signature::handle_signature_help;
use handlers::symbols::handle_document_symbols;
use settings::{
	InitOptions, LspState, ServerEnvironment, handle_configuration_change, log_makensis_path,
	log_nsis_dir,
};
use workspace::{Document, Workspace};

use clap::Parser;

fn main() {
	// Exits on --version, --help, or an unrecognised argument.
	let cli = Cli::parse();

	let (connection, io_threads) = Connection::stdio();

	let capabilities = ServerCapabilities {
		document_formatting_provider: Some(OneOf::Left(true)),
		hover_provider: Some(HoverProviderCapability::Simple(true)),
		completion_provider: Some(CompletionOptions {
			trigger_characters: Some(vec!["!".into(), "$".into()]),
			..Default::default()
		}),
		definition_provider: Some(OneOf::Left(true)),
		declaration_provider: Some(DeclarationCapability::Simple(true)),
		type_definition_provider: Some(TypeDefinitionProviderCapability::Simple(true)),
		implementation_provider: Some(ImplementationProviderCapability::Simple(true)),
		semantic_tokens_provider: Some(handlers::semantic::server_capabilities()),
		inlay_hint_provider: Some(OneOf::Left(true)),
		document_symbol_provider: Some(OneOf::Left(true)),
		references_provider: Some(OneOf::Left(true)),
		rename_provider: Some(OneOf::Right(RenameOptions {
			prepare_provider: Some(true),
			work_done_progress_options: Default::default(),
		})),
		signature_help_provider: Some(SignatureHelpOptions {
			trigger_characters: Some(vec![" ".into()]),
			retrigger_characters: None,
			work_done_progress_options: Default::default(),
		}),
		code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
		text_document_sync: Some(TextDocumentSyncCapability::Options(
			lsp_types::TextDocumentSyncOptions {
				open_close: Some(true),
				change: Some(TextDocumentSyncKind::FULL),
				save: Some(lsp_types::TextDocumentSyncSaveOptions::Supported(true)),
				..Default::default()
			},
		)),
		..Default::default()
	};

	let init_result = connection.initialize(serde_json::to_value(&capabilities).unwrap());
	let init_params = match init_result {
		Ok(params) => params,
		Err(e) => {
			if e.channel_is_disconnected() {
				drop(connection);
				io_threads.join().ok();
			}
			return;
		}
	};

	let options: InitOptions = init_params
		.get("initializationOptions")
		.and_then(|v| serde_json::from_value(v.clone()).ok())
		.unwrap_or_default();
	let roots = workspace_roots_from_init(&init_params);

	let mut state = LspState::from_options(options);
	let server_env = ServerEnvironment {
		cli_makensis: cleaned_arg(cli.makensis),
		cli_nsis_dir: cleaned_arg(cli.nsis_dir),
		roots,
		active: true,
	};
	state.resolve_environment(&server_env, &[]);
	let client = Stdio::new(&connection);

	client.log(
		MessageType::INFO,
		&format!(
			"winc-nsis-lsp v{} initialized",
			env!("CARGO_PKG_VERSION")
		),
	);
	log_makensis_path(&client, state.makensis_path.as_deref());
	log_nsis_dir(&client, state.nsis_dir.as_deref());

	let mut workspace = Workspace::new();

	for msg in &connection.receiver {
		match msg {
			Message::Request(req) => {
				if connection.handle_shutdown(&req).unwrap_or(true) {
					break;
				}
				handle_request(&client, req, &workspace, &state);
			}
			Message::Notification(not) => {
				handle_notification_with(&client, not, &mut workspace, &mut state, &server_env);
			}
			Message::Response(_) => {}
		}
	}

	// The writer thread only finishes once every sender is gone, so the
	// connection has to be dropped before joining or `join` blocks forever.
	drop(connection);
	io_threads.join().ok();
}

const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;

fn handle_request(client: &impl Client, req: Request, workspace: &Workspace, state: &LspState) {
	match req.method.as_str() {
		Formatting::METHOD => {
			if let Some(params) = parse_params::<DocumentFormattingParams>(client, &req) {
				match handle_formatting(workspace, params, state) {
					Ok(edits) => client.respond(req.id, edits),
					Err((uri, msg)) => {
						publish_format_error(client, uri, &msg);
						client.show_message(MessageType::ERROR, &msg);
						client.respond(req.id, Vec::<TextEdit>::new());
					}
				}
			}
		}
		HoverRequest::METHOD => {
			if let Some(params) = parse_params::<HoverParams>(client, &req) {
				client.respond(req.id, handle_hover(workspace, params));
			}
		}
		Completion::METHOD => {
			if let Some(params) = parse_params::<CompletionParams>(client, &req) {
				client.respond(req.id, handle_completion(workspace, params));
			}
		}
		GotoDefinition::METHOD => {
			if let Some(params) = parse_params::<GotoDefinitionParams>(client, &req) {
				client.respond(req.id, handle_goto_definition(workspace, params));
			}
		}
		GotoDeclaration::METHOD => {
			if let Some(params) = parse_params::<GotoDefinitionParams>(client, &req) {
				client.respond(req.id, handle_goto_declaration(workspace, params));
			}
		}
		GotoTypeDefinition::METHOD => {
			if let Some(params) = parse_params::<GotoDefinitionParams>(client, &req) {
				client.respond(req.id, handle_goto_type_definition(workspace, params));
			}
		}
		GotoImplementation::METHOD => {
			if let Some(params) = parse_params::<GotoDefinitionParams>(client, &req) {
				client.respond(req.id, handle_goto_implementation(workspace, params));
			}
		}
		SemanticTokensFullRequest::METHOD => {
			if let Some(params) = parse_params::<SemanticTokensParams>(client, &req) {
				client.respond(req.id, handle_semantic_tokens_full(workspace, params));
			}
		}
		InlayHintRequest::METHOD => {
			if let Some(params) = parse_params::<InlayHintParams>(client, &req) {
				client.respond(req.id, handle_inlay_hints(workspace, params));
			}
		}
		DocumentSymbolRequest::METHOD => {
			if let Some(params) = parse_params::<DocumentSymbolParams>(client, &req) {
				client.respond(req.id, handle_document_symbols(workspace, params));
			}
		}
		References::METHOD => {
			if let Some(params) = parse_params::<ReferenceParams>(client, &req) {
				client.respond(req.id, handle_references(workspace, params));
			}
		}
		PrepareRenameRequest::METHOD => {
			if let Some(params) =
				parse_params::<lsp_types::TextDocumentPositionParams>(client, &req)
			{
				client.respond(req.id, handle_prepare_rename(workspace, params));
			}
		}
		Rename::METHOD => {
			if let Some(params) = parse_params::<RenameParams>(client, &req) {
				client.respond(req.id, handle_rename(workspace, params));
			}
		}
		SignatureHelpRequest::METHOD => {
			if let Some(params) = parse_params::<SignatureHelpParams>(client, &req) {
				client.respond(req.id, handle_signature_help(workspace, params));
			}
		}
		CodeActionRequest::METHOD => {
			if let Some(params) = parse_params::<CodeActionParams>(client, &req) {
				client.respond(req.id, handle_code_actions(params));
			}
		}
		_ => client.send_error(
			req.id,
			METHOD_NOT_FOUND,
			format!("Method not found: {}", req.method),
		),
	}
}

/// Parse a request's parameters, answering `InvalidParams` when they do not
/// match the method. `None` means the request has already been answered.
fn parse_params<P: serde::de::DeserializeOwned>(client: &impl Client, req: &Request) -> Option<P> {
	match serde_json::from_value(req.params.clone()) {
		Ok(params) => Some(params),
		Err(err) => {
			client.send_error(
				req.id.clone(),
				INVALID_PARAMS,
				format!("Invalid params for {}: {err}", req.method),
			);
			None
		}
	}
}

fn handle_notification(
	client: &impl Client,
	not: Notification,
	workspace: &mut Workspace,
	state: &mut LspState,
) {
	handle_notification_with(
		client,
		not,
		workspace,
		state,
		&ServerEnvironment::default(),
	);
}

fn handle_notification_with(
	client: &impl Client,
	not: Notification,
	workspace: &mut Workspace,
	state: &mut LspState,
	env: &ServerEnvironment,
) {
	if let Some(params) = cast_notification::<DidChangeConfiguration>(not.clone()) {
		let doc_dirs = workspace.client_doc_dirs();
		handle_configuration_change(client, params.settings, state, env, &doc_dirs);
		if env.active {
			workspace.refresh_includes(state.nsis_dir.as_deref(), &env.roots);
		}
	} else if let Some(params) = cast_notification::<DidOpenTextDocument>(not.clone()) {
		let doc = workspace.open(params.text_document.uri, params.text_document.text);
		client.publish_diagnostics(doc.uri.clone(), doc.diagnostics.clone());
		refresh_environment(client, state, env, workspace);
		if env.active {
			workspace.refresh_includes(state.nsis_dir.as_deref(), &env.roots);
		}
	} else if let Some(params) = cast_notification::<DidChangeTextDocument>(not.clone())
		&& let Some(change) = params.content_changes.into_iter().last()
	{
		let doc = workspace.open(params.text_document.uri, change.text);
		client.publish_diagnostics(doc.uri.clone(), doc.diagnostics.clone());
		refresh_environment(client, state, env, workspace);
		if env.active {
			workspace.refresh_includes(state.nsis_dir.as_deref(), &env.roots);
		}
	} else if let Some(params) = cast_notification::<DidCloseTextDocument>(not.clone()) {
		workspace.close_client(&params.text_document.uri);
		refresh_environment(client, state, env, workspace);
		if env.active {
			workspace.refresh_includes(state.nsis_dir.as_deref(), &env.roots);
		}
	} else if let Some(params) = cast_notification::<DidSaveTextDocument>(not) {
		refresh_environment(client, state, env, workspace);
		if env.active {
			workspace.refresh_includes(state.nsis_dir.as_deref(), &env.roots);
		}
		if state.diagnostics_on_save
			&& let Some(doc) = workspace.document(&params.text_document.uri)
			&& workspace.is_client_document(&doc.uri)
		{
			run_compiler_diagnostics(client, state, doc);
		}
	}
}

/// Update the detected NSIS toolchain as documents open and close. A project
/// does not have a root folder when a single file is opened, so the directory
/// of the file itself can reveal `NSIS\makensis.exe`.
fn refresh_environment(
	client: &impl Client,
	state: &mut LspState,
	env: &ServerEnvironment,
	workspace: &Workspace,
) {
	if !env.active {
		return;
	}
	let change = state.resolve_environment(env, &workspace.client_doc_dirs());
	if change.makensis {
		log_makensis_path(client, state.makensis_path.as_deref());
	}
	if change.nsis_dir {
		log_nsis_dir(client, state.nsis_dir.as_deref());
	}
}

fn cleaned_arg(value: String) -> String {
	if value.trim().is_empty() {
		String::new()
	} else {
		value.trim().to_string()
	}
}

/// Folder roots from the LSP initialize parameters, in priority order.
fn workspace_roots_from_init(params: &serde_json::Value) -> Vec<PathBuf> {
	let mut roots = Vec::new();
	if let Some(folders) = params.get("workspaceFolders").and_then(|v| v.as_array()) {
		for folder in folders {
			if let Some(uri) = folder.get("uri").and_then(|v| v.as_str()) {
				push_root(&mut roots, uri);
			}
		}
	}
	if let Some(uri) = params.get("rootUri").and_then(|v| v.as_str()) {
		push_root(&mut roots, uri);
	}
	if let Some(path) = params.get("rootPath").and_then(|v| v.as_str())
		&& !path.is_empty()
	{
		let path = PathBuf::from(path);
		if !roots.contains(&path) {
			roots.push(path);
		}
	}
	roots
}

fn push_root(roots: &mut Vec<PathBuf>, value: &str) {
	if value.is_empty() {
		return;
	}
	let path = value
		.parse::<lsp_types::Uri>()
		.ok()
		.and_then(|uri| paths::uri_to_path(&uri))
		.unwrap_or_else(|| PathBuf::from(value));
	if !roots.contains(&path) {
		roots.push(path);
	}
}

/// Republish `doc`'s diagnostics with what the compiler has to say on top.
///
/// The document's own diagnostics come along because the client replaces the
/// whole set for a URI on every publish — dropping them here would clear the
/// deprecation warnings the moment the file was saved.
fn run_compiler_diagnostics(client: &impl Client, state: &LspState, doc: &Document) {
	let Some(makensis_path) = &state.makensis_path else {
		return;
	};

	let Some(file_path) = compiler::uri_to_file_path(&doc.uri.to_string()) else {
		return;
	};

	let Ok(output) = compiler::run_makensis(makensis_path, &file_path, &state.preprocess_mode)
	else {
		return;
	};

	let mut all_diagnostics = doc.diagnostics.clone();
	all_diagnostics.extend(diagnostics::parse_warnings(&output.stdout, &file_path));
	if let Some(diag) = diagnostics::parse_error(&output.stderr, &file_path) {
		all_diagnostics.push(diag);
	}

	client.publish_diagnostics(doc.uri.clone(), all_diagnostics);
}

fn cast_notification<N: lsp_types::notification::Notification>(
	not: Notification,
) -> Option<N::Params> {
	not.extract::<N::Params>(N::METHOD).ok()
}

#[cfg(test)]
mod tests {
	use super::*;

	use client::Recorder;
	use lsp_types::Hover;
	use lsp_types::notification::Notification as _;
	use serde_json::json;
	use testing::{TEST_URI, position_params, quiet_state, uri, workspace_with};

	fn did_open(uri_str: &str, text: &str) -> Notification {
		Notification::new(
			DidOpenTextDocument::METHOD.to_string(),
			json!({
				"textDocument": {
					"uri": uri_str,
					"languageId": "nsis",
					"version": 1,
					"text": text,
				},
			}),
		)
	}

	fn did_change(uri_str: &str, text: &str) -> Notification {
		Notification::new(
			DidChangeTextDocument::METHOD.to_string(),
			json!({
				"textDocument": { "uri": uri_str, "version": 2 },
				"contentChanges": [{ "text": text }],
			}),
		)
	}

	fn configuration_change(settings: serde_json::Value) -> Notification {
		Notification::new(
			DidChangeConfiguration::METHOD.to_string(),
			json!({ "settings": settings }),
		)
	}

	#[test]
	fn opening_a_document_indexes_it_and_publishes_diagnostics() {
		let client = Recorder::new();
		let mut workspace = Workspace::new();

		handle_notification(
			&client,
			did_open(TEST_URI, "Function myFunc\nFunctionEnd"),
			&mut workspace,
			&mut quiet_state(),
		);

		let doc = workspace.document(&uri(TEST_URI)).unwrap();
		assert_eq!(doc.index.roots().len(), 1);

		let published = client.diagnostics();
		assert_eq!(published.len(), 1);
		assert_eq!(published[0].uri, uri(TEST_URI));
		assert_eq!(published[0].diagnostics, doc.diagnostics);
	}

	/// A change carries the whole document, so the diagnostics that go with it
	/// are computed from the new text, not the text on disk.
	#[test]
	fn changing_a_document_republishes_diagnostics_for_the_new_text() {
		let client = Recorder::new();
		let mut workspace = Workspace::new();
		let mut state = quiet_state();

		handle_notification(
			&client,
			did_open(TEST_URI, "Section main"),
			&mut workspace,
			&mut state,
		);
		handle_notification(
			&client,
			did_change(TEST_URI, "Function myFunc\nFunctionEnd"),
			&mut workspace,
			&mut state,
		);

		let doc = workspace.document(&uri(TEST_URI)).unwrap();
		assert_eq!(doc.text, "Function myFunc\nFunctionEnd");

		let published = client.diagnostics();
		assert_eq!(published.len(), 2);
		assert_eq!(published[1].diagnostics, doc.diagnostics);
	}

	/// The document is the one source of what its text implies, so a warning
	/// cannot outlive the text that produced it: the edit that fixes the script
	/// is the edit that clears the warning.
	#[test]
	fn fixing_the_text_clears_the_warning_it_produced() {
		let client = Recorder::new();
		let mut workspace = Workspace::new();
		let mut state = quiet_state();

		handle_notification(
			&client,
			did_open(TEST_URI, "SubSection foo"),
			&mut workspace,
			&mut state,
		);
		handle_notification(
			&client,
			did_change(TEST_URI, "SectionGroup foo"),
			&mut workspace,
			&mut state,
		);

		let published = client.diagnostics();
		assert_eq!(published[0].diagnostics.len(), 1);
		assert!(published[1].diagnostics.is_empty());
		assert!(
			workspace
				.document(&uri(TEST_URI))
				.unwrap()
				.diagnostics
				.is_empty()
		);
	}

	/// Without a compiler there is nothing to run on save, and the diagnostics
	/// already published stay as they are.
	#[test]
	fn saving_without_a_compiler_says_nothing() {
		let client = Recorder::new();
		let mut workspace = workspace_with(&[(TEST_URI, "Section main")]);

		handle_notification(
			&client,
			Notification::new(
				DidSaveTextDocument::METHOD.to_string(),
				json!({ "textDocument": { "uri": TEST_URI } }),
			),
			&mut workspace,
			&mut quiet_state(),
		);

		assert!(client.is_silent());
	}

	#[test]
	fn a_configuration_change_reloads_the_state_and_says_so() {
		let client = Recorder::new();
		let mut state = quiet_state();

		handle_notification(
			&client,
			configuration_change(json!({ "nsis": { "formatter": { "print_width": 100 } } })),
			&mut Workspace::new(),
			&mut state,
		);

		assert_eq!(state.print_width, 100);
		assert!(client.logs().iter().any(|l| l == "Configuration reloaded"));
	}

	#[test]
	fn unparseable_settings_are_logged_and_left_alone() {
		let client = Recorder::new();
		let mut state = quiet_state();
		state.print_width = 80;

		handle_notification(
			&client,
			configuration_change(json!({ "formatter": { "print_width": "wide" } })),
			&mut Workspace::new(),
			&mut state,
		);

		assert_eq!(state.print_width, 80);
		assert_eq!(client.logs().len(), 1);
		assert!(client.logs()[0].contains("could not be parsed"));
	}

	/// Clients that keep their settings server-side send `null`. There is
	/// nothing to reload and nothing worth logging.
	#[test]
	fn settings_the_client_will_not_send_are_ignored_silently() {
		let client = Recorder::new();

		handle_notification(
			&client,
			configuration_change(serde_json::Value::Null),
			&mut Workspace::new(),
			&mut quiet_state(),
		);

		assert!(client.is_silent());
	}

	#[test]
	fn a_request_is_answered_once() {
		let client = Recorder::new();
		let workspace = workspace_with(&[(TEST_URI, "!include file.nsh")]);

		handle_request(
			&client,
			Request::new(
				1.into(),
				HoverRequest::METHOD.to_string(),
				position_params(TEST_URI, 0, 2),
			),
			&workspace,
			&quiet_state(),
		);

		assert!(client.response::<Hover>().is_some());
	}

	/// A request for a method the server does not implement still gets an
	/// answer, so the client is not left waiting.
	#[test]
	fn an_unknown_request_is_answered_with_method_not_found() {
		let client = Recorder::new();

		handle_request(
			&client,
			Request::new(
				1.into(),
				"workspace/unknownMethod".to_string(),
				json!({}),
			),
			&Workspace::new(),
			&quiet_state(),
		);

		let (code, message) = client.error_response().unwrap();
		assert_eq!(code, METHOD_NOT_FOUND);
		assert!(message.contains("workspace/unknownMethod"));
	}

	/// Invalid parameters are also answered rather than silently dropped.
	#[test]
	fn malformed_params_are_answered_with_invalid_params() {
		let client = Recorder::new();

		handle_request(
			&client,
			Request::new(1.into(), HoverRequest::METHOD.to_string(), json!({})),
			&Workspace::new(),
			&quiet_state(),
		);

		let (code, message) = client.error_response().unwrap();
		assert_eq!(code, INVALID_PARAMS);
		assert!(message.contains(HoverRequest::METHOD));
	}
}
