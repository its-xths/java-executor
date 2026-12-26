param(
    [Parameter(Mandatory = $true)]
    [string]$NotepadPlusPlusPath,
    [ValidateSet('x64', 'x86', 'arm64')]
    [string]$Architecture = 'x64'
)

$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$SourceDll = Join-Path $ProjectRoot "dist\$Architecture\JavaExecutor.dll"

if (-not (Test-Path $SourceDll)) {
    throw "Plugin DLL for $Architecture not found: $SourceDll. Run .\scripts\build.ps1 -Architecture $Architecture first."
}
if (-not (Test-Path (Join-Path $NotepadPlusPlusPath 'notepad++.exe'))) {
    throw "Notepad++ executable not found in: $NotepadPlusPlusPath"
}

$PluginDir = Join-Path $NotepadPlusPlusPath 'plugins\JavaExecutor'
New-Item -ItemType Directory -Force -Path $PluginDir | Out-Null
Copy-Item -Force $SourceDll (Join-Path $PluginDir 'JavaExecutor.dll')
Write-Host "Installed $Architecture build to: $PluginDir" -ForegroundColor Green
Write-Host 'Restart Notepad++ to load Java Executor.'
