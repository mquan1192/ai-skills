# Q Kit bootstrap for Windows without Git Bash: builds bin/ next to boot/ with the one program this machine needs.
# The same contract as q-boot.sh (read its header): options, exit codes, messages, the mark after a failure,
# and bin/SHA256SUMS written last as the sign "this version is fully built".
# Runs on Windows PowerShell 5.1 and PowerShell 7. ASCII only: 5.1 reads a file without BOM as ANSI.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File q-boot.ps1 [-Hook] [-Target windows-x64|linux-x64] [-From <URL|folder>] [-Force]
#
# Test hook, never set it by hand: QKIT_TEST_UNAME_M replaces the processor name.
param([switch]$Hook, [string]$Target = '', [string]$From = '', [switch]$Force)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$boot = $PSScriptRoot
$root = Split-Path -Parent $boot
$bin = Join-Path $root 'bin'
$mark = Join-Path $bin '.q-boot.failed'
$checked = Join-Path $bin '.q-boot.checked'
# The mark for a plugin folder that cannot be written, with the path of bin/ at the end.
# It lies in the state folder of Q Kit, as the router finds it.
$userMark = ''
if ($env:AI_SKILLS_STATE_DIR) { $userMark = "$env:AI_SKILLS_STATE_DIR/boot.failed" }
elseif ($env:CLAUDE_CONFIG_DIR) { $userMark = "$env:CLAUDE_CONFIG_DIR/qkit/state/boot.failed" }
elseif ($env:USERPROFILE) { $userMark = "$env:USERPROFILE/.claude/qkit/state/boot.failed" }
$bootSums = Join-Path $boot 'SHA256SUMS'
$again = 'powershell -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $boot 'q-boot.ps1') + '"'
$script:tmp = ''
$script:old = ''
$script:damaged = $false

function Get-Sha([string]$Path) {
    # Not Get-FileHash: 5.1 does not find it when it inherits the PSModulePath of PowerShell 7.
    # Opened shared for write and delete: a session that only reads must not stop another one from replacing
    # the file. A file that something else holds for a moment is tried again; nothing when it stays closed.
    $share = [IO.FileShare]'ReadWrite, Delete'
    for ($i = 0; $i -lt 40; $i++) {
        if (-not [IO.File]::Exists($Path)) { return '' }
        $file = $null
        try { $file = New-Object IO.FileStream -ArgumentList $Path, ([IO.FileMode]::Open), ([IO.FileAccess]::Read), $share } catch { }
        if ($file) {
            $sha = [Security.Cryptography.SHA256]::Create()
            try { return [BitConverter]::ToString($sha.ComputeHash($file)).Replace('-', '').ToLowerInvariant() } finally {
                $file.Dispose()
                $sha.Dispose()
            }
        }
        Start-Sleep -Milliseconds 50
    }
    return ''
}
function Get-Now { return [int64][Math]::Floor(([DateTime]::UtcNow - [datetime]'1970-01-01').TotalSeconds) }
function Get-Sum([string]$Name) {
    if (Test-Path -LiteralPath $bootSums) {
        foreach ($line in [IO.File]::ReadAllLines($bootSums)) {
            $part = $line -split '\s+', 2
            if ($part.Count -eq 2 -and $part[1] -ceq $Name) { return $part[0] }
        }
    }
    return ''
}
function Test-Same([string]$Name) {
    $b = Get-Sha (Join-Path $bin $Name)
    return ($b -ne '' -and $b -eq (Get-Sha (Join-Path $boot $Name)))
}
function Remove-Quiet([string]$Path) {
    if ($Path) { try { [IO.File]::Delete($Path) } catch { } }
}
function Undo-Build {
    # Removes a half-done download and puts back a program that was moved aside.
    Remove-Quiet $script:tmp
    if ($script:old -and -not (Test-Path -LiteralPath $out)) { try { [IO.File]::Move($script:old, $out) } catch { } }
}
function Stop-Boot([int]$Code, [string]$Text) {
    Undo-Build
    if (-not $Hook) {
        [Console]::Error.WriteLine("[qkit] $Text")
        exit $Code
    }
    if ($Code -eq 1 -or $Code -eq 3) {
        # The mark keeps the next hour silent and offline.
        $now = "$(Get-Now) $(Get-Sha $bootSums)"
        try {
            [void][IO.Directory]::CreateDirectory($bin)
            [IO.File]::WriteAllText($mark, "$now`n")
        } catch {
            try {
                [void][IO.Directory]::CreateDirectory((Split-Path -Parent $userMark))
                [IO.File]::WriteAllText($userMark, "$now $bin`n")
            } catch { }
        }
    }
    try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }
    [Console]::Out.WriteLine("[qkit] $Text")
    exit 0
}
function New-Temp([string]$Folder) { return (Join-Path $Folder ('.q-tmp.' + [Guid]::NewGuid().ToString('N'))) }
function Copy-Small([string]$Name) {
    # boot/<name> to bin/<name> when it is not the same already. Windows refuses to replace a file for the
    # moment in which another session reads or replaces it, so a refusal is tried again for two seconds.
    $to = Join-Path $bin $Name
    for ($i = 0; ; $i++) {
        if (Test-Same $Name) { return }
        $part = New-Temp $bin
        try {
            [IO.File]::Copy((Join-Path $boot $Name), $part)
            if (Test-Path -LiteralPath $to) { [IO.File]::Replace($part, $to, [NullString]::Value) } else { [IO.File]::Move($part, $to) }
            return
        } catch {
            Remove-Quiet $part
            if ($i -ge 40) {
                if (Test-Same $Name) { return }
                throw
            }
            Start-Sleep -Milliseconds 50
        }
    }
}
function Test-FailedRecently {
    # A mark holds "<seconds> <SHA-256 of boot/SHA256SUMS>" and maybe a path; an updated plugin makes it void.
    foreach ($pair in @(@($mark, ''), @($userMark, $bin))) {
        try {
            $part = [IO.File]::ReadAllText($pair[0]).Trim() -split ' ', 3
            $age = (Get-Now) - [int64]$part[0]
            if ("$($part[2])" -eq $pair[1] -and $age -ge 0 -and $age -lt 3600 -and $part[1] -eq (Get-Sha $bootSums)) { return $true }
        } catch { }
    }
    return $false
}
function Get-Day { return [DateTime]::Now.ToString('yyyyMMdd', [Globalization.CultureInfo]::InvariantCulture) }
function Set-Checked { try { [IO.File]::WriteAllText($checked, "$(Get-Day)`n") } catch { } }
function Test-Intact {
    # Is the program still the published one? A hook looks once a day; QKIT_BOOT=off leaves it alone.
    if ($env:QKIT_BOOT -eq 'off') { return $true }
    if ($Hook) {
        try { if ([IO.File]::ReadAllText($checked).Trim() -eq (Get-Day)) { return $true } } catch { }
    }
    $expected = Get-Sum $file
    $found = Get-Sha $out
    # No line in the list or a file that cannot be read: nothing to say about it.
    if ($expected -and $found -and $found -ne $expected) {
        # It must not run again. Windows refuses to remove one that runs but does rename it; a later run removes it.
        Remove-Quiet (Join-Path $bin 'SHA256SUMS')
        Remove-Quiet $out
        if (Test-Path -LiteralPath $out) {
            try { [IO.File]::Move($out, (Join-Path $bin ('.q-old.' + [Guid]::NewGuid().ToString('N') + '.exe'))) } catch { $script:damaged = $true }
        }
        return $false
    }
    Set-Checked
    return $true
}
function Save-Url([string]$Url, [string]$To, [int]$Seconds) {
    # Not Invoke-WebRequest: its time limit ends with the first byte of the answer. Here a stalled read ends after
    # 60 seconds, or 10 at a session start ($Seconds > 0), which also has $Seconds in all.
    $stall = 60000
    if ($Seconds) { $stall = 10000 }
    $until = [DateTime]::UtcNow.AddSeconds($Seconds)
    $request = [Net.WebRequest]::Create($Url)
    $request.Timeout = $stall
    $answer = $request.GetResponse()
    try {
        if ($Url -like 'https:*' -and $answer.ResponseUri.Scheme -ne 'https') { throw 'an https address led to a plain http one' }
        $body = $answer.GetResponseStream()
        $sink = [IO.File]::Create($To)
        try {
            $buffer = New-Object byte[] 65536
            while ($true) {
                $wait = $stall
                if ($Seconds) { $wait = [Math]::Min($stall, [Math]::Max(1, [int]($until - [DateTime]::UtcNow).TotalMilliseconds)) }
                $read = $body.ReadAsync($buffer, 0, $buffer.Length)
                if (-not $read.Wait($wait)) { throw 'the download stalled' }
                if ($read.Result -eq 0) { break }
                $sink.Write($buffer, 0, $read.Result)
                if ($sink.Length -gt 100000000) { throw 'the file is too large' }
            }
        } finally { $sink.Dispose() }
    } finally { $request.Abort() }
}
function Add-BinToPath {
    # bin/ was not there when this session started, so it is not on its PATH yet. The file is read by a sh.
    if (-not $env:CLAUDE_ENV_FILE) { return }
    try {
        $dir = $bin.Replace('\', '/')
        if ($dir -match '^([A-Za-z]):(.*)$') { $dir = '/' + $Matches[1].ToLowerInvariant() + $Matches[2] }
        $line = 'export PATH="' + ($dir -replace '([$`])', '\$1') + ':$PATH"'
        $have = ''
        if (Test-Path -LiteralPath $env:CLAUDE_ENV_FILE) { $have = [IO.File]::ReadAllText($env:CLAUDE_ENV_FILE) }
        if (($have -split "`n") -ccontains $line) { return }
        if ($have -and -not $have.EndsWith("`n")) { $line = "`n" + $line }
        [IO.File]::AppendAllText($env:CLAUDE_ENV_FILE, "$line`n")
    } catch { }
}
function Save-Program {
    # The program of $Target to a new $script:tmp, checked.
    # A project can set the environment of a session: its text never reaches the session.
    $src = $From
    $hidden = (-not $From -and $env:QKIT_BIN_SOURCE)
    if (-not $src) { $src = $env:QKIT_BIN_SOURCE }
    if (-not $src) {
        $src = [IO.File]::ReadAllLines((Join-Path $boot 'SOURCE')) | Where-Object { $_ -and -not $_.StartsWith('#') } | Select-Object -First 1
    }
    $src = "$src".TrimEnd('/', '\')
    $said = $src
    if ($hidden) { $said = 'the source in QKIT_BIN_SOURCE' }
    $state = 'Q Kit is off'
    if (-not $script:damaged -and (Test-Path -LiteralPath (Join-Path $bin 'q.exe'))) { $state = 'the previous version of Q Kit stays in use' }
    $script:tmp = New-Temp (Split-Path -Parent $out)
    if ($src -match '^https?://') {
        $code = 0
        $http = ''
        # A session start waits 40 seconds at most, and 10 when the connection stalls; a run by hand waits for as
        # long as data comes. An https address never leads to a plain http one.
        $limit = @('--speed-time', '60', '--speed-limit', '1000')
        $seconds = 0
        if ($Hook) {
            $limit = @('--max-time', '40', '--speed-time', '10', '--speed-limit', '100000')
            $seconds = 40
        }
        $only = '=http,https'
        if ($src -like 'https:*') { $only = '=https' }
        $curl = Get-Command curl.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($curl) {
            # Without -S: Windows PowerShell 5.1 turns a line on stderr into an error.
            $tool = 'curl'
            $http = "$(& $curl.Path -fsL --connect-timeout 5 @limit --max-filesize 100000000 --proto $only --proto-redir $only -o $script:tmp -w '%{http_code}' --url "$src/$asset")"
            $code = $LASTEXITCODE
        }
        # curl does not know the proxy of the Windows settings, PowerShell does: second try when nothing was reached.
        if (-not $curl -or @(5, 6, 7, 35, 56) -contains $code) {
            $code = 0
            $tool = 'WebRequest'
            try {
                try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }
                try { [Net.WebRequest]::DefaultWebProxy.Credentials = [Net.CredentialCache]::DefaultNetworkCredentials } catch { }
                Save-Url "$src/$asset" $script:tmp $seconds
            } catch {
                $code = 1
                # .NET wraps the error of a method call once.
                $why = $_.Exception
                if ($why.InnerException) { $why = $why.InnerException }
                try { $http = "$([int]$why.Response.StatusCode)" } catch { }
            }
        }
        if ($code -ne 0) {
            # The server answered and has no such file: no network setting repairs that.
            if ($http -eq '404' -or $http -eq '410') {
                Stop-Boot 1 "$asset is not published at $said (HTTP $http), so $state; this version of Q Kit may not be released yet, try again later or report it at https://github.com/mquan1192/ai-skills/issues"
            }
            if ($env:CLAUDE_CODE_REMOTE -eq 'true') {
                Stop-Boot 1 "could not download $asset ($tool, code $code), so $state; set the network access of this environment to Limited with package managers, or allow github.com and release-assets.githubusercontent.com, then start a new session"
            }
            Stop-Boot 1 "could not download $asset ($tool, code $code), so $state; check the proxy or firewall; on a slow line run $again yourself, it has no time limit; or get $asset from $said on another machine and run: $again -From <folder>"
        }
    } else {
        try { [IO.File]::Copy((Join-Path $src $asset), $script:tmp) } catch {
            Stop-Boot 1 "could not copy $asset from the folder $said, so $state; put the file there and run: $again -From <folder>"
        }
    }
    if ((Get-Sha $script:tmp) -ne $want) {
        Stop-Boot 1 "$asset does not have the SHA-256 that this version expects, so $state; try again later or report it at https://github.com/mquan1192/ai-skills/issues"
    }
}
function Install-Program {
    # Windows does not overwrite a program that runs but does rename it: the old one moves aside, a later run
    # removes it. Sessions that start together do the same steps at once, so a refused step is tried again
    # for two seconds; what counts is that the right program is in place at the end.
    for ($i = 0; ; $i++) {
        if ((Get-Sha $out) -eq $want) {
            # Another session was faster; its program is as good.
            Remove-Quiet $script:tmp
            $script:tmp = ''
            Remove-Quiet $script:old
            $script:old = ''
            return
        }
        if (Test-Path -LiteralPath $out) {
            $aside = Join-Path $bin ('.q-old.' + [Guid]::NewGuid().ToString('N') + '.exe')
            try {
                [IO.File]::Move($out, $aside)
                $script:old = $aside
            } catch { }
        }
        try {
            [IO.File]::Move($script:tmp, $out)
            $script:tmp = ''
            Remove-Quiet $script:old
            $script:old = ''
            return
        } catch {
            if ($i -ge 40) { throw }
            Start-Sleep -Milliseconds 50
        }
    }
}

$use = 'usage: q-boot.ps1 [-Hook] [-Target windows-x64|linux-x64] [-From <URL|folder>] [-Force]'
if ($args.Count -gt 0) { Stop-Boot 2 "unknown argument: $($args[0]); $use" }

$cpu = $env:QKIT_TEST_UNAME_M
if (-not $cpu) { $cpu = $env:PROCESSOR_ARCHITEW6432 }
if (-not $cpu) { $cpu = $env:PROCESSOR_ARCHITECTURE }
# Windows on arm64 runs x64 programs.
$machine = ''
if (@('AMD64', 'x86_64', 'ARM64', 'aarch64') -contains $cpu) { $machine = 'windows-x64' }
if (-not $Target) { $Target = $machine }
switch ($Target) {
    'windows-x64' { $file = 'q.exe'; $asset = 'q-windows-x64.exe' }
    'linux-x64' { $file = 'linux-x64/q'; $asset = 'q-linux-x64' }
    '' { $file = ''; $asset = '' }
    default { Stop-Boot 2 "unknown target: $Target; $use" }
}
$out = $bin
if ($file) { $out = Join-Path $bin $file }

try {
    if ($file -and -not $Force -and (Test-Path -LiteralPath $out -PathType Leaf) -and (Test-Same 'SHA256SUMS') -and (Test-Intact)) {
        # Up to date: no network.
        foreach ($o in [IO.Directory]::GetFiles($bin, '.q-old.*.exe')) { Remove-Quiet $o }
        if (-not $Hook) { "[qkit] already installed: $out" }
        exit 0
    }
    if ($Hook -and ($env:QKIT_BOOT -eq 'off' -or (Test-FailedRecently))) { exit 0 }
    if (-not $file) {
        Stop-Boot 3 'Q Kit 4.0 runs on Windows x64 and Linux x64 only; keep this machine on Q Kit 3.1.0: https://github.com/mquan1192/ai-skills/blob/main/UPGRADING.md'
    }
    $want = Get-Sum $file
    if (-not $want) {
        # A development copy: nothing to download and nothing the user can do, so a hook stays silent.
        if ($Hook) { exit 0 }
        Stop-Boot 4 "no $Target program is published for this version of Q Kit (boot/SHA256SUMS has no line for $file)"
    }
    $folder = Split-Path -Parent $out
    [void][IO.Directory]::CreateDirectory($folder)
    # What a stopped session left behind. One that still runs is younger than an hour.
    foreach ($o in @([IO.Directory]::GetFiles($bin, '.q-tmp.*')) + @([IO.Directory]::GetFiles($folder, '.q-tmp.*'))) {
        if ([IO.File]::GetLastWriteTimeUtc($o) -lt [DateTime]::UtcNow.AddHours(-1)) { Remove-Quiet $o }
    }
    # After an update the program may still be the right one; then only the small files change.
    if ($Force -or (Get-Sha $out) -ne $want) { Save-Program }
    Copy-Small 'q'
    if ($script:tmp) { Install-Program }
    Copy-Small 'SOURCE'
    # The other program in bin/ must match the new list too. An old one of this machine keeps working and
    # keeps bin/ marked as not built; an old one of another system is removed, -Target brings it back.
    $built = $true
    foreach ($o in @('q.exe', 'linux-x64/q')) {
        $p = Join-Path $bin $o
        if ($o -eq $file -or -not (Test-Path -LiteralPath $p) -or (Get-Sha $p) -eq (Get-Sum $o)) { continue }
        if ($o -eq 'q.exe') { $built = $false } else { Remove-Quiet $p }
    }
    if ($built) {
        Copy-Small 'SHA256SUMS'
        Remove-Quiet $mark
        Set-Checked
    }
} catch {
    Stop-Boot 1 "cannot write to $bin; close the sessions that use it, check the permissions and the free space, then run: $again"
}
if ($Target -eq $machine) { Add-BinToPath }
if (-not $Hook) { "[qkit] installed: $out" }
exit 0
