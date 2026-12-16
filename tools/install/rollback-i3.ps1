<#
rollback-i3.ps1 - tra thu muc du an ve dung byte nhu truoc install-i3.ps1:
ai-skills 2.1.0 ... 2.4.0, Q Kit 3.0.1 hoac may chua co gi (fresh). Stash do bo cai 3.0.x ghi: dung rollback-i3.ps1 cua ban do.

  pwsh -NoProfile -File rollback-i3.ps1 -Target <goc workspace>            # chay thu (mac dinh)
  pwsh -NoProfile -File rollback-i3.ps1 -Target <goc workspace> -Apply     # tra lai
  -Stash <thu muc sao luu> (mac dinh: qkit-i3-stash canh repo, cung gia tri da dung khi cai). -WhatIf = chay thu.

Doc <Stash>\install-state.json, <Stash>\manifest-before.txt va <Stash>\before\ do install-i3 ghi.
Viec lam khi -Apply:
  1. Kiem ban sao luu: <Stash>\before\ bam lai phai trung manifest-before.txt (sha256 tung file).
  2. settings.json: ma hien tai = ma truoc / sau khi cai, hoac cung noi dung JSON ban sau cai (CLI ghi lai, doi thu tu khoa)
     -> tra ve ban truoc. Co thay doi khac (vd them quyen) -> tu choi, exit 1, khong ghi gi.
  3. Moi duong dan cai da doi (settings.json, v<ban>, v3.0.1, v3.0.1-alias, file trang thai): ban hien tai chuyen (move) sang
     <Stash>\rolled-back\ (khong xoa); ban truoc chep lai tu <Stash>\before\.
  4. Bam lai nhom duong dan do: phai trung manifest-before.txt.
  5. Thu muc do install tao (.claude, .claude\qkit; ghi trong install-state created_dirs): con rong thi bo.
Exit: 0 xong / chay thu OK · 1 tu choi · 3 sau rollback ma khac.
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$Target = '',
    [string]$Stash = '',
    [switch]$Apply
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
. (Join-Path $PSScriptRoot 'i3-lib.ps1')
function Stop-I3([int]$Code, [string]$Msg) { Write-Host "DUNG: $Msg"; Write-Host "KET QUA: exit $Code (khong ghi gi)"; exit $Code }

if (-not $Target) { Stop-I3 1 'can -Target <goc workspace> (khong co mac dinh)' }
if (-not (Test-Path -LiteralPath $Target -PathType Container)) { Stop-I3 1 "khong thay thu muc $Target" }
$Target = (Resolve-Path -LiteralPath $Target).Path.TrimEnd('\')
if (-not $Stash) { $Stash = Join-Path $PSScriptRoot '..\..\..\qkit-i3-stash' }   # = mac dinh cua install-i3.ps1 (canh repo)
$Stash = Get-I3Full $Stash
$doApply = $Apply -and -not $WhatIfPreference
$mode = if ($doApply) { 'APPLY' } else { 'DRYRUN' }
Write-Host "rollback-i3 ($mode) goc: $Target"
$Settings = Join-Path $Target '.claude\settings.json'

$stateFile = Join-Path $Stash 'install-state.json'
if (-not (Test-Path -LiteralPath $stateFile)) { Stop-I3 1 "khong thay $stateFile" }
$state = Get-Content -LiteralPath $stateFile -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
try { Set-I3Version ([string]$state.version) } catch { Stop-I3 1 "install-state.json: $($_.Exception.Message)" }
if (-not (Test-I3Older $script:I3Prev $script:I3Version)) { Stop-I3 1 "stash nay do bo cai $($script:I3Version) ghi: dung tools\install\rollback-i3.ps1 cua ban $($script:I3Version)" }
$Touched = Get-I3Touched
$from = [string]$state.from
if ($state.root -ne $Target) { Stop-I3 1 "install-state ghi goc '$($state.root)', khac '$Target'" }
if ($state.Contains('rolled_back_at')) { Stop-I3 1 "da rollback luc $($state.rolled_back_at)" }
if ($state.step -eq 'start') { Stop-I3 1 'install dung truoc khi sao luu xong; khong co gi de tra (xem tay)' }
$existed = @($state.existed)
$beforeDir = Join-Path $Stash 'before'
$manBefore = Join-Path $Stash 'manifest-before.txt'
if (-not (Test-Path -LiteralPath $manBefore)) { Stop-I3 1 "khong thay $manBefore" }
$want = [IO.File]::ReadAllText($manBefore)
if ((Get-I3TextSha $want) -ne $state.before_digest) { Stop-I3 1 'manifest-before.txt khong khop digest trong install-state.json' }
if ((Get-I3Manifest $beforeDir $Touched).Digest -ne $state.before_digest) { Stop-I3 1 'ban sao luu before\ khong khop manifest-before.txt (file bi doi?)' }

if (Test-Path -LiteralPath $Settings) {
    $cur = Get-I3FileSha $Settings
    if ($cur -ne $state.settings_before_sha -and $cur -ne $state.settings_after_sha) {
        $after = Join-Path $Stash 'settings.after.json'
        $ok = $false
        if (Test-Path -LiteralPath $after) {
            try { $ok = (Get-I3Canon (ConvertFrom-I3Json ([IO.File]::ReadAllText($Settings)))) -eq (Get-I3Canon (ConvertFrom-I3Json ([IO.File]::ReadAllText($after)))) } catch { $ok = $false }
        }
        if (-not $ok) { Stop-I3 1 'settings.json co thay doi khac ngoai ban cai cua install-i3; xem bang tay (so voi stash\before\.claude\settings.json)' }
        Write-Host '  settings.json: khac ma sau cai nhung cung noi dung (thu tu khoa / dinh dang) -> tra ve ban truoc'
    }
}
$rb = Join-Path $Stash 'rolled-back'
if (Test-Path -LiteralPath $rb) { Stop-I3 1 "$rb da co" }
$now = @($Touched | Where-Object { Test-Path -LiteralPath (Join-Path $Target $_) })
Write-Host "  chuyen sang stash\rolled-back: $($now -join ', ')"
Write-Host "  chep lai tu stash\before: $($existed -join ', ')"
if (-not $doApply) { Write-Host 'KET QUA: DRYRUN OK (chua ghi gi; them -Apply de tra lai)'; exit 0 }

foreach ($rel in $now) {
    $dest = Join-Path $rb $rel
    New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force | Out-Null
    Move-Item -LiteralPath (Join-Path $Target $rel) -Destination $dest
}
foreach ($rel in $existed) {
    $dest = Join-Path $Target $rel
    New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $beforeDir $rel) -Destination $dest -Recurse
}
# thu muc do install tao, con rong -> bo (sau sau truoc); khong rong thi giu va bao
$createdLeft = @()
foreach ($rel in @(@($state.created_dirs) | Where-Object { $_ } | Sort-Object { $_.Length } -Descending)) {
    $d = Join-Path $Target $rel
    if (-not (Test-Path -LiteralPath $d -PathType Container)) { continue }
    if (@(Get-ChildItem -LiteralPath $d -Force).Count -eq 0) { Remove-Item -LiteralPath $d } else { $createdLeft += $rel }
}
foreach ($rel in $createdLeft) { Write-Host "  chu y: $rel do install tao nhung nay co file khac; giu nguyen" }
$got = Get-I3Manifest $Target $Touched
$state.rolled_back_at = (Get-Date -Format 's')
$state.rolled_back_digest = $got.Digest
Write-I3Text $stateFile (ConvertTo-I3Json $state)
if ($got.Digest -ne $state.before_digest) {
    Write-I3Text (Join-Path $Stash 'manifest-rolled-back.txt') $got.Text
    Write-Host "LOI: sau rollback ma khac manifest-before.txt (xem $Stash\manifest-rolled-back.txt)"
    Write-Host 'KET QUA: exit 3'
    exit 3
}
Write-Host "  ma sau rollback = manifest-before ($($got.Digest.Substring(0,12)))"
$back = if ($from -eq 'fresh') { 'may khong con Q Kit' } else { "da ve $from" }
Write-Host "KET QUA: APPLY OK ($back). Buoc tiep: tools/install/README.md muc 5 (mo phien moi)."
exit 0
