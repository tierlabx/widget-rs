<#
.SYNOPSIS
    widget-rs 可复现内存与性能基准测试脚本
.DESCRIPTION
    1. 可选运行 Rust 单元性能基准测试（bench_*）；
    2. 启动目标可执行文件，采集阶段 1（冷启动 5 秒稳态：控制面板打开）与阶段 2（向主窗口发送 WM_CLOSE 销毁控制面板后 3 秒：日常托盘+小组件常驻态）的内存、线程和句柄指标；
    3. 对比控制面板真销毁前后的内存降幅与进程存活状态。
#>
param(
    [string]$ExePath = "",
    [switch]$RunRustBench,
    [bool]$OpenPanel = $true,
    [int]$WarmupSeconds = 5,
    [int]$AfterCloseSeconds = 4
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $ExePath = Join-Path $repoRoot "target\release\widget-rs.exe"
}

if (-not (Test-Path $ExePath)) {
    Write-Error "未找到目标可执行文件: $ExePath，请先构建（例如 cargo build --release -j 2）。"
    exit 1
}

# 注册 Win32 P/Invoke 辅助方法，用于向主窗口发送 WM_CLOSE 与校验 IsWindow
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class Win32BenchHelper {
    public const uint WM_CLOSE = 0x0010;

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);
}
'@ -ErrorAction SilentlyContinue

function Get-ProcessMemorySample([int]$ProcessId) {
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$ProcessId"
    if (-not $perf) {
        return $null
    }
    [PSCustomObject]@{
        PID               = $ProcessId
        PrivateWS_MB      = [math]::Round($perf.WorkingSetPrivate / 1MB, 2)
        TotalWS_MB        = [math]::Round($perf.WorkingSet / 1MB, 2)
        PrivateBytes_MB   = [math]::Round($perf.PrivateBytes / 1MB, 2)
        Threads           = [int]$perf.ThreadCount
        Handles           = [int]$perf.HandleCount
    }
}

if ($RunRustBench) {
    Write-Output "=== [1/2] 运行 Rust 单元性能基准测试 ==="
    Push-Location $repoRoot
    try {
        cargo test --workspace -j 2 -- bench_ --nocapture
        if ($LASTEXITCODE -ne 0) {
            throw "Rust bench 测试执行失败，退出码: $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

$exeSizeMB = [math]::Round((Get-Item $ExePath).Length / 1MB, 2)
Write-Output ("=== 内存实测目标: {0} ({1} MB, OpenPanel={2}) ===" -f $ExePath, $exeSizeMB, $OpenPanel)
$tmpOut = Join-Path ([System.IO.Path]::GetTempPath()) ("widget_rs_bench_out_{0}.log" -f $PID)
$tmpErr = Join-Path ([System.IO.Path]::GetTempPath()) ("widget_rs_bench_err_{0}.log" -f $PID)
Remove-Item $tmpOut, $tmpErr -ErrorAction SilentlyContinue

$proc = $null
try {
    $startParams = @{
        FilePath               = $ExePath
        PassThru               = $true
        RedirectStandardOutput = $tmpOut
        RedirectStandardError  = $tmpErr
    }
    if ($OpenPanel) {
        $startParams["ArgumentList"] = @("--open-panel")
    }
    $proc = Start-Process @startParams

    Start-Sleep -Seconds $WarmupSeconds
    if ($proc.HasExited) {
        $errText = Get-Content $tmpErr -Raw -ErrorAction SilentlyContinue
        throw "进程在冷启动阶段意外退出，退出码: 0x$($proc.ExitCode.ToString('x8'))`n$errText"
    }

    $stage1 = Get-ProcessMemorySample -ProcessId $proc.Id
    $stdoutLines = Get-Content $tmpOut -Encoding UTF8 -ErrorAction SilentlyContinue

    $mainHwnd = [IntPtr]::Zero
    foreach ($line in $stdoutLines) {
        if ($line -match '\[main\]\s*主窗口\s*HWND\s*=\s*(\d+)') {
            $mainHwnd = [IntPtr]::new([long]$Matches[1])
            break
        }
    }

    $results = New-Object System.Collections.Generic.List[object]
    $results.Add([PSCustomObject]@{
        Stage           = if ($mainHwnd -ne [IntPtr]::Zero) { "阶段1: 冷启动稳态 (含控制面板)" } else { "阶段1: 静默启动稳态" }
        PrivateWS_MB    = $stage1.PrivateWS_MB
        TotalWS_MB      = $stage1.TotalWS_MB
        PrivateBytes_MB = $stage1.PrivateBytes_MB
        Threads         = $stage1.Threads
        Handles         = $stage1.Handles
        MainWindowAlive = if ($mainHwnd -ne [IntPtr]::Zero) { [Win32BenchHelper]::IsWindow($mainHwnd) } else { $false }
    })

    if ($mainHwnd -ne [IntPtr]::Zero) {
        $posted = [Win32BenchHelper]::PostMessageW($mainHwnd, [Win32BenchHelper]::WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
        if (-not $posted) {
            Write-Warning "向主窗口发送 WM_CLOSE 失败"
        }
        Start-Sleep -Seconds $AfterCloseSeconds
        if ($proc.HasExited) {
            throw "关闭主窗口后整个进程意外退出（QuitMode::Explicit 未生效），退出码: 0x$($proc.ExitCode.ToString('x8'))"
        }

        $stage2 = Get-ProcessMemorySample -ProcessId $proc.Id
        $stillValid = [Win32BenchHelper]::IsWindow($mainHwnd)
        $results.Add([PSCustomObject]@{
            Stage           = "阶段2: 关闭控制面板后 (日常常驻)"
            PrivateWS_MB    = $stage2.PrivateWS_MB
            TotalWS_MB      = $stage2.TotalWS_MB
            PrivateBytes_MB = $stage2.PrivateBytes_MB
            Threads         = $stage2.Threads
            Handles         = $stage2.Handles
            MainWindowAlive = $stillValid
        })

        $wsDelta = [math]::Round($stage1.PrivateWS_MB - $stage2.PrivateWS_MB, 2)
        $pbDelta = [math]::Round($stage1.PrivateBytes_MB - $stage2.PrivateBytes_MB, 2)
        Write-Output ("`n[对比] 关闭控制面板后变化: PrivateWS -{0} MB, PrivateBytes -{1} MB" -f $wsDelta, $pbDelta)
    } else {
        Write-Warning "未检测到主窗口 HWND（静默启动模式），跳过阶段 2 WM_CLOSE 测试。"
    }

    Write-Output ""
    Write-Output "=== 内存基准测试结果 ==="
    $results | Format-Table -AutoSize

    Write-Output "=== 启动日志摘要 ==="
    Get-Content $tmpOut -Encoding UTF8 -ErrorAction SilentlyContinue
    $errContent = Get-Content $tmpErr -Encoding UTF8 -ErrorAction SilentlyContinue
    if ($errContent) {
        Write-Output "=== 标准错误输出 ==="
        $errContent
    }
} finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        $proc.WaitForExit(3000) | Out-Null
    }
    Remove-Item $tmpOut, $tmpErr -ErrorAction SilentlyContinue
}
