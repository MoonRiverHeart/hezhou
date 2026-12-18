# Hezhou引擎 C#脚本统一编译脚本
# 合并了 build_mono.ps1 + build_mono_ui.ps1 + build_ui_mono.ps1
# 用法:
#   powershell -ExecutionPolicy Bypass -File build_mono.ps1          # 编译所有C#脚本（默认）
#   powershell -ExecutionPolicy Bypass -File build_mono.ps1 -UiOnly  # 只编译UI相关脚本
#   powershell -ExecutionPolicy Bypass -File build_mono.ps1 -All     # 编译所有（等同于默认）
#
# 统一使用PATH中的mcs编译器（不硬编码路径）
# 输出统一到 scripts/bin/Mono/Release/net8.0/

param(
    [string]$Configuration = "Release",
    [switch]$UiOnly = $false,
    [switch]$All = $false
)

$ErrorActionPreference = "Continue"

# 路径配置
$ScriptsDir = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
$OutputDir = "$ScriptsDir/bin/Mono/$Configuration/net8.0"

# 创建输出目录
if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

# ============================================================
# 检测mcs编译器（优先PATH，fallback硬编码路径）
# ============================================================
$McsPath = $null

# 优先从PATH中查找mcs
try {
    $mcsVersion = & mcs --version 2>&1
    if ($LASTEXITCODE -eq 0) {
        $McsPath = "mcs"
        Write-Host "[信息] 使用PATH中的mcs: $mcsVersion" -ForegroundColor DarkGray
    }
} catch {
    # PATH中没有mcs，尝试硬编码路径
}

if (-not $McsPath) {
    $HardcodedMcs = "C:\Program Files\Mono\bin\mcs.bat"
    if (Test-Path $HardcodedMcs) {
        $McsPath = $HardcodedMcs
        Write-Host "[信息] 使用硬编码路径的mcs: $HardcodedMcs" -ForegroundColor DarkGray
    } else {
        Write-Host "[错误] Mono编译器未找到！" -ForegroundColor Red
        Write-Host "  请安装Mono SDK: https://www.mono-project.com/download/stable/" -ForegroundColor Red
        Write-Host "  或将mcs添加到PATH环境变量" -ForegroundColor Red
        exit 1
    }
}

# ============================================================
# 定义编译文件列表
# ============================================================

# 全量编译、编辑器热重载和打包共享 editor-sources.rsp。
$SourceManifest = "$ScriptsDir/editor-sources.rsp"

$SourceNames = Get-Content -LiteralPath $SourceManifest -ErrorAction Stop
if ($UiOnly -and -not $All) {
    # 从同一清单选取 UI 分部类及其依赖，避免漏掉新控件或引入编辑器测试。
    $SourceNames = $SourceNames | Where-Object {
        $_ -like "UI.*.cs" -or $_ -in @("UI.cs", "IconIds.cs", "DFX.cs", "TestTelemetry.cs", "EngineApi.cs")
    }
    $SourceArguments = $SourceNames
    $AssemblyPrefix = "UIScript"
    Write-Host "[模式] UI脚本编译 (UiOnly)" -ForegroundColor Cyan
} else {
    $SourceArguments = "@editor-sources.rsp"
    $AssemblyPrefix = "RotationScript"
    Write-Host "[模式] 全量脚本编译 (All)" -ForegroundColor Cyan
}

# ============================================================
# 验证源文件存在
# ============================================================
Write-Host "[信息] 编译文件列表:" -ForegroundColor DarkGray
$MissingFiles = @()
foreach ($FileName in $SourceNames) {
    $file = Join-Path $ScriptsDir $FileName
    if (Test-Path $file) {
        Write-Host "  ✓ $FileName" -ForegroundColor DarkGray
    } else {
        Write-Host "  ✗ $FileName (缺失)" -ForegroundColor Red
        $MissingFiles += $file
    }
}

if ($MissingFiles.Count -gt 0) {
    Write-Host "[错误] 缺失源文件:" -ForegroundColor Red
    foreach ($f in $MissingFiles) {
        Write-Host "  $f" -ForegroundColor Red
    }
    exit 1
}

# ============================================================
# 编译
# ============================================================
# 生成唯一assembly名称（绕过Mono缓存）
$Timestamp = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$AssemblyName = "${AssemblyPrefix}_$Timestamp"

$OutputDll = "$OutputDir/$AssemblyName.dll"

Write-Host ""
Write-Host "[编译] $AssemblyName → $OutputDir" -ForegroundColor Green

Push-Location -LiteralPath $ScriptsDir
try {
    $Output = & $McsPath -target:library -out:"$OutputDll" -define:MONO $SourceArguments 2>&1
    $CompileExitCode = $LASTEXITCODE
} finally {
    Pop-Location
}

if ($CompileExitCode -eq 0) {
    $DllSize = (Get-Item $OutputDll).Length
    Write-Host "[成功] $AssemblyName.dll 编译完成" -ForegroundColor Green
    Write-Host "  DLL大小: $DllSize 字节 ($([math]::Round($DllSize / 1024, 2)) KB)" -ForegroundColor DarkGray
    # 输出assembly名称供Rust热重载使用
    Write-Host "AssemblyName:$AssemblyName"

    # 复制到编辑器加载路径 scripts/bin/Mono/EditorScript.dll
    # 编辑器在 editor/mod.rs 中硬编码加载此路径
    if (-not $UiOnly -or $All) {
        $EditorDllPath = "$ScriptsDir/bin/Mono/EditorScript.dll"
        Copy-Item -LiteralPath $OutputDll -Destination $EditorDllPath -Force
        Write-Host "[部署] 已复制到编辑器加载路径: $EditorDllPath" -ForegroundColor Cyan
    }
} else {
    Write-Host "[错误] 编译失败:" -ForegroundColor Red
    if ($Output -is [System.Array]) {
        $Output | ForEach-Object { Write-Host $_ -ForegroundColor Red }
    } else {
        Write-Host $Output -ForegroundColor Red
    }
    exit 1
}