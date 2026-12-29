# 第三方声明 / Third-party notices

## winc-nsis-lsp.exe

`bin/winc-nsis-lsp.exe` 是 [idleberg/nsis-lsp](https://github.com/idleberg/nsis-lsp) v0.5.11 的修改版，按 MIT OR Apache-2.0 许可分发。

在此基础上做了以下修改（源码见仓库根目录 `nsis-lsp-winc/`）：

- 增加 `--stdio`、`--makensis`、`--nsis-dir` 命令行参数；
- 解析 `makensis.exe` / NSIS 安装目录：支持相对工作区或打开文件解析、项目内 `NSIS\makensis.exe` / `NSIS\Bin\makensis.exe` 自动查找、环境变量 `NSIS_MAKENSIS` / `NSISDIR` 以及常见安装位置；
- 递归解析 `!include`、`!define` / `!undef`（用于 include 路径展开）、`!addincludedir`、`${NSISDIR}` / `${__FILEDIR__}` / `${__FILE__}`，把未打开的 NSIS 头文件作为合成文档纳入符号索引；
- 基于 include 关系搜索定义，支持跨头文件的 `!macro` / `!define` / `Function` / `Var` 跳转与 `Find References`；
- `Go to Definition` 支持 `!include` 指令（含引号和路径）直接跳转到目标文件；
- 支持 GBK 编码的 NSIS 头文件读取，处理 `didClose`，限制重命名只修改编辑器已打开的文件。

原始 nsis-lsp：

- Copyright Jan T. Sott 及贡献者
- 许可：MIT OR Apache-2.0
- MIT 许可文本：[`LICENSE-NSIS-LSP-MIT`](LICENSE-NSIS-LSP-MIT)
- Apache-2.0 许可文本：[`LICENSE-NSIS-LSP-APACHE`](LICENSE-NSIS-LSP-APACHE)

## 语法参考

NSIS 语法高亮规则参考了 NSIS 官方文档以及 idleberg 的 NSIS 语言支持项目（zed-nsis-extension、vscode-nsis、sublime-lsp-nsis、nova-nsis、pulsar-language-nsis、tree-sitter-nsis），规则文件为独立编写。
