# Builds the Windows download: powershell -File tools/release/package.ps1
# It ends up in dist/Orpheus-<version>-windows.zip, with the folder it was made from beside it.
$ErrorActionPreference = 'Stop'
$project = (Resolve-Path "$PSScriptRoot/../..").Path
$version = ([regex]'(?m)^version = "(.+)"').Match((Get-Content -Raw "$project/server/Cargo.toml")).Groups[1].Value
$name = "Orpheus-$version-windows"
$folder = "$project/dist/$name"

function Invoke-Step([string]$where, [scriptblock]$step) {
    Push-Location "$project/$where"
    try { & $step; if ($LASTEXITCODE) { throw "A step in $where failed." } } finally { Pop-Location }
}

if (-not (Test-Path "$project/web/node_modules")) { Invoke-Step 'web' { npm ci --no-audit --no-fund } }
Invoke-Step 'web' { npm run build }
# With the C runtime built in, nobody has to install one. A folder of its own leaves a running Orpheus alone,
# and the name of whoever builds it stays out of the program.
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$HOME=~"
try { Invoke-Step 'server' { cargo build --release --locked --target-dir target/download } } finally { $env:RUSTFLAGS = $null }

if (Test-Path "$project/dist") { Remove-Item -Recurse -Force "$project/dist" }
New-Item -ItemType Directory "$folder/yue2" | Out-Null
Copy-Item "$project/server/target/download/release/orpheus-server.exe" "$folder/Orpheus.exe"
Copy-Item -Recurse "$project/web/.output/public" "$folder/pages"
Copy-Item "$project/yue2/worker.py", "$project/yue2/requirements.txt" "$folder/yue2"
Copy-Item "$PSScriptRoot/Install AI music.cmd", "$PSScriptRoot/Read me.txt" $folder
Copy-Item "$project/LICENSE" "$folder/LICENSE.txt"
Invoke-Step '.' { node tools/release/licences.mjs "$folder/THIRD-PARTY.txt" }
Compress-Archive -Path $folder -DestinationPath "$project/dist/$name.zip"
"{0}  {1:N1} MB" -f "dist/$name.zip", ((Get-Item "$project/dist/$name.zip").Length / 1MB)
