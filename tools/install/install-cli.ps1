#requires -Version 7.2
<#
install-cli.ps1 - nang Q Kit len ban cua repo nay cho nguoi cai bang lenh `claude plugin ...`: tu 3.0.1 (marketplace `qkit`)
hoac thang tu ai-skills 2.1.0 - 2.4.0 (marketplace `ai-skills`); marketplace la thu muc hoac kho git.

  pwsh -NoProfile -File tools\install\install-cli.ps1                    chay thu: chi doc, in viec se lam
  pwsh -NoProfile -File tools\install\install-cli.ps1 -Apply             sao luu, roi nang
  pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback [-Apply] tra lai (khong co -Apply: chay thu)

  -ConfigDir  thu muc cau hinh Claude Code (mac dinh: $env:CLAUDE_CONFIG_DIR, roi ~\.claude)
  -Stash      noi sao luu (mac dinh: <ConfigDir>\qkit-cli-stash). Ban sao co the chua khoa / token cua settings.json: khong chia se.
  -Source     repo Q Kit ban moi (mac dinh: repo chua script nay)
  -UseFolder  marketplace cu la kho git: chuyen sang dung thu muc -Source (mac dinh: giu nguyen kho git do)

Tu 3.0.1: `marketplace add <repo>` de len ten `qkit` (kho git: `marketplace update qkit`), roi `plugin update` tung goi theo dung
scope va du an. KHONG dung `marketplace remove` o day: lenh do go goi o moi du an va xoa ca tuy chon, du lieu cua goi.
Tu 2.x: ten marketplace va ten goi doi, va CLI khong cho mot kho git mang hai ten, nen phai go `ai-skills` roi cai lai. Truoc
khi go, script sao luu file cau hinh, du lieu goi, ban goi cu va ban clone; sau do tra lai bat / tat, tuy chon va du lieu duoi ten moi.
Ma thoat: 0 xong / chay thu OK / da nang; 1 dieu kien truoc khong dat, chua ghi gi; 2 repo nguon sai, chua ghi gi;
3 loi giua chung: chay lenh rollback script in ra.
<Stash>\stash.json (ghi truoc lenh dau tien): { backup, completed, rolled_back } cua lan nang gan nhat.
Dia chi kho git co the chua ten / token dang nhap: moi dong in ra deu che phan do (***).
#>
[CmdletBinding()]
param([switch]$Apply, [switch]$Rollback, [string]$Stash, [string]$ConfigDir, [string]$Source, [switch]$UseFolder)
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$Market = 'qkit'; $OldMarket = 'ai-skills'; $Prev = '3.0.1'; $Prev3 = @('3.0.1', '3.1.0', '4.0.0', '4.1.0', '4.2.0')   # cac ban duoc nang len; ban cuoi phai cu hon ban cua repo
# ten goi 2.x -> ten moi (cac dong since 3.0.0 cua shared/rename-map.json)
$NewName = @{ 'kb' = 'q-kb'; 'flow' = 'q-flow'; 'writing-style' = 'q-write'; 'design' = 'q-design'; 'review' = 'q-review'; 'code' = 'q-code' }
$IdMaps = 'enabledPlugins', 'pluginConfigs'         # khoa cua settings co ten goi <goi>@<marketplace>
$Utf8 = [Text.UTF8Encoding]::new($false)

# ---- in ra: moi dong di qua day, che phan dang nhap trong dia chi git (ke ca chu loi cua CLI)
$script:secrets = @()
function Hide-Login([string]$Text) {
    $t = $Text -replace '(://)[^/\s"'']*@', '$1***@' -replace '([?&][^=\s&"'']*(?:token|key|secret|password|sig)[^=\s&"'']*=)[^&\s"'']+', '$1***'
    foreach ($s in $script:secrets) { $t = $t.Replace($s, '***') }
    return $t
}
# Nho phan dang nhap cua mot dia chi: CLI co the in rieng token, khong kem dia chi.
function Add-Login([string]$Url) {
    if ($Url -notmatch '://([^/\s]*)@') { return }
    $user, $pass = $Matches[1] -split ':', 2
    $s = if ($pass) { $pass } else { $user }
    $script:secrets = @(@($script:secrets) + $s + [Uri]::UnescapeDataString($s) | Where-Object { $_.Length -ge 6 } | Select-Object -Unique | Sort-Object Length -Descending)
}
function Write-Host([string]$Object) { Microsoft.PowerShell.Utility\Write-Host (Hide-Login $Object) }

# ---- dung. $script:started: da chay lenh ghi dau tien -> moi loi la exit 3 kem lenh rollback
$script:started = $false; $script:undo = ''; $script:onFail = $null
function Stop-Cli([int]$Code, [string[]]$Lines) {
    if ($script:started) {
        $Code = 3
        if ($script:undo -and $script:undo -notin $Lines) { $Lines = @($Lines) + 'tra lai bang:' + $script:undo }
        if ($script:onFail) { try { & $script:onFail } catch { Write-Host "CANH BAO: khong ghi duoc trang thai: $($_.Exception.Message)" } }
    }
    Write-Host "DUNG: $($Lines[0])"
    foreach ($l in @($Lines | Select-Object -Skip 1)) { Write-Host "  $l" }
    exit $Code
}
trap { Stop-Cli 1 "$(if (-not $script:started) { 'chua ghi gi; ' })loi: $($_.Exception.Message) (dong $($_.InvocationInfo.ScriptLineNumber))" }
function Read-Json([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return @{} }
    try { $v = [IO.File]::ReadAllText($Path) | ConvertFrom-Json -AsHashtable -Depth 100 } catch { Stop-Cli 1 "khong doc duoc JSON: $Path" }
    if ($v -is [Collections.IDictionary]) { return $v }
    return @{}
}
function Get-Sub($Map, [string]$Key) {
    if ($Map -is [Collections.IDictionary] -and $Map.Contains($Key) -and $Map[$Key] -is [Collections.IDictionary]) { return $Map[$Key] }
    return @{}
}
function Get-Val($Map, [string]$Key) { if ($Map -is [Collections.IDictionary] -and $Map.Contains($Key)) { return $Map[$Key] }; return $null }
function Get-Sha([string]$Path) {
    if (Test-Path -LiteralPath $Path -PathType Leaf) { return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
    return '-'
}
function Test-Same([string]$A, [string]$B) { [IO.Path]::GetFullPath($A).TrimEnd('\', '/') -ieq [IO.Path]::GetFullPath($B).TrimEnd('\', '/') }

# ---- duong dan
$ownEnv = [bool]$ConfigDir
if (-not $ConfigDir) { $ConfigDir = if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $HOME '.claude' } }
$ConfigDir = [IO.Path]::GetFullPath($ConfigDir, (Get-Location).ProviderPath)
# Chi dat bien moi truong khi nguoi dung chi ro -ConfigDir: khi khong dat, CLI giu .claude.json o thu muc nguoi dung.
if ($ownEnv) { $env:CLAUDE_CONFIG_DIR = $ConfigDir }
if (-not $Stash) { $Stash = Join-Path $ConfigDir 'qkit-cli-stash' }
$Stash = [IO.Path]::GetFullPath($Stash, (Get-Location).ProviderPath)
if (-not $Source) { $Source = Split-Path -Parent (Split-Path -Parent $PSScriptRoot) }
$Source = [IO.Path]::GetFullPath($Source, (Get-Location).ProviderPath).TrimEnd('\', '/')
$settingsFile = Join-Path $ConfigDir 'settings.json'
$knownFile = Join-Path $ConfigDir 'plugins\known_marketplaces.json'
$installedFile = Join-Path $ConfigDir 'plugins\installed_plugins.json'
$here = (Get-Location).ProviderPath
$undo = "pwsh -NoProfile -File `"$PSCommandPath`" -Rollback -Apply"
if ($ownEnv) { $undo += " -ConfigDir `"$ConfigDir`"" }
if ($PSBoundParameters.ContainsKey('Stash')) { $undo += " -Stash `"$Stash`"" }

# ---- sua JSON giu nguyen moi khoa khac (JsonNode: khong doi ngay gio, so, thu tu)
function Edit-Json([string]$Path, [scriptblock]$Do) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return }
    $old = [IO.File]::ReadAllText($Path)
    $node = [Text.Json.Nodes.JsonNode]::Parse($old)
    $before = $node.ToJsonString()
    [void](& $Do $node)
    if ($node.ToJsonString() -ceq $before) { return }
    $o = [Text.Json.JsonSerializerOptions]::new(); $o.WriteIndented = $true; $o.Encoder = [Text.Encodings.Web.JavaScriptEncoder]::UnsafeRelaxedJsonEscaping
    [IO.File]::WriteAllText($Path, ($node.ToJsonString($o).Replace("`r`n", "`n") + "`n"), $Utf8)
}
function Copy-Node($Node) { if ($null -eq $Node) { return $null }; return , [Text.Json.Nodes.JsonNode]::Parse($Node.ToJsonString()) }
function Get-Keys($Node) { if ($null -ne $Node) { foreach ($kv in $Node.GetEnumerator()) { $kv.Key } } }
function ConvertTo-NewId([string]$Id) { $n = ($Id -split '@')[0]; if ($NewName.ContainsKey($n)) { $n = $NewName[$n] }; return "$n@$Market" }
function Get-DataDir([string]$Id) { Join-Path $ConfigDir ('plugins\data\' + ($Id -replace '[^A-Za-z0-9_-]', '-')) }
# Bo moi khoa cua marketplace cu khoi mot file settings.
function Remove-OldKeys([string]$Path) {
    Edit-Json $Path { param($n)
        foreach ($m in $IdMaps) { foreach ($k in @(Get-Keys $n[$m] | Where-Object { $_ -like "*@$OldMarket" })) { [void]$n[$m].Remove($k) } }
        if ($null -ne $n['extraKnownMarketplaces']) { [void]$n['extraKnownMarketplaces'].Remove($OldMarket) }
    }
}
# Tra bat / tat va tuy chon cua goi cu (doc tu ban sao luu) ve duoi ten moi.
function Set-NewKeys([string]$Path, [string]$SavedCopy) {
    if (-not (Test-Path -LiteralPath $SavedCopy -PathType Leaf)) { return }
    $was = [Text.Json.Nodes.JsonNode]::Parse([IO.File]::ReadAllText($SavedCopy))
    Edit-Json $Path { param($n)
        foreach ($m in $IdMaps) {
            foreach ($k in @(Get-Keys $was[$m] | Where-Object { $_ -like "*@$OldMarket" })) {
                if ($null -eq $n[$m]) { $n[$m] = [Text.Json.Nodes.JsonObject]::new() }
                $n[$m][(ConvertTo-NewId $k)] = Copy-Node $was[$m][$k]
            }
        }
    }
}
# Rollback khi file da doi sau lan nang: chi thay cac muc cua Q Kit bang ban sao luu, giu moi thu khac.
function Restore-Merged([string]$Path, [string]$SavedCopy) {
    $text = if (Test-Path -LiteralPath $SavedCopy -PathType Leaf) { [IO.File]::ReadAllText($SavedCopy) } else { '{}' }
    $was = [Text.Json.Nodes.JsonNode]::Parse($text)                   # khong gan qua if: PowerShell tach JsonObject thanh mang
    $ours = { param($k) $k -in @($Market, $OldMarket) -or $k -like "*@$Market" -or $k -like "*@$OldMarket" }
    $swap = { param($now, $old)
        foreach ($k in @(Get-Keys $now | Where-Object { & $ours $_ })) { [void]$now.Remove($k) }
        foreach ($k in @(Get-Keys $old | Where-Object { & $ours $_ })) { $now[$k] = Copy-Node $old[$k] }
    }
    Edit-Json $Path { param($n)
        if ($Path -eq $knownFile) { & $swap $n $was; return }
        foreach ($m in $IdMaps + 'extraKnownMarketplaces' + 'plugins') {
            if ($null -eq $n[$m] -and $null -eq $was[$m]) { continue }
            if ($null -eq $n[$m]) { $n[$m] = [Text.Json.Nodes.JsonObject]::new() }
            & $swap $n[$m] $was[$m]
        }
    }
}

# ---- trang thai dang co
function Get-Entries {
    $plugins = Get-Sub (Read-Json $installedFile) 'plugins'
    foreach ($id in @($plugins.Keys | Sort-Object)) {
        foreach ($e in @($plugins[$id])) {
            [pscustomobject]@{ Id = [string]$id; Name = ([string]$id -split '@')[0]; Market = ([string]$id -split '@')[-1]; Scope = [string](Get-Val $e 'scope')
                Version = [string](Get-Val $e 'version'); Project = [string](Get-Val $e 'projectPath'); Path = [string](Get-Val $e 'installPath') }
        }
    }
}
function Get-SettingsFiles([string[]]$Projects) {
    [pscustomobject]@{ Path = $settingsFile; Scope = 'user'; Project = '' }
    foreach ($p in $Projects) {
        [pscustomobject]@{ Path = (Join-Path $p '.claude\settings.json'); Scope = 'project'; Project = $p }
        [pscustomobject]@{ Path = (Join-Path $p '.claude\settings.local.json'); Scope = 'local'; Project = $p }
    }
}
# Bat / tat cua moi goi Q Kit trong moi file, theo ten moi: so truoc va sau. $Skip: goi cai them, khong so.
function Get-EnabledText($Files, [string[]]$Skip = @()) {
    $lines = foreach ($f in $Files) {
        $on = Get-Sub (Read-Json $f.Path) 'enabledPlugins'
        foreach ($k in @($on.Keys | Where-Object { $_ -like "*@$Market" -or $_ -like "*@$OldMarket" })) {
            $id = ConvertTo-NewId $k
            if ("$($f.Path)|$id" -notin $Skip) { "$($f.Path)|$id|$($on[$k] | ConvertTo-Json -Compress)" }
        }
    }
    return (@($lines | Sort-Object) -join "`n")
}
function Find-Claude {
    $c = Get-Command claude -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($c) { return $c.Source }
    return $null
}
function Get-Commands($Entries, $Declared, [string]$Repo) {
    foreach ($d in $Declared) { [pscustomobject]@{ Dir = $d.Project; Args = @('plugin', 'marketplace', 'add', $Repo, '--scope', $d.Scope) } }
    foreach ($e in $Entries) { [pscustomobject]@{ Dir = $e.Project; Args = @('plugin', 'update', $e.Id, '--scope', $e.Scope) } }
}
function Show-Commands($Commands) {
    foreach ($c in $Commands) {
        $text = 'claude ' + (@($c.Args | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join ' ')
        if ($c.Dir) { "(trong $($c.Dir))  $text" } else { $text }
    }
}
function Invoke-Commands($Commands) {
    foreach ($c in $Commands) {
        Push-Location -LiteralPath $(if ($c.Dir) { $c.Dir } else { $here })
        try { $out = & $script:claude @($c.Args) 2>&1 | Out-String; $code = $LASTEXITCODE } finally { Pop-Location }
        if ($code -ne 0) { return "lenh loi (exit $code): $(@(Show-Commands @($c))[0])`n$($out.Trim())" }
        Write-Host "  ok: $(@(Show-Commands @($c))[0])"
    }
    return $null
}

# ---- ban sao luu moi nhat cua $ConfigDir chua tra lai
function Get-LastStash {
    if (-not (Test-Path -LiteralPath $Stash)) { return $null }
    Get-ChildItem -LiteralPath $Stash -Directory | Sort-Object Name -Descending |
        Where-Object { $s = Read-Json (Join-Path $_.FullName 'stash.json'); (Get-Val $s 'config_dir') -and (Test-Same $s.config_dir $ConfigDir) -and
            -not (Get-Val $s 'rolled_back') -and -not (Test-Path -LiteralPath (Join-Path $_.FullName 'rolled-back.txt')) } | Select-Object -First 1
}
# <Stash>\stash.json: lan nang gan nhat da ghi hay chua, da xong chua (doc lai khi -Rollback).
function Save-Pointer([string]$Backup, [bool]$Completed, [bool]$RolledBack) {
    $p = [ordered]@{ backup = $Backup; completed = $Completed; rolled_back = $RolledBack }
    [IO.File]::WriteAllText((Join-Path $Stash 'stash.json'), ($p | ConvertTo-Json), $Utf8)
}
# Chuyen vao ban sao luu, khong de len thu da co (rollback co the chay lai).
function Move-Aside([string]$Path, [string]$Folder, [string]$Name) {
    [void](New-Item -ItemType Directory -Path $Folder -Force)
    $to = Join-Path $Folder $Name; $i = 1
    while (Test-Path -LiteralPath $to) { $i++; $to = Join-Path $Folder "$Name.$i" }
    Move-Item -LiteralPath $Path -Destination $to
}

# ==== ROLLBACK
if ($Rollback) {
    $last = Get-LastStash
    if (-not $last) { Stop-Cli 1 "khong co ban sao luu nao cua $ConfigDir trong $Stash" }
    $state = Read-Json (Join-Path $last.FullName 'stash.json')
    Write-Host "ban sao luu: $($last.FullName) ($($state.from) -> $($state.to))"
    foreach ($f in $state.files) {
        if ($f.sha -ne '-' -and (Get-Sha (Join-Path $last.FullName $f.copy)) -ne $f.sha) { Stop-Cli 1 "ban sao luu hong: $($f.copy)" }
    }
    $oldRepo = [string]$state.old_repo
    $merge = [string](Get-Val $state 'kind') -in @('2x', 'git3')      # ban sao luu co ca thu muc: tra lai khong can CLI
    if ($oldRepo -and -not (Test-Path -LiteralPath (Join-Path $oldRepo '.claude-plugin\marketplace.json'))) {
        Stop-Cli 1 "khong con thu muc Q Kit $($state.from): $oldRepo", 'giai nen lai ban cu vao dung thu muc do, roi chay lai'
    }
    # File doi sau lan nang (nguoi dung hoac Claude Code ghi them): tra dung byte se mat phan do, nen dung lenh nguoc.
    $changed = @($state.files | Where-Object { $_.after -and (Get-Sha $_.path) -ne $_.after } | ForEach-Object { $_.path })
    $gone = @($state.entries | Where-Object { -not $merge } | Where-Object { -not (Test-Path -LiteralPath $_.path) })
    $byBytes = -not $changed -and -not $gone
    if ($byBytes) {
        Write-Host 'cach tra: chep lai dung byte:'
        foreach ($f in $state.files) { Write-Host "  $($f.path)" }
    } elseif ($merge) {
        foreach ($p in $changed) { Write-Host "CANH BAO: da doi sau lan nang, chi tra lai cac muc cua Q Kit, giu phan con lai: $p" }
    } else {
        foreach ($p in $changed) { Write-Host "CANH BAO: da doi sau lan nang, giu phan doi do: $p" }
        foreach ($g in $gone) { Write-Host "CANH BAO: Claude Code da don ban cu: $($g.path)" }
        $script:claude = Find-Claude
        $now = @(Get-Entries | Where-Object { $_.Market -eq $Market -and $_.Version -ne $state.from -and (-not $_.Project -or (Test-Path -LiteralPath $_.Project)) })
        $cmds = @(Get-Commands $now @($state.declared | ForEach-Object { [pscustomobject]@{ Project = $_.project; Scope = $_.scope } }) $oldRepo)
        Write-Host 'cach tra: chay lenh nguoc:'
        Show-Commands $cmds | ForEach-Object { Write-Host "  $_" }
        if (-not $script:claude) { Stop-Cli 1 'khong thay lenh claude trong PATH; chay tay cac lenh tren' }
    }
    if ($merge) { foreach ($d in $state.trees) { Write-Host "  thu muc: $($d.path)" } }
    if (-not $Apply) { Write-Host 'KET QUA: DRYRUN OK (them -Apply de tra lai)'; exit 0 }
    $script:undo = $undo; $script:started = $true               # tu day moi loi la exit 3; chay lai lenh rollback duoc
    if ($merge) {
        foreach ($p in $state.created) {                       # ban clone va du lieu goi ten moi: chuyen vao ban sao luu, khong xoa
            if (Test-Path -LiteralPath $p) { Move-Aside $p (Join-Path $last.FullName 'moi') ('{0:00}-{1}' -f [array]::IndexOf(@($state.created), $p), (Split-Path -Leaf $p)) }
        }
        foreach ($d in $state.trees) {
            if (Test-Path -LiteralPath $d.path) {
                if (-not $d.replace) { $mark = Join-Path $d.path '.orphaned_at'; if (Test-Path -LiteralPath $mark) { Remove-Item -LiteralPath $mark }; continue }
                Move-Aside $d.path (Join-Path $last.FullName 'thay') $d.copy
            }
            [void](New-Item -ItemType Directory -Path (Split-Path -Parent $d.path) -Force)
            Copy-Item -LiteralPath (Join-Path $last.FullName $d.copy) -Destination $d.path -Recurse -Force
        }
    }
    if ($byBytes -or $merge) {
        foreach ($f in $state.files) {
            if ((Get-Sha $f.path) -eq $f.sha) { continue }
            if ($f.path -in $changed) { Restore-Merged $f.path (Join-Path $last.FullName $f.copy); continue }
            if ($f.sha -eq '-') {
                # File chua co truoc khi nang: chuyen vao ban sao luu, khong xoa.
                if (Test-Path -LiteralPath $f.path) { Move-Aside $f.path $last.FullName "$($f.copy).new" }
            } else { Copy-Item -LiteralPath (Join-Path $last.FullName $f.copy) -Destination $f.path -Force }
        }
        $bad = @($state.files | Where-Object { $_.path -notin $changed -and (Get-Sha $_.path) -ne $_.sha } | ForEach-Object { $_.path })
    } else {
        $err = Invoke-Commands $cmds
        if ($err) { Stop-Cli 3 $err, "ban sao luu con nguyen: $($last.FullName)" }
        $bad = @(Get-Entries | Where-Object { $_.Market -eq $Market -and $_.Version -ne $state.from } | ForEach-Object { "$($_.Id) $($_.Scope) $($_.Project)" })
    }
    if ($bad) { Stop-Cli 3 (@("chua ve $($state.from):") + $bad) }
    [IO.File]::WriteAllText((Join-Path $last.FullName 'rolled-back.txt'), (Get-Date -Format 's'), $Utf8)
    $state['rolled_back'] = $true
    [IO.File]::WriteAllText((Join-Path $last.FullName 'stash.json'), ($state | ConvertTo-Json -Depth 20), $Utf8)
    Save-Pointer $last.FullName ([bool](Get-Val $state 'completed')) $true
    Write-Host "KET QUA: ROLLBACK OK ($($state.from)). Mo lai Claude Code."
    exit 0
}

# ==== NANG: repo nguon
$srcMarket = Read-Json (Join-Path $Source '.claude-plugin\marketplace.json')
if ((Get-Val $srcMarket 'name') -ne $Market) { Stop-Cli 2 "repo nguon khong phai Q Kit: $Source" }
$new = @{}
foreach ($p in @($srcMarket.plugins)) {
    $new[[string]$p.name] = [string](Get-Val (Read-Json (Join-Path $Source "plugins\$($p.name)\.claude-plugin\plugin.json")) 'version')
}
$To = if ($new.ContainsKey('q-core')) { $new['q-core'] } else { '' }
if ($To -notmatch '^[34]\.\d+\.\d+$' -or [version]$To -le [version]$Prev3[-1]) { Stop-Cli 2 "repo nguon la ban '$To', can moi hon $($Prev3[-1])" }
$odd = @($new.Keys | Where-Object { $new[$_] -ne $To } | Sort-Object)
if ($odd) { Stop-Cli 2 "repo nguon lech ban: $(@($odd | ForEach-Object { "$_ $($new[$_])" }) -join ', ') (can $To)" }

# ==== NANG: dieu kien truoc
$last = Get-LastStash
if ($last) {
    $s = Read-Json (Join-Path $last.FullName 'stash.json')          # thieu khoa `completed`: ban sao luu cua ban script cu, coi nhu xong
    if ($s.Contains('completed') -and -not $s['completed']) {
        Stop-Cli 1 "lan nang truoc dung giua chung, chua xong va chua tra lai: $($last.FullName)", 'tra lai truoc, roi nang lai. Lenh tra lai:', $undo
    }
}
$all = @(Get-Entries)
$known = Read-Json $knownFile
$hasOld = $known.Contains($OldMarket) -or @($all | Where-Object Market -eq $OldMarket)
if ($hasOld -and ($known.Contains($Market) -or @($all | Where-Object Market -eq $Market))) {
    Stop-Cli 1 "co ca hai marketplace '$OldMarket' va '$Market'; script khong tu chon ban nao", "giu $Market`: bo ban cu bang  claude plugin marketplace remove $OldMarket  (lenh nay xoa ca du lieu cua goi $OldMarket), roi chay lai"
}
$two = [bool]$hasOld; $cur = if ($two) { $OldMarket } else { $Market }
$mine = @($all | Where-Object Market -eq $cur)
if (-not $known.Contains($cur)) {
    if ($two) { Stop-Cli 1 "goi $OldMarket con, nhung marketplace '$OldMarket' khong con trong $ConfigDir; them lai no roi chay lai script nay:", 'claude plugin marketplace add <thu muc hoac kho git cua ban cu>' }
    Stop-Cli 1 "chua co marketplace '$Market' trong $ConfigDir; cai moi bang:", "claude plugin marketplace add `"$Source`"", "claude plugin install q-core@$Market"
}
$src = Get-Sub $known[$cur] 'source'; Add-Login ([string](Get-Val $src 'url')); $srcKind = [string](Get-Val $src 'source'); $oldRepo = ''; $target = $Source
switch ($srcKind) {
    'directory' { $oldRepo = [string](Get-Val $src 'path') }
    'git' { $target = [string](Get-Val $src 'url') }
    'github' { $target = [string](Get-Val $src 'repo') }
    default { if (-not $UseFolder) { Stop-Cli 1 "marketplace '$cur' lay tu '$srcKind', script khong nang duoc; chay lai voi -UseFolder de chuyen sang thu muc $Source" } }
}
$git = $srcKind -ne 'directory' -and -not $UseFolder
if ($git -and (Get-Val $src 'ref')) { Stop-Cli 1 "marketplace '$cur' ghim o '$(Get-Val $src 'ref')' cua $target nen khong len ban moi duoc", "chay lai voi -UseFolder de chuyen sang thu muc $Source" }
if (-not $git) { $target = $Source }
$kind = if ($two) { '2x' } elseif ($srcKind -ne 'directory') { 'git3' } else { 'dir3' }
if ($oldRepo -match '[\\/]\.claude[\\/](ai-skills|qkit)[\\/]v\d') { Stop-Cli 1 "ban dang dung do bo cai script cai ($oldRepo); nang bang q setup plan --target <du an>" }
# 2.x: goi q-* ban moi nam duoi ten cu = nguoi dung da chay `marketplace update` / `install` khi kho git da len ban moi
$accept = if ($two) { { param($e) $e.Version -match '^2\.([1-9]\d*)\.\d+$' -and $NewName.ContainsKey($e.Name) -or ($e.Name -like 'q-*' -and $e.Version -eq $To) } } else { { param($e) $e.Version -in @($Prev3 + $To) } }
$alien = @($mine | Where-Object { -not (& $accept $_) })
if ($alien) {
    Stop-Cli 1 (@("chi nang tu 2.1.0 - 2.4.0, $($Prev3 -join ', '); dang co:") + @($alien | ForEach-Object { "$($_.Id) $($_.Version) ($($_.Scope)) $($_.Project)" }) + 'ban khac: go bo roi cai moi (UPGRADING.md)')
}
$managed = @($mine | Where-Object { $_.Scope -notin @('user', 'project', 'local') })
if ($managed) { Stop-Cli 1 (@('goi do quan tri cai, script khong doi duoc:') + @($managed.Id)) }
$lost = @($mine | Where-Object { -not $new.ContainsKey(((ConvertTo-NewId $_.Id) -split '@')[0]) })
if ($lost) { Stop-Cli 1 (@("goi khong con trong ban $To`:") + @($lost.Id)) }
$From = if ($two) { @(@($mine | Where-Object { $_.Version -like '2.*' } | ForEach-Object Version) + $(if (-not $mine) { '2.x' }) | Sort-Object -Unique) -join ',' } else { $v3 = @($mine | ForEach-Object Version | Where-Object { $_ -in $Prev3 } | Sort-Object -Unique); if ($v3) { $v3 -join ',' } else { $Prev } }

$missing = @($mine | Where-Object { $_.Project -and -not (Test-Path -LiteralPath $_.Project -PathType Container) })
foreach ($m in $missing) { Write-Host "CANH BAO: bo qua $($m.Id) ($($m.Scope)): khong con thu muc du an $($m.Project)" }
$projects = @(@($mine | Where-Object { $_.Project -and $_ -notin $missing } | ForEach-Object Project) + $here | Sort-Object -Unique |
        Where-Object { -not (Test-Same (Join-Path $_ '.claude') $ConfigDir) })   # dung o thu muc nguoi dung: .claude do la cau hinh chung
$files = @(Get-SettingsFiles $projects)
# Noi khai bao marketplace: doi o moi noi, neu khong file con tro cu se keo ve ban cu.
$declared = @($files | Where-Object { (Get-Sub (Read-Json $_.Path) 'extraKnownMarketplaces').Contains($cur) })
if (-not $declared) { $declared = @($files[0]) }
$todo = @($mine | Where-Object { ($two -or $_.Version -ne $To) -and $_ -notin $missing })
$stale = @($declared | Where-Object { $p = Get-Val (Get-Sub (Get-Sub (Get-Sub (Read-Json $_.Path) 'extraKnownMarketplaces') $Market) 'source') 'path'; -not $p -or -not (Test-Same $p $Source) })
if (-not $two -and -not $todo -and ($git -or (-not $stale -and $oldRepo -and (Test-Same $oldRepo $Source)))) { Write-Host "KET QUA: DA O BAN $To, khong co gi de lam"; exit 0 }
if ($oldRepo -and (Test-Same $oldRepo $Source)) { Write-Host "CANH BAO: ban moi nam de len thu muc cu ($Source): rollback can giai nen lai $From vao do" }
$added = @()                                           # q-core co tu 3.0.0: cai them o moi noi dang co goi 2.x
if ($two) {
    foreach ($g in @($todo | Group-Object { "$($_.Scope)|$($_.Project)" })) {
        $e = $g.Group[0]
        if (-not @($g.Group | Where-Object Name -eq 'q-core')) { $added += [pscustomobject]@{ Id = "q-core@$Market"; Scope = $e.Scope; Project = $e.Project } }
    }
}

$first = @()
if ($two) {
    $first = @([pscustomobject]@{ Dir = ''; Args = @('plugin', 'marketplace', 'remove', $OldMarket) })
    $cmds = @(foreach ($d in $declared) { [pscustomobject]@{ Dir = $d.Project; Args = @('plugin', 'marketplace', 'add', $target, '--scope', $d.Scope) } }
        foreach ($e in @($added) + $todo) { [pscustomobject]@{ Dir = $e.Project; Args = @('plugin', 'install', (ConvertTo-NewId $e.Id), '--scope', $e.Scope) } })
} elseif ($git) {
    $cmds = @([pscustomobject]@{ Dir = ''; Args = @('plugin', 'marketplace', 'update', $Market) }) + @(Get-Commands $todo @() '')
} else { $cmds = @(Get-Commands $todo $declared $Source) }
Write-Host "Q Kit $From -> $To (CLI) · cau hinh: $ConfigDir"
if ($git) { Write-Host "nguon moi: van la kho git $target" } else { Write-Host "nguon moi: $Source  (giu thu muc nay: Claude Code doc goi tu do)" }
Write-Host "goi nang: $($todo.Count); sao luu vao: $Stash"
if ($two) {
    Write-Host 'doi ten: giu bat / tat, scope, tuy chon va du lieu goi'
    foreach ($e in $todo) { Write-Host "  $($e.Id) $($e.Version) -> $(ConvertTo-NewId $e.Id) ($($e.Scope)) $($e.Project)" }
    foreach ($e in $added) { Write-Host "  (them) $($e.Id) ($($e.Scope)) $($e.Project)" }
}
Write-Host 'lenh:'
Show-Commands ($first + $cmds) | ForEach-Object { Write-Host "  $_" }
$script:claude = Find-Claude
if (-not $script:claude -and $two) { Stop-Cli 1 'khong thay lenh claude trong PATH; chua ghi gi. Dung chay tay lenh remove khi chua sao luu: no xoa du lieu goi' }
if (-not $script:claude) { Stop-Cli 1 'khong thay lenh claude trong PATH; chua ghi gi. Sao luu 3 file duoi day roi chay tay cac lenh tren:', $settingsFile, $knownFile, $installedFile }
# ConvertFrom-Json nhan chu thich va dau phay cuoi, JsonNode thi khong: thu truoc moi file ma nang / rollback se sua.
if ($kind -ne 'dir3') {
    foreach ($p in @($files | ForEach-Object Path) + $knownFile + $installedFile) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { continue }
        try { $ok = [Text.Json.Nodes.JsonNode]::Parse([IO.File]::ReadAllText($p)) -is [Text.Json.Nodes.JsonObject] } catch { $ok = $false }
        if (-not $ok) { Stop-Cli 1 "khong sua duoc file nay vi JSON khong chuan (chu thich //, dau phay cuoi, hoac khong phai doi tuong): $p", 'sua file cho dung JSON roi chay lai; chua ghi gi' }
    }
}
if (-not $Apply) { Write-Host 'KET QUA: DRYRUN OK (dong Claude Code, roi them -Apply)'; exit 0 }

# ==== NANG: sao luu
$enabledBefore = Get-EnabledText $files
$dir = Join-Path $Stash ("cli-$($From -replace ',', '_')-$To-" + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[void](New-Item -ItemType Directory -Path $dir -Force)
$saved = @(); $n = 0
foreach ($path in @($settingsFile, $knownFile, $installedFile) + @($files | Where-Object Project | ForEach-Object Path)) {
    $n++; $copy = '{0:00}-{1}' -f $n, (Split-Path -Leaf $path); $sha = Get-Sha $path
    if ($sha -ne '-') { Copy-Item -LiteralPath $path -Destination (Join-Path $dir $copy) }
    $saved += [ordered]@{ path = $path; copy = $copy; sha = $sha; after = $null }
}
# 2.x va kho git: lenh CLI xoa / thay ban clone, du lieu goi, ban goi cu -> sao luu ca thu muc
$trees = @()
if ($kind -ne 'dir3') {
    $want = @($mine | ForEach-Object { [pscustomobject]@{ P = $_.Path; R = $false } }) + @($mine | ForEach-Object { [pscustomobject]@{ P = (Get-DataDir $_.Id); R = $true } })
    if ($srcKind -ne 'directory') { $want += [pscustomobject]@{ P = [string](Get-Val $known[$cur] 'installLocation'); R = $true } }
    $pluginsDir = [IO.Path]::GetFullPath((Join-Path $ConfigDir 'plugins')) + [IO.Path]::DirectorySeparatorChar
    foreach ($w in @($want | Where-Object { $_.P -and (Test-Path -LiteralPath $_.P -PathType Container) } | Sort-Object P -Unique)) {
        if (-not [IO.Path]::GetFullPath($w.P).StartsWith($pluginsDir, [StringComparison]::OrdinalIgnoreCase)) { continue }   # chi thu muc cua CLI
        $copy = 'd{0:00}' -f $trees.Count
        Copy-Item -LiteralPath $w.P -Destination (Join-Path $dir $copy) -Recurse -Force
        $cnt = { param($q) @(Get-ChildItem -LiteralPath $q -Recurse -Force -File).Count }
        if ((& $cnt $w.P) -ne (& $cnt (Join-Path $dir $copy))) { Stop-Cli 1 "sao luu thieu file: $($w.P); chua nang" }
        $trees += [ordered]@{ path = $w.P; copy = $copy; replace = $w.R }
    }
}
$state = [ordered]@{ config_dir = $ConfigDir; kind = $kind; from = $From; completed = $false; rolled_back = $false; trees = $trees; created = @(); to = $To; old_repo = $oldRepo; new_repo = $Source; files = $saved
    entries = @($todo | ForEach-Object { [ordered]@{ id = $_.Id; scope = $_.Scope; project = $_.Project; path = $_.Path } })
    declared = @($declared | ForEach-Object { [ordered]@{ scope = $_.Scope; project = $_.Project } }) }
function Save-State { [IO.File]::WriteAllText((Join-Path $dir 'stash.json'), ($state | ConvertTo-Json -Depth 20), $Utf8) }
foreach ($f in $saved) { if ($f.sha -ne '-' -and (Get-Sha (Join-Path $dir $f.copy)) -ne $f.sha) { Stop-Cli 1 "sao luu hong: $($f.path); chua nang" } }
if ($two) {
    $state.created = @(@($mine | ForEach-Object { Get-DataDir (ConvertTo-NewId $_.Id) } | Where-Object { -not (Test-Path -LiteralPath $_) }) + $(if ($git) { Join-Path $ConfigDir "plugins\marketplaces\$Market" }) | Select-Object -Unique)
}
Save-State; Save-Pointer $dir $false $false
Write-Host "da sao luu: $dir"
Write-Host "CANH BAO: thu muc sao luu co the chua khoa / token (settings.json, dia chi git): khong chia se, khong dua vao kho git: $Stash"

# ==== NANG: chay lenh, kiem lai
$bad = @()
$script:undo = $undo; $script:started = $true
$script:onFail = { foreach ($f in $saved) { $f.after = Get-Sha $f.path }; Save-State }
$err = Invoke-Commands $first
if ($two -and -not $err) { foreach ($f in $files) { Remove-OldKeys $f.Path } }      # CLI de sot khoa cu trong file cua du an
if (-not $err) { $err = Invoke-Commands $cmds }
if ($two) {
    if (-not $err) {
        foreach ($f in $files) { $s = @($saved | Where-Object { $_.path -eq $f.Path })[0]; Set-NewKeys $f.Path (Join-Path $dir $s.copy) }
        foreach ($m in $mine) {
            $d = @($trees | Where-Object { $_.path -eq (Get-DataDir $m.Id) })
            $n = Get-DataDir (ConvertTo-NewId $m.Id)
            if ($d -and -not (Test-Path -LiteralPath $n)) { [void](New-Item -ItemType Directory -Path (Split-Path -Parent $n) -Force); Copy-Item -LiteralPath (Join-Path $dir $d[0].copy) -Destination $n -Recurse -Force }
        }
        foreach ($f in $files) { $x = Read-Json $f.Path; if ((Get-Sub $x 'extraKnownMarketplaces').Contains($OldMarket) -or @((Get-Sub $x 'enabledPlugins').Keys | Where-Object { $_ -like "*@$OldMarket" })) { $bad += "con khoa $OldMarket`: $($f.Path)" } }
        $have = @(Get-Entries | ForEach-Object { "$($_.Id)|$($_.Scope)|$($_.Project)" })
        foreach ($e in @($todo) + $added) { if ("$(ConvertTo-NewId $e.Id)|$($e.Scope)|$($e.Project)" -notin $have) { $bad += "thieu goi $(ConvertTo-NewId $e.Id) ($($e.Scope)) $($e.Project)" } }
        if (@(Get-Entries | Where-Object Market -eq $OldMarket)) { $bad += "con goi $OldMarket" }
    }
}
foreach ($f in $saved) { $f.after = Get-Sha $f.path }
Save-State; $script:onFail = $null
if ($err) { Stop-Cli 3 $err, 'tra lai bang:', $undo }
$bad += @(Get-Entries | Where-Object { $_.Market -eq $Market -and $_.Version -ne $To -and (-not $_.Project -or (Test-Path -LiteralPath $_.Project)) } |
        ForEach-Object { "$($_.Id) con $($_.Version) ($($_.Scope)) $($_.Project)" })
$skip = @(foreach ($e in $added) { foreach ($f in $files) { if ($f.Scope -eq $e.Scope -and $f.Project -eq $e.Project) { "$($f.Path)|$($e.Id)" } } })
if ((Get-EnabledText $files $skip) -ne $enabledBefore) { $bad += 'trang thai bat / tat da doi' }
$nowPath = [string](Get-Val (Get-Sub (Get-Sub (Read-Json $knownFile) $Market) 'source') 'path')
if (-not $git -and (-not $nowPath -or -not (Test-Same $nowPath $Source))) { $bad += "marketplace con tro $nowPath" }
if ($bad) { Stop-Cli 3 (@('nang chua dat:') + $bad + 'tra lai bang:' + $undo) }
$state.completed = $true; Save-State; Save-Pointer $dir $true $false
Write-Host "KET QUA: CAI OK $To ($($todo.Count) goi). Mo lai Claude Code, roi go /q-core:doctor."
Write-Host "tra lai: $undo"
exit 0
