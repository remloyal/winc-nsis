# winc-nsis

[Winc](https://winc.si) 的 NSIS（Nullsoft Scriptable Install System）语言支持插件与语言服务器源码仓库。

- Winc 插件目录：[`plugins/nsis/`](./plugins/nsis/)（插件标识 `remloyal.nsis`，版本 `0.1.0`）
- 语言服务器源码：[`lsp/`](./lsp/)（`winc-nsis-lsp`，基于 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11）

## 目录结构

```text
winc-nsis/
├── plugins/
│   └── nsis/                     # Winc 插件目录（Winc Registry 注册路径）
│       ├── plugin.json           # 插件清单
│       ├── syntax/               # NSIS / NLF 语法文件
│       ├── bin/winc-nsis-lsp.exe # 随附语言服务器（Windows x64）
│       ├── install.ps1           # 将语言服务器安装到 PATH
│       ├── locales/              # 中英文界面文案
│       ├── CHANGELOG.md
│       ├── LICENSE               # MIT OR Apache-2.0 完整许可文本
│       └── README.md             # 插件功能、安装与使用说明
├── lsp/                          # 语言服务器 Rust 源码
├── LICENSE-MIT
├── LICENSE-APACHE
└── README.md
```

## 安装插件

打开 Winc → **设置 → 插件 → 添加插件**，填入仓库地址：

```text
https://github.com/remloyal/winc-nsis
```

Winc 会跟踪默认分支 `main`，并自动找到 `plugins/nsis` 插件目录。也可以从 GitHub Releases 下载 `remloyal.nsis-<version>.zip` 通过 ZIP 安装。

插件的详细功能、权限说明与语言服务器 PATH 配置见 [`plugins/nsis/README.md`](./plugins/nsis/README.md)。

## 构建与测试

```powershell
cd lsp
cargo test
cargo build --release

# 将新构建的语言服务器放入插件目录
copy target\release\winc-nsis-lsp.exe ..\plugins\nsis\bin\winc-nsis-lsp.exe

# 校验并打包插件
winc plugin check plugins/nsis
winc plugin pack plugins/nsis -o remloyal.nsis-0.1.0.zip
```

## 许可

本仓库采用 **MIT OR Apache-2.0** 双许可，可按需选择其中一种：见 [`LICENSE-MIT`](./LICENSE-MIT) 与 [`LICENSE-APACHE`](./LICENSE-APACHE)。插件目录内的 [`plugins/nsis/LICENSE`](./plugins/nsis/LICENSE) 包含两份完整许可文本及上游 `idleberg/nsis-lsp` 版权声明。
