#requires -Version 7
<#
Builds go/bin/q.exe (the Go hook router of q-core) with a Go toolchain given by its full path.
  pwsh -File build.ps1 -Go <full path of go.exe> [-Out <q.exe>] [-Work <folder for the Go cache>]
-Go defaults to the environment variable QKIT_GO. It never changes PATH, never uses the network (GOPROXY=off,
GOTOOLCHAIN=local, no module is needed: standard library only) and keeps the Go cache in -Work (default: a folder of
system TEMP), not in the repository. Steps: copy lib/aiskills/auto.rules.json and auto.chain.json into rules/ (the exe
embeds them), go vet, go build, print size and sha256, run q.exe --selftest. Exit code 0 only when all of it passed.
#>
param(
    [string]$Go = $env:QKIT_GO,
    [string]$Out = (Join-Path $PSScriptRoot 'bin\q.exe'),
    [string]$Work = (Join-Path ([IO.Path]::GetTempPath()) 'qcore-go')
)
$ErrorActionPreference = 'Stop'
if (-not $Go -or -not (Test-Path -LiteralPath $Go -PathType Leaf)) {
    Write-Error 'build.ps1: give the full path of go.exe with -Go or QKIT_GO'
    exit 2
}
$lib = Join-Path (Split-Path $PSScriptRoot -Parent) 'lib\aiskills'
foreach ($name in 'auto.rules.json', 'auto.chain.json') {
    Copy-Item -LiteralPath (Join-Path $lib $name) -Destination (Join-Path $PSScriptRoot "rules\$name") -Force
}
$env:GOCACHE = Join-Path $Work 'cache'
$env:GOPATH = Join-Path $Work 'path'
$env:GOPROXY = 'off'
$env:GOTOOLCHAIN = 'local'
$env:GOFLAGS = '-mod=readonly'
$env:CGO_ENABLED = '0'
New-Item -ItemType Directory -Force -Path (Split-Path $Out -Parent) | Out-Null
Push-Location $PSScriptRoot
try {
    & $Go vet ./...
    if ($LASTEXITCODE -ne 0) { Write-Error 'go vet failed'; exit 1 }
    & $Go build -trimpath -ldflags '-s -w -buildid=' -o $Out .
    if ($LASTEXITCODE -ne 0) { Write-Error 'go build failed'; exit 1 }
}
finally { Pop-Location }
$file = Get-Item -LiteralPath $Out
$hash = (Get-FileHash -LiteralPath $Out -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Output ('built {0}  {1} bytes  sha256 {2}' -f $file.FullName, $file.Length, $hash)
& $Out --selftest
exit $LASTEXITCODE
