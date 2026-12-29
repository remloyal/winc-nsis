# winc-nsis-lsp

[Winc](https://winc.si) 使用的 NSIS 语言服务器，是 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11 的修改版（MIT OR Apache-2.0）。它被随附在 `winc-nsis` 插件中，供 Winc 提供 Go to Definition、Find References、悬停提示、补全、文档符号、诊断、格式化、重命名和签名帮助。

## 相对于上游的改动

- **命令行参数**：`--stdio`（兼容）、`--makensis <path>`、`--nsis-dir <dir>`。空值/省略值均可，仍保留上游通过 LSP `initializationOptions` 与 `workspace/didChangeConfiguration` 配置 `makensis.path` 的方式。
- **NSIS 环境解析**：`--makensis` 或 LSP 的 `makensis.path` 可以指向 `makensis.exe`，也可以指向 NSIS 安装目录；支持 `%VAR%` / `${VAR}` 环境变量展开和相对路径（相对 workspace 根目录及打开文件所在目录）。留空时不会自动运行项目内的编译器（项目内的 `NSIS`/`Include` 仅用于头文件解析，并会继续向下查找已安装的 NSIS）；编译器依次查找 `NSIS_MAKENSIS` / `NSISDIR` 等环境变量、常见安装目录与 `PATH`（跳过项目目录内的程序）。需要执行项目内 `makensis` 时必须显式设置路径。
- **安全默认**：保存时诊断默认使用 `safe_ppo`（`makensis -SAFEPPO`），不执行脚本中的 `!system` 等预处理命令；仍可通过 LSP 设置 `diagnostics.preprocess_mode` 改为 `ppo` 或 `none`。
- **递归解析 `!include`**：跟随 `!include` 读取未打开的头文件，支持 `${NSISDIR}`、`${__FILEDIR__}`、`${__FILE__}`、已扫描的 `!define` / `!undef`（含 `/ifndef` 标记）、`!addincludedir`、`/NONFATAL`、`/CHARSET=` 参数，以及 GBK 编码头文件。头文件作为合成文档进入符号索引，因此宏、`!define`、Function、Var 可以从 `.nsi` 跳转到 `NSIS\Include` / `NSIS\Contrib\Modern UI 2` 等未打开的文件，并支持跨这些文件的 Find References。
- **include 跳转**：光标位于 `!include` 指令或路径（包括引号）内时，Go to Definition 直接打开被包含文件。
- **扩展 LSP 能力**：新增 `textDocument/declaration`、`textDocument/typeDefinition`、`textDocument/implementation`（等价到 Go to Definition），`textDocument/inlayHint`（在 `!include` 行尾显示解析到的目标路径），以及 `textDocument/semanticTokens/full`（为 Function / Macro / Variable / Section / Label / Define 用户符号提供基础语义标记）。
- **生命周期**：收到 `didClose` 时移除对应文档；重新打开或修改 `.nsi` 时自动刷新 include 闭包；`rename` 仅编辑编辑器已打开的文件，避免修改未打开的系统头文件。
- **include 顺序**：定义搜索优先当前文件，其次按照 include 图广度优先查找，再查找其它已打开文档。

## 构建

```powershell
cargo test
cargo build --release
```

三端（Windows x64、Linux x64、macOS universal）构建由仓库根目录 `.github/workflows/release.yml` 完成。本机构建后可直接运行 `..\plugins\nsis\install.ps1`（或 `sh ..\plugins\nsis\install.sh`）安装到 PATH；如果插件目录内没有 `bin/<platform>/winc-nsis-lsp`，脚本会从对应版本 GitHub Release 下载并校验。

## 配置

- 命令行：`winc-nsis-lsp --stdio --makensis "NSIS\makensis.exe"`，或 `--nsis-dir "D:\tools\NSIS"`。
- LSP `initializationOptions` / `workspace/didChangeConfiguration`：`{ "makensis": { "path": "...", "dir": "..." } }`，也可包在 `nsis` 键下；其他选项（`diagnostics`、`formatter`）与上游相同。
- 日志（`window/logMessage`）会显示实际使用的 `makensis` 与 NSIS include 目录，例如 `Using makensis: ...`、`Using NSIS include directory: ...`。

## 已知限制

- 条件编译（`!if`/`!ifdef`）不求值；所有分支里的 `!include` 与符号都会进入索引。
- 不解析 NSIS 的 `\` 行续接跨行 `!include`（单行 include 和 MUI2 / LogicLib 等常见头文件均不受影响）。
- 由运行时变量或非标准宏动态拼出的 include 路径无法解析。
- 未在编辑器中打开的 include 文件在外部被修改后，需要保存/重新打开当前脚本或重启语言服务器才会刷新。

## 许可

MIT OR Apache-2.0，原始版权归 Jan T. Sott 及 idleberg/nsis-lsp 贡献者所有；详见 `LICENSE-MIT`、`LICENSE-APACHE`。
