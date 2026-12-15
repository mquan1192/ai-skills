<#
install-i3.ps1 - cai Q Kit 3.0.x vao mot thu muc du an: may moi, hoac nang tu ai-skills 2.3.1 / 2.4.0. Huong dan: README.md.
pwsh 7. Khong mang, khong sua PATH, khong xoa file (chi copy / move vao stash).

  pwsh -NoProfile -File install-i3.ps1 -Target <goc workspace>                 # chay thu (mac dinh), khong ghi gi
  pwsh -NoProfile -File install-i3.ps1 -Target <goc workspace> -Apply          # cai
  ... -EnableL4  |  -Enable q-video,q-design:extract                           # bat goi / skill L4 (mac dinh tat)
  ... -Router auto|go|python   (mac dinh auto = chay q.exe --selftest)           -SelftestTimeoutMs 10000
  -WhatIf = chay thu. -Source <repo 3.0.x> (mac dinh: repo chua script nay). -Stash <thu muc sao luu> (mac dinh: qkit-i3-stash canh repo).

Viec lam khi -Apply (dung o loi dau tien):
  1. Kiem nguon: rename-map (dong since 3.0.0), moi goi can cai co plugin.json ten moi + ban 3.0.0, moi skill moi co SKILL.md,
     hooks.json q-core co 4 lenh router Python. Sai -> exit 2, khong ghi gi.
  2. Kiem dieu kien truoc: settings.json tro marketplace 'ai-skills' ve .claude\ai-skills\v2.3.1, co khoa <goi>@ai-skills,
     chua co 'qkit', chua co v3.0.0 / v3.0.0-alias / stash, khong co link. Khong dat -> exit 1. Da cai 3.0.0 -> exit 0, khong ghi.
  3. Sao luu: chep moi duong dan se doi vao <Stash>\before\, ghi <Stash>\manifest-before.txt (sha256 moi file) va kiem lai.
  4. Chep goi vao .claude\ai-skills\v3.0.0\<goi>-v3.0.0\ (so tung file voi nguon). Goi L4 tat: van chep va ghi vao
     marketplace.json, khong them khoa enabledPlugins. Skill L4 (q-design:extract) tat: khong chep.
  5. Chon router: chay <q-core da chep>\go\bin\q.exe --selftest co gioi han thoi gian. hooks.json KHONG doi (lenh Python qua
     run-hook.sh, run-hook.sh cho q.exe tra loi truoc va tu quay ve Python). Dat -> 'go'; khong dat / thieu / qua gio / -Router
     python -> 'python' va ghi go\bin\q.exe.off canh q.exe (tat Go; xoa file nay de bat lai). Ghi qkit-install.json.
  6. Bi danh ten cu (toi 3.1.0): .claude\ai-skills\v3.0.0-alias\ = marketplace 'ai-skills' gom goi ten cu, moi skill cu la
     skill chuyen huong sang ten moi (chi go tay). Chuyen v2.3.1 vao <Stash>\old\.
  7. settings.json: 'ai-skills' -> v3.0.0-alias; them 'qkit' -> v3.0.0; them khoa q-<goi>@qkit cho goi bat. Moi khoa khac giu.
Tu 3.0.1: -From auto|fresh|2.3.1|2.4.0 (mac dinh auto = tu nhan):
  fresh  may chua co ai-skills (khong co marketplace 'ai-skills' / khoa @ai-skills): chep moi goi cua repo (goi optional tat),
         tao / them settings.json; khong bi danh, khong chuyen gi vao stash. Rollback tra ve dung byte (settings.json chua co
         -> chuyen vao stash; thu muc do cai tao, con rong -> bo).
  2.3.1  nhu tren (v2.3.1 trong .claude\ai-skills).
  2.4.0  marketplace 'ai-skills' trong settings.json tro thu muc giai nen zip 2.4.0 (o dau cung duoc): doc marketplace.json o do,
         goi tai <thu muc>\plugins\<goi>. Thu muc cu KHONG chuyen, KHONG sua (con can de quay lai; kiem van tay truoc / sau);
         'ai-skills' -> bi danh v3.0.x-alias nhu 2.3.1. Marketplace dang ky bang CLI (khong co trong settings.json) -> exit 1.
  Ban cai = version trong plugins\q-core\.claude-plugin\plugin.json cua repo (3.0.x); rename-map doc dong since 3.0.0.
Exit: 0 xong / chay thu OK / da cai · 1 tu choi · 2 nguon sai · 3 loi giua chung (chay rollback-i3.ps1 -Apply).
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [string]$Target = '',
    [string]$Source = '',
    [ValidateSet('auto', 'fresh', '2.3.1', '2.4.0')][string]$From = 'auto',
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
    $rows = Get-I3RenameRows $Source
    $plugMap = [ordered]@{}
    foreach ($r in @($rows | Where-Object { $_.kind -eq 'plugin' })) { $plugMap[$r.old] = $r.new }
    $skillRows = @($rows | Where-Object { $_.kind -eq 'skill' -and $_.new })
    if (-not $plugMap.Count -or -not $skillRows.Count) { throw 'rename-map khong co dong plugin / skill since 3.0.0' }
    # Goi tat mac dinh = goi co "tags": ["optional"] trong marketplace.json cua repo ; khong ghi cung.
    $mpSrc = Join-Path $Source '.claude-plugin\marketplace.json'
    if (-not (Test-Path -LiteralPath $mpSrc -PathType Leaf)) { throw 'khong thay .claude-plugin\marketplace.json' }
    $smp = ConvertFrom-I3Json ([IO.File]::ReadAllText($mpSrc))
    if ($smp.name -ne $script:I3Market) { throw "repo chua doi ten 3.0: marketplace.json ten '$($smp.name)', can '$($script:I3Market)'" }
    $mpNames = @($smp.plugins | ForEach-Object { $_.name })
    $optional = @($smp.plugins | Where-Object { $_.Contains('tags') -and @($_.tags) -contains 'optional' } | ForEach-Object { $_.name })
    if ($script:I3Core -notin $mpNames) { throw "marketplace.json khong co $($script:I3Core)" }
    if ($script:I3Core -in $optional) { throw "$($script:I3Core) khong duoc co tag optional" }
    # Ban cai doc tu repo (3.0.0 / 3.0.1 ...), khong ghi cung
    $cpj = Join-Path $Source "plugins\$($script:I3Core)\.claude-plugin\plugin.json"
    if (-not (Test-Path -LiteralPath $cpj -PathType Leaf)) { throw "khong thay plugins\$($script:I3Core)\.claude-plugin\plugin.json" }
    Set-I3Version ([string](Get-Content -LiteralPath $cpj -Raw -Encoding utf8 | ConvertFrom-Json).version)
} catch { Stop-I3 2 "SOURCE: $($_.Exception.Message)" }
$V = $script:I3Version; $OV = $script:I3OldVersion
$MarketTop = Join-Path $Target $script:I3MarketRel
$NewDir = Join-Path $MarketTop "v$V"
$AliasDir = Join-Path $MarketTop "v$V-alias"
$OldDir = Join-Path $MarketTop "v$OV"
$Touched = Get-I3Touched
Write-Host "  ban cai: $V"

# ---- 2. dieu kien truoc (settings.json: fresh / 2.3.1 / 2.4.0)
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
$qkPath = Get-MarketPath $sj $script:I3Market
if ($null -ne $qkPath) {
    $st = Join-Path $NewDir $script:I3StateName
    if ((Test-SamePath $qkPath $NewDir) -and (Test-Path -LiteralPath $st)) {
        $s = Get-Content -LiteralPath $st -Raw -Encoding utf8 | ConvertFrom-Json
        Write-Host "KET QUA: DA CAI $V (router $($s.router.choice)); khong lam gi. Doi lua chon: rollback-i3.ps1 -Apply roi cai lai."
        exit 0
    }
    if (-not (Test-SamePath $qkPath $NewDir) -and (Test-Path -LiteralPath (Join-Path $qkPath $script:I3StateName))) {
        Stop-I3 1 "settings.json da co marketplace '$($script:I3Market)' ban khac ($qkPath); nang giua cac ban 3.0.x chua ho tro: rollback ban do roi cai lai"
    }
    Stop-I3 1 "settings.json da co marketplace '$($script:I3Market)' ($qkPath) nhung chua cai du; xem bang tay / rollback-i3.ps1"
}
$oldPath = Get-MarketPath $sj $script:I3OldMarket
$oldPlugins = @()
if ($sj.Contains('enabledPlugins') -and $sj.enabledPlugins -is [Collections.IDictionary]) {
    foreach ($k in $sj.enabledPlugins.Keys) { if ($k -match "^(.+)@$([regex]::Escape($script:I3OldMarket))$" -and $sj.enabledPlugins[$k] -eq $true) { $oldPlugins += $Matches[1] } }
}
# Nhan dien ban cu: fresh = khong co marketplace 'ai-skills', khong co khoa @ai-skills, khong co thu muc v2.3.1
$kind = ''
if ($null -eq $oldPath) {
    if ($oldPlugins.Count) { Stop-I3 1 "settings.json co khoa $($oldPlugins[0])@$($script:I3OldMarket) nhung khong co marketplace '$($script:I3OldMarket)' trong extraKnownMarketplaces (dang ky bang CLI?): nang bang tay theo UPGRADING.md" }
    if (Test-Path -LiteralPath $OldDir) { Stop-I3 1 "co $($script:I3MarketRel)\v$OV nhung settings.json khong tro toi; xem bang tay" }
    $kind = 'fresh'
} elseif (Test-SamePath $oldPath $OldDir) { $kind = $OV }
else {
    $omp = Join-Path $oldPath '.claude-plugin\marketplace.json'
    if (-not (Test-Path -LiteralPath $omp -PathType Leaf)) { Stop-I3 1 "marketplace '$($script:I3OldMarket)' tro '$oldPath' nhung khong thay .claude-plugin\marketplace.json o do" }
    try { $oj = ConvertFrom-I3Json ([IO.File]::ReadAllText($omp)) } catch { Stop-I3 1 "marketplace.json cua ban cu khong phai JSON hop le" }
    $ov2 = if ($oj.Contains('metadata') -and $oj.metadata.Contains('version')) { [string]$oj.metadata.version } else { '' }
    if ($oj.name -ne $script:I3OldMarket -or $ov2 -ne $script:I3Zip240) { Stop-I3 1 "marketplace '$($script:I3OldMarket)' tro '$oldPath': ten '$($oj.name)' ban '$ov2', chi nhan $OV (.claude\ai-skills\v$OV) hoac $($script:I3Zip240) (thu muc giai nen zip)" }
    $kind = $script:I3Zip240
}
if ($From -ne 'auto' -and $From -ne $kind) { Stop-I3 1 "-From $From nhung may dang o '$kind'" }
if ($kind -ne 'fresh' -and -not $oldPlugins.Count) { Stop-I3 1 "settings.json khong co khoa <goi>@$($script:I3OldMarket) nao dang bat" }
$oldPlugDir = @{}   # goi cu -> thu muc goi
foreach ($p in $oldPlugins) {
    if (-not $plugMap.Contains($p)) { Stop-I3 1 "goi '$p@$($script:I3OldMarket)' khong co trong rename-map $($script:I3RenameSince); gop bang tay" }
    if ($kind -eq $OV) { $pd = Join-Path $OldDir "$p-v$OV"; $pv = $OV }
    else {
        $e = @($oj.plugins | Where-Object { $_.name -eq $p })
        if ($e.Count -ne 1 -or -not ($e[0].source -is [string])) { Stop-I3 1 "marketplace.json $($script:I3Zip240) khong co goi '$p' (source thu muc)" }
        $pd = Get-I3Full (Join-Path $oldPath ($e[0].source -replace '/', '\')); $pv = $script:I3Zip240
    }
    $pj = Join-Path $pd '.claude-plugin\plugin.json'
    if (-not (Test-Path -LiteralPath $pj)) { Stop-I3 1 "khong thay $pd\.claude-plugin\plugin.json" }
    if ((Get-Content -LiteralPath $pj -Raw -Encoding utf8 | ConvertFrom-Json).version -ne $pv) { Stop-I3 1 "$pd\plugin.json khong phai ban $pv" }
    $oldPlugDir[$p] = $pd
}
if ($kind -eq $script:I3Zip240) {
    if (Test-Path -LiteralPath $OldDir) { Stop-I3 1 "co ca $($script:I3MarketRel)\v$OV va ban $($script:I3Zip240); xem bang tay" }
    if (Test-I3Reparse $oldPath) { Stop-I3 1 "thu muc ban $($script:I3Zip240) la link; khong xu ly" }
    $oldKeep = Get-I3Manifest $oldPath @(Get-ChildItem -LiteralPath $oldPath -Force | ForEach-Object Name)
}
foreach ($d in $NewDir, $AliasDir) { if (Test-Path -LiteralPath $d) { Stop-I3 1 "$d da co nhung settings chua tro toi (lan cai truoc dung giua chung? chay rollback-i3.ps1)" } }
if (Test-Path -LiteralPath $Stash) { Stop-I3 1 "thu muc stash da co: $Stash (lan cai truoc chua don?)" }
if ($Stash.StartsWith($Target + '\', [StringComparison]::OrdinalIgnoreCase) -and $Stash -match '\\\.claude(\\|$)') { Stop-I3 1 'stash khong duoc nam trong .claude' }
foreach ($rel in (@($Touched) + @('.claude', $script:I3MarketRel))) { if (Test-I3Reparse (Join-Path $Target $rel)) { Stop-I3 1 "$rel la link; khong xu ly" } }

# ---- goi se cai (ten moi)
$newOf = @{}; foreach ($p in $oldPlugins) { $newOf[$p] = $plugMap[$p] }
$mapped = @($oldPlugins | ForEach-Object { $plugMap[$_] })
foreach ($p in $mapped) { if ($p -notin $mpNames) { Stop-I3 2 "SOURCE: marketplace.json khong co goi $p" } }
# Cai: goi doi ten tu goi 2.3.1 dang bat, cong moi goi khong phai dich doi ten (q-core, goi optional, goi moi khac).
# q-kb / q-flow (dich doi ten cua goi 2.3.1 khong cai kieu plugin) khong chep.
# Cai moi (fresh): moi goi cua marketplace.json repo (goi optional chep nhung tat).
$install = if ($kind -eq 'fresh') { @($mpNames) } else { @($mpNames | Where-Object { $_ -notin @($plugMap.Values) -or $_ -in $mapped }) }
# Bat L4: ten hop le = goi optional + skill L4 trong goi bat.
$l4Names = @($optional + $script:I3L4Skills)
$on = @()
if ($EnableL4) { $on = $l4Names }
foreach ($e in $enReq) {
    if ($e -notin $l4Names) { Stop-I3 1 "-Enable '$e' khong phai goi / skill tat mac dinh ($($l4Names -join ', '))" }
    if ($e -notin $on) { $on += $e }
}
$enabledNew = @($install | Where-Object { $_ -notin $optional -or $_ -in $on })
$plugOff = @($install | Where-Object { $_ -notin $enabledNew })
# Skill L4 chi can loai khi nam trong goi se bat (goi tat thi ca goi da tat); khong co trong repo thi bo qua.
$skillOff = @($script:I3L4Skills | Where-Object { $_ -notin $on -and ($_ -split ':', 2)[0] -in $enabledNew -and (Test-Path -LiteralPath (Join-Path $Source "plugins\$(($_ -split ':', 2)[0])\skills\$(($_ -split ':', 2)[1])")) })
try {
    foreach ($p in $install) {
        $pd = Join-Path $Source "plugins\$p"
        if (-not (Test-Path -LiteralPath $pd -PathType Container)) {
            $old = @($plugMap.Keys | Where-Object { $plugMap[$_] -eq $p })
            if ($old.Count -and (Test-Path -LiteralPath (Join-Path $Source "plugins\$($old[0])"))) { throw "repo chua doi ten 3.0: thu muc plugins\$($old[0]) chua doi thanh plugins\$p" }
            throw "khong thay plugins\$p"
        }
        $pj = Get-Content -LiteralPath (Join-Path $pd '.claude-plugin\plugin.json') -Raw -Encoding utf8 | ConvertFrom-Json
        if ($pj.name -ne $p -or $pj.version -ne $V) { throw "plugins\$p\plugin.json: name '$($pj.name)' version '$($pj.version)', can '$p' $V" }
    }
    $aliases = @()
    foreach ($r in $skillRows) {
        $op, $os = $r.old -split ':', 2; $np, $ns = $r.new -split ':', 2
        if ($op -notin $oldPlugins) { continue }
        if ($np -ne $plugMap[$op]) { throw "rename-map: $($r.old) -> $($r.new) khong theo goi $op -> $($plugMap[$op])" }
        if (-not (Test-Path -LiteralPath (Join-Path $Source "plugins\$np\skills\$ns\SKILL.md"))) { throw "repo chua co skill moi $($r.new) (plugins\$np\skills\$ns)" }
        $aliases += [pscustomobject]@{ OldPlugin = $op; OldSkill = $os; Old = $r.old; New = $r.new }
    }
    foreach ($p in $oldPlugins) {
        foreach ($sd in @(Get-ChildItem -LiteralPath (Join-Path $oldPlugDir[$p] 'skills') -Directory -ErrorAction SilentlyContinue)) {
            if (-not @($aliases | Where-Object { $_.OldPlugin -eq $p -and $_.OldSkill -eq $sd.Name }).Count) { throw "skill $p`:$($sd.Name) cua $kind khong co dong trong rename-map $($script:I3RenameSince)" }
        }
    }
    $coreHooks = [IO.File]::ReadAllText((Join-Path $Source "plugins\$($script:I3Core)\hooks\hooks.json"))
    $hr = Get-I3HookRouter (Join-Path $Source "plugins\$($script:I3Core)\hooks\hooks.json")
    if ($hr.Py -ne $script:I3RouterEvents.Count) { throw "hooks.json q-core co $($hr.Py) lenh router Python, can $($script:I3RouterEvents.Count)" }
    $srcMan = Get-I3Manifest $Source (@($install | ForEach-Object { "plugins\$_" }) + 'shared\rename-map.json')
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
Write-Host "  ban cu: $kind$(if ($kind -eq $script:I3Zip240) { " (thu muc $oldPath, giu nguyen; van tay $($oldKeep.Digest.Substring(0,12)))" })"
if ($kind -ne 'fresh') { Write-Host "  goi $kind dang bat: $($oldPlugins -join ', ') -> $(@($oldPlugins | ForEach-Object { $plugMap[$_] }) -join ', ')" }
Write-Host "  se chep vao $($script:I3MarketRel)\v$V\: $(@($install | ForEach-Object { "$_-v$V" }) -join ', '); digest nguon $($srcMan.Digest.Substring(0,12))"
Write-Host "  bat (enabledPlugins @$($script:I3Market)): $($enabledNew -join ', ')"
Write-Host "  tat mac dinh (tag optional): goi $(if ($plugOff) { $plugOff -join ', ' } else { '-' }) (chep, khong bat); skill $(if ($skillOff) { $skillOff -join ', ' } else { '-' }) (khong chep)"
if ($kind -eq 'fresh') {
    Write-Host "  khong bi danh (may chua co ban cu)"
    Write-Host "  settings.json $(if ($hasSettings) { "sha truoc $((Get-I3BytesSha $bytes).Substring(0,12)): them" } else { 'chua co -> tao moi:' }) '$($script:I3Market)' -> v$V; $($enabledNew.Count) khoa @$($script:I3Market)"
} else {
    Write-Host "  bi danh toi $($script:I3AliasRemoveIn): marketplace '$($script:I3OldMarket)' -> $($script:I3MarketRel)\v$V-alias, $($aliases.Count) skill chuyen huong ($(@($aliases | ForEach-Object { "$($_.Old)->$($_.New)" }) -join ', '))"
    if ($kind -eq $OV) { Write-Host "  se chuyen sang stash: $($script:I3MarketRel)\v$OV" }
    Write-Host "  settings.json sha truoc $((Get-I3BytesSha $bytes).Substring(0,12)): '$($script:I3OldMarket)' -> v$V-alias; them '$($script:I3Market)' -> v$V; them $($enabledNew.Count) khoa @$($script:I3Market)"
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
    old_path = $(if ($kind -eq $script:I3Zip240) { $oldPath } else { '' }); old_keep_digest = $(if ($kind -eq $script:I3Zip240) { $oldKeep.Digest } else { '' })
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
    else {
        $sel = Invoke-I3Selftest $exe $SelftestTimeoutMs   # I3-SELFTEST (red proof: i3.RedProof.ps1 bo dong nay)
        if ($Router -eq 'go' -and -not $sel.Ok) { throw "-Router go nhung selftest khong dat ($($sel.Reason) $($sel.Line))" }
    }
    $choice = if ($sel.Ok) { 'go' } else { 'python' }
    # 3.0.1: hooks.json giu lenh Python; run-hook.sh cho q.exe tra loi truoc. 'python' -> q.exe.off canh q.exe (tat Go).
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
        aliases = @($aliases | ForEach-Object { [ordered]@{ old = $_.Old; new = $_.New; remove_in = $script:I3AliasRemoveIn } })
        source_digest = $srcMan.Digest
    }
    Write-I3Text (Join-Path $NewDir $script:I3StateName) (ConvertTo-I3Json $small)

    # 6. bi danh ten cu (khong co khi cai moi)
    if ($kind -ne 'fresh') {
    $amp = [ordered]@{
        name = $script:I3OldMarket
        owner = [ordered]@{ name = 'mquan1192'; url = 'https://github.com/mquan1192' }
        metadata = [ordered]@{ description = "Bi danh ten cu cua Q Kit $V (giu toi $($script:I3AliasRemoveIn)): moi skill chi chuyen sang ten moi. Sinh boi install-i3.ps1."; version = $V }
        plugins = @(foreach ($p in $oldPlugins) { [ordered]@{ name = $p; source = "./$p"; description = "Bi danh: $p -> $($plugMap[$p]) (giu toi $($script:I3AliasRemoveIn)). | Alias of $($plugMap[$p]), kept until $($script:I3AliasRemoveIn)."; version = $V } })
    }
    Write-I3Text (Join-Path $AliasDir '.claude-plugin\marketplace.json') (ConvertTo-I3Json $amp)
    foreach ($p in $oldPlugins) {
        $pj = [ordered]@{ name = $p; version = $V; description = "Bi danh ten cu: dung /$($plugMap[$p]):... Giu toi Q Kit $($script:I3AliasRemoveIn). | Old-name alias of $($plugMap[$p]); kept until Q Kit $($script:I3AliasRemoveIn)."; license = 'Apache-2.0' }
        Write-I3Text (Join-Path $AliasDir "$p\.claude-plugin\plugin.json") (ConvertTo-I3Json $pj)
        foreach ($a in @($aliases | Where-Object { $_.OldPlugin -eq $p })) {
            Write-I3Text (Join-Path $AliasDir "$p\skills\$($a.OldSkill)\SKILL.md") (New-I3AliasSkill $a.OldSkill $a.Old $a.New)
        }
    }
    }
    # 2.3.1: chuyen v2.3.1 vao stash. 2.4.0: thu muc giai nen giu nguyen (con can de quay lai).
    if ($kind -eq $OV) { Move-Item -LiteralPath $OldDir -Destination (New-Item -ItemType Directory -Path (Join-Path $Stash "old\$($script:I3MarketRel)") -Force).FullName }
    Step 'alias'

    # 7. settings.json
    $nj = if ($hasSettings) { ConvertFrom-I3Json $before } else { [ordered]@{} }
    foreach ($k in 'extraKnownMarketplaces', 'enabledPlugins') { if (-not $nj.Contains($k) -or $null -eq $nj[$k]) { $nj[$k] = [ordered]@{} } }
    if ($kind -ne 'fresh') { $nj.extraKnownMarketplaces[$script:I3OldMarket].source.path = $AliasDir }
    $nj.extraKnownMarketplaces[$script:I3Market] = [ordered]@{ source = [ordered]@{ source = 'directory'; path = $NewDir } }
    foreach ($p in $enabledNew) { $nj.enabledPlugins["$p@$($script:I3Market)"] = $true }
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
if ($kind -eq $script:I3Zip240 -and (Get-I3Manifest $oldPath @(Get-ChildItem -LiteralPath $oldPath -Force | ForEach-Object Name)).Digest -ne $oldKeep.Digest) { Write-Host "LOI: thu muc ban $($script:I3Zip240) ($oldPath) da doi trong luc cai"; exit 3 }
Write-Host "  settings.json sha sau: $($state.settings_after_sha.Substring(0,12)); sao luu: $Stash"
Write-Host "KET QUA: APPLY OK (router $choice). Buoc tiep: README-i3.md muc 3 (cap nhat plugin trong Claude Code)."
exit 0
