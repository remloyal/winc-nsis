# Changelog

## 0.1.0 - 2026-12-29

- 首个公开版本，可通过 GitHub 仓库直接安装到 Winc。
- NSIS / NLF 语法高亮、注释配置与编辑器默认设置。
- 支持 Windows x64、Linux x64 与 macOS universal 的 `winc-nsis-lsp` 语言服务器（基于 idleberg/nsis-lsp 0.5.11）：跨文件 Go to Definition、Declaration / Type Definition / Implementation、Find References、Inlay Hints、Semantic Tokens、Hover、Completion、Document Symbols、保存时诊断、格式化、重命名、签名帮助与代码操作。
- 安装脚本优先使用插件自带的平台二进制，没有时按版本从 GitHub Release 下载并校验 SHA-256；Release 同时提供 `winc-nsis.zip`（内含三平台二进制）与各平台单独包。
- 支持递归解析 `!include`、`!define` / `!undef`、`!addincludedir`、`${NSISDIR}` 等，并读取 GBK 编码头文件；兼容 Windows 与 Unix 路径分隔符。
- 修复非 ASCII 脚本崩溃、未响应 LSP 请求、makensis 警告解析与函数回调引用漏检。
