# winc-nsis

[Winc](https://winc.si) 的 NSIS（Nullsoft Scriptable Install System）语言支持插件与语言服务器源码仓库。

- Winc 插件目录：[`plugins/nsis/`](./plugins/nsis/)（插件标识 `remloyal.nsis`，版本 `0.1.1`）
- 语言服务器源码：[`lsp/`](./lsp/)（`winc-nsis-lsp`，基于 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11）

## 目录结构

```text
winc-nsis/
├── plugins/
│   └── nsis/                     # Winc 插件目录（Winc Registry 注册路径）
│       ├── plugin.json           # 插件清单
│       ├── syntax/               # NSIS / NLF 语法文件
│       ├── install.ps1           # Windows 安装脚本
│       ├── install.sh            # macOS / Linux 安装脚本
│       ├── locales/              # 中英文界面文案
│       ├── CHANGELOG.md
│       ├── LICENSE               # MIT OR Apache-2.0 完整许可文本
│       └── README.md             # 插件功能、安装与使用说明
├── lsp/                          # 语言服务器 Rust 源码
├── .github/workflows/release.yml # 三端构建、Release 与 winc-nsis.zip
├── LICENSE-MIT
├── LICENSE-APACHE
└── README.md
```

仓库本身不提交二进制。推送 `v*` 标签后 GitHub Actions 构建 Windows x64、Linux x64、macOS universal 的 `winc-nsis-lsp` 并发布 Release：

- `winc-nsis-lsp-0.1.1-windows-x64.zip` + `.sha256`
- `winc-nsis-lsp-0.1.1-linux-x64.zip` + `.sha256`
- `winc-nsis-lsp-0.1.1-macos-universal.zip` + `.sha256`
- `winc-nsis.zip` + `.sha256`：包含完整插件目录，并把三平台二进制放进 `bin/{windows-x64,linux-x64,macos-universal}/`，可离线直接使用

`install.ps1` / `install.sh` 会先检查插件内 `bin/<platform>/winc-nsis-lsp`，存在则直接使用；不存在则按 `plugin.json` 的版本从对应 Release 下载对应平台 zip 并校验 SHA-256 后安装到 PATH。

## 安装插件

打开 Winc → **设置 → 插件 → 添加插件**，填入仓库地址：

```text
https://github.com/remloyal/winc-nsis
```

Winc 会跟踪默认分支 `main`，并自动找到 `plugins/nsis` 插件目录。也可以从 GitHub Releases 下载 `winc-nsis.zip`（含三平台二进制，离线可用）或 `remloyal.nsis-<version>.zip` 通过 ZIP 安装。

插件的详细功能、权限说明与语言服务器 PATH 配置见 [`plugins/nsis/README.md`](./plugins/nsis/README.md)。

## 构建与测试

```powershell
cd lsp
cargo test
cargo build --release

# 校验插件清单；本地打包（不含三平台二进制，Release workflow 会生成完整包）
cd ..
winc plugin check plugins/nsis
winc plugin pack plugins/nsis -o remloyal.nsis-0.1.1.zip
```

三端二进制与完整 `winc-nsis.zip` 由 [`.github/workflows/release.yml`](./.github/workflows/release.yml) 在推送 `v*` 标签（或手动 workflow_dispatch）时构建和发布。

## 许可

本仓库采用 **MIT OR Apache-2.0** 双许可，可按需选择其中一种：见 [`LICENSE-MIT`](./LICENSE-MIT) 与 [`LICENSE-APACHE`](./LICENSE-APACHE)。插件目录内的 [`plugins/nsis/LICENSE`](./plugins/nsis/LICENSE) 包含两份完整许可文本及上游 `idleberg/nsis-lsp` 版权声明。
