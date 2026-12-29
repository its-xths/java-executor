param(
    [ValidateSet('x64', 'x86', 'arm64', 'local', 'all')]
    [string]$Architecture = 'x64'
)

$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

$Targets = @{
    x64 = 'x86_64-pc-windows-msvc'
    x86 = 'i686-pc-windows-msvc'
    arm64 = 'aarch64-pc-windows-msvc'
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -or
    -not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    throw 'Rust/Cargo was not found. Install Rust from https://rustup.rs/ and reopen PowerShell.'
}

$Architectures = switch ($Architecture) {
    'local' { @('x64', 'x86'); break }
    'all' { @('x64', 'x86', 'arm64'); break }
    default { @($Architecture) }
}

foreach ($Arch in $Architectures) {
    $Target = $Targets[$Arch]
    Write-Host "`nBuilding $Arch ($Target)..." -ForegroundColor Cyan

    rustup target add $Target
    if ($LASTEXITCODE -ne 0) { throw "Could not install Rust target $Target." }

    cargo build --release --locked --target $Target
    if ($LASTEXITCODE -ne 0) { throw "The $Arch release build failed." }

    $BuiltDll = Join-Path $ProjectRoot "target\$Target\release\JavaExecutor.dll"
    if (-not (Test-Path $BuiltDll)) {
        throw "Build completed but the DLL was not found at $BuiltDll"
    }

    $DistDir = Join-Path $ProjectRoot "dist\$Arch"
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
    Copy-Item -Force $BuiltDll (Join-Path $DistDir 'JavaExecutor.dll')
    Write-Host "Built $Arch`: $DistDir\JavaExecutor.dll" -ForegroundColor Green
}

if ($Architectures -contains 'x64') {
    Write-Host "`nRunning host x64 tests..." -ForegroundColor Cyan
    cargo test --locked --target $Targets.x64
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
}
