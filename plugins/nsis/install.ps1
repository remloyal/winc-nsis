#Requires -Version 5.1
<#
.SYNOPSIS
    将随插件附带的 winc-nsis-lsp.exe 安装到 PATH 中的目录，供 Winc 启动语言服务器。
#>
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'

$source = Join-Path $PSScriptRoot 'bin\winc-nsis-lsp.exe'
if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
    Write-Error "未找到附带的可执行文件：$source"
    exit 1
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
