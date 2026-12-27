param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$Notes = "Cập nhật phiên bản mới."
)

$ErrorActionPreference = "Stop"
$tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
$verClean = $tag.TrimStart("v")

# Ensure MinGW binutils are on PATH if installed via WinGet
$mingwBin = (Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue |
    ForEach-Object { Get-ChildItem $_.FullName -Recurse -Directory -Filter "bin" } |
    Where-Object { Test-Path (Join-Path $_.FullName "dlltool.exe") } |
    Select-Object -First 1).FullName
if ($mingwBin) { $env:PATH = "$mingwBin;" + $env:PATH }

$cargo = if (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") { "$env:USERPROFILE\.cargo\bin\cargo.exe" } else { "cargo" }

# Sanity-check Cargo.toml version matches tag
$toml = Get-Content -Raw "Cargo.toml"
if ($toml -notmatch "version\s*=\s*`"$([regex]::Escape($verClean))`"") {
    throw "Hãy cập nhật version = `"$verClean`" trong Cargo.toml trước khi phát hành $tag!"
}

& $cargo test
if ($LASTEXITCODE -ne 0) { throw "Unit tests thất bại!" }

& $cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Build release thất bại!" }

$exe = "target\release\DeepwokenEtherBalancer.exe"
$shaFile = "target\release\DeepwokenEtherBalancer.exe.sha256"
$hash = (Get-FileHash -Path $exe -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -Path $shaFile -Value "$hash  DeepwokenEtherBalancer.exe" -NoNewline -Encoding ASCII

git add -A
git status --short
gh release create $tag $exe $shaFile --title "Deepwoken Ether Balancer $tag" --notes $Notes
Write-Host "Đã phát hành $tag (SHA256: $hash)"
