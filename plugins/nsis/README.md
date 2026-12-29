# winc-nsis

[Winc](https://winc.si) 的 NSIS（Nullsoft Scriptable Install System）语言支持插件：语法高亮、注释、编辑器默认值，以及带**跨文件引用跳转**的 NSIS 语言服务器。

插件标识：`remloyal.nsis`，版本：`0.1.1`，要求 Winc `>= 0.4.0`。

仓库：<https://github.com/remloyal/winc-nsis>

## 功能

### 语言服务器（跨文件跳转与查找引用）

插件随附并启动 `winc-nsis-lsp`（基于 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11 的修改版，源码见仓库根目录 [`lsp/`](../../lsp/)）：

- **Go to Definition**（VS Code 键位 `F12`，IntelliJ 键位 `Ctrl+B`，或 `Ctrl+单击`）：
  - 在 `!include "MUI2.nsh"` 的指令或路径上跳转到被包含的文件；例如 `build.nsi` 的 `!include "MUI2.nsh"` → `NSIS\Include\MUI2.nsh`，再点其中的 `!include "${NSISDIR}\Contrib\Modern UI 2\MUI2.nsh"` 进入实际实现。
  - 宏与 `!define`：`!insertmacro MUI_PAGE_WELCOME` / `${If}` / `${EndIf}` / `${nsProcess::FindProcess}` 等跳转到 `NSIS\Contrib\Modern UI 2\Pages\*.nsh`、`NSIS\Include\LogicLib.nsh`、`NSIS\Include\nsProcess.nsh` 等未打开的头文件中的定义。
  - 函数、变量与自定义宏：`Call getSid`、`Function FindProcess`、`$POWER`、`${APP_NAME}`、`!define MUI_PAGE_CUSTOMFUNCTION_SHOW FindProcess` 等在当前脚本或 include 闭包中定位。
  - 预处理器会解析 `!include`（含 `/NONFATAL`、`/CHARSET=`、引号路径）、`!define` / `!undef`（可用于 include 路径）、`!addincludedir`、`${NSISDIR}`、`${__FILEDIR__}`、`${__FILE__}`，递归加载未打开的头文件（含 GBK 编码头文件）。
- **Go to Declaration / Type Definition / Implementation**：Winc 0.4 支持这些请求；NSIS 没有独立的声明/类型/实现关系，本服务器将它们等价到 Go to Definition（同样支持 `!include` 路径跳转）。
- **Inlay Hints（内联提示）**：在 `!include` 行尾显示解析到的目标路径（例如 `→ NSIS\Include\MUI2.nsh`）；需在 Winc 设置中开启 `lsp.inlayHints`。
- **Semantic Tokens（语义标记）**：为 NSIS 用户符号（函数、宏、变量、Section/标签）提供基础语义着色。
- **Find References**（`Shift+F12` / `Alt+F7`）：在已打开脚本和 include 闭包（含未打开头文件）中查找定义/宏/函数/变量的引用。
- 语言服务器其他能力（来自 nsis-lsp）：悬停文档、补全、文档符号、保存时调用 `makensis -SAFEPPO` 的安全预处理诊断、格式化（`Format Document`）、重命名（仅修改已打开文件，不修改未打开的头文件）、签名帮助、代码操作。

### 语法高亮与编辑体验

- **NSIS 脚本**（`.nsi`、`.nsh`、`.bnsi`、`.bnsh`）
  - 语法高亮：
    - 编译器属性与指令：`Name`、`OutFile`、`InstallDir`、`RequestExecutionLevel`、`Manifest*`、`VI*`、`PageEx`、`Section`、`Function`、`Var` 等
    - 运行时指令：`StrCpy`、`MessageBox`、`File`、`SetOutPath`、`WriteRegStr`、`ExecWait`、`IntCmp` 等，以及已弃用的兼容指令
    - 预处理器命令（`!define`、`!include`、`!macro`、`!if`/`!ifdef`、`!else if`、`!insertmacro` 等）
    - 插件调用（`nsDialogs::Create`、`nsProcess::_FindProcess`、`System::Call` 等）
    - 回调（`.onInit`、`un.onInit`、`.onInstSuccess` 等）与标签（`MyLabel:`）
    - 变量（`$INSTDIR`、`$R0`、`$0`、`$%TEMP%`）、宏引用（`${APP_NAME}`）、语言字符串（`$(^Name)`）
    - 双引号 / 单引号 / 反引号字符串及其中的插值、转义（`$\"`、`$\r`、`$\n`、`$$` 等）
    - 数字、运算符、注册表根键、文件属性、MessageBox / 控件 ID、常用选项常量、命令行标志（`/r`、`/GLOBAL`、`/oname=` 等）
    - 行注释（`;`、`#`）、块注释（`/* ... */`）、反斜杠续行；字符串可跨行
    - 基于上下文的着色：`Function` / `Call` / `Goto` 后的函数名、`Var` 后的变量名、`!define` / `!insertmacro` / `!ifdef` 后的宏名、`Page custom` 后的自定义页面函数等
  - 编辑器默认值：2 空格缩进、支持单引号/反引号字符串、包围选区字符
  - 注释配置：行注释 `;` 与 `#`，块注释 `/* */`
- **NSIS Language File**（`.nlf`）：独立语言定义，高亮行首 `#` 注释、`$(...)`、`$_CLICK`、`%s`、`&Next`、转义序列与数字。`.nlf` 仅高亮，不启用语言服务器。

## LSP 能力说明（v0.1.1 当前）

| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 代码补全 Completion | 已支持 | NSIS 指令、预处理器命令、常量等补全 |
| 悬浮提示 Hover | 已支持 | 内置 NSIS 指令文档与弃用提示 |
| 签名帮助 Signature Help | 已支持 | NSIS 指令参数提示 |
| 跳转到定义 Go to Definition | 已支持 | 含 `!include` 路径跳转与头文件符号 |
| 跳转到声明 Declaration | 已支持（等价定义） | NSIS 无独立声明概念，等价到 Go to Definition |
| 跳转到类型定义 Type Definition | 已支持（等价定义） | NSIS 无类型系统，等价到 Go to Definition |
| 跳转到实现 Implementation | 已支持（等价定义） | NSIS 无接口/实现分离，等价到 Go to Definition |
| 查找引用 References | 已支持 | 已打开脚本 + include 闭包头文件 |
| 文档符号 Document Symbols | 已支持 | Function / Macro / Variable / Section / Label / Define |
| 诊断 Diagnostics | 部分 | 编辑时弃用警告；保存时调用 `makensis -SAFEPPO`（默认 `safe_ppo`）做预处理诊断 |
| 代码操作 Code Action | 部分 | 已弃用指令的快速修复 |
| 格式化 Formatting | 部分 | 整篇文档格式化；未实现范围格式化与输入时格式化 |
| 重命名 Rename | 部分 | 仅修改编辑器已打开的文件；定义在未打开头文件时拒绝 |
| 内联提示 Inlay Hints | 已支持 | 在 `!include` 行尾显示解析到的目标路径（需开启 `lsp.inlayHints`） |
| 语义标记 Semantic Tokens | 已支持（基础） | 用户符号的 function / macro / variable / namespace 标记 |
| 代码透镜 Code Lens | 未实现 | Winc 0.4 手册未见对应支持 |
| 调用层次 Call Hierarchy | 未实现 | Winc 0.4 手册未见对应支持 |
| 范围/输入时格式化 Range/On-Type Formatting | 未实现 | 格式化器仅支持整篇文档；Winc 0.4 手册未见对应入口 |

## 文件结构

```text
winc-nsis/                   # GitHub 仓库根目录
├── plugins/
│   └── nsis/                # Winc 插件目录（Winc Registry 注册路径）
│       ├── plugin.json      # Winc 插件清单（语言、语言服务器、权限、设置）
│       ├── syntax/
│       │   ├── nsis.syntax  # NSIS 脚本语法（Winc limn）
│       │   └── nlf.syntax   # NSIS Language File 语法
│       ├── install.ps1      # Windows 安装脚本（自带二进制或从 Release 下载）
│       ├── install.sh       # macOS / Linux 安装脚本
│       ├── locales/
│       │   ├── en-US.json   # 英文界面文案
│       │   └── zh-CN.json   # 中文界面文案
│       ├── CHANGELOG.md     # 版本更新记录
│       ├── LICENSE          # MIT OR Apache-2.0 完整许可文本
│       └── README.md
├── lsp/                     # 语言服务器源码（nsis-lsp-winc，基于 idleberg/nsis-lsp）
│   ├── Cargo.toml
│   ├── src/
│   └── ...
├── .github/workflows/       # GitHub Actions：三端构建与 Release
├── LICENSE-MIT              # MIT 许可（包含上游 nsis-lsp 版权声明）
├── LICENSE-APACHE           # Apache-2.0 许可
└── README.md                # 仓库说明
```

> 仓库本身不提交二进制。GitHub Release 提供三平台单独压缩包（`winc-nsis-lsp-<version>-windows-x64.zip`、`linux-x64`、`macos-universal` 及各自 `.sha256`）和总的 `winc-nsis.zip`；`winc-nsis.zip` 内含整个插件目录并在 `bin/{windows-x64,linux-x64,macos-universal}/` 放入三平台语言服务器，下载后可直接离线安装。
>
> Winc 以 `plugin.json` 的 `"id": "remloyal.nsis"` 识别插件，目录名不影响安装。通过 Git URL 添加仓库 `https://github.com/remloyal/winc-nsis` 时，Winc 会自动找到 `plugins/nsis`。

## 安装

### 1. 安装语言服务器可执行文件到 PATH

Winc 的语言服务器 `command` 不能引用插件目录中的程序（只接受 PATH 中的程序名或绝对路径），因此需要把 `winc-nsis-lsp` 放到 PATH 中的目录。插件自带安装脚本 `install.ps1`（Windows）与 `install.sh`（macOS / Linux）：

```powershell
# Windows：在仓库根目录运行
powershell -ExecutionPolicy Bypass -File .\plugins\nsis\install.ps1
# 或在已安装的插件目录内运行
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

```sh
# macOS / Linux：在仓库根目录或已安装的插件目录内运行
sh plugins/nsis/install.sh
sh ./install.sh
```

脚本逻辑相同：

1. 如果插件目录内存在对应平台的 `bin/<platform>/winc-nsis-lsp`（例如从 `winc-nsis.zip` 安装），直接使用它，不联网；
2. 否则读取 `plugin.json` 的版本，从 GitHub Release 下载 `winc-nsis-lsp-<version>-<platform>.zip`、校验同版本 `.sha256`，解压后再安装；
3. 复制到 PATH 目录：Windows 优先 `%LOCALAPPDATA%\Programs\winc\bin`、`%USERPROFILE%\.cargo\bin`、`%USERPROFILE%\.local\bin` 等已存在且在 PATH 的目录，否则创建 `%LOCALAPPDATA%\Programs\winc-nsis\bin` 并写入用户 PATH；macOS/Linux 优先 `~/.local/bin`、`~/bin`、`/usr/local/bin` 中已存在且在 PATH 的目录，否则创建 `~/.local/bin` 并追加到 `~/.profile` / `~/.zshrc` / `~/.bashrc`。

也可以在 Winc 命令面板运行 **NSIS: 将语言服务器安装到 PATH**（对应 `install-lsp` 命令），无需手动执行脚本；另有 **NSIS: 显示语言服务器版本**（`server-version`）可用于确认 PATH 中的可执行文件版本。离线时请手动下载对应 Release 压缩包并放到 PATH 目录（或使用带 `bin/` 的 `winc-nsis.zip` 安装）。

`install.sh` 内部使用 `curl`（或 `wget`）下载、`unzip`（或 `python3 -m zipfile`）解压、`sha256sum` / `shasum` 校验；这是本插件唯一的网络访问，只访问 `github.com/remloyal/winc-nsis/releases/`。

如果尚未安装 `winc-nsis-lsp`，插件页会提示缺少该程序并提供安装按钮（调用 `install-lsp` 命令）；由于插件的 `requires` 已绑定该安装命令，安装命令本身在程序缺失时仍可运行。安装完成后重启 Winc。

### 2. 安装 Winc 插件

1. **通过 GitHub 安装（推荐）**：打开 Winc → **设置 → 插件 → 添加插件**，填入仓库地址 `https://github.com/remloyal/winc-nsis`。Winc 会读取默认分支 `main`，后续在 Installed 里点 Update 即可拉取更新。
2. **通过 ZIP / 本地目录安装**：
   - 从 GitHub Release 下载 `winc-nsis.zip`（内含插件文件与 `bin/` 下的三平台语言服务器），在 Winc → **设置 → 插件 → 添加插件** 中选择 **选择 ZIP 压缩包**；
   - 或者使用仓库内插件目录打包（不含二进制，安装时需要联网下载；也可先运行 `install.ps1` / `install.sh` 放到 PATH）：

     ```powershell
     winc plugin pack plugins/nsis -o remloyal.nsis-0.1.1.zip
     ```
   - 在 Winc 添加插件时也可以选择 **选择插件所在目录** 选中 `plugins/nsis` 目录。
3. Winc 首次会要求批准插件运行 `winc-nsis-lsp`（语言服务器）、`powershell`（Windows 安装脚本）与 `sh`（macOS/Linux 安装脚本）的 `process` 权限，确认启用插件。
4. 如果还没有把 `winc-nsis-lsp` 放到 PATH，可运行命令 **NSIS: 将语言服务器安装到 PATH**，然后重启 Winc 并确认进程权限。

也可手动安装：关闭 Winc，把 `plugins/nsis` 里的插件文件（或 `winc-nsis.zip` 解压后的内容）复制到 `%APPDATA%\winc\plugins\remloyal.nsis\`（确保 `plugin.json` 存在），再启动 Winc。

### 3. 启用语言服务器

- 确保 Winc 的 **设置 → 语言服务器** 已开启（`config.json` 中 `lsp.enabled` 为 `true`）。若 `lsp.autoStart` 为 `false`，打开项目时 Winc 会询问是否为项目启用语言服务器，选择启用。
- 打开项目文件夹 `D:\project\nsis_build`（或任意 NSIS 项目）并打开 `.nsi` 文件。状态栏会显示 NSIS 语言服务器状态；如提示选择服务器，选择 `winc-nsis-lsp`。
- 若 Winc 之前运行过旧版插件，更新后需要重新批准新增的 `winc-nsis-lsp` 进程权限。

## 设置 NSIS 路径与环境

插件不需要预先在系统 PATH 中安装 NSIS。默认留空时会读取项目内的 `NSIS\Include` 目录来解析头文件，但**不会自动运行项目内的 `makensis` 编译器**（避免克隆仓库中的恶意脚本在保存时被执行）。在包含项目内 NSIS 的工程（例如 `D:\project\nsis_build`）中，留空时日志会显示：

```text
Using NSIS include directory: D:\project\nsis_build\NSIS
```

如果同时显式设置 `makensisPath` 为 `NSIS\makensis.exe`，才会运行该编译器并显示：

```text
Using makensis: D:\project\nsis_build\NSIS\makensis.exe
Using NSIS include directory: D:\project\nsis_build\NSIS
```

（可在 Winc 的日志/输出面板中确认。）

自动查找顺序：

1. **插件设置**：Winc 设置 → 插件 → NSIS 的 **NSIS 路径（makensis.exe）**（`makensisPath`）；同样显示在 设置 → 语言服务器 中。
   - 可填 `makensis.exe` 的路径或 NSIS 安装目录（绝对路径、相对工作区根目录或打开文件目录的路径，如 `NSIS\makensis.exe`）。
   - 支持 `%变量%` 与 `${变量}` 形式的环境变量展开（例如 `%NSISDIR%\makensis.exe`）。
   - **只有显式设置路径时才会执行项目内的编译器**。
   - 留空（默认）表示自动探测：读取项目内 `NSIS\Include`（仅头文件）并查找全局安装的 makensis。
2. **LSP 设置**（可选，优先级低于插件设置）：Winc 用户配置 `config.json` 或项目 `.winc/config.json` 中 `lsp.servers.winc-nsis-lsp`：

   ```json
   {
     "lsp": {
       "servers": {
         "winc-nsis-lsp": {
           "settings": {
             "makensis": { "path": "D:\\project\\nsis_build\\NSIS\\makensis.exe" }
           }
         }
       }
     }
   }
   ```

   也可使用 `initializationOptions`；`makensis.path` / `makensis.dir` 均支持。注意项目的 `.winc/config.json` 修改后 Winc 会再次请求项目信任确认。

3. **项目内头文件探测**：从工作区根目录、打开文件所在目录逐级向上查找真正的 NSIS 头文件目录（如 `NSIS\Include\MUI2.nsh`、`LogicLib.nsh`）；仅用于读取头文件，不执行其中的任何程序。找不到编译器时会继续搜索，不会在普通 C/C++ 项目的 `include`/`bin` 目录处停止。
4. **环境变量**：`NSIS_MAKENSIS` / `MAKENSIS`（可执行文件）、`NSISDIR` / `NSIS_DIR`（安装目录）；这些由用户环境显式配置的路径可用于运行编译器。
5. **常见安装位置与 PATH**：`%ProgramFiles(x86)%\NSIS`、`%ProgramFiles%\NSIS`、`%LOCALAPPDATA%\Programs\NSIS`，最后是 PATH 中的 `makensis`（项目目录内的路径会被跳过，除非在插件设置中显式指定）。Unix 上 `/usr/bin/makensis` 会推导出 `/usr/share/nsis` 头文件目录。

保存时的诊断默认使用 `safe_ppo`（`makensis -SAFEPPO`），不会执行脚本里的 `!system` 等预处理命令；可在 Winc 的 LSP 设置中通过 `diagnostics.preprocess_mode` 改为 `ppo` 或 `none`。

NSIS 的 include 搜索目录由找到的 `makensis.exe` 或项目内的 `NSIS\Include` 推导；`!include` 依次在当前文件目录、`!addincludedir`、`${NSISDIR}\Include` 等位置解析。

### 使用示例（`build.nsi`）

以示例工程 `D:\project\nsis_build` 的 `build.nsi` 为例（按 VS Code 键位）：

- 光标放在 `!include "MUI2.nsh"` → `F12`：打开 `NSIS\Include\MUI2.nsh`；再在新文件第 1 行的 `!include "${NSISDIR}\Contrib\Modern UI 2\MUI2.nsh"` 上按 `F12` 进入实现。
- `!insertmacro MUI_PAGE_WELCOME` → `F12`：定位到 `NSIS\Contrib\Modern UI 2\Pages\Welcome.nsh` 第 90 行附近的 `!macro MUI_PAGE_WELCOME`。
- `${if}` / `${EndIf}` → `F12`：定位到 `NSIS\Include\LogicLib.nsh` 中的对应 `!define` 行。
- `Call getSid` → `F12`：定位到 `build.nsi` 中的 `Function getSid`；`$POWER` → `Var POWER`。
- `!define MUI_PAGE_CUSTOMFUNCTION_SHOW FindProcess` 中的 `FindProcess` → `F12`：定位到 `Function FindProcess`。
- 光标放在任意定义/引用上按 `Shift+F12` 查找引用（包含未打开的 include 头文件）。

## 验证

```powershell
# 插件清单与语法检查（需要 winc-nsis-lsp 已在 PATH，以验证 requires）
winc plugin check plugins/nsis
# 0 个错误，0 个警告

# 打包（仓库内置文件，不含三平台二进制；完整包由 Release workflow 生成）
winc plugin pack plugins/nsis -o remloyal.nsis-0.1.1.zip

# 语言服务器单元测试（Windows / Linux / macOS 均支持）
cd lsp
cargo test
cargo build --release
```

已验证内容：

- Winc 0.4.0：`winc plugin check` 0 错误 0 警告；语法编译检查（错误语法会使 check 失败）；ZIP 解压后检查一致。
- `lsp/` 单元测试覆盖 include 解析/递归、GBK 解码、相对路径与 `NSISDIR`、`!addincludedir`、循环引用、注释忽略、Unix/Windows 路径分隔符；环境探测测试覆盖相对 `NSIS\makensis.exe` 解析、目录/文件设置、项目内自动探测与 Unix `share/nsis` 布局；Workspace 测试覆盖 include 跳转与合成文档生命周期。
- 使用 LSP stdio 探针在真实 `build.nsi`（GBK 编码）上验证：`!include` 路径与关键字跳转、`MUI_PAGE_WELCOME`→`Welcome.nsh:90`、`MUI_PAGE_DIRECTORY`→`Directory.nsh:68`、`${if}`/`${EndIf}`→`LogicLib.nsh`、`Call getSid`→`build.nsi:599`、`$POWER`→`Var POWER`、`Function FindProcess`、引用查找，以及 `didChange` 删除/恢复 include、`didClose`/重新打开后的行为；`--makensis` 显式相对路径、空值和省略参数三种方式均解析到 `D:\project\nsis_build\NSIS\makensis.exe`。

## 为什么不是 Winc 代码插件

Winc 的**声明式插件**可以通过 `contributes.languageServers` 接入原生语言服务器协议，从而使用 Winc 自带的 Go to Definition（`F12` / `Ctrl+B` / `Ctrl+单击`）、Find References（`Shift+F12`）、悬停、补全、诊断、格式化等能力。

Winc 0.4.0 的**代码插件**（`type: "code"`）的 `main` 进程可以用 `${plugin:dir}` 启动插件目录内的程序，但它不提供定义/引用导航协议；它面向自定义命令、页面、装饰、补全和格式化，跳转只能通过自定义命令调用 `winc/openFile` 自行实现，无法接管原生 `F12` / `Ctrl+单击` / `Shift+F12`。同时 `languageServers[].command` 在两种插件类型下都只允许 PATH 中的程序名或绝对路径（明确禁止 `${plugin:dir}`，`winc plugin check` 会报错）。因此本插件采用「声明式插件 + 独立语言服务器 + 安装到 PATH」的组合；`install.ps1` / `install.sh` 与两个命令仅负责部署/检查语言服务器，不改变语言服务器协议接入方式。

- 能力验证（Node LSP 探针，真实 `build.nsi`）：初始化声明 `declarationProvider`、`typeDefinitionProvider`、`implementationProvider`、`inlayHintProvider`、`semanticTokensProvider`（legend: function/macro/variable/namespace）；`MUI_PAGE_WELCOME` 与 `!include "MUI2.nsh"` 的 definition/declaration/typeDefinition/implementation 均返回正确文件；`textDocument/inlayHint` 返回 10 个 include 目标提示（如 `→ NSIS\Include\MUI2.nsh`）；`semanticTokens/full` 返回 1380 个整数（276 个 token）。`cargo test` 262 passed。

## 已知限制

- 语言服务器只对 `.nsi` / `.nsh` / `.bnsi` / `.bnsh` 启用；`.nlf` 仅语法高亮。
- 条件编译（`!if` / `!ifdef`）不求值：所有分支中的 `!include` 和符号都会进入 include 闭包与索引。
- 不支持将 `!include` 路径用 `\` 跨行续写（NSIS 常见头文件不受影响）。
- 由运行时变量拼出的动态 include 路径无法解析。
- 未在编辑器中打开的 include 头文件在外部被修改后，需要保存/重新打开当前脚本（或重启语言服务器）刷新；语言服务器不监视文件系统。
- `rename` 仅修改编辑器已打开的文件；从脚本中重命名仅定义在未打开头文件里的宏/关键字时会被拒绝，避免破坏系统头文件。
- Release 提供 Windows x64、Linux x64 与 macOS universal（x64 + arm64）的 `winc-nsis-lsp`；其它架构需自行用 `lsp/` 源码编译并在 PATH 中提供 `winc-nsis-lsp`。
- 仓库本身不提交二进制；从 Git URL 或 Winc Registry 安装后，需要运行一次安装命令（联网下载对应版本 Release）才能启用语言服务器；从 `winc-nsis.zip` 或手动放入 `bin/` 时可直接离线安装。
- `winc-nsis-lsp` 会调用本机的 `makensis`（Linux 常见为 `/usr/bin/makensis`、头文件位于 `/usr/share/nsis`）生成保存时诊断，未安装 makensis 时其余功能仍可用。
- 语法高亮本身的限制：`Page custom First Second` 只有第一个自定义页面函数通过上下文着色；参数位置的跳转标签、`!define | ...` 等符号宏名不能被 limn 规则单独识别。

- LSP 能力范围：未实现 Code Lens、Call Hierarchy、Range/On-Type Formatting；Declaration/Type Definition/Implementation 按 NSIS 语义等价到 Go to Definition；Semantic Tokens 为基础版，仅标注用户符号（指令关键字由语法高亮负责）。

## 参考资料

- NSIS 官方文档：<https://nsis.sourceforge.io/Docs/>
- [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp)（语言服务器上游，原许可 MIT OR Apache-2.0）
- idleberg 的 NSIS 语言支持项目：<https://github.com/idleberg/zed-nsis-extension>、<https://github.com/idleberg/vscode-nsis>、<https://github.com/idleberg/sublime-lsp-nsis>、<https://github.com/idleberg/nova-nsis>、<https://github.com/idleberg/pulsar-language-nsis>、<https://github.com/idleberg/tree-sitter-nsis>
- Winc 源码与手册（`crates/winc-syntax/languages/README.md`、<https://winc.si/manual/>）

## 许可

本插件与 `lsp/` 源码采用 **MIT OR Apache-2.0** 双许可，可按需选择其中一种：插件目录内提供完整文本 [`LICENSE`](./LICENSE)，仓库根目录保留 [`LICENSE-MIT`](../../LICENSE-MIT) 与 [`LICENSE-APACHE`](../../LICENSE-APACHE)。`winc-nsis-lsp` 为 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11 的修改版，沿用上游双许可并保留其版权声明。
