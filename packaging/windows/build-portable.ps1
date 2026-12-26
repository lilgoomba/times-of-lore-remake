# Builds build\times-of-lore-remake-windows-portable-x86_64\ (and its .zip):
# the release program with SDL2 linked in, the controller mappings, the
# licences and docs, and a portable.txt marker so settings.ini and saves\
# stay beside the program. As in ultima1-engine / ultima2-engine.
# No game files: the player brings their own Amiga files (see README.txt).
# Run on Windows with the MSVC Rust toolchain and cmake (the GitHub runner).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$name = 'times-of-lore-remake-windows-portable-x86_64'
$env:CMAKE_POLICY_VERSION_MINIMUM = '3.5'
cargo build --release --locked -p tol --features tol/bundled,tol/windows-gui
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }

$out = Join-Path 'build' $name
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $target 'release\tol.exe') (Join-Path $out 'tol.exe')
Copy-Item 'packaging\windows\README.txt' $out
Copy-Item 'packaging\windows\portable.txt' $out
Copy-Item 'LICENSE' (Join-Path $out 'LICENSE.txt')
Copy-Item 'README.md' $out
Copy-Item 'ROADMAP.md' $out

# Controller mappings: the community SDL_GameControllerDB (zlib licence,
# https://github.com/mdqinc/SDL_GameControllerDB), the same pinned revision
# as packaging/build-appimage.sh. tol loads gamecontrollerdb.txt from its
# own folder.
$rev = if ($env:GCDB_REV) { $env:GCDB_REV } else { '7593c5fe37f730b9a0dba7f60e1cb2d22ee6e4de' }
$url = "https://raw.githubusercontent.com/mdqinc/SDL_GameControllerDB/$rev"
Invoke-WebRequest -UseBasicParsing "$url/gamecontrollerdb.txt" -OutFile (Join-Path $out 'gamecontrollerdb.txt')
Invoke-WebRequest -UseBasicParsing "$url/LICENSE" -OutFile (Join-Path $out 'gamecontrollerdb-LICENSE.txt')
if ((Get-Item (Join-Path $out 'gamecontrollerdb.txt')).Length -lt 10000) { throw 'gamecontrollerdb.txt looks wrong' }
@("SDL_GameControllerDB $rev",
  "https://github.com/mdqinc/SDL_GameControllerDB (zlib licence, see gamecontrollerdb-LICENSE.txt)") |
    Set-Content -Encoding utf8 (Join-Path $out 'gamecontrollerdb-SOURCE.txt')

$metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'tol').version
$sha = git rev-parse HEAD
@("Version: $version", "Source: $sha") | Set-Content -Encoding utf8 (Join-Path $out 'BUILD-INFO.txt')

# DLLs the program needs that are not part of Windows itself are shipped
# beside it (only the Visual C++ runtime, if it is linked dynamically).
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -property installationPath
$dumpbin = Get-ChildItem -Recurse "$vs\VC\Tools\MSVC" -Filter dumpbin.exe | Where-Object { $_.FullName -match 'Hostx64\\x64' } | Select-Object -First 1
$deps = & $dumpbin.FullName /nologo /dependents (Join-Path $out 'tol.exe') | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '\.dll$' }
Write-Host "imports: $($deps -join ', ')"
$system = '^(kernel32|user32|gdi32|winmm|imm32|ole32|oleaut32|version|setupapi|shell32|advapi32|ws2_32|bcrypt|bcryptprimitives|ntdll|userenv|cfgmgr32|hid|dinput8|dxgi|d3d9|d3d11|d3d12|opengl32|glu32|uxtheme|dwmapi|secur32|crypt32|shlwapi|comdlg32|wintrust|rpcrt4|powrprof|msimg32|api-ms-win-[a-z0-9-]+)\.dll$'
$crt = '^(vcruntime140|vcruntime140_1|msvcp140)\.dll$'
foreach ($d in $deps) {
    if ($d -imatch $system) { continue }
    if ($d -imatch $crt) {
        # The newest redistributable (never older than the toolset that linked us).
        $src = Get-ChildItem -Recurse "$vs\VC\Redist\MSVC" -Filter $d |
            Where-Object { $_.FullName -match '\\MSVC\\(\d+\.\d+\.\d+)\\x64\\Microsoft\.VC\d+\.CRT\\' -and $_.FullName -notmatch 'onecore|debug' } |
            Sort-Object { [version]([regex]::Match($_.FullName, '\\MSVC\\(\d+\.\d+\.\d+)\\').Groups[1].Value) } -Descending |
            Select-Object -First 1
        if (-not $src) { throw "no redistributable $d found" }
        Copy-Item $src.FullName $out
        Write-Host "shipped $d from $($src.FullName)"
        continue
    }
    throw "unexpected DLL dependency $d"
}

# Safety net: nothing that looks like original game data goes in.
$game = '^(AM-GAME|ALLDATA\.CRN|AMERICAN\.GRA|TOL\.PIC|M_TUNE\d|g14a6|ZDATA\.PRG|TimesOfLore.*|.*\.info)$'
$bad = Get-ChildItem -Recurse -File $out | Where-Object {
    ($_.Extension -imatch '^\.(adf|adz|hdf|nes|fds|unf|unif|7z|lha|chr|dms|ipf)$') -or ($_.Name -imatch $game) -or ($_.Extension -ieq '.exe' -and $_.Name -ne 'tol.exe')
}
if ($bad) { $bad | ForEach-Object { Write-Host $_.FullName }; throw 'refusing to package game data' }

$zip = Join-Path 'build' "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "built $zip"
