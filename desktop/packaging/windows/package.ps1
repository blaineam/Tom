<#
 Lays out Tom for Windows from a release build.
   pwsh packaging/windows/package.ps1 -Exe target/release/tom.exe -Out dist

 Produces (in -Out):
   Tom-windows-x64.zip       tom.exe + LICENSE + README.txt: unzip and run (the direct download)
   msix/                     the MSIX layout (AppxManifest.xml, tom.exe, Assets\): what MakeAppx packs
   Tom-ci-unsigned.msix      only when MakeAppx is found: an UNSIGNED package that proves the manifest packs.
                             It carries a throw-away identity and is not for the Store.
 For a Store build, pass -IdentityName and -Publisher exactly as Partner Center shows them for the reserved name,
 then sign (or let the Store sign) outside this repository. Nothing about the account is stored here.
#>
param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [string]$Out = 'dist',
  [string]$Version = '',
  [string]$IdentityName = 'TomMusicMachine',
  [string]$Publisher = 'CN=Tom CI',
  [string]$PublisherDisplay = 'Tom'
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here '..\..\..')
if (-not $Version) {
  $m = Select-String -Path (Join-Path $root 'desktop\Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
  $Version = $m.Matches[0].Groups[1].Value
}
$msixVersion = ($Version -split '\.')[0..2] -join '.'
$msixVersion = "$msixVersion.0"

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path

# 1. The direct download: a folder with the program, the licence and a short README, zipped.
$zipDir = Join-Path $Out 'Tom'
Remove-Item -Recurse -Force $zipDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $zipDir | Out-Null
Copy-Item $Exe (Join-Path $zipDir 'tom.exe')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $zipDir 'LICENSE')
Copy-Item (Join-Path $root 'THIRD-PARTY-NOTICES.txt') $zipDir
@"
Tom $Version for Windows
========================
Run tom.exe. Nothing to install, no account, no network: your saved songs and Radio history
stay in %APPDATA%\Tom.

Open a Tom link by pasting it into the window (Ctrl+V), or run:  tom.exe "https://wemiller.com/tools/tom/app/#song:quiet-owl-7"
Keyboard: Space play/pause, N new melody, Ctrl+1..4 screens, Ctrl+Left/Right Radio previous/next, Ctrl+S save, Ctrl+E export.
Your keyboard's media keys and the Windows media flyout control Tom too.

Tom is free and open source (AGPL-3.0): https://github.com/blaineam/Tom
"@ | Set-Content -Encoding UTF8 (Join-Path $zipDir 'README.txt')
$zip = Join-Path $Out 'Tom-windows-x64.zip'
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $zipDir '*') -DestinationPath $zip

# 2. The MSIX layout.
$msix = Join-Path $Out 'msix'
Remove-Item -Recurse -Force $msix -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $msix | Out-Null
Copy-Item $Exe (Join-Path $msix 'tom.exe')
Copy-Item (Join-Path $root 'LICENSE') $msix
Copy-Item (Join-Path $root 'THIRD-PARTY-NOTICES.txt') $msix
Copy-Item (Join-Path $here 'Assets') (Join-Path $msix 'Assets') -Recurse
$manifest = Get-Content (Join-Path $here 'AppxManifest.xml') -Raw
$manifest = $manifest.Replace('@IDENTITY_NAME@', $IdentityName).Replace('@PUBLISHER@', $Publisher).Replace('@VERSION@', $msixVersion).Replace('@PUBLISHER_DISPLAY@', $PublisherDisplay)
Set-Content -Encoding UTF8 (Join-Path $msix 'AppxManifest.xml') $manifest

# 3. Prove the layout packs, when the SDK is here (it is on GitHub's Windows runners).
$kit = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending |
  ForEach-Object { Join-Path $_.FullName 'x64\makeappx.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($kit) {
  $pkg = Join-Path $Out 'Tom-ci-unsigned.msix'
  Remove-Item $pkg -ErrorAction SilentlyContinue
  & $kit pack /o /d $msix /p $pkg
  if ($LASTEXITCODE -ne 0) { throw "makeappx failed ($LASTEXITCODE)" }
  Write-Host "packed $pkg"
} else {
  Write-Host 'MakeAppx not found: skipped the MSIX pack check.'
}
Write-Host "done: $zip and $msix"
