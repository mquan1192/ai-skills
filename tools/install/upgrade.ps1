#requires -Version 7.0
<#
upgrade.ps1 - nang Q Kit (hoac ai-skills 2.x) trong MOT du an len ban cua repo nay. Tu nhan ban va kieu cai, goi dung script co san.
Huong dan cho nguoi dung va cho Claude: UPGRADE-WITH-CLAUDE.md (goc repo). Mac dinh chay thu; chi -Apply moi ghi.

  pwsh -NoProfile -File tools\install\upgrade.ps1 -Target <goc du an>                 chay thu: chi doc, in viec se lam
  pwsh -NoProfile -File tools\install\upgrade.ps1 -Target <goc du an> -Apply          sao luu, roi nang
  pwsh -NoProfile -File tools\install\upgrade.ps1 -Target <goc du an> -Rollback [-Apply]   tra lai (khong co -Apply: chay thu)
  -Fresh      du an chua co Q Kit: cai moi (install-i3.ps1 -From fresh). Khong co -Fresh thi script dung, khong cai.
  -Source     repo Q Kit ban moi (mac dinh: repo chua script nay)
  -Stash      noi sao luu cua script nay (mac dinh: qkit-upgrade-stash canh repo; nam ngoai du an). Moi lan nang can mot -Stash chua co.
  -ConfigDir  thu muc cau hinh Claude Code, cho kieu `claude plugin` (mac dinh: $env:CLAUDE_CONFIG_DIR, roi ~\.claude)
  -Python     lenh Python 3.10+ cho kieu chep thu muc (mac dinh: tim python, python3, py -3)
  -ScriptDir  thu muc chua install-i3.ps1, rollback-i3.ps1, install-cli.ps1 (mac dinh: thu muc cua script nay; de thu bang ban gia)

Kieu cai tu nhan (mot du an co the co nhieu kieu; lam lan luot: script, chep thu muc, lenh claude plugin):
  script           settings.json co marketplace 'qkit' / 'ai-skills' tro vao thu muc trong du an (.claude\ai-skills\v<ban>)
                   -> install-i3.ps1 (nhan 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1)
  chep thu muc     ban ghi cai dat .qkb / .workflow / .design\install-record.json -> plugins\<goi>\setup\install.py (nhan 2.1.0 tro len)
  claude plugin    installed_plugins.json (ConfigDir) co goi @qkit / @ai-skills cua nguoi dung hoac cua du an nay, hoac settings.json
                   co khoa goi ma khong co marketplace tro thu muc -> install-cli.ps1
Nhan: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1. Tu choi (exit 1, chua ghi gi): ban 1, 2.0.x, 3.0.0, ban la, ban moi hon repo,
ban khong doc duoc. Da la ban cua repo thi khong lam gi.

Cach lam: 1. kiem nguon va nhan ban; 2. chay thu tung script (loi o dau thi dung, chua ghi gi); 3. voi -Apply: ghi lai
<Stash>\upgrade-state.json, roi chay that tung script; loi giua chung thi dung o do va in lenh rollback.
Ma thoat: 0 xong / chay thu OK / khong co gi de lam · 1 dieu kien khong dat, chua ghi gi · 3 loi giua chung (chay lenh rollback in ra).
Dong cuoi luon la 'KET QUA: ...'. Thong bao tieng Viet khong dau.
#>
[CmdletBinding()]
param(
    [string]$Target = '',
    [switch]$Apply,
    [switch]$Rollback,
    [switch]$Fresh,
    [string]$Source = '',
    [string]$Stash = '',
    [string]$ConfigDir = '',
    [string]$Python = '',
    [string]$ScriptDir = ''
)
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$Market = 'qkit'; $OldMarket = 'ai-skills'
$script:CfgGiven = [bool]$ConfigDir     # nguoi dung tu truyen -ConfigDir: lenh rollback in ra phai mang no
$Supported = @('2.1.0', '2.2.0', '2.2.1', '2.3.0', '2.3.1', '2.4.0', '3.0.1')
$ScriptSupported = @('2.1.0', '2.2.0', '2.2.1', '2.3.0', '2.3.1', '2.4.0', '3.0.1')
$FolderPlugins = @(
    [pscustomobject]@{ State = '.qkb'; Plugin = 'q-kb' }
    [pscustomobject]@{ State = '.workflow'; Plugin = 'q-flow' }
    [pscustomobject]@{ State = '.design'; Plugin = 'q-design' }
)
$ThreeZero = '3.0.1'
$Hint = "len $ThreeZero truoc bang bo cai cua ban $ThreeZero (UPGRADING.md), roi chay lai"

function Stop-Up([int]$Code, [string[]]$Lines) {
    Write-Host "DUNG: $($Lines[0])"
    foreach ($l in @($Lines | Select-Object -Skip 1)) { Write-Host "  $l" }
    Write-Host "KET QUA: exit $Code (khong ghi gi)"
    exit $Code
}
function Get-CfgArg { if ($script:CfgGiven) { return " -ConfigDir `"$ConfigDir`"" }; return '' }
function Hide-Token([string]$s) { $s -replace '(://)[^/@\s]+@', '$1***@' }
function Get-Full([string]$Path) { [IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath).TrimEnd('\', '/') }
function Test-Same([string]$A, [string]$B) { (Get-Full $A) -ieq (Get-Full $B) }
function Read-JsonFile([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    $bytes = [IO.File]::ReadAllBytes($Path)
    $text = [Text.UTF8Encoding]::new($false).GetString($bytes).TrimStart([char]0xFEFF)
    try { $v = $text | ConvertFrom-Json -AsHashtable -Depth 100 } catch { Stop-Up 1 "khong doc duoc JSON: $Path" }
    if ($v -isnot [Collections.IDictionary]) { Stop-Up 1 "khong phai mot doi tuong JSON: $Path" }
    return $v
}
function Get-Val($Map, [string]$Key) { if ($Map -is [Collections.IDictionary] -and $Map.Contains($Key)) { return $Map[$Key] }; return $null }
function Get-Sub($Map, [string]$Key) { $v = Get-Val $Map $Key; if ($v -is [Collections.IDictionary]) { return $v }; return @{} }
function Test-Semver([string]$V) { $V -match '^\d+\.\d+\.\d+$' }

if (-not $Target) { Stop-Up 1 'can -Target <goc du an> (khong co mac dinh)' }
if (-not (Test-Path -LiteralPath $Target -PathType Container)) { Stop-Up 1 "khong thay thu muc $Target" }
$Target = (Resolve-Path -LiteralPath $Target).Path.TrimEnd('\')
if (-not $ScriptDir) { $ScriptDir = $PSScriptRoot }
$ScriptDir = Get-Full $ScriptDir
if (-not $Source) { $Source = Split-Path -Parent (Split-Path -Parent $PSScriptRoot) }
$Source = Get-Full $Source
if (-not $Stash) { $Stash = Join-Path (Split-Path -Parent $Source) 'qkit-upgrade-stash' }
$Stash = Get-Full $Stash
if (-not $ConfigDir) { $ConfigDir = if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $HOME '.claude' } }
$ConfigDir = Get-Full $ConfigDir
$stateFile = Join-Path $Stash 'upgrade-state.json'
$pwsh = [Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
$mode = if ($Rollback) { if ($Apply) { 'ROLLBACK APPLY' } else { 'ROLLBACK DRYRUN' } } elseif ($Apply) { 'APPLY' } else { 'DRYRUN' }
Write-Host "upgrade ($mode) du an: $Target"
Write-Host "  nguon: $Source"
if ($Stash.StartsWith($Target + '\', [StringComparison]::OrdinalIgnoreCase)) { Stop-Up 1 '-Stash khong duoc nam trong du an' }
$gd = $Stash; $inGit = $false
while ($gd) { if (Test-Path -LiteralPath (Join-Path $gd '.git')) { $inGit = $true; break }; $par = Split-Path -Parent $gd; if (-not $par -or $par -eq $gd) { break }; $gd = $par }
if ($inGit) { Write-Host "CANH BAO: thu muc sao luu $Stash nam trong mot kho git ($gd): ban sao settings.json co the chua khoa / token; dung -Stash ngoai kho git, khong commit, khong day len" }

# ---- chay mot script con, in ket qua, tra ma thoat
function Invoke-Pwsh([string]$Script, [string[]]$Arguments) {
    if (-not (Test-Path -LiteralPath $Script -PathType Leaf)) { Stop-Up 1 "khong thay script: $Script" }
    $argList = @('-NoProfile', '-File', $Script) + $Arguments
    Write-Host "  > pwsh $(Split-Path -Leaf $Script) $($Arguments -join ' ')"
    & $pwsh @argList 2>&1 | ForEach-Object { Write-Host ("    " + (Hide-Token ([string]$_))) }
    return $LASTEXITCODE
}
function Get-PythonCommand {
    if ($Python) { return @($Python) }
    foreach ($n in 'python', 'python3') { if (Get-Command $n -CommandType Application -ErrorAction SilentlyContinue) { return @($n) } }
    if (Get-Command py -CommandType Application -ErrorAction SilentlyContinue) { return @('py', '-3') }
    return $null
}
function Invoke-Py([string[]]$Cmd, [string[]]$Arguments, [switch]$Quiet) {
    $exe = $Cmd[0]; $pre = @($Cmd | Select-Object -Skip 1)
    if (-not $Quiet) { Write-Host "  > $($Cmd -join ' ') $($Arguments -join ' ')" }
    $out = & $exe @pre @Arguments 2>&1 | ForEach-Object { [string]$_ }
    $code = $LASTEXITCODE
    if (-not $Quiet) { foreach ($l in $out) { Write-Host ("    " + (Hide-Token $l)) } }
    return [pscustomobject]@{ Code = $code; Lines = @($out) }
}

function Write-Hints([string[]]$Lines, [string]$Title) {
    if (-not $Lines.Count) { return }
    Write-Host $Title
    Write-Host "  (chay trong thu muc du an: $Target)"
    foreach ($l in $Lines) { Write-Host "    $l" }
}

# ---- -Rollback: tra lai tung buoc theo thu tu nguoc
if ($Rollback) {
    $state = Read-JsonFile $stateFile
    if (-not $state) { Stop-Up 1 "khong co ban ghi lan nang truoc: $stateFile (dung dung -Stash da dung khi nang)" }
    if (-not (Test-Same ([string](Get-Val $state 'target')) $Target)) { Stop-Up 1 "ban ghi o $stateFile la cua du an khac: $(Get-Val $state 'target')" }
    $steps = @(Get-Val $state 'steps')
    if (-not $steps.Count) { Stop-Up 1 "ban ghi $stateFile khong co buoc nao" }
    $py = Get-PythonCommand
    $failed = $null
    foreach ($s in @($steps | Sort-Object { [int]$_.n } -Descending)) {
        $kind = [string]$s.kind
        Write-Host "[rollback] $kind $($s.what)"
        if (-not $s.written) { Write-Host '  buoc nay chua ghi gi, bo qua'; continue }
        if ($kind -eq 'script') {
            $a = @('-Target', $Target, '-Stash', (Join-Path $Stash 'i3')); if ($Apply) { $a += '-Apply' }
            $code = Invoke-Pwsh (Join-Path $ScriptDir 'rollback-i3.ps1') $a
        } elseif ($kind -eq 'cli') {
            $cs = Read-JsonFile (Join-Path $Stash 'cli\stash.json')
            if ($cs -and (Get-Val $cs 'rolled_back')) { Write-Host '  buoc cli da tra lai (install-cli.ps1 -Rollback da chay), bo qua'; continue }
            $a = @('-Rollback', '-Stash', (Join-Path $Stash 'cli'), '-ConfigDir', $ConfigDir); if ($Apply) { $a += '-Apply' }
            $code = Invoke-Pwsh (Join-Path $ScriptDir 'install-cli.ps1') $a
        } elseif ($kind -eq 'folder') {
            $inst = Join-Path $Source "plugins\$($s.plugin)\setup\install.py"
            if (-not $s.stamp) { Write-Host '  khong co moc sao luu (buoc chua ghi gi), bo qua'; continue }
            if (-not $py) { $failed = 'khong thay Python (python, python3, py -3)'; break }
            if ($Apply) { $code = (Invoke-Py $py @($inst, '--target', $Target, '--rollback', [string]$s.stamp)).Code }
            else { Write-Host "  se chay: $($py -join ' ') $inst --target $Target --rollback $($s.stamp)"; $code = 0 }
        } else { $failed = "buoc la: $kind"; break }
        if ($code -ne 0) { $failed = "$kind (exit $code)"; break }
    }
    if ($failed) { Write-Host "KET QUA: exit 3 - rollback dung o: $failed. Doc thong bao tren, roi chay lai tung lenh bang tay."; exit 3 }
    if (-not $Apply) { Write-Host 'KET QUA: DRYRUN OK (chua ghi gi; them -Apply de tra lai)'; exit 0 }
    $state['rolled_back'] = $true; [IO.File]::WriteAllText($stateFile, ($state | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    $rh = @(Get-Val (Get-Sub $state 'hints') 'rollback' | Where-Object { $_ })
    Write-Hints $rh 'Goi claude plugin cua kieu script: chay cac lenh nay truoc de tro lai thu muc cu (muc 5 README), roi dong va mo lai Claude Code:'
    Write-Host 'KET QUA: ROLLBACK OK. Mo lai Claude Code.'
    exit 0
}

# ---- 1. nguon
try {
    $mpf = Join-Path $Source '.claude-plugin\marketplace.json'
    if (-not (Test-Path -LiteralPath $mpf -PathType Leaf)) { throw 'khong thay .claude-plugin\marketplace.json' }
    $mp = [IO.File]::ReadAllText($mpf) | ConvertFrom-Json -AsHashtable -Depth 100
    if ($mp.name -ne $Market) { throw "repo khong phai Q Kit: marketplace.json ten '$($mp.name)', can '$Market'" }
    $cpj = Join-Path $Source 'plugins\q-core\.claude-plugin\plugin.json'
    if (-not (Test-Path -LiteralPath $cpj -PathType Leaf)) { throw 'khong thay plugins\q-core\.claude-plugin\plugin.json' }
    $RepoVersion = [string]([IO.File]::ReadAllText($cpj) | ConvertFrom-Json).version
    if (-not (Test-Semver $RepoVersion)) { throw "ban cua repo khong doc duoc: '$RepoVersion'" }
} catch { Stop-Up 1 "nguon sai: $($_.Exception.Message)" }
Write-Host "  ban cua repo: $RepoVersion"

# ---- 2d. lan nang truoc o -Stash hong giua chung (chua completed, chua rolled_back): khong coi la da xong
$prev = Read-JsonFile $stateFile
$prevCli = Read-JsonFile (Join-Path $Stash 'cli\stash.json')
if (($prev -or $prevCli) -and -not $Rollback) {
    $open = $false
    foreach ($o in $prev, $prevCli) { if ($o) { $pc = Get-Val $o 'completed'; if (($null -ne $pc -and -not $pc) -and -not (Get-Val $o 'rolled_back')) { $open = $true } } }
    if ($open) {
        $tg = [string](Get-Val $prev 'target'); if (-not $tg) { $tg = $Target }     # stash mac dinh dung chung nhieu du an: lenh tra lai dung du an cua lan nang do
        Stop-Up 1 @("lan nang truoc o -Stash $Stash chua xong (loi giua chung) va chua tra lai; khong ghi gi them", "tra lai truoc: pwsh -NoProfile -File `"$PSCommandPath`" -Target `"$tg`" -Stash `"$Stash`" -Source `"$Source`"$(Get-CfgArg) -Rollback -Apply")
    }
}

# ---- 2. nhan ban va kieu cai
function Get-DirVersion([string]$Dir) {
    # thu muc cai bang script: qkit-install.json (3.0.1) hoac marketplace.json (2.x)
    $st = Read-JsonFile (Join-Path $Dir 'qkit-install.json')
    if ($st -and (Get-Val $st 'version')) { return [string](Get-Val $st 'version') }
    $m = Read-JsonFile (Join-Path $Dir '.claude-plugin\marketplace.json')
    if ($m) { $v = Get-Val (Get-Sub $m 'metadata') 'version'; if ($v) { return [string]$v } }
    return ''
}
$found = [Collections.Generic.List[object]]::new()
$settingsFile = Join-Path $Target '.claude\settings.json'
$sj = Read-JsonFile $settingsFile
if (-not $sj) { $sj = @{} }

# 2a. script: marketplace tro vao thu muc
$pathMarkets = @{}
$mk = Get-Sub $sj 'extraKnownMarketplaces'
foreach ($name in $Market, $OldMarket) {
    $p = [string](Get-Val (Get-Sub (Get-Sub $mk $name) 'source') 'path')
    if (-not $p) { continue }
    $dir = if ([IO.Path]::IsPathRooted($p)) { $p } else { Join-Path $Target $p }
    $dir = Get-Full ($dir.Replace('/', '\'))
    $pathMarkets[$name] = $dir
}
if ($pathMarkets.Count) {
    $use = if ($pathMarkets.ContainsKey($Market)) { $Market } else { $OldMarket }
    $dir = $pathMarkets[$use]
    $v = if (Test-Path -LiteralPath $dir -PathType Container) { Get-DirVersion $dir } else { '' }
    $found.Add([pscustomobject]@{ Kind = 'script'; Version = $v; What = "marketplace '$use' -> $dir"; Plugin = '' })
}
# 2b. chep thu muc
foreach ($fp in $FolderPlugins) {
    $rec = Read-JsonFile (Join-Path $Target "$($fp.State)\install-record.json")
    if ($rec) { $found.Add([pscustomobject]@{ Kind = 'folder'; Version = [string](Get-Val $rec 'version'); What = "$($fp.State)\install-record.json ($($fp.Plugin))"; Plugin = $fp.Plugin }) }
}
# 2c. claude plugin
# Goi CLI ma marketplace tro vao <Target>\.claude\(ai-skills|qkit)\v... la goi cua kieu SCRIPT (README muc 5: nguoi dung tu chay
# `marketplace add <thu muc script> --scope project` + `plugin install`): khong them buoc cli (install-cli.ps1 se tu choi); in lenh muc 5 sau khi nang.
$scriptDirPat = '[\\/]\.claude[\\/](ai-skills|qkit)[\\/]v\d'
$known = Read-JsonFile (Join-Path $ConfigDir 'plugins\known_marketplaces.json')
if (-not $known) { $known = @{} }
function Get-MarketDir([string]$M, [string]$Scope) {
    # known_marketplaces.json vale cho ca may va khoa theo TEN: voi nhieu du an cung kieu script no chi tro vao du an them sau cung.
    # Goi pham vi project / local cua du an nay: lay thu muc tu settings.json cua CHINH du an truoc; pham vi user: known_marketplaces truoc.
    if ($Scope -in 'project', 'local' -and $pathMarkets.ContainsKey($M)) { return $pathMarkets[$M] }
    $p = [string](Get-Val (Get-Sub (Get-Sub $known $M) 'source') 'path')
    if ($p) { return (Get-Full $p.Replace('/', '\')) }
    if ($pathMarkets.ContainsKey($M)) { return $pathMarkets[$M] }
    return ''
}
$cliVersions = [Collections.Generic.List[string]]::new(); $cliWhat = @()
$scriptOwned = [Collections.Generic.List[object]]::new(); $foreignOwned = @()
$ip = Read-JsonFile (Join-Path $ConfigDir 'plugins\installed_plugins.json')
if ($ip) {
    $plugins = Get-Sub $ip 'plugins'
    foreach ($id in @($plugins.Keys)) {
        $mkt = ([string]$id -split '@')[-1]
        if ($mkt -notin $Market, $OldMarket) { continue }
        foreach ($e in @($plugins[$id])) {
            $scope = [string](Get-Val $e 'scope'); $proj = [string](Get-Val $e 'projectPath')
            if (-not ($scope -eq 'user' -or ($proj -and (Test-Same $proj $Target)))) { continue }
            $mdir = Get-MarketDir $mkt $scope
            if ($mdir -match $scriptDirPat) {
                if ($mdir.StartsWith($Target + '\', [StringComparison]::OrdinalIgnoreCase)) { $scriptOwned.Add([pscustomobject]@{ Id = [string]$id; Scope = $scope; Version = [string](Get-Val $e 'version') }) }
                else { $foreignOwned += "$id ($scope) -> $mdir" }
                continue
            }
            $cliVersions.Add([string](Get-Val $e 'version')); $cliWhat += "$id ($scope)"
        }
    }
}
if ($foreignOwned.Count) {
    $mine = if ($pathMarkets.Count) { $pathMarkets[$(if ($pathMarkets.ContainsKey($Market)) { $Market } else { $OldMarket })] } else { '<thu muc script cua du an nay>' }
    Stop-Up 1 (@('co goi claude plugin cua marketplace tro vao thu muc script cua du an khac (known_marketplaces.json la chung cho ca may, khoa theo ten); khong doan, khong ghi gi:') + $foreignOwned +
        "de tiep tuc: trong du an nay chay  claude plugin marketplace add '$mine' --scope project  roi chay lai upgrade.ps1")
}
$enabled = Get-Sub $sj 'enabledPlugins'
$keyOnly = @($enabled.Keys | Where-Object { $mkt = ([string]$_ -split '@')[-1]; $mkt -in $Market, $OldMarket -and -not $pathMarkets.ContainsKey($mkt) })
if ($cliVersions.Count -or $keyOnly.Count) {
    $vs = @($cliVersions | Where-Object { $_ } | Sort-Object -Unique)
    $what = if ($cliWhat.Count) { $cliWhat -join ', ' } else { "settings.json: $($keyOnly -join ', ')" }
    if ($vs.Count -le 1) { $found.Add([pscustomobject]@{ Kind = 'cli'; Version = $(if ($vs.Count) { $vs[0] } else { '' }); What = $what; Plugin = '' }) }
    else { $found.Add([pscustomobject]@{ Kind = 'cli'; Version = ($vs -join ' / '); What = $what; Plugin = '' }) }
}
# dau vet cu khong co kieu nao nhan ra
$traces = @(@('.claude\ai-skills', '.claude\qkit', '.webdesign') | Where-Object { Test-Path -LiteralPath (Join-Path $Target $_) })

Write-Host '  nhan duoc:'
if (-not $found.Count) { Write-Host '    (khong co kieu cai nao)' }
foreach ($d in $found) { Write-Host "    $($d.Kind): ban '$($d.Version)'  [$($d.What)]" }

if (-not $found.Count) {
    if ($traces.Count -and -not $Fresh) { Stop-Up 1 @("co dau vet Q Kit / ai-skills ($($traces -join ', ')) nhung khong nhan ra ban hay kieu cai", "khong ghi gi; xem ban cai that cua du an roi $Hint") }
    if (-not $Fresh) { Stop-Up 1 @('khong thay Q Kit trong du an nay (khong co settings.json tro thu muc, ban ghi cai dat .qkb / .workflow / .design, hay goi claude plugin)', 'cai moi: them -Fresh (chay install-i3.ps1 -From fresh)') }
}
if ($found.Count -and $Fresh) { Stop-Up 1 '-Fresh chi dung khi du an chua co Q Kit; da nhan duoc kieu cai o tren' }

# ---- 3. kiem ban
$todo = @(); $current = @(); $refuse = @()
foreach ($d in $found) {
    $v = $d.Version
    if (-not (Test-Semver $v)) { $refuse += "$($d.Kind): khong doc duoc ban ('$v') o $($d.What)"; continue }
    $vv = [version]$v; $rv = [version]$RepoVersion
    if ($vv -eq $rv) { $current += $d }
    elseif ($vv -gt $rv) { $refuse += "$($d.Kind): ban $v moi hon repo ($RepoVersion)" }
    elseif ($v -notin $Supported) { $refuse += "$($d.Kind): ban $v khong nang thang duoc (nhan: $($Supported -join ', ')); $Hint" }
    elseif ($d.Kind -eq 'script' -and $v -notin $ScriptSupported) { $refuse += "script: ban $v cai bang script khong nang thang duoc (nhan: $($ScriptSupported -join ', ')); $Hint" }
    else { $todo += $d }
}
if ($refuse.Count) { Stop-Up 1 (@("khong nang duoc: $($refuse[0])") + @($refuse | Select-Object -Skip 1)) }
if (-not $Fresh -and -not $todo.Count) {
    Write-Host "KET QUA: DA O BAN $RepoVersion, khong co gi de lam"
    exit 0
}

# ---- 4. ke hoach: script -> chep thu muc -> claude plugin
function New-Plan {
    $plan = @(); $n = 0
    $src = @('-Source', $Source)
    if ($Fresh) {
        $n++; $plan += [pscustomobject]@{ n = $n; kind = 'script'; plugin = ''; what = 'cai moi (install-i3 -From fresh)'; version = ''; I3From = 'fresh' }
        return $plan
    }
    foreach ($d in @($todo | Where-Object Kind -eq 'script')) { $n++; $plan += [pscustomobject]@{ n = $n; kind = 'script'; plugin = ''; what = $d.What; version = $d.Version; I3From = $d.Version } }
    foreach ($d in @($todo | Where-Object Kind -eq 'folder')) { $n++; $plan += [pscustomobject]@{ n = $n; kind = 'folder'; plugin = $d.Plugin; what = $d.What; version = $d.Version; I3From = '' } }
    foreach ($d in @($todo | Where-Object Kind -eq 'cli')) { $n++; $plan += [pscustomobject]@{ n = $n; kind = 'cli'; plugin = ''; what = $d.What; version = $d.Version; I3From = '' } }
    return $plan
}
$plan = @(New-Plan)
# lenh muc 5 README cho goi CLI cua kieu script: nguoi dung tu chay (Claude Code phai doc lai thu muc moi)
$NewNames = @{ 'kb' = 'q-kb'; 'flow' = 'q-flow'; 'writing-style' = 'q-write'; 'design' = 'q-design'; 'review' = 'q-review'; 'code' = 'q-code' }
function Get-NewPkg([string]$Id) { $n = ($Id -split '@')[0]; if ($NewNames.ContainsKey($n)) { $n = $NewNames[$n] }; return $n }
$hints = [ordered]@{ apply = @(); rollback = @() }
$userEnabled = Get-Sub (Read-JsonFile (Join-Path $ConfigDir 'settings.json')) 'enabledPlugins'
if (@($plan | Where-Object kind -eq 'script').Count -and -not $Fresh) {
    $sc = @($plan | Where-Object kind -eq 'script' | Select-Object -First 1)
    $newDir = Join-Path $Target ".claude\$Market\v$RepoVersion"
    $oldDir = if ($pathMarkets.Count) { $pathMarkets[$(if ($pathMarkets.ContainsKey($Market)) { $Market } else { $OldMarket })] } else { '' }
    $oldMkt = if ($pathMarkets.ContainsKey($Market)) { $Market } else { $OldMarket }
    $a = @("claude plugin marketplace add '$newDir' --scope project")
    $r = @(); if ($oldDir) { $r += "claude plugin marketplace add '$oldDir' --scope project" }
    $from2 = $false
    $pkgs = [Collections.Generic.List[object]]::new()
    foreach ($o in $scriptOwned) { $pkgs.Add($o) }
    $sver = [string](@($plan | Where-Object kind -eq 'script')[0].version)
    if ($sver -like '2.*') { $from2 = $true }          # tinh truoc khi bo qua khoa false: van can lenh cai q-core
    foreach ($k in @($enabled.Keys)) {
        if (([string]$k -split '@')[-1] -notin $Market, $OldMarket) { continue }
        if ($scriptOwned | Where-Object { (Get-NewPkg $_.Id) -eq (Get-NewPkg ([string]$k)) }) { continue }
        if ($enabled[$k] -eq $false) { continue }      # tat va chua cai bang CLI: `plugin install` se bat no len, nen khong in
        $pkgs.Add([pscustomobject]@{ Id = [string]$k; Scope = 'project'; Version = '2.0.0'; EnabledOnly = $true })   # chua cai bang CLI: install (update se loi 'not installed')
    }
    foreach ($o in $pkgs) {
        $verb = if ($o.Version -like '2.*') { 'install' } else { 'update' }
        if ($o.Version -like '2.*' -and -not ($o.PSObject.Properties['EnabledOnly'] -and $o.EnabledOnly)) { $from2 = $true }
        if ($o.PSObject.Properties['EnabledOnly'] -and $o.EnabledOnly -and $sver -like '2.*') { $from2 = $true }
        $a += "claude plugin $verb $(Get-NewPkg $o.Id)@$Market --scope $($o.Scope)"
        if ($verb -eq 'install' -and -not ($o.PSObject.Properties['EnabledOnly'] -and $o.EnabledOnly)) {
            $src = if ($o.Scope -eq 'user') { $userEnabled } else { $enabled }
            if ($src -is [Collections.IDictionary] -and $src.Contains($o.Id) -and $src[$o.Id] -eq $false) { $a += "claude plugin disable $(Get-NewPkg $o.Id)@$Market --scope $($o.Scope)" }
        }
        if (-not ($o.PSObject.Properties['EnabledOnly'] -and $o.EnabledOnly)) { $r += "claude plugin update $($o.Id) --scope $($o.Scope)" }
    }
    if ($from2 -and -not ($pkgs | Where-Object { (Get-NewPkg $_.Id) -eq 'q-core' })) { $a += "claude plugin install q-core@$Market --scope project" }
    $hints.apply = @($a | Select-Object -Unique); $hints.rollback = @($r | Select-Object -Unique)
}
$py = $null
if (@($plan | Where-Object kind -eq 'folder').Count) {
    $py = Get-PythonCommand
    if (-not $py) { Stop-Up 1 'kieu chep thu muc can Python 3.10+ (python, python3 hoac py -3); them -Python <lenh>' }
    foreach ($s in @($plan | Where-Object kind -eq 'folder')) {
        if (-not (Test-Path -LiteralPath (Join-Path $Source "plugins\$($s.plugin)\setup\install.py") -PathType Leaf)) { Stop-Up 1 "repo khong co plugins\$($s.plugin)\setup\install.py" }
    }
}
if ($Apply -and (Test-Path -LiteralPath $stateFile)) { Stop-Up 1 "stash da co: $Stash (lan nang truoc?). Tra lai bang -Rollback -Apply, hoac dung -Stash khac" }

function Get-StepCommand($s, [bool]$Write) {
    # tra ve {Run: scriptblock-free description}: kind + tham so
    switch ($s.kind) {
        'script' {
            $a = @('-Target', $Target, '-Source', $Source, '-Stash', (Join-Path $Stash 'i3'), '-From', $s.I3From)
            if ($Write) { $a += '-Apply' }
            return [pscustomobject]@{ Script = (Join-Path $ScriptDir 'install-i3.ps1'); Args = $a }
        }
        'cli' {
            $a = @('-Source', $Source, '-Stash', (Join-Path $Stash 'cli'), '-ConfigDir', $ConfigDir)
            if ($Write) { $a += '-Apply' }
            return [pscustomobject]@{ Script = (Join-Path $ScriptDir 'install-cli.ps1'); Args = $a }
        }
        default {
            $a = @((Join-Path $Source "plugins\$($s.plugin)\setup\install.py"), '--target', $Target)
            if ($Write) { $a += '--apply' }
            return [pscustomobject]@{ Script = ''; Args = $a }
        }
    }
}
function Invoke-Step($s, [bool]$Write) {
    $c = Get-StepCommand $s $Write
    if ($s.kind -eq 'folder') { return (Invoke-Py $py $c.Args).Code }
    $code = Invoke-Pwsh $c.Script $c.Args
    return $code
}
$script:Completed = $false
function Save-State($steps) {
    New-Item -ItemType Directory -Force -Path $Stash | Out-Null
    $obj = [ordered]@{ schema = 1; target = $Target; source = $Source; repo_version = $RepoVersion; at = (Get-Date).ToString('s'); completed = [bool]$script:Completed; rolled_back = $false; steps = @($steps); hints = $hints }
    [IO.File]::WriteAllText($stateFile, ($obj | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
}

# ---- 5. chay thu tung buoc (khong ghi gi)
Write-Host "ke hoach: $(@($plan).Count) buoc"
foreach ($s in $plan) { Write-Host "  buoc $($s.n): $($s.kind) $($s.what)" }
foreach ($s in $plan) {
    Write-Host "[chay thu $($s.n)/$(@($plan).Count)] $($s.kind) $($s.plugin)"
    $code = Invoke-Step $s $false
    if ($code -ne 0) { Stop-Up 1 "chay thu buoc $($s.n) ($($s.kind) $($s.plugin)) thoat $code; xem thong bao tren" }
}
if (-not $Apply) {
    Write-Hints @($hints.apply) 'Sau -Apply, goi claude plugin cua kieu script can lenh muc 5 (tools\install\README.md); script se in lai:'
    Write-Host "KET QUA: DRYRUN OK ($(@($plan).Count) buoc, nang len $RepoVersion). Dong Claude Code, doc lai ke hoach, roi them -Apply."
    exit 0
}

# ---- 6. ghi that
$steps = @($plan | ForEach-Object { [ordered]@{ n = $_.n; kind = $_.kind; plugin = $_.plugin; what = $_.what; version = $_.version; written = $false; stamp = '' } })
Save-State $steps
$done = 0
foreach ($i in 0..(@($plan).Count - 1)) {
    $s = $plan[$i]
    Write-Host "[ghi $($s.n)/$(@($plan).Count)] $($s.kind) $($s.plugin)"
    $before = @()
    if ($s.kind -eq 'folder') {
        $inst = (Get-StepCommand $s $true).Args[0]
        $before = @((Invoke-Py $py @($inst, '--target', $Target, '--list-backups') -Quiet).Lines | Where-Object { $_ })
    }
    $steps[$i].written = $true            # chua biet: dat true truoc khi chay de mot lan mat dien giua chung van tra lai duoc
    Save-State $steps
    $code = Invoke-Step $s $true
    $cliStarted = ($s.kind -eq 'cli' -and (Test-Path -LiteralPath (Join-Path $Stash 'cli\stash.json') -PathType Leaf))   # install-cli ghi stash.json truoc lenh CLI dau tien
    if ($s.kind -ne 'folder' -and $code -in 1, 2 -and -not $cliStarted) { $steps[$i].written = $false; Save-State $steps }   # script con hua: thoat 1 / 2 = chua ghi gi (tru khi cli da bat dau)
    if ($s.kind -eq 'folder') {
        $after = @((Invoke-Py $py @($inst, '--target', $Target, '--list-backups') -Quiet).Lines | Where-Object { $_ })
        $new = @($after | Where-Object { $_ -notin $before } | Sort-Object)
        if ($new.Count) { $steps[$i].stamp = $new[-1] } else { $steps[$i].written = $false }
        Save-State $steps
    }
    if ($code -ne 0) {
        Write-Host "LOI: buoc $($s.n) ($($s.kind) $($s.plugin)) thoat $code. Cac buoc da ghi ($done truoc do) va buoc nay can tra lai:"
        Write-Host "  pwsh -NoProfile -File `"$PSCommandPath`" -Target `"$Target`" -Stash `"$Stash`" -Source `"$Source`"$(Get-CfgArg) -Rollback -Apply"
        Write-Host "KET QUA: exit 3 (loi giua chung o buoc $($s.n))"
        exit 3
    }
    $done++
}
$script:Completed = $true; Save-State $steps
Write-Host "CANH BAO: thu muc sao luu $Stash co the chua khoa / token (ban sao settings.json, muc env): khong chia se, khong dua len kho git; giu den khi chac chan khong can quay lai."
Write-Hints @($hints.apply) 'Goi claude plugin cua kieu script: chay cac lenh nay truoc (muc 5 README), roi dong va mo lai Claude Code:'
Write-Host "KET QUA: NANG OK $RepoVersion ($done buoc). Mo lai Claude Code, go /q-core:doctor. Tra lai: upgrade.ps1 -Target `"$Target`" -Stash `"$Stash`"$(Get-CfgArg) -Rollback -Apply"
exit 0
