# i3-lib.ps1 - ham va bang dung chung cho install-i3.ps1 / rollback-i3.ps1 / i3.Tests.ps1
# (ai-skills 2.3.1 -> Q Kit 3.0.x; cai moi; nang tu 2.4.0; ban 3.0.x doc tu repo). Chi doc bang dot-source. Khong mang, khong xoa file (chi copy / move).
# Huong dan: tools/install/README.md.
Set-StrictMode -Version 3.0

$script:I3Version = '3.0.0'                  # ban se cai; install-i3 doi theo plugin.json cua q-core trong repo (Set-I3Version)
$script:I3RenameSince = '3.0.0'              # dong rename-map can doc (doi ten xay ra o 3.0.0, giu cho 3.0.x)
$script:I3OldVersion = '2.3.1'               # ban cu cai kieu thu muc .claude\ai-skills\v2.3.1 (i2)
$script:I3Zip240 = '2.4.0'                   # ban cu cai tu zip: marketplace 'ai-skills' tro thu muc giai nen
$script:I3OldMarket = 'ai-skills'            # ten cu: giu lam bi danh toi 3.1.0 (rename-map: ai-skills -> qkit)
$script:I3Market = 'qkit'
$script:I3MarketRel = '.claude\ai-skills'
$script:I3Core = 'q-core'
$script:I3AliasRemoveIn = '3.1.0'
# Goi tat mac dinh: doc tu "tags": ["optional"] trong .claude-plugin/marketplace.json cua repo, khong ghi o day.
# Goi tat: chep + co trong marketplace.json, KHONG co khoa enabledPlugins. Skill L4 nam trong goi dang bat: KHONG chep
# (khong co cach tat mot skill cua goi dang bat; disable-model-invocation van go tay duoc).
$script:I3L4Skills = @('q-design:extract')
# Lenh hook router (q-core/hooks/hooks.json): luon la lenh Python qua run-hook.sh; run-hook.sh cho go/bin/q.exe tra loi truoc
# (3.0.1, thu nghiem) va quay ve Python khi q.exe thieu / sha lech / selftest hong / loi. I3GoHook: lenh goi thang q.exe cua 3.0.0, chi de nhan ra.
$script:I3PyHook = 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin q-core'
$script:I3GoHook = '"${CLAUDE_PLUGIN_ROOT}/go/bin/q.exe" hook --plugin q-core'
$script:I3RouterEvents = @('SessionStart', 'UserPromptSubmit', 'PostToolUse', 'PostToolUseFailure')
$script:I3GoExeRel = 'go\bin\q.exe'
$script:I3StateName = 'qkit-install.json'    # trang thai nho: router da chon, goi L4 bat, nguon
$script:I3Skip = '\\(__pycache__|\.pytest_cache)(\\|$)'

# Duong dan (tuong doi goc workspace) ma -Apply duoc doi; rollback tra ve dung byte nhom nay.
# .claude\ai-skills\state KHONG o day: hook ghi luc chay.
function Get-I3Touched {
    @('.claude\settings.json', "$($script:I3MarketRel)\v$($script:I3OldVersion)", "$($script:I3MarketRel)\v$($script:I3Version)",
        "$($script:I3MarketRel)\v$($script:I3Version)-alias")
}

function Set-I3Version([string]$V) {
    if ($V -notmatch '^3\.0\.\d+$') { throw "ban '$V' khong phai 3.0.x" }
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

# Cac duong dan phai giu nguyen: moi muc con cua .claude (tru settings.json, ai-skills) va cua .claude\ai-skills
# (tru state va 3 thu muc cai), cong CLAUDE.md / AGENTS.md o goc.
function Get-I3Untouched([string]$Root) {
    $out = New-Object System.Collections.Generic.List[string]
    $cl = Join-Path $Root '.claude'
    if (Test-Path -LiteralPath $cl) {
        foreach ($i in Get-ChildItem -LiteralPath $cl -Force) {
            if ($i.Name -in 'settings.json', 'ai-skills') { continue }
            $out.Add(".claude\$($i.Name)")
        }
    }
    $mk = Join-Path $Root $script:I3MarketRel
    if (Test-Path -LiteralPath $mk) {
        $skip = @('state', "v$($script:I3OldVersion)", "v$($script:I3Version)", "v$($script:I3Version)-alias")
        foreach ($i in Get-ChildItem -LiteralPath $mk -Force) { if ($i.Name -notin $skip) { $out.Add("$($script:I3MarketRel)\$($i.Name)") } }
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

# Dong rename-map cua dot doi ten (since = I3RenameSince = 3.0.0).
function Get-I3RenameRows([string]$Source) {
    $p = Join-Path $Source 'shared\rename-map.json'
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw "SOURCE: khong thay shared\rename-map.json trong $Source" }
    $m = ConvertFrom-I3Json ([IO.File]::ReadAllText($p))
    return @($m.entries | Where-Object { $_.Contains('since') -and $_.since -eq $script:I3RenameSince })
}

# Ten skill trong goi: doc "name:" o frontmatter SKILL.md, khong co thi ten thu muc.
function Get-I3SkillName([string]$SkillDir) {
    $md = Join-Path $SkillDir 'SKILL.md'
    foreach ($line in [IO.File]::ReadAllLines($md)) { if ($line -match '^name:\s*"?([^"]+?)"?\s*$') { return $Matches[1] } }
    return (Split-Path -Leaf $SkillDir)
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

# SKILL.md cua skill bi danh: ten cu -> lenh moi; chi go tay; giu toi 3.1.0.
function New-I3AliasSkill([string]$OldSkill, [string]$OldFull, [string]$NewFull) {
    $t = @(
        '---'
        "name: $OldSkill"
        "description: ""Ten cu cua /$NewFull (bi danh, giu toi Q Kit $($script:I3AliasRemoveIn)). | Old name of /$NewFull, alias kept until Q Kit $($script:I3AliasRemoveIn)."""
        'argument-hint: "[same arguments as the new skill]"'
        'disable-model-invocation: true'
        '---'
        ''
        "# /$OldFull -> /$NewFull"
        ''
        "This skill was renamed in Q Kit $($script:I3Version). Run ``/$NewFull`` now with the same arguments: ``$('$ARGUMENTS')``."
        "Tell the user once: ""/$OldFull is an alias of /$NewFull; it is kept until Q Kit $($script:I3AliasRemoveIn), then only /$NewFull works."""
        'Do nothing else in this alias. Source: shared/rename-map.json (since 3.0.0).'
        ''
    )
    return ($t -join "`n")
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
