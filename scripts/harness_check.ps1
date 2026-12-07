<#
.SYNOPSIS
    widget-rs 仓库级 AI 研发 Agent Harness 机械门禁检查脚本
.DESCRIPTION
    校验架构单向依赖、单文件 400 行限制、UI 禁 Emoji、Win+D 桌面常驻不变量、
    小组件容器包装、UI 页面滚动隔离、渲染期禁止改全局主题，以及可选的 Rust fmt/clippy/test 与内存基准。
    采用非阻塞双流读取 + 周期心跳 + 进程退出 2 秒残余句柄超时保护，避免管道缓冲静默或子进程句柄泄漏挂死。
#>
param(
    [switch]$Fast,
    [switch]$IncludeBench,
    [int]$StageTimeoutSec = 600,
    [switch]$VerboseCargo
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

$script:TotalChecks = 0
$script:FailedChecks = 0
$script:OverallStopwatch = [System.Diagnostics.Stopwatch]::StartNew()

function Write-GateLine {
    param(
        [string]$Text,
        [ConsoleColor]$Color = [ConsoleColor]::Gray
    )
    if (-not [Console]::IsOutputRedirected) {
        $prev = [Console]::ForegroundColor
        try {
            [Console]::ForegroundColor = $Color
            [Console]::Out.WriteLine($Text)
        } finally {
            [Console]::ForegroundColor = $prev
        }
    } else {
        [Console]::Out.WriteLine($Text)
    }
    [Console]::Out.Flush()
}

function Strip-RustLineComment([string]$Line) {
    # 仅剥离非 URL 的 // 行尾注释（避免误截断 https://）
    return [System.Text.RegularExpressions.Regex]::Replace($Line, '(?<!:)//.*$', '')
}

function Report-Gate {
    param(
        [string]$GateId,
        [string]$Description,
        [string[]]$Violations,
        [string]$FixHint,
        [string]$ElapsedText = ""
    )
    $script:TotalChecks++
    $suffix = if ($ElapsedText) { " ($ElapsedText)" } else { "" }
    if ($null -eq $Violations -or $Violations.Count -eq 0) {
        Write-GateLine ("[PASS] {0,-26} - {1}{2}" -f $GateId, $Description, $suffix) ([ConsoleColor]::Green)
    } else {
        $script:FailedChecks++
        Write-GateLine ("[FAIL] {0,-26} - {1} ({2} 处违规){3}" -f $GateId, $Description, $Violations.Count, $suffix) ([ConsoleColor]::Red)
        foreach ($v in $Violations) {
            Write-GateLine ("       {0}" -f $v) ([ConsoleColor]::Yellow)
        }
        Write-GateLine ("       修复建议: {0}" -f $FixHint) ([ConsoleColor]::Cyan)
    }
}

function Invoke-CargoStage {
    param(
        [string]$GateId,
        [string]$Arguments,
        [int]$TimeoutSec,
        [switch]$VerboseOutput
    )

    $cargoExe = (Get-Command cargo -ErrorAction Stop).Source
    Write-GateLine ("[RUN ] {0,-26} - cargo {1}" -f $GateId, $Arguments) ([ConsoleColor]::Cyan)

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $cargoExe
    $psi.Arguments = $Arguments
    $psi.WorkingDirectory = $repoRoot
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8

    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi

    $allLines = New-Object System.Collections.Generic.List[string]
    $stageSw = [System.Diagnostics.Stopwatch]::StartNew()
    $lastProgressSw = [System.Diagnostics.Stopwatch]::StartNew()
    $lastCompilePrintSw = [System.Diagnostics.Stopwatch]::StartNew()
    $timedOut = $false
    $exitCode = -1

    try {
        [void]$proc.Start()

        $outTask = $proc.StandardOutput.ReadLineAsync()
        $errTask = $proc.StandardError.ReadLineAsync()
        $outDone = $false
        $errDone = $false
        $drainSw = $null

        $handleLine = {
            param([string]$line)
            $allLines.Add($line)
            $trimmed = $line.Trim()
            if (-not $trimmed) { return }

            if ($VerboseOutput) {
                Write-GateLine ("       {0}" -f $line) ([ConsoleColor]::DarkGray)
                $lastProgressSw.Restart()
                return
            }

            if ($trimmed -match '^(Running |test result:|Finished |FAILED\b|error\[|error:)') {
                $col = if ($trimmed -match '^(FAILED\b|error\[|error:)') {
                    [ConsoleColor]::Red
                } elseif ($trimmed -match '^test result:.*ok') {
                    [ConsoleColor]::DarkGreen
                } else {
                    [ConsoleColor]::DarkGray
                }
                Write-GateLine ("       {0}" -f $trimmed) $col
                $lastProgressSw.Restart()
            } elseif ($trimmed -match '^(Compiling |Checking )') {
                if ($lastCompilePrintSw.Elapsed.TotalSeconds -ge 3.0) {
                    Write-GateLine ("       {0}" -f $trimmed) ([ConsoleColor]::DarkGray)
                    $lastCompilePrintSw.Restart()
                    $lastProgressSw.Restart()
                }
            }
        }

        while (-not ($outDone -and $errDone)) {
            $didRead = $false

            if (-not $outDone -and $outTask.IsCompleted) {
                $line = $outTask.GetAwaiter().GetResult()
                if ($null -eq $line) {
                    $outDone = $true
                } else {
                    & $handleLine $line
                    $outTask = $proc.StandardOutput.ReadLineAsync()
                }
                $didRead = $true
            }

            if (-not $errDone -and $errTask.IsCompleted) {
                $line = $errTask.GetAwaiter().GetResult()
                if ($null -eq $line) {
                    $errDone = $true
                } else {
                    & $handleLine $line
                    $errTask = $proc.StandardError.ReadLineAsync()
                }
                $didRead = $true
            }

            if ($proc.HasExited) {
                if ($null -eq $drainSw) {
                    $drainSw = [System.Diagnostics.Stopwatch]::StartNew()
                } elseif ($drainSw.ElapsedMilliseconds -ge 2000) {
                    # 进程已退出且超出 2 秒排空窗口：防止子孙进程继承句柄拖死脚本
                    break
                }
            } else {
                if ($stageSw.Elapsed.TotalSeconds -ge $TimeoutSec) {
                    $timedOut = $true
                    try {
                        & taskkill /PID $proc.Id /T /F 2>&1 | Out-Null
                    } catch {}
                    try {
                        if (-not $proc.HasExited) { $proc.Kill() }
                    } catch {}
                    break
                }

                if ($lastProgressSw.Elapsed.TotalSeconds -ge 15.0) {
                    Write-GateLine ("       ... {0} 运行中 (已耗时 {1:N1}s)" -f $GateId, $stageSw.Elapsed.TotalSeconds) ([ConsoleColor]::DarkCyan)
                    $lastProgressSw.Restart()
                }
            }

            if (-not $didRead) {
                Start-Sleep -Milliseconds 80
            }
        }

        if (-not $proc.HasExited) {
            try { [void]$proc.WaitForExit(1000) } catch {}
        }
        $exitCode = if ($proc.HasExited) { $proc.ExitCode } else { -1 }
    } finally {
        try { $proc.StandardOutput.Close() } catch {}
        try { $proc.StandardError.Close() } catch {}
        try { $proc.Dispose() } catch {}
        $stageSw.Stop()
    }

    return [pscustomobject]@{
        ExitCode    = $exitCode
        TimedOut    = $timedOut
        ElapsedSec  = $stageSw.Elapsed.TotalSeconds
        Lines       = $allLines.ToArray()
    }
}

try {
    $allRsFiles = Get-ChildItem -Path "crates", "plugins" -Recurse -Filter "*.rs"

    # 1. max-file-lines: 任何 .rs 文件不得超过 400 行
    $lineViolations = @()
    foreach ($f in $allRsFiles) {
        $lineCount = (Get-Content -Path $f.FullName -Encoding UTF8 | Measure-Object -Line).Lines
        if ($lineCount -gt 400) {
            $rel = $f.FullName.Substring($repoRoot.Length + 1).Replace('\', '/')
            $lineViolations += "${rel}: ${lineCount} 行 (上限 400 行)"
        }
    }
    Report-Gate -GateId "max-file-lines" `
        -Description "所有 crates/ 与 plugins/ 下 .rs 文件 <= 400 行" `
        -Violations $lineViolations `
        -FixHint "请按职责拆分为子模块或独立文件（例如拆出 tests、widgets、lifecycle 等模块）。"

    # 2. no-ui-emoji: UI 与窗口壳代码严禁出现 Emoji
    $uiEmojiViolations = @()
    $uiTargetFiles = @()
    $uiTargetFiles += Get-ChildItem -Path "crates/ui/src", "plugins" -Recurse -Filter "*.rs" |
        Where-Object { $_.FullName -notmatch 'tests?\.rs$' -and $_.FullName -match '\\src\\' }
    foreach ($extra in @("crates/core/src/widget_window.rs", "crates/core/src/settings_window.rs")) {
        if (Test-Path $extra) { $uiTargetFiles += Get-Item $extra }
    }
    $surrogateEmojiPattern = '[\uD83C-\uD83F][\uDC00-\uDFFF]'
    $bmpEmojiPattern = '[\u2600-\u2604\u2614-\u2615\u261D\u26A0-\u26A1\u26C4-\u26C5\u26D4\u26F0-\u26FA\u2705\u2708-\u270D\u2728\u274C\u274E\u2753-\u2755\u2757\u2764\u2B50\u23F0-\u23F3]'
    foreach ($f in $uiTargetFiles) {
        $rel = $f.FullName.Substring($repoRoot.Length + 1).Replace('\', '/')
        $lines = Get-Content -Path $f.FullName -Encoding UTF8
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $code = Strip-RustLineComment $lines[$i]
            if ($code -match $surrogateEmojiPattern -or $code -match $bmpEmojiPattern) {
                $uiEmojiViolations += "${rel}:$($i + 1): $($lines[$i].Trim())"
            }
        }
    }
    Report-Gate -GateId "no-ui-emoji" `
        -Description "UI 与插件界面代码禁止使用 Emoji" `
        -Violations $uiEmojiViolations `
        -FixHint "请移除界面文案中的 Emoji，改用纯文本或 gpui_component::Icon / IconName。"

    # 3. no-hwnd-bottom: 禁止使用 HWND_BOTTOM 导致窗口沉底异常
    $hwndBottomViolations = @()
    foreach ($f in $allRsFiles) {
        $rel = $f.FullName.Substring($repoRoot.Length + 1).Replace('\', '/')
        $lines = Get-Content -Path $f.FullName -Encoding UTF8
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $code = Strip-RustLineComment $lines[$i]
            if ($code -match '\bHWND_BOTTOM\b') {
                $hwndBottomViolations += "${rel}:$($i + 1): $($lines[$i].Trim())"
            }
        }
    }
    Report-Gate -GateId "no-hwnd-bottom" `
        -Description "严禁误用 HWND_BOTTOM 替代 HWND_NOTOPMOST" `
        -Violations $hwndBottomViolations `
        -FixHint "请统一调用 widget_core::set_window_always_on_top(hwnd, false)。"

    # 4. win-d-guard: 核心桌面常驻与按需生命周期不变量检查
    $winDViolations = @()
    $stylesFile = "crates/app/src/window/platform/styles.rs"
    if (-not (Test-Path $stylesFile) -or -not ((Get-Content $stylesFile -Raw -Encoding UTF8) -match 'find_desktop_owner_hwnd')) {
        $winDViolations += "${stylesFile}: 缺少 find_desktop_owner_hwnd 桌面宿主挂载调用"
    }
    $winFile = "crates/app/src/window/platform/windows.rs"
    if (-not (Test-Path $winFile) -or -not ((Get-Content $winFile -Raw -Encoding UTF8) -match 'should_block_sibling_zorder_change')) {
        $winDViolations += "${winFile}: 缺少 should_block_sibling_zorder_change 兄弟 Z 序隔离检查"
    }
    $mgrFile = "crates/app/src/window/manager.rs"
    if (Test-Path $mgrFile) {
        $mgrLines = Get-Content $mgrFile -Encoding UTF8
        for ($i = 0; $i -lt $mgrLines.Count; $i++) {
            $code = Strip-RustLineComment $mgrLines[$i]
            if ($code -match '\bDestroyWindow\b') {
                $winDViolations += "${mgrFile}:$($i + 1): 严禁在窗口管理器中直接 DestroyWindow(owner_hwnd)"
            }
        }
    }
    $mainFile = "crates/app/src/main.rs"
    if (-not (Test-Path $mainFile) -or -not ((Get-Content $mainFile -Raw -Encoding UTF8) -match 'QuitMode::Explicit')) {
        $winDViolations += "${mainFile}: 缺少 QuitMode::Explicit，关闭控制面板或隐藏小组件可能导致进程意外退出"
    }
    Report-Gate -GateId "win-d-guard" `
        -Description "Win+D 桌面宿主挂载、Z 序隔离与 QuitMode::Explicit 不变量" `
        -Violations $winDViolations `
        -FixHint "请检查 .agents/skills/widget-win32-window/SKILL.md，恢复桌面宿主绑定与显式退出模式。"

    # 5. plugin-window-wrappers: 所有小组件窗口必须同时由 WidgetWindow::new 与 Root::new 包装
    $wrapperViolations = @()
    $pluginEntries = @()
    $pluginEntries += Get-ChildItem -Path "plugins" -Directory | ForEach-Object { Join-Path $_.FullName "src\lib.rs" }
    $pluginEntries += (Resolve-Path "crates/core/src/js_plugin/plugin.rs").Path
    foreach ($entry in $pluginEntries) {
        if (-not (Test-Path $entry)) { continue }
        $rel = $entry.Substring($repoRoot.Length + 1).Replace('\', '/')
        $raw = Get-Content -Path $entry -Raw -Encoding UTF8
        if ($raw -notmatch 'WidgetWindow::new') {
            $wrapperViolations += "${rel}: 缺少 WidgetWindow::new 包装"
        }
        if ($raw -notmatch 'Root::new') {
            $wrapperViolations += "${rel}: 缺少 gpui_component::Root::new 根容器包装"
        }
    }
    Report-Gate -GateId "plugin-window-wrappers" `
        -Description "所有原生与 JS 小组件入口必须使用 WidgetWindow::new + Root::new" `
        -Violations $wrapperViolations `
        -FixHint "请按照 .agents/skills/widget-native-plugin/SKILL.md 使用 WidgetWindow::new 与 Root::new 包装窗口。"

    # 6. ui-page-scroll-guard: pages/*.rs（除双栏设置的 settings/mod.rs）禁止自行加滚动与 min_h_0
    $scrollViolations = @()
    $pageFiles = Get-ChildItem -Path "crates/ui/src/pages" -Recurse -Filter "*.rs"
    foreach ($f in $pageFiles) {
        $rel = $f.FullName.Substring($repoRoot.Length + 1).Replace('\', '/')
        if ($rel -eq "crates/ui/src/pages/settings/mod.rs") { continue }
        $lines = Get-Content -Path $f.FullName -Encoding UTF8
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $code = Strip-RustLineComment $lines[$i]
            if ($code -match '\.overflow_y_scroll\s*\(' -or $code -match '\.min_h_0\s*\(') {
                $scrollViolations += "${rel}:$($i + 1): $($lines[$i].Trim())"
            }
        }
    }
    Report-Gate -GateId "ui-page-scroll-guard" `
        -Description "控制面板子页面禁止自建 overflow_y_scroll / min_h_0（统一由 main_window 托管）" `
        -Violations $scrollViolations `
        -FixHint "请移除子页面内的 .overflow_y_scroll() / .min_h_0()，直接返回内容元素。"

    # 7. no-render-theme-mutation: 禁止在 UI / 插件中修改全局 Theme 引发全窗口联动重绘
    $themeViolations = @()
    $themeTargets = Get-ChildItem -Path "crates/ui/src", "plugins" -Recurse -Filter "*.rs"
    foreach ($f in $themeTargets) {
        $rel = $f.FullName.Substring($repoRoot.Length + 1).Replace('\', '/')
        $lines = Get-Content -Path $f.FullName -Encoding UTF8
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $code = Strip-RustLineComment $lines[$i]
            if ($code -match 'Theme::global_mut') {
                $themeViolations += "${rel}:$($i + 1): $($lines[$i].Trim())"
            }
        }
    }
    Report-Gate -GateId "no-render-theme-mutation" `
        -Description "UI 与插件源码严禁调用 Theme::global_mut 污染全局主题" `
        -Violations $themeViolations `
        -FixHint "请改用局部元素样式 API（如 .text_color(...)），仅允许在 crates/app/src/main.rs 初始化主题。"

    # 8. crate-dependency-direction: 强制 Crate 单向分层依赖
    $depViolations = @()
    $tomlChecks = @(
        @{ Path = "crates/core/Cargo.toml"; Forbidden = '^widget-ui$|^widget-rs$|_plugin$' },
        @{ Path = "crates/ui/Cargo.toml";   Forbidden = '^widget-rs$|_plugin$' }
    )
    Get-ChildItem -Path "plugins" -Directory | ForEach-Object {
        $tomlChecks += @{ Path = (Join-Path "plugins" (Join-Path $_.Name "Cargo.toml")).Replace('\', '/'); Forbidden = '^widget-ui$|^widget-rs$|_plugin$' }
    }
    foreach ($chk in $tomlChecks) {
        if (-not (Test-Path $chk.Path)) { continue }
        $lines = Get-Content -Path $chk.Path -Encoding UTF8
        $inDeps = $false
        for ($i = 0; $i -lt $lines.Count; $i++) {
            $trimmed = $lines[$i].Trim()
            if ($trimmed -match '^\[(.+)\]$') {
                $inDeps = ($Matches[1] -eq "dependencies")
                continue
            }
            if ($inDeps -and $trimmed -and -not $trimmed.StartsWith('#')) {
                if ($trimmed -match '^([a-zA-Z0-9_-]+)\s*=') {
                    $depName = $Matches[1]
                    if ($depName -match $chk.Forbidden) {
                        $depViolations += "$($chk.Path):$($i + 1): 禁止依赖 '${depName}'"
                    }
                }
            }
        }
    }
    Report-Gate -GateId "crate-dependency-direction" `
        -Description "Workspace Crate 单向依赖约束 (core <- ui/plugins <- app)" `
        -Violations $depViolations `
        -FixHint "跨层交互请通过 widget-core 中的回调 Global 桥接，不要引入反向或横向插件依赖。"

    # 9. Rust 工具链与测试门禁（非 -Fast 模式）
    if (-not $Fast) {
        $fmtRes = Invoke-CargoStage -GateId "cargo-fmt" -Arguments "fmt --all -- --check" -TimeoutSec $StageTimeoutSec -VerboseOutput:$VerboseCargo
        $fmtViolations = @()
        if ($fmtRes.TimedOut) {
            $fmtViolations += "执行超时 (> ${StageTimeoutSec}s)"
        } elseif ($fmtRes.ExitCode -ne 0) {
            $fmtViolations += "存在未格式化代码，请执行 cargo fmt --all"
        }
        Report-Gate -GateId "cargo-fmt" `
            -Description "cargo fmt --all -- --check 格式一致性" `
            -Violations $fmtViolations `
            -FixHint "请运行 cargo fmt --all。" `
            -ElapsedText ("{0:N1}s" -f $fmtRes.ElapsedSec)

        $clippyRes = Invoke-CargoStage -GateId "cargo-clippy" -Arguments "clippy --workspace --all-targets -j 2 -- -D warnings" -TimeoutSec $StageTimeoutSec -VerboseOutput:$VerboseCargo
        $clippyViolations = @()
        if ($clippyRes.TimedOut) {
            $clippyViolations += "执行超时 (> ${StageTimeoutSec}s)"
            $clippyViolations += ($clippyRes.Lines | Select-Object -Last 10)
        } elseif ($clippyRes.ExitCode -ne 0) {
            $clippyLines = $clippyRes.Lines | Where-Object { $_ -match 'error|warning:' } | Select-Object -First 15
            $clippyViolations += if ($clippyLines) { $clippyLines } else { @("cargo clippy 退出码 $($clippyRes.ExitCode)") }
        }
        Report-Gate -GateId "cargo-clippy" `
            -Description "cargo clippy --workspace --all-targets -j 2 -- -D warnings 零警告" `
            -Violations $clippyViolations `
            -FixHint "请修复上方 clippy 报错/警告后重新检查。" `
            -ElapsedText ("{0:N1}s" -f $clippyRes.ElapsedSec)

        $testRes = Invoke-CargoStage -GateId "cargo-test" -Arguments "test --workspace -j 2" -TimeoutSec $StageTimeoutSec -VerboseOutput:$VerboseCargo
        $testViolations = @()
        if ($testRes.TimedOut) {
            $testViolations += "执行超时 (> ${StageTimeoutSec}s)"
            $testViolations += ($testRes.Lines | Select-Object -Last 10)
        } elseif ($testRes.ExitCode -ne 0) {
            $failLines = $testRes.Lines | Where-Object { $_ -match 'FAILED|error\[' } | Select-Object -First 15
            $testViolations += if ($failLines) { $failLines } else { @("cargo test 退出码 $($testRes.ExitCode)") }
        }
        Report-Gate -GateId "cargo-test" `
            -Description "cargo test --workspace -j 2 全量单元/不变量测试通过" `
            -Violations $testViolations `
            -FixHint "请检查失败用例，特别是 crates/app/src/window/platform/tests.rs。" `
            -ElapsedText ("{0:N1}s" -f $testRes.ElapsedSec)
    }

    if ($IncludeBench) {
        Write-GateLine ""
        Write-GateLine "=== 附加执行内存与性能基准测试 ===" ([ConsoleColor]::Cyan)
        & (Join-Path $PSScriptRoot "bench_memory.ps1") -RunRustBench
        if ($LASTEXITCODE -ne 0) {
            $script:FailedChecks++
        }
    }

    $script:OverallStopwatch.Stop()
    Write-GateLine ""
    $summaryColor = if ($script:FailedChecks -eq 0) { [ConsoleColor]::Green } else { [ConsoleColor]::Red }
    Write-GateLine ("=== Harness 门禁总结: {0}/{1} 项通过 (总耗时 {2:N1}s) ===" -f ($script:TotalChecks - $script:FailedChecks), $script:TotalChecks, $script:OverallStopwatch.Elapsed.TotalSeconds) $summaryColor

    [Console]::Out.Flush()
    [Console]::Error.Flush()

    if ($script:FailedChecks -gt 0) {
        exit 1
    }
    exit 0
} finally {
    Pop-Location
}
