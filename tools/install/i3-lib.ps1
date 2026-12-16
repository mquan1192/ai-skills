# i3-lib.ps1 - ham va bang dung chung cho install-i3.ps1 / rollback-i3.ps1 / i3.Tests.ps1
# (2.1.0 ... 2.4.0 / 3.0.1 -> 3.1.0 tro len; cai moi). Chi doc bang dot-source. Khong mang, khong xoa file (chi copy / move).
# Huong dan: tools/install/README.md.
Set-StrictMode -Version 3.0

$script:I3Version = '3.1.0'                  # ban se cai; install-i3 doi theo plugin.json cua q-core trong repo (Set-I3Version)
$script:I3Market = 'qkit'
$script:I3MarketRel = '.claude\qkit'         # thu muc cai tu 3.1.0 (truoc do: .claude\ai-skills)
$script:I3Core = 'q-core'
$script:I3Prev = '3.0.1'                     # ban 3.x nang len duoc: .claude\ai-skills\v3.0.1 + qkit-install.json
$script:I3Old2 = @('2.1.0', '2.2.0', '2.2.1', '2.3.0', '2.3.1', '2.4.0')   # ban 2.x nang thang duoc: marketplace 'ai-skills' tro thu muc
$script:I3RenameSince = '3.0.0'              # dong rename-map can doc: ten goi 2.x -> ten 3.x
$script:I3PrevRel = '.claude\ai-skills'
$script:I3PrevSums = 'sha-3.0.1.txt'         # sha256 tung file goi cua ban 3.0.1 (canh script nay): tim file nguoi dung da sua
$script:I3OldMarket = 'ai-skills'            # ten 2.x (khoa <goi>@ai-skills doi sang q-<goi>@qkit); o 3.0.1 la bi danh (v3.0.1-alias), bo khi nang
# File trang thai doi ten o 3.1.0 (trong du an): cu -> moi. File o thu muc nguoi dung khong dung toi: du an khac co the con 3.0.1,
# phan chay cua 3.1.0 tu doc ten cu khi chua co file moi.
$script:I3Renames = [ordered]@{ '.claude\ai-skills.auto.json' = '.claude\qkit.auto.json'; '.ai-skills.json' = '.qkit.json' }
# Goi tat mac dinh: doc tu "tags": ["optional"] trong .claude-plugin/marketplace.json cua repo, khong ghi o day.
# Goi tat: chep + co trong marketplace.json, KHONG co khoa enabledPlugins. Skill L4 nam trong goi dang bat: KHONG chep
# (khong co cach tat mot skill cua goi dang bat; disable-model-invocation van go tay duoc).
$script:I3L4Skills = @('q-design:extract', 'q-design:liquid-glass')
# Lenh hook router (q-core/hooks/hooks.json): luon la lenh Python qua run-hook.sh; run-hook.sh cho go/bin/q.exe tra loi truoc
# (3.0.1, thu nghiem) va quay ve Python khi q.exe thieu / sha lech / selftest hong / loi. I3GoHook: lenh goi thang q.exe cua 3.0.0, chi de nhan ra.
$script:I3PyHook = 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin q-core'
$script:I3GoHook = '"${CLAUDE_PLUGIN_ROOT}/go/bin/q.exe" hook --plugin q-core'
$script:I3RouterEvents = @('SessionStart', 'UserPromptSubmit', 'PostToolUse', 'PostToolUseFailure')
$script:I3GoExeRel = 'go\bin\q.exe'
$script:I3StateName = 'qkit-install.json'    # trang thai nho: router da chon, goi L4 bat, nguon
$script:I3Skip = '\\(__pycache__|\.pytest_cache)(\\|$)'

# Duong dan (tuong doi goc workspace) ma -Apply duoc doi; rollback tra ve dung byte nhom nay.
function Get-I3Touched {
    @('.claude\settings.json', "$($script:I3MarketRel)\v$($script:I3Version)", "$($script:I3PrevRel)\v$($script:I3Prev)",
        "$($script:I3PrevRel)\v$($script:I3Prev)-alias") + @($script:I3Renames.Keys) + @($script:I3Renames.Values)
}

# So SemVer a < b (chi so, 3 phan).
function Test-I3Older([string]$a, [string]$b) { [version]$a -lt [version]$b }

# File trong thu muc goi cua ban 3.0.1 da cai khac ban phat hanh: so voi $script:I3PrevSums ("<sha256>  <goi>/<duong dan>").
# Bo qua dau do run-hook.sh / install-i3 ghi canh q.exe (q.exe.ok / .bad / .off) va __pycache__. Tra ve "sua: ..." / "them: ...".
function Get-I3PrevChanged([string]$PrevDir, [string[]]$Plugins, [string]$SumsFile) {
    $want = @{}
    foreach ($line in [IO.File]::ReadAllLines($SumsFile)) { if ($line -match '^([0-9a-f]{64})  (.+)$') { $want[$Matches[2]] = $Matches[1] } }
    $out = New-Object System.Collections.Generic.List[string]
    foreach ($p in $Plugins) {
        $root = Join-Path $PrevDir "$p-v$($script:I3Prev)"
        if (-not (Test-Path -LiteralPath $root -PathType Container)) { continue }
        foreach ($f in Get-ChildItem -LiteralPath $root -Recurse -File -Force) {
            if ($f.FullName -match $script:I3Skip -or $f.Name -match '^q\.exe\.(ok|bad|off)$') { continue }
            $rel = "$p/" + $f.FullName.Substring($root.Length).TrimStart('\').Replace('\', '/')
            if (-not $want.ContainsKey($rel)) { $out.Add("them: $rel") }
            elseif ($want[$rel] -ne (Get-I3FileSha $f.FullName)) { $out.Add("sua: $rel") }
        }
    }
    return @($out)
}

function Set-I3Version([string]$V) {
    if ($V -notmatch '^3\.\d+\.\d+$') { throw "ban '$V' khong phai 3.x" }
    $script:I3Version = $V
}

function Get-I3FileSha([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Get-I3BytesSha([byte[]]$Bytes) {
    $h = [Security.Cryptography.SHA256]::Create()
    try { ([BitConverter]::ToString($h.ComputeHash($Bytes)) -replace '-', '').ToLowerInvariant() } finally { $h.Dispose() }
}
function Get-I3TextSha([string]$Text) { Get-I3BytesSha ([Text.Encoding]::UTF8.GetBytes($Text)) }
# Ghi UTF-8 khong BOM, xuong dong LF.
function Write-I3Text([string]$Path, [string]$Text) {
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    [IO.File]::WriteAllText($Path, ($Text -replace "`r`n", "`n"), (New-Object Text.UTF8Encoding($false)))
}
function Get-I3Full([string]$p) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($p).TrimEnd('\') }

# Manifest cua mot nhom duong dan: "<sha256>  <rel>" moi file, "D  <rel>" thu muc rong, "-  <rel>" khong co.
# Sap theo thu tu ordinal. Digest = SHA-256 cua van ban manifest (LF). Bo qua __pycache__.
function Get-I3Manifest([string]$Root, [string[]]$Rels) {
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($rel in $Rels) {
        $full = Join-Path $Root $rel
        if (Test-Path -LiteralPath $full -PathType Leaf) { $lines.Add("$(Get-I3FileSha $full)  $rel") }
        elseif (Test-Path -LiteralPath $full -PathType Container) {
            $items = @(Get-ChildItem -LiteralPath $full -Recurse -Force | Where-Object { $_.FullName -notmatch $script:I3Skip })
            if ($items.Count -eq 0) { $lines.Add("D  $rel") }
            foreach ($i in $items) {
                $r = $rel + $i.FullName.Substring($full.Length)
                if ($i.PSIsContainer) { if (@(Get-ChildItem -LiteralPath $i.FullName -Force).Count -eq 0) { $lines.Add("D  $r") } }
                else { $lines.Add("$(Get-I3FileSha $i.FullName)  $r") }
            }
        } else { $lines.Add("-  $rel") }
    }
    $arr = $lines.ToArray(); [Array]::Sort($arr, [StringComparer]::Ordinal)
    $text = if ($arr.Count) { ($arr -join "`n") + "`n" } else { '' }
    return [pscustomobject]@{ Digest = Get-I3TextSha $text; Lines = $arr; Text = $text }
}

# Cac duong dan phai giu nguyen: moi muc con cua .claude, cua .claude\ai-skills va cua .claude\qkit tru nhom Get-I3Touched
# (va .claude\ai-skills\state: hook cu ghi luc chay), cong CLAUDE.md / AGENTS.md o goc.
function Get-I3Untouched([string]$Root) {
    $out = New-Object System.Collections.Generic.List[string]
    $skip = @(Get-I3Touched) + @($script:I3MarketRel, $script:I3PrevRel, "$($script:I3PrevRel)\state")
    foreach ($top in '.claude', $script:I3PrevRel, $script:I3MarketRel) {
        $d = Join-Path $Root $top
        if (-not (Test-Path -LiteralPath $d)) { continue }
        foreach ($i in Get-ChildItem -LiteralPath $d -Force) { if ("$top\$($i.Name)" -notin $skip) { $out.Add("$top\$($i.Name)") } }
    }
    foreach ($f in 'CLAUDE.md', 'AGENTS.md') { if (Test-Path -LiteralPath (Join-Path $Root $f)) { $out.Add($f) } }
    return @($out)
}

function ConvertFrom-I3Json([string]$Text) { ConvertFrom-Json -InputObject $Text -AsHashtable -Depth 100 -NoEnumerate }
function ConvertTo-I3Json($Obj) { ((ConvertTo-Json -InputObject $Obj -Depth 100) -replace "`r`n", "`n") + "`n" }
# Dang chuan de so noi dung JSON (khong phu thuoc thu tu khoa / thut le).
function Get-I3Sorted($o) {
    if ($o -is [System.Collections.IDictionary]) {
        $r = [ordered]@{}
        foreach ($k in @($o.Keys | Sort-Object -CaseSensitive)) { $r[$k] = Get-I3Sorted $o[$k] }
        return $r
    }
    if ($o -is [System.Collections.IList]) { return , @($o | ForEach-Object { Get-I3Sorted $_ }) }
    return $o
}
function Get-I3Canon($Obj) { ConvertTo-Json -InputObject (Get-I3Sorted $Obj) -Depth 100 -Compress }

# Ten goi cua ban 3.0.1 phat hanh (tu sha-3.0.1.txt): goi nao cua repo khong co trong day la goi moi.
function Get-I3PrevNames([string]$SumsFile) {
    @([IO.File]::ReadAllLines($SumsFile) | ForEach-Object { if ($_ -match '^[0-9a-f]{64}  ([^/]+)/') { $Matches[1] } } | Sort-Object -Unique)
}

# Dong rename-map cua dot doi ten 3.0 (since = I3RenameSince): kind 'plugin' (kb -> q-kb) va 'skill' (kb:search -> q-kb:search).
function Get-I3RenameRows([string]$Source) {
    $p = Join-Path $Source 'shared\rename-map.json'
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw 'khong thay shared\rename-map.json' }
    $m = ConvertFrom-I3Json ([IO.File]::ReadAllText($p))
    return @($m.entries | Where-Object { $_.Contains('since') -and $_.since -eq $script:I3RenameSince })
}

# Dau vet ban cu hon 3.0.1 trong du an (ban ghi cai dat kieu thu muc): tra ve mo ta, '' khi khong co.
function Get-I3OlderTrace([string]$Root) {
    foreach ($rec in '.qkb\install\installed.json', '.workflow\install-record.json', '.writing-style\install-record.json', '.webdesign\install-record.json',
        '.qkb\install-record.json', '.design\install-record.json') {
        $p = Join-Path $Root $rec
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { continue }
        try { $j = ConvertFrom-I3Json ([IO.File]::ReadAllText($p)) } catch { return "ban ghi cai dat $rec khong doc duoc" }
        if (-not ($j -is [Collections.IDictionary]) -or -not $j.Contains('schema')) { return "ban ghi cai dat version 1 ($rec)" }
        $v = if ($j.Contains('version')) { [string]$j.version } else { '' }
        if ($v -notmatch '^\d+\.\d+\.\d+$' -or (Test-I3Older $v $script:I3Prev)) { return "ban ghi cai dat '$v' ($rec)" }
    }
    $d = Join-Path $Root $script:I3PrevRel
    if (Test-Path -LiteralPath $d) { foreach ($i in Get-ChildItem -LiteralPath $d -Directory -Force) { if ($i.Name -match '^v\d') { return "thu muc $($script:I3PrevRel)\$($i.Name)" } } }
    return ''
}

# Chay "<exe> --selftest" co gioi han thoi gian. Tra ve Ok (exit 0 va dong 'selftest: OK'), Reason, Line, Ms, Exit.
# Reason: ok | missing | blocked (khong khoi dong duoc: Smart App Control / antivirus / file hong) | timeout | fail.
function Invoke-I3Selftest([string]$Exe, [int]$TimeoutMs) {
    $r = [ordered]@{ Ok = $false; Reason = ''; Line = ''; Ms = 0; Exit = $null }
    if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { $r.Reason = 'missing'; return [pscustomobject]$r }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe; $psi.Arguments = '--selftest'; $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.CreateNoWindow = $true
    $sw = [Diagnostics.Stopwatch]::StartNew()
    try { $proc = [Diagnostics.Process]::Start($psi) }
    catch { $r.Reason = 'blocked'; $r.Line = ($_.Exception.InnerException ?? $_.Exception).Message; return [pscustomobject]$r }
    $outTask = $proc.StandardOutput.ReadToEndAsync(); $null = $proc.StandardError.ReadToEndAsync()
    if (-not $proc.WaitForExit([Math]::Max(1, $TimeoutMs))) {
        try { $proc.Kill($true) } catch { }
        $r.Reason = 'timeout'; $r.Ms = $sw.ElapsedMilliseconds; return [pscustomobject]$r
    }
    $proc.WaitForExit()
    $r.Ms = $sw.ElapsedMilliseconds; $r.Exit = $proc.ExitCode
    $r.Line = (($outTask.Result -split "`n")[0]).Trim()
    if ($proc.ExitCode -eq 0 -and $r.Line -match '^selftest: OK\b') { $r.Ok = $true; $r.Reason = 'ok' } else { $r.Reason = 'fail' }
    return [pscustomobject]$r
}

# Dem lenh router trong hooks.json: tra ve @{ Py; Go }.
function Get-I3HookRouter([string]$HooksJson) {
    $j = ConvertFrom-I3Json ([IO.File]::ReadAllText($HooksJson))
    $py = 0; $go = 0
    foreach ($ev in $script:I3RouterEvents) {
        foreach ($g in @($j.hooks[$ev] | Where-Object { $_ })) { foreach ($h in @($g.hooks)) { if ($h.command -eq $script:I3PyHook) { $py++ } elseif ($h.command -eq $script:I3GoHook) { $go++ } } }
    }
    return [pscustomobject]@{ Py = $py; Go = $go }
}

function Test-I3Reparse([string]$Path) {
    (Test-Path -LiteralPath $Path) -and [bool]((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)
}

# Chep cay thu muc (bo __pycache__, bo cac thu muc con trong $Exclude, tuong doi). Tra ve so file.
function Copy-I3Tree([string]$From, [string]$To, [string[]]$Exclude = @()) {
    $n = 0
    New-Item -ItemType Directory -Path $To -Force | Out-Null
    foreach ($i in Get-ChildItem -LiteralPath $From -Recurse -Force) {
        if ($i.FullName -match $script:I3Skip) { continue }
        $rel = $i.FullName.Substring($From.Length).TrimStart('\')
        if (@($Exclude | Where-Object { $rel -eq $_ -or $rel.StartsWith("$_\") }).Count) { continue }
        $dest = Join-Path $To $rel
        if ($i.PSIsContainer) { New-Item -ItemType Directory -Path $dest -Force | Out-Null }
        else { New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force | Out-Null; Copy-Item -LiteralPath $i.FullName -Destination $dest; $n++ }
    }
    return $n
}
