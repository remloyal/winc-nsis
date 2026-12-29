#!/bin/sh
# 将 winc-nsis-lsp 安装到 PATH 目录。
# 优先使用插件自带的 bin/<platform>/winc-nsis-lsp；没有时从对应版本的 GitHub Release 下载并校验 SHA-256。
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
version=$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$root/plugin.json" | head -n 1)
if [ -z "$version" ]; then
  echo "无法从 plugin.json 读取 version" >&2
  exit 1
fi

os=$(uname -s 2>/dev/null || echo unknown)
arch=$(uname -m 2>/dev/null || echo unknown)
case "$os" in
  Darwin)
    platform="macos-universal"
    ;;
  Linux)
    case "$arch" in
      x86_64|amd64) platform="linux-x64" ;;
      *)
        echo "暂不支持当前 Linux 架构：$arch（目前仅提供 linux-x64）" >&2
        exit 1
        ;;
    esac
    ;;
  *)
    echo "暂不支持当前系统：$os" >&2
    exit 1
    ;;
esac

local_bin="$root/bin/$platform/winc-nsis-lsp"
tmp=""
cleanup() {
  if [ -n "$tmp" ] && [ -d "$tmp" ]; then
    rm -rf "$tmp"
  fi
}
trap cleanup EXIT INT TERM

source_bin=""
if [ -f "$local_bin" ]; then
  source_bin="$local_bin"
  echo "使用插件自带的语言服务器：$source_bin"
else
  asset="winc-nsis-lsp-$version-$platform.zip"
  base="https://github.com/remloyal/winc-nsis/releases/download/v$version"
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/winc-nsis.XXXXXX")
  echo "未找到自带二进制，正在下载 $base/$asset ..."
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$tmp/$asset" "$base/$asset"
    curl -fsSL --retry 3 -o "$tmp/$asset.sha256" "$base/$asset.sha256"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$tmp/$asset" "$base/$asset"
    wget -q -O "$tmp/$asset.sha256" "$base/$asset.sha256"
  else
    echo "需要 curl 或 wget 下载语言服务器；也可以手动下载 $base/$asset 并放到 PATH 目录" >&2
    exit 1
  fi
  expected=$(head -n 1 "$tmp/$asset.sha256" | awk '{print $1}' | tr 'A-F' 'a-f')
  if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$asset" | awk '{print $1}')
  elif command -v shasum >/dev/null 2>&1; then
    actual=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')
  else
    echo "缺少 sha256sum 或 shasum，无法校验下载" >&2
    exit 1
  fi
  if [ "$actual" != "$expected" ]; then
    echo "校验失败：$asset 的 SHA-256 不匹配" >&2
    exit 1
  fi
  unpacked="$tmp/unpacked"
  mkdir -p "$unpacked"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$tmp/$asset" -d "$unpacked"
  elif command -v python3 >/dev/null 2>&1; then
    python3 -m zipfile -e "$tmp/$asset" "$unpacked"
  else
    echo "需要 unzip 或 python3 解压 $asset" >&2
    exit 1
  fi
  found=$(find "$unpacked" -type f -name 'winc-nsis-lsp' | head -n 1)
  if [ -z "$found" ]; then
    echo "压缩包中没有 winc-nsis-lsp" >&2
    exit 1
  fi
  source_bin="$found"
fi

install_dir=""
for dir in "$HOME/.local/bin" "$HOME/bin" "/usr/local/bin"; do
  case ":$PATH:" in
    *":$dir:"*)
      if [ -d "$dir" ] && [ -w "$dir" ]; then
        install_dir="$dir"
        break
      fi
      ;;
  esac
done

if [ -z "$install_dir" ]; then
  install_dir="$HOME/.local/bin"
  mkdir -p "$install_dir"
  for rc in "$HOME/.profile" "$HOME/.zshrc" "$HOME/.bashrc"; do
    if [ "$rc" = "$HOME/.profile" ] || [ -f "$rc" ]; then
      touch "$rc"
      if ! grep -F '.local/bin' "$rc" >/dev/null 2>&1; then
        printf '\n# Added by winc-nsis install.sh\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$rc"
      fi
    fi
  done
  echo "已将 $install_dir 添加到 PATH（新开终端或重新登录后生效）。"
fi

cp "$source_bin" "$install_dir/winc-nsis-lsp"
chmod +x "$install_dir/winc-nsis-lsp"
echo "已安装 winc-nsis-lsp 到：$install_dir/winc-nsis-lsp"
echo "请重新启动 Winc；首次使用需要在 设置 → 插件 中批准运行程序 winc-nsis-lsp。"
echo "如果刚把新目录加入 PATH 后 Winc 仍提示找不到程序，请重新登录系统后再打开 Winc。"
