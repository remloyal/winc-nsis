#Requires -Version 5.1
<#
.SYNOPSIS
    将 winc-nsis-lsp.exe 安装到 PATH 中的目录，供 Winc 启动语言服务器。
    优先使用插件自带的 bin\windows-x64\winc-nsis-lsp.exe；没有时从对应版本的
    GitHub Release 下载并校验 SHA-256。
#>
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$manifestPath = Join-Path $root 'plugin.json'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    Write-Error "未找到插件清单：$manifestPath"
    exit 1
}
$version = (Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json).version
if (-not $version) {
    Write-Error "无法从 plugin.json 读取 version"
    exit 1
}

$local = Join-Path $root 'bin\windows-x64\winc-nsis-lsp.exe'
$temp = $null
$source = $null
try {
    if (Test-Path -LiteralPath $local -PathType Leaf) {
        $source = $local
        Write-Host "使用插件自带的语言服务器：$source"
    } else {
        $asset = "winc-nsis-lsp-$version-windows-x64.zip"
        $base = "https://github.com/remloyal/winc-nsis/releases/download/v$version"
        $temp = Join-Path ([IO.Path]::GetTempPath()) ("winc-nsis-" + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $temp | Out-Null
        $zipPath = Join-Path $temp $asset
        $sumPath = Join-Path $temp "$asset.sha256"
        Write-Host "未找到自带二进制，正在下载 $base/$asset ..."
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        try {
            Invoke-WebRequest -Uri "$base/$asset" -OutFile $zipPath -UseBasicParsing
            Invoke-WebRequest -Uri "$base/$asset.sha256" -OutFile $sumPath -UseBasicParsing
        } catch {
            throw "下载失败：$($_.Exception.Message)。请检查网络，或手动下载 $base/$asset 并放到 PATH 目录。"
        }
        $expected = ((Get-Content -Raw -LiteralPath $sumPath).Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $zipPath).Hash.ToLowerInvariant()
        if ($actual -ne $expected) {
            throw "校验失败：$asset 的 SHA-256 不匹配"
        }
        $unpacked = Join-Path $temp 'unpacked'
        Expand-Archive -LiteralPath $zipPath -DestinationPath $unpacked -Force
        $found = Get-ChildItem -LiteralPath $unpacked -Filter 'winc-nsis-lsp.exe' -Recurse -File | Select-Object -First 1
        if (-not $found) {
            throw "压缩包中没有 winc-nsis-lsp.exe"
        }
        $source = $found.FullName
    }

    function Normalize-Dir([string]$dir) {
        if (-not $dir) { return '' }
        return $dir.Trim().Trim('"').TrimEnd('\').ToLowerInvariant()
    }

    $pathDirs = @(
        ($env:PATH -split ';') |
            Where-Object { $_ } |
            ForEach-Object { Normalize-Dir $_ }
    )

    $candidates = @()
    if ($env:LOCALAPPDATA) {
        $candidates += (Join-Path $env:LOCALAPPDATA 'Programs\winc\bin')
        $candidates += (Join-Path $env:LOCALAPPDATA 'Programs\winc-nsis\bin')
    }
    if ($env:USERPROFILE) {
        $candidates += (Join-Path $env:USERPROFILE '.cargo\bin')
        $candidates += (Join-Path $env:USERPROFILE '.local\bin')
    }

    $copied = @()
    foreach ($dir in ($candidates | Select-Object -Unique)) {
        if ((Test-Path -LiteralPath $dir -PathType Container) -and ($pathDirs -contains (Normalize-Dir $dir))) {
            try {
                Copy-Item -LiteralPath $source -Destination (Join-Path $dir 'winc-nsis-lsp.exe') -Force -ErrorAction Stop
                $copied += $dir
            } catch {
                Write-Warning "无法写入 ${dir}：$($_.Exception.Message)。请先关闭 Winc 后重试。"
            }
        }
    }

    if ($copied.Count -eq 0) {
        $targetDir = Join-Path $env:LOCALAPPDATA 'Programs\winc-nsis\bin'
        New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
        Copy-Item -LiteralPath $source -Destination (Join-Path $targetDir 'winc-nsis-lsp.exe') -Force
        $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (-not $userPath) { $userPath = '' }
        $already = ($userPath -split ';') | Where-Object { (Normalize-Dir $_) -eq (Normalize-Dir $targetDir) }
        if (-not $already) {
            $newPath = if ($userPath.TrimEnd(';')) { $userPath.TrimEnd(';') + ';' + $targetDir } else { $targetDir }
            [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
            # Notify running Explorer/Winc so newly started processes pick up the user PATH change.
            try {
                if (-not ('WincNsis.Native' -as [type])) {
                    $nativeCode = @'
[DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
'@
                    Add-Type -Namespace 'WincNsis' -Name 'Native' -MemberDefinition $nativeCode
                }
                $result = [UIntPtr]::Zero
                [void][WincNsis.Native]::SendMessageTimeout([IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, 'Environment', 0x0002, 5000, [ref]$result)
            } catch {
                Write-Verbose "无法广播 PATH 变更：$($_.Exception.Message)"
            }
            Write-Host "已将 $targetDir 添加到用户 PATH。"
        }
        $copied += $targetDir
    }

    Write-Host "已安装 winc-nsis-lsp.exe 到：$($copied -join '; ')"
    Write-Host "请关闭并重新启动 Winc；首次使用需要在 设置 → 插件 中批准运行程序 winc-nsis-lsp。"
    Write-Host "如果刚把新目录加入 PATH 后 Winc 仍提示找不到程序，请注销并重新登录 Windows 后再打开 Winc。"
} finally {
    if ($temp -and (Test-Path -LiteralPath $temp)) {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
