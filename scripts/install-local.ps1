# Compile Régie sur ce PC et l'installe par-dessus la version actuelle.
# Usage (PowerShell, depuis la racine du dépôt) :  .\scripts\install-local.ps1
# Prérequis une seule fois : Rust (rustup), Visual Studio Build Tools (C++), tauri-cli.
#   winget install Rustlang.Rustup Microsoft.VisualStudio.2022.BuildTools
#   cargo install tauri-cli --version "^2" --locked
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

git pull --ff-only
cargo test -p regie-core
cargo build --release -p regie-restore
New-Item -ItemType Directory -Force src-tauri/bin | Out-Null
Copy-Item target/release/regie-restore.exe, target/release/regie-ctl.exe src-tauri/bin/ -Force
cargo tauri build --config src-tauri/ci.conf.json

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Sort-Object LastWriteTime | Select-Object -Last 1
Get-Process regie -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$docs = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "Regie"
New-Item -ItemType Directory -Force $docs | Out-Null
Copy-Item target/release/regie-restore.exe $docs -Force
Write-Host "Régie installée depuis $($setup.Name). Secours : $docs\regie-restore.exe"
