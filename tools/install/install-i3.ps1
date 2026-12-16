<#
install-i3.ps1 - cai Q Kit vao mot thu muc du an: may moi, hoac nang tu ai-skills 2.1.0 ... 2.4.0 / Q Kit 3.0.1. Huong dan: README.md.
pwsh 7. Khong mang, khong sua PATH, khong xoa file (chi copy / move vao stash).

  pwsh -NoProfile -File install-i3.ps1 -Target <goc du an>                 # chay thu (mac dinh), khong ghi gi
  pwsh -NoProfile -File install-i3.ps1 -Target <goc du an> -Apply          # cai
  ... -EnableL4  |  -Enable q-video,q-design:extract                       # bat goi / skill L4 (mac dinh tat)
  ... -Router auto|go|python   (mac dinh auto = chay q.exe --selftest)       -SelftestTimeoutMs 10000
  -WhatIf = chay thu. -Source <repo> (mac dinh: repo chua script nay). -Stash <thu muc sao luu> (mac dinh: qkit-i3-stash canh repo).
  -From auto|fresh|2.1.0|2.2.0|2.2.1|2.3.0|2.3.1|2.4.0|3.0.1 (mac dinh auto = tu nhan):
    fresh  may chua co Q Kit / ai-skills: chep moi goi cua repo (goi optional tat), tao / them settings.json.
    3.0.1  marketplace 'qkit' tro .claude\ai-skills\v3.0.1 co qkit-install.json ban 3.0.1. Khoa q-<goi>@qkit giu nguyen; router
           mang theo (q.exe.off cua 3.0.1 -> giu python); file da sua trong v3.0.1 -> CANH BAO, khong mang sang; v3.0.1 de
           nguyen cho; bi danh 2.x cua 3.0.1 (marketplace 'ai-skills', khoa @ai-skills, v3.0.1-alias) bo; file trang thai cua
           du an doi ten (.claude\ai-skills.auto.json -> .claude\qkit.auto.json, .ai-skills.json -> .qkit.json).
    2.x    marketplace 'ai-skills' tro mot thu muc (zip giai nen, hoac .claude\ai-skills\v2.3.1) ban 2.1.0 / 2.2.0 / 2.2.1 /
           2.3.0 / 2.3.1 / 2.4.0. Khoa <goi>@ai-skills doi sang q-<goi>@qkit (dang tat thi van tat), them q-core va goi moi khong
           optional; goi 2.x khong co khoa thi khong cai. Marketplace 'ai-skills' bo khoi settings; KHONG co bi danh ten cu.
           Thu muc ban cu de nguyen cho. File trang thai doi ten nhu 3.0.1.
  Version 1, 2.0.x, 3.0.0: exit 1, khong ghi gi; nang len 3.0.1 truoc bang bo cai cua ban 3.0.1 (UPGRADING.md).
  Ban chep thu muc (.claude\skills, co install-record.json): dung plugins\<goi>\setup\install.py.
  Cai bang lenh claude plugin (khong co trong settings.json cua du an): dung install-cli.ps1.

Viec lam khi -Apply (dung o loi dau tien):
  1. Kiem nguon: marketplace.json ten 'qkit', moi goi co plugin.json dung ten + ban, hooks.json q-core co 4 lenh router Python. Sai -> exit 2.
  2. Kiem dieu kien truoc (nhu tren). Khong dat -> exit 1. Da cai ban nay -> exit 0, khong ghi.
  3. Sao luu: chep moi duong dan se doi vao <Stash>\before\, ghi <Stash>\manifest-before.txt (sha256 moi file) va kiem lai.
  4. Chep goi vao .claude\qkit\v<ban>\<goi>-v<ban>\ (so tung file voi nguon). Goi L4 tat: van chep va ghi vao marketplace.json,
     khong them khoa enabledPlugins. Skill L4 tat: khong chep.
  5. Chon router: chay <q-core da chep>\go\bin\q.exe --selftest co gioi han thoi gian. hooks.json KHONG doi (lenh Python qua
     run-hook.sh, run-hook.sh cho q.exe tra loi truoc va tu quay ve Python). Dat -> 'go'; khong dat / thieu / qua gio / -Router
     python -> 'python' va ghi go\bin\q.exe.off canh q.exe (tat Go; xoa file nay de bat lai). Ghi qkit-install.json.
  6. Nang tu 3.0.1: v3.0.1-alias chuyen vao <Stash>\old\. Nang tu 3.0.1 / 2.x: doi ten file trang thai.
  7. settings.json: 'qkit' -> v<ban>; them khoa q-<goi>@qkit cho goi bat. Moi khoa khac giu.
Exit: 0 xong / chay thu OK / da cai | 1 tu choi | 2 nguon sai | 3 loi giua chung (chay rollback-i3.ps1 -Apply).
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$Target = '',
    [string]$Source = '',
    [ValidateSet('auto', 'fresh', '2.1.0', '2.2.0', '2.2.1', '2.3.0', '2.3.1', '2.4.0', '3.0.1')][string]$From = 'auto',
    [string]$Stash = '',
    [switch]$EnableL4,
    [string[]]$Enable = @(),
    [ValidateSet('auto', 'go', 'python')][string]$Router = 'auto',
    [int]$SelftestTimeoutMs = 10000,
    [string]$ExpectSourceDigest = '',
    [switch]$Apply
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
. (Join-Path $PSScriptRoot 'i3-lib.ps1')
function Stop-I3([int]$Code, [string]$Msg) { Write-Host "DUNG: $Msg"; Write-Host "KET QUA: exit $Code (khong ghi gi)"; exit $Code }

if (-not $Target) { Stop-I3 1 'can -Target <goc workspace> (khong co mac dinh)' }
if (-not (Test-Path -LiteralPath $Target -PathType Container)) { Stop-I3 1 "khong thay thu muc $Target" }
$Target = (Resolve-Path -LiteralPath $Target).Path.TrimEnd('\')
if (-not $Source) {
    # script nam o <repo>\tools\install: nguon mac dinh la repo do
    $Source = Join-Path $PSScriptRoot '..\..'
}
$Source = Get-I3Full $Source
if (-not $Stash) { $Stash = Join-Path (Split-Path -Parent $Source) 'qkit-i3-stash' }
$Stash = Get-I3Full $Stash
$doApply = $Apply -and -not $WhatIfPreference
$mode = if ($doApply) { 'APPLY' } else { 'DRYRUN' }
Write-Host "install-i3 ($mode) goc: $Target"
Write-Host "  nguon: $Source"

$Settings = Join-Path $Target '.claude\settings.json'

# ---- bat L4
$enReq = @($Enable | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })

# ---- 1. nguon
try {
    if (-not (Test-Path -LiteralPath $Source -PathType Container)) { throw "khong thay repo $Source" }
    # Goi tat mac dinh = goi co "tags": ["optional"] trong marketplace.json cua repo ; khong ghi cung.
    $mpSrc = Join-Path $Source '.claude-plugin\marketplace.json'
    if (-not (Test-Path -LiteralPath $mpSrc -PathType Leaf)) { throw 'khong thay .claude-plugin\marketplace.json' }
    $smp = ConvertFrom-I3Json ([IO.File]::ReadAllText($mpSrc))
    if ($smp.name -ne $script:I3Market) { throw "repo khong phai Q Kit: marketplace.json ten '$($smp.name)', can '$($script:I3Market)'" }
    $mpNames = @($smp.plugins | ForEach-Object { $_.name })
    $optional = @($smp.plugins | Where-Object { $_.Contains('tags') -and @($_.tags) -contains 'optional' } | ForEach-Object { $_.name })
    if ($script:I3Core -notin $mpNames) { throw "marketplace.json khong co $($script:I3Core)" }
    if ($script:I3Core -in $optional) { throw "$($script:I3Core) khong duoc co tag optional" }
    # Ban cai doc tu repo (3.0.0 / 3.0.1 ...), khong ghi cung
    $cpj = Join-Path $Source "plugins\$($script:I3Core)\.claude-plugin\plugin.json"
    if (-not (Test-Path -LiteralPath $cpj -PathType Leaf)) { throw "khong thay plugins\$($script:I3Core)\.claude-plugin\plugin.json" }
    Set-I3Version ([string](Get-Content -LiteralPath $cpj -Raw -Encoding utf8 | ConvertFrom-Json).version)
    if (-not (Test-I3Older $script:I3Prev $script:I3Version)) { throw "ban trong repo $($script:I3Version) khong moi hon $($script:I3Prev)" }
    $sums = Join-Path $PSScriptRoot $script:I3PrevSums
    if (-not (Test-Path -LiteralPath $sums -PathType Leaf)) { throw "khong thay tools\install\$($script:I3PrevSums)" }
} catch { Stop-I3 2 "SOURCE: $($_.Exception.Message)" }
$V = $script:I3Version
$MarketTop = Join-Path $Target $script:I3MarketRel
$NewDir = Join-Path $MarketTop "v$V"
$PrevTop = Join-Path $Target $script:I3PrevRel
$PrevDir = Join-Path $PrevTop "v$($script:I3Prev)"
$PrevAlias = "$PrevDir-alias"
$FolderHint = 'ban chep thu muc tu 2.1.0: nang bang plugins\<goi>\setup\install.py --target <du an>'
$PrevHint = "nang len Q Kit $($script:I3Prev) truoc bang bo cai cua ban $($script:I3Prev) (UPGRADING.md), roi chay lai script nay"
$Touched = Get-I3Touched
Write-Host "  ban cai: $V"

# ---- 2. dieu kien truoc (settings.json: fresh / 2.x / 3.0.1)
$hasSettings = Test-Path -LiteralPath $Settings -PathType Leaf
if ($hasSettings) {
    $bytes = [IO.File]::ReadAllBytes($Settings)
    if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) { Stop-I3 1 'settings.json co BOM; khong xu ly' }
    $before = [Text.Encoding]::UTF8.GetString($bytes)
    try { $sj = ConvertFrom-I3Json $before } catch { Stop-I3 1 "settings.json khong phai JSON hop le: $($_.Exception.Message)" }
    if (-not ($sj -is [Collections.IDictionary])) { Stop-I3 1 'settings.json khong phai mot doi tuong JSON' }
} else {
    if ($From -notin 'auto', 'fresh') { Stop-I3 1 "khong thay $Settings (-From $From can settings.json cua ban cu)" }
    $bytes = [byte[]]@(); $before = ''; $sj = [ordered]@{}
}
function Get-MarketPath($j, [string]$Name) {
    if (-not ($j -is [Collections.IDictionary]) -or -not $j.Contains('extraKnownMarketplaces')) { return $null }
    $m = $j.extraKnownMarketplaces
    if (-not $m.Contains($Name)) { return $null }
    try { return ([string]$m[$Name].source.path).Replace('/', '\').TrimEnd('\') } catch { return '' }
}
function Test-SamePath([string]$a, [string]$b) { $a -and $b -and [string]::Equals($a.TrimEnd('\'), $b.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase) }
function Get-OnPlugins($j, [string]$Market) {
    if (-not $j.Contains('enabledPlugins') -or -not ($j.enabledPlugins -is [Collections.IDictionary])) { return @() }
    @($j.enabledPlugins.Keys | Where-Object { $_ -like "*@$Market" -and $j.enabledPlugins[$_] -eq $true } | ForEach-Object { $_.Substring(0, $_.Length - $Market.Length - 1) })
}
$qkPath = Get-MarketPath $sj $script:I3Market
$oldPath = Get-MarketPath $sj $script:I3OldMarket
$oldKeys = @(if ($sj.Contains('enabledPlugins') -and $sj.enabledPlugins -is [Collections.IDictionary]) { $sj.enabledPlugins.Keys | Where-Object { $_ -like "*@$($script:I3OldMarket)" } })
$prevPlugins = @(); $prevEnabled = @(); $prevChanged = @(); $prevRouterOff = $false; $renames = @(); $renameBoth = @()
$is2 = $false; $old2On = @(); $old2Off = @(); $plugMap = [ordered]@{}; $skillRows = @(); $old2Keep = $null
if ($null -ne $qkPath) {
    $st = Join-Path $NewDir $script:I3StateName
    if ((Test-SamePath $qkPath $NewDir) -and (Test-Path -LiteralPath $st)) {
        $s = Get-Content -LiteralPath $st -Raw -Encoding utf8 | ConvertFrom-Json
        Write-Host "KET QUA: DA CAI $V (router $($s.router.choice)); khong lam gi. Doi lua chon: rollback-i3.ps1 -Apply roi cai lai."
        exit 0
    }
    $pst = Join-Path $qkPath $script:I3StateName
    if ((Test-SamePath $qkPath $NewDir) -or -not (Test-Path -LiteralPath $pst)) {
        Stop-I3 1 "settings.json da co marketplace '$($script:I3Market)' ($qkPath) nhung khong phai ban do install-i3 cai (hoac chua cai du); cai bang claude plugin thi dung install-cli.ps1"
    }
    try { $ps = ConvertFrom-I3Json ([IO.File]::ReadAllText($pst)) } catch { Stop-I3 1 "$pst khong phai JSON hop le" }
    $psv = if ($ps -is [Collections.IDictionary] -and $ps.Contains('version')) { [string]$ps.version } else { '' }
    # I3-PREV-CHECK (red proof: bo kiem ban / duong dan -> T-M9 phai FAIL)
    if ($psv -ne $script:I3Prev -or -not (Test-SamePath $qkPath $PrevDir)) {
        Stop-I3 1 "marketplace '$($script:I3Market)' ban '$psv' tai $qkPath; chi nang tu $($script:I3Prev) ($($script:I3PrevRel)\v$($script:I3Prev)). Ban khac: $PrevHint"
    }
    $kind = $script:I3Prev
    # goi da cai doc tu marketplace.json cua v3.0.1; khoa @ai-skills la bi danh 3.0.1 (bo khi nang)
    $prevMp = Join-Path $PrevDir '.claude-plugin\marketplace.json'
    if (-not (Test-Path -LiteralPath $prevMp -PathType Leaf)) { Stop-I3 1 "khong thay $prevMp" }
    try { $pj0 = ConvertFrom-I3Json ([IO.File]::ReadAllText($prevMp)) } catch { Stop-I3 1 "$prevMp khong phai JSON hop le" }
    if ($pj0.name -ne $script:I3Market -or [string]$pj0.metadata.version -ne $script:I3Prev) { Stop-I3 1 "$prevMp ten '$($pj0.name)' ban '$($pj0.metadata.version)', can '$($script:I3Market)' $($script:I3Prev)" }
    $prevPlugins = @($pj0.plugins | ForEach-Object { $_.name })
    foreach ($p in $prevPlugins) {
        $pj = Join-Path $PrevDir "$p-v$($script:I3Prev)\.claude-plugin\plugin.json"
        if (-not (Test-Path -LiteralPath $pj)) { Stop-I3 1 "khong thay $pj" }
        if ((Get-Content -LiteralPath $pj -Raw -Encoding utf8 | ConvertFrom-Json).version -ne $script:I3Prev) { Stop-I3 1 "$pj khong phai ban $($script:I3Prev)" }
    }
    if ($null -ne $oldPath -and -not (Test-SamePath $oldPath $PrevAlias)) { Stop-I3 1 "marketplace '$($script:I3OldMarket)' tro '$oldPath', khong phai bi danh cua $($script:I3Prev); ban 2.x con bat: $PrevHint" }
    $prevEnabled = @(Get-OnPlugins $sj $script:I3Market)
    $prevRouterOff = Test-Path -LiteralPath (Join-Path $PrevDir "$($script:I3Core)-v$($script:I3Prev)\$($script:I3GoExeRel).off")
    $prevChanged = @(Get-I3PrevChanged $PrevDir $prevPlugins $sums)
    $prevKeep = Get-I3Manifest $PrevTop @("v$($script:I3Prev)")
} elseif ($null -ne $oldPath) {
    # 2.x: marketplace 'ai-skills' tro mot thu muc; ban doc tu marketplace.json (2.1.0 chua ghi) roi doi chieu plugin.json tung goi
    $oldFull = if ($oldPath) { Get-I3Full $oldPath } else { '' }
    $omp = if ($oldFull) { Join-Path $oldFull '.claude-plugin\marketplace.json' } else { '' }
    if (-not $omp -or -not (Test-Path -LiteralPath $omp -PathType Leaf)) { Stop-I3 1 "marketplace '$($script:I3OldMarket)' trong settings.json khong tro thu muc co .claude-plugin\marketplace.json ('$oldPath'). Marketplace git / cai bang claude plugin: dung install-cli.ps1" }
    try { $oj = ConvertFrom-I3Json ([IO.File]::ReadAllText($omp)) } catch { Stop-I3 1 "$omp khong phai JSON hop le" }
    if (-not $oldKeys.Count) { Stop-I3 1 "settings.json co marketplace '$($script:I3OldMarket)' nhung khong co khoa <goi>@$($script:I3OldMarket) nao" }
    try { foreach ($r in @(Get-I3RenameRows $Source)) { if ($r.kind -eq 'plugin') { $plugMap[$r.old] = $r.new } elseif ($r.kind -eq 'skill') { $skillRows += $r } } } catch { Stop-I3 2 "SOURCE: $($_.Exception.Message)" }
    if (-not $plugMap.Count) { Stop-I3 2 "SOURCE: rename-map khong co dong plugin since $($script:I3RenameSince)" }
    $kind = if ($oj.Contains('metadata') -and $oj.metadata.Contains('version')) { [string]$oj.metadata.version } else { '' }
    foreach ($k in $oldKeys) {
        $p = $k.Substring(0, $k.Length - $script:I3OldMarket.Length - 1)
        if (-not $plugMap.Contains($p)) { Stop-I3 1 "goi '$k' khong co trong rename-map; gop bang tay" }
        $e = @($oj.plugins | Where-Object { $_.name -eq $p })
        if ($e.Count -ne 1 -or -not ($e[0].source -is [string])) { Stop-I3 1 "$omp khong co goi '$p' (source thu muc)" }
        $pj = Join-Path $oldFull (($e[0].source -replace '/', '\') + '\.claude-plugin\plugin.json')
        if (-not (Test-Path -LiteralPath $pj -PathType Leaf)) { Stop-I3 1 "khong thay $pj" }
        $pv = [string](Get-Content -LiteralPath $pj -Raw -Encoding utf8 | ConvertFrom-Json).version
        if (-not $kind) { $kind = $pv }
        if ($pv -ne $kind) { Stop-I3 1 "$pj ban '$pv', khac ban '$kind' cua marketplace '$($script:I3OldMarket)'" }
        if ($sj.enabledPlugins[$k] -eq $true) { $old2On += $plugMap[$p] } else { $old2Off += $plugMap[$p] }
    }
    # I3-OLD2-CHECK (red proof: bo kiem ban 2.x -> TM4 phai FAIL)
    if ($kind -notin $script:I3Old2) { Stop-I3 1 "marketplace '$($script:I3OldMarket)' ban '$kind' ($oldPath); chi nang thang tu $($script:I3Old2 -join ', '), $($script:I3Prev). Ban khac: $PrevHint" }
    if (Test-I3Reparse $oldFull) { Stop-I3 1 "thu muc ban $kind la link; khong xu ly" }
    $is2 = $true
    $old2Keep = Get-I3Manifest $oldFull @(Get-ChildItem -LiteralPath $oldFull -Force | ForEach-Object Name)
} elseif ($oldKeys.Count) {
    Stop-I3 1 "settings.json co khoa $($oldKeys[0]) nhung khong co marketplace '$($script:I3OldMarket)' (cai bang claude plugin?): dung install-cli.ps1"
} else {
    # I3-OLD-CHECK (red proof: bo tu choi ban cu -> T-M9 / T-M10 phai FAIL). Version 1 / chep thu muc / con lai cua ban cu: khong cai de
    $trace = Get-I3OlderTrace $Target
    if ($trace) { Stop-I3 1 "co ban cu hon hoac cai do: $trace. $FolderHint. Version 1, 2.0.x, 3.0.0: $PrevHint" }
    $cli = @(Get-OnPlugins $sj $script:I3Market)
    if ($cli.Count) { Stop-I3 1 "settings.json co khoa $($cli[0])@$($script:I3Market) nhung khong co marketplace '$($script:I3Market)' (cai bang claude plugin?): dung install-cli.ps1" }
    $kind = 'fresh'
}
if ($kind -ne 'fresh') {
    foreach ($k in $script:I3Renames.Keys) {
        if (-not (Test-Path -LiteralPath (Join-Path $Target $k) -PathType Leaf)) { continue }
        if (Test-Path -LiteralPath (Join-Path $Target $script:I3Renames[$k])) { $renameBoth += $k } else { $renames += $k }
    }
}
if ($From -ne 'auto' -and $From -ne $kind) { Stop-I3 1 "-From $From nhung may dang o '$kind'" }
foreach ($d in @($NewDir)) { if (Test-Path -LiteralPath $d) { Stop-I3 1 "$d da co nhung settings chua tro toi (lan cai truoc dung giua chung? chay rollback-i3.ps1)" } }
if (Test-Path -LiteralPath $Stash) { Stop-I3 1 "thu muc stash da co: $Stash (lan cai truoc chua don?)" }
if ($Stash.StartsWith($Target + '\', [StringComparison]::OrdinalIgnoreCase) -and $Stash -match '\\\.claude(\\|$)') { Stop-I3 1 'stash khong duoc nam trong .claude' }
foreach ($rel in (@($Touched) + @('.claude', $script:I3MarketRel))) { if (Test-I3Reparse (Join-Path $Target $rel)) { Stop-I3 1 "$rel la link; khong xu ly" } }

# ---- goi se cai: cai moi = moi goi cua repo (goi optional chep nhung tat); tu 3.0.1 = goi dang co + goi moi cua repo
# (goi 3.0.1 ma nguoi dung khong cai thi van khong cai); tu 2.x = goi co khoa (bat hoac tat) + goi khong co o 2.x (q-core, goi moi).
$known = @(Get-I3PrevNames $sums)
$install = if ($kind -eq 'fresh') { @($mpNames) } elseif ($is2) { @($mpNames | Where-Object { $_ -notin @($plugMap.Values) -or $_ -in $old2On -or $_ -in $old2Off }) } else { @($mpNames | Where-Object { $_ -in $prevPlugins -or $_ -notin $known }) }
# Bat L4: ten hop le = goi optional + skill L4 trong goi bat.
$l4Names = @($optional + $script:I3L4Skills)
$on = @()
if ($EnableL4) { $on = $l4Names }
foreach ($e in $enReq) {
    if ($e -notin $l4Names) { Stop-I3 1 "-Enable '$e' khong phai goi / skill tat mac dinh ($($l4Names -join ', '))" }
    if ($e -notin $on) { $on += $e }
}
$enabledNew = if ($is2) { @($install | Where-Object { $_ -in $old2On -or $_ -in $on -or ($_ -notin @($plugMap.Values) -and $_ -notin $optional) }) }
elseif ($kind -eq $script:I3Prev) { @($install | Where-Object { $_ -in $prevEnabled -or $_ -in $on -or ($_ -notin $prevPlugins -and $_ -notin $optional) }) }
else { @($install | Where-Object { $_ -notin $optional -or $_ -in $on }) }
$plugOff = @($install | Where-Object { $_ -notin $enabledNew })
# Skill L4 chi can loai khi nam trong goi se bat (goi tat thi ca goi da tat); khong co trong repo thi bo qua.
# 3.0.1: skill L4 da chep o 3.0.1 (nguoi dung bat) thi giu bat.
$skillOff = @($script:I3L4Skills | Where-Object { $_ -notin $on -and ($_ -split ':', 2)[0] -in $enabledNew -and (Test-Path -LiteralPath (Join-Path $Source "plugins\$(($_ -split ':', 2)[0])\skills\$(($_ -split ':', 2)[1])")) -and
    ($kind -ne $script:I3Prev -or -not (Test-Path -LiteralPath (Join-Path $PrevDir "$(($_ -split ':', 2)[0])-v$($script:I3Prev)\skills\$(($_ -split ':', 2)[1])"))) })
try {
    foreach ($p in $install) {
        $pd = Join-Path $Source "plugins\$p"
        if (-not (Test-Path -LiteralPath $pd -PathType Container)) {
            throw "khong thay plugins\$p"
        }
        $pj = Get-Content -LiteralPath (Join-Path $pd '.claude-plugin\plugin.json') -Raw -Encoding utf8 | ConvertFrom-Json
        if ($pj.name -ne $p -or $pj.version -ne $V) { throw "plugins\$p\plugin.json: name '$($pj.name)' version '$($pj.version)', can '$p' $V" }
    }
    $hr = Get-I3HookRouter (Join-Path $Source "plugins\$($script:I3Core)\hooks\hooks.json")
    if ($hr.Py -ne $script:I3RouterEvents.Count) { throw "hooks.json q-core co $($hr.Py) lenh router Python, can $($script:I3RouterEvents.Count)" }
    $srcMan = Get-I3Manifest $Source (@($install | ForEach-Object { "plugins\$_" }) + '.claude-plugin\marketplace.json')
    if ($ExpectSourceDigest -and $srcMan.Digest -ne $ExpectSourceDigest.ToLowerInvariant()) { throw "digest nguon $($srcMan.Digest.Substring(0,12)) khac -ExpectSourceDigest" }
} catch { Stop-I3 2 "SOURCE: $($_.Exception.Message)" }

# ---- quet trung ten voi skill thu muc cua workspace (.claude\skills)
$warn = @()
$wsSkills = Join-Path $Target '.claude\skills'
if (Test-Path -LiteralPath $wsSkills) {
    $have = @(Get-ChildItem -LiteralPath $wsSkills -Directory | ForEach-Object Name)
    foreach ($p in $install) {
        if ($p -in $have) { $warn += ".claude\skills\$p trung ten goi $p" }
        foreach ($sd in @(Get-ChildItem -LiteralPath (Join-Path $Source "plugins\$p\skills") -Directory -ErrorAction SilentlyContinue)) {
            if ("$p-$($sd.Name)" -in $have) { $warn += ".claude\skills\$p-$($sd.Name) de lan voi /$p`:$($sd.Name)" }
        }
    }
}

$untouched = @(Get-I3Untouched $Target)
$keep = Get-I3Manifest $Target $untouched
$pre = Get-I3Manifest $Target $Touched
Write-Host "  ban cu: $kind"
Write-Host "  se chep vao $($script:I3MarketRel)\v$V\: $(@($install | ForEach-Object { "$_-v$V" }) -join ', '); digest nguon $($srcMan.Digest.Substring(0,12))"
Write-Host "  bat (enabledPlugins @$($script:I3Market)): $($enabledNew -join ', ')"
Write-Host "  tat mac dinh (tag optional): goi $(if ($plugOff) { $plugOff -join ', ' } else { '-' }) (chep, khong bat); skill $(if ($skillOff) { $skillOff -join ', ' } else { '-' }) (khong chep)"
if ($kind -eq $script:I3Prev) {
    Write-Host "  khoa @$($script:I3Market) dang bat (giu nguyen): $($prevEnabled -join ', '); router $($script:I3Prev): $(if ($prevRouterOff) { 'python (co q.exe.off, giu)' } else { 'go / tu chon' })"
    Write-Host "  $($script:I3PrevRel)\v$($script:I3Prev) de nguyen cho (van tay $($prevKeep.Digest.Substring(0,12)))$(if ($null -ne $oldPath -or $oldKeys.Count) { "; bo marketplace '$($script:I3OldMarket)' + $($oldKeys.Count) khoa @$($script:I3OldMarket) (ten 2.x het han)" })$(if (Test-Path -LiteralPath $PrevAlias) { "; chuyen v$($script:I3Prev)-alias sang stash" })"
    foreach ($k in $renames) { Write-Host "  doi ten file trang thai: $k -> $($script:I3Renames[$k])" }
    foreach ($k in $renameBoth) { Write-Host "  CANH BAO co ca $k va $($script:I3Renames[$k]): giu file moi, file cu khong con duoc doc" }
    foreach ($c in $prevChanged) { Write-Host "  CANH BAO file da sua trong v$($script:I3Prev) (khong mang sang $V): $c" }
    Write-Host "  settings.json sha truoc $((Get-I3BytesSha $bytes).Substring(0,12)): '$($script:I3Market)' -> $($script:I3MarketRel)\v$V"
} elseif ($is2) {
    Write-Host "  goi $kind`: bat $(if ($old2On) { $old2On -join ', ' } else { '-' }); tat (giu tat) $(if ($old2Off) { $old2Off -join ', ' } else { '-' })"
    Write-Host "  $oldPath de nguyen cho (van tay $($old2Keep.Digest.Substring(0,12))); settings: bo marketplace '$($script:I3OldMarket)', $($oldKeys.Count) khoa @$($script:I3OldMarket) doi sang @$($script:I3Market). Ten 2.x het han, khong co bi danh"
    foreach ($r in $skillRows) { if ($plugMap[($r.old -split ':', 2)[0]] -in $install) { Write-Host "  ten skill: /$($r.old) -> /$($r.new)" } }
    foreach ($k in $renames) { Write-Host "  doi ten file trang thai: $k -> $($script:I3Renames[$k])" }
    foreach ($k in $renameBoth) { Write-Host "  CANH BAO co ca $k va $($script:I3Renames[$k]): giu file moi, file cu khong con duoc doc" }
    $trace = Get-I3OlderTrace $Target
    if ($trace -and $trace -notlike 'thu muc *') { Write-Host "  CANH BAO du an con $trace`: script nay khong dung toi; $FolderHint" }
    Write-Host "  settings.json sha truoc $((Get-I3BytesSha $bytes).Substring(0,12)): '$($script:I3Market)' -> $($script:I3MarketRel)\v$V"
} else {
    Write-Host "  settings.json $(if ($hasSettings) { "sha truoc $((Get-I3BytesSha $bytes).Substring(0,12)): them" } else { 'chua co -> tao moi:' }) '$($script:I3Market)' -> $($script:I3MarketRel)\v$V; $($enabledNew.Count) khoa @$($script:I3Market)"
}
foreach ($w in $warn) { Write-Host "  CANH BAO trung ten: $w" }
Write-Host "  giu nguyen: $($untouched.Count) duong dan (dau van tay $($keep.Digest.Substring(0,12)))"
if (-not $doApply) {
    $ex = Join-Path $Source "plugins\$($script:I3Core)\$($script:I3GoExeRel)"
    $pv = if ($Router -eq 'auto') { Invoke-I3Selftest $ex $SelftestTimeoutMs } else { $null }
    $txt = if ($pv) { "selftest ban nguon: $($pv.Reason) $($pv.Line)" } else { "ep '$Router'" }
    Write-Host "  router: chon khi cai, tren ban da chep ($txt)"
    Write-Host 'KET QUA: DRYRUN OK (chua ghi gi; them -Apply de cai)'
    exit 0
}

# ---- 3-7. ghi
$stateFile = Join-Path $Stash 'install-state.json'
$state = [ordered]@{
    tool = 'install-i3'; version = $V; from = $kind; root = $Target; at = (Get-Date -Format 's')
    created_dirs = @(@('.claude', $script:I3MarketRel) | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Target $_)) })
    settings_before_sha = Get-I3BytesSha $bytes; settings_after_sha = ''
    before_digest = $pre.Digest; after_digest = ''; keep_digest = $keep.Digest; source_digest = $srcMan.Digest
    existed = @(); step = 'start'; router = $null; enabled = $enabledNew; l4_on = $on
}
function Step([string]$s) { $state.step = $s; Write-I3Text $stateFile (ConvertTo-I3Json $state) }
try {
    New-Item -ItemType Directory -Path $Stash | Out-Null
    Step 'start'
    # 3. sao luu
    foreach ($rel in $Touched) {
        $full = Join-Path $Target $rel
        if (Test-Path -LiteralPath $full) {
            $dest = Join-Path $Stash "before\$rel"
            New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force | Out-Null
            Copy-Item -LiteralPath $full -Destination $dest -Recurse
            $state.existed += $rel
        }
    }
    Write-I3Text (Join-Path $Stash 'manifest-before.txt') $pre.Text
    if ((Get-I3Manifest (Join-Path $Stash 'before') $Touched).Digest -ne $pre.Digest) { throw 'ban sao before\ khac ban goc' }
    Step 'snapshot'

    # 4. chep goi
    New-Item -ItemType Directory -Path $NewDir | Out-Null
    foreach ($p in $install) {
        $srcP = Join-Path $Source "plugins\$p"; $to = Join-Path $NewDir "$p-v$V"
        $ex = @($skillOff | Where-Object { ($_ -split ':', 2)[0] -eq $p } | ForEach-Object { "skills\$(($_ -split ':', 2)[1])" })
        $n = Copy-I3Tree $srcP $to $ex
        foreach ($f in Get-ChildItem -LiteralPath $to -Recurse -File -Force) {
            $rel = $f.FullName.Substring($to.Length)
            if ((Get-I3FileSha $f.FullName) -ne (Get-I3FileSha (Join-Path $srcP $rel))) { throw "chep $p`: $rel khac nguon" }
        }
        Write-Host "  chep $p-v$V`: $n file"
    }
    Step 'plugins'

    # 5. router
    $coreDir = Join-Path $NewDir "$($script:I3Core)-v$V"
    $exe = Join-Path $coreDir $script:I3GoExeRel
    $exeSha = if (Test-Path -LiteralPath $exe) { Get-I3FileSha $exe } else { '' }
    if ($Router -eq 'python') { $sel = [pscustomobject]@{ Ok = $false; Reason = 'forced-python'; Line = ''; Ms = 0; Exit = $null } }
    elseif ($Router -eq 'auto' -and $kind -eq $script:I3Prev -and $prevRouterOff) { $sel = [pscustomobject]@{ Ok = $false; Reason = 'kept-off'; Line = 'q.exe.off cua 3.0.1'; Ms = 0; Exit = $null } }
    else {
        $sel = Invoke-I3Selftest $exe $SelftestTimeoutMs   # I3-SELFTEST (red proof: i3.RedProof.ps1 bo dong nay)
        if ($Router -eq 'go' -and -not $sel.Ok) { throw "-Router go nhung selftest khong dat ($($sel.Reason) $($sel.Line))" }
    }
    $choice = if ($sel.Ok) { 'go' } else { 'python' }
    # hooks.json giu lenh Python; run-hook.sh cho q.exe tra loi truoc. 'python' -> q.exe.off canh q.exe (tat Go).
    if ($choice -eq 'python' -and $exeSha) { Write-I3Text (Join-Path (Split-Path -Parent $exe) 'q.exe.off') "install-i3: router python ($($sel.Reason)); xoa file nay de bat lai router Go" }
    $hooksPath = Join-Path $coreDir 'hooks\hooks.json'
    $hr = Get-I3HookRouter $hooksPath
    if ($hr.Py -ne 4 -or $hr.Go -ne 0) { throw "hooks.json q-core khong con 4 lenh router Python (py $($hr.Py), go $($hr.Go))" }
    $state.router = [ordered]@{ choice = $choice; reason = $sel.Reason; selftest_line = $sel.Line; selftest_ms = $sel.Ms; selftest_exit = $sel.Exit; exe_sha = $exeSha; timeout_ms = $SelftestTimeoutMs }
    Write-Host "  router: $choice (selftest $($sel.Reason)$(if ($sel.Line) { ': ' + $sel.Line }))"
    Step 'router'

    # marketplace.json qkit + trang thai nho
    $mp = [ordered]@{
        name = $script:I3Market
        owner = [ordered]@{ name = 'mquan1192'; url = 'https://github.com/mquan1192' }
        metadata = [ordered]@{ description = "Q Kit $V. Sinh boi install-i3.ps1 tu plugin.json cua tung goi; goi L4 co trong danh sach nhung tat mac dinh (khong co khoa enabledPlugins)."; version = $V }
        plugins = @(foreach ($p in $install) {
            $pj = Get-Content -LiteralPath (Join-Path $NewDir "$p-v$V\.claude-plugin\plugin.json") -Raw -Encoding utf8 | ConvertFrom-Json
            [ordered]@{ name = $p; source = "./$p-v$V"; description = $pj.description; version = $V }
        })
    }
    Write-I3Text (Join-Path $NewDir '.claude-plugin\marketplace.json') (ConvertTo-I3Json $mp)
    $small = [ordered]@{
        schema = 1; version = $V; from = $kind; marketplace = $script:I3Market; at = (Get-Date -Format 's'); router = $state.router
        plugins_enabled = $enabledNew; plugins_off = $plugOff; optional_from = 'marketplace.json tags'; skills_off = $skillOff
        prev_changed = $(if ($kind -eq $script:I3Prev) { $prevChanged } else { @() })
        renamed = @($renames | ForEach-Object { [ordered]@{ old = $_; new = $script:I3Renames[$_] } })
        source_digest = $srcMan.Digest
    }
    Write-I3Text (Join-Path $NewDir $script:I3StateName) (ConvertTo-I3Json $small)

    # 6. nang tu 3.0.1: v3.0.1 giu nguyen; bi danh v3.0.1-alias (het han) chuyen vao stash; doi ten file trang thai
    if ($kind -eq $script:I3Prev -and (Test-Path -LiteralPath $PrevAlias)) { Move-Item -LiteralPath $PrevAlias -Destination (New-Item -ItemType Directory -Path (Join-Path $Stash "old\$($script:I3PrevRel)") -Force).FullName }
    foreach ($k in $renames) { Move-Item -LiteralPath (Join-Path $Target $k) -Destination (Join-Path $Target $script:I3Renames[$k]) }   # I3-RENAME
    Step 'state'

    # 7. settings.json
    $nj = if ($hasSettings) { ConvertFrom-I3Json $before } else { [ordered]@{} }
    foreach ($k in 'extraKnownMarketplaces', 'enabledPlugins') { if (-not $nj.Contains($k) -or $null -eq $nj[$k]) { $nj[$k] = [ordered]@{} } }
    if ($kind -ne 'fresh') {
        # ten 2.x het han: bo marketplace 'ai-skills' va moi khoa <goi>@ai-skills (rollback tra lai dung byte)
        $nj.extraKnownMarketplaces.Remove($script:I3OldMarket)
        foreach ($k in $oldKeys) { $nj.enabledPlugins.Remove($k) }
    }
    $nj.extraKnownMarketplaces[$script:I3Market] = [ordered]@{ source = [ordered]@{ source = 'directory'; path = $NewDir } }
    foreach ($p in $enabledNew) { $nj.enabledPlugins["$p@$($script:I3Market)"] = $true }
    foreach ($p in $old2Off) { if ($p -notin $enabledNew) { $nj.enabledPlugins["$p@$($script:I3Market)"] = $false } }   # I3-KEEP-OFF: 2.x dang tat thi van tat
    $newText = ConvertTo-I3Json $nj
    $chk = ConvertFrom-I3Json $newText; $b0 = if ($hasSettings) { ConvertFrom-I3Json $before } else { [ordered]@{} }
    foreach ($k in 'extraKnownMarketplaces', 'enabledPlugins') { $chk.Remove($k); $b0.Remove($k) }
    if ((Get-I3Canon $chk) -ne (Get-I3Canon $b0)) { throw 'settings moi khac settings cu ngoai 2 khoa extraKnownMarketplaces / enabledPlugins' }
    $tmp = "$Settings.i3-new"
    Write-I3Text $tmp $newText
    Copy-Item -LiteralPath $tmp -Destination (Join-Path $Stash 'settings.after.json')
    Move-Item -LiteralPath $tmp -Destination $Settings -Force
    $state.settings_after_sha = Get-I3FileSha $Settings
    $post = Get-I3Manifest $Target $Touched
    $state.after_digest = $post.Digest
    Write-I3Text (Join-Path $Stash 'manifest-after.txt') $post.Text
    Step 'done'
} catch {
    Write-Host "LOI giua chung o buoc '$($state.step)': $($_.Exception.Message)"
    Write-Host "Chay: pwsh -NoProfile -File `"$(Join-Path $PSScriptRoot 'rollback-i3.ps1')`" -Target `"$Target`" -Stash `"$Stash`" -Apply"
    Write-Host 'KET QUA: exit 3'
    exit 3
}
if ((Get-I3Manifest $Target $untouched).Digest -ne $keep.Digest) { Write-Host 'LOI: duong dan giu nguyen (.claude\skills, hooks, CLAUDE.md ...) da doi trong luc cai'; exit 3 }
if ($kind -eq $script:I3Prev -and (Get-I3Manifest $PrevTop @("v$($script:I3Prev)")).Digest -ne $prevKeep.Digest) { Write-Host "LOI: v$($script:I3Prev) da doi trong luc cai"; exit 3 }
if ($is2 -and (Get-I3Manifest $oldFull @(Get-ChildItem -LiteralPath $oldFull -Force | ForEach-Object Name)).Digest -ne $old2Keep.Digest) { Write-Host "LOI: $oldPath da doi trong luc cai"; exit 3 }
Write-Host "  settings.json sha sau: $($state.settings_after_sha.Substring(0,12)); sao luu: $Stash"
Write-Host "KET QUA: APPLY OK (router $choice). Buoc tiep: tools/install/README.md muc 5 (cap nhat plugin trong Claude Code)."
exit 0
