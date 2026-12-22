# PowerShell scripts

Two programs share the language: Windows PowerShell 5.1 (`powershell.exe`, part of Windows) and PowerShell 7 (`pwsh`, installed separately). Ask or look which one runs the script. The 7 points of the contract still apply.

Not verified: this page follows Microsoft's documentation; the examples were not run. Run yours on the target version before you report it as done.

## Start of the file

```powershell
#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Path,
    [switch]$Apply
)
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
```

- Without `'Stop'`, many cmdlets print an error and the script goes on.
- `Set-StrictMode` turns a misspelled variable name into an error.
- Full cmdlet names, no aliases: `curl` and `ls` mean something else on another version or system.
- Syntax that 5.1 does not have: `&&`, `||`, `??`, `? :`, `ForEach-Object -Parallel`.

## Exit codes

`$ErrorActionPreference = 'Stop'` does not turn the exit code of another program into an error. Check it after every call:

```powershell
& git fetch --quiet
if ($LASTEXITCODE -ne 0) {
    Write-Output "git fetch failed ($LASTEXITCODE). Fix: check the remote"
    exit 1
}
```

- `$PSNativeCommandUseErrorActionPreference = $true` does it for you, only in PowerShell 7 (its default is `$false`). Some programs, such as `robocopy`, use codes above 0 for success.
- End the script with an explicit `exit <code>`: 0 = pass, 1 = check failed, 2 = the command or input cannot be used.
- Start it with `-File`. `-Command` turns every code other than 0 into 1:

```
powershell.exe -NoProfile -File .\check.ps1 -Path data
```

- Before 7.2, `2>&1` on a program turns its error text into error records; with `'Stop'` that can end the script even though the program succeeded. Set `'Continue'` around that one call.

## Paths and quotes

- `-LiteralPath` whenever the name comes from outside: `-Path` reads `[`, `]` and `*` as a pattern, so `report[1].txt` is not found.
- `Join-Path $dir $name` and `$PSScriptRoot` instead of text with `\` and the current folder.
- `'single quotes'` keep text as it is; `"double quotes"` replace `$name`. A property needs `"$($file.Name)"`.
- Pass arguments of a program as an array: `& $exe @arguments`. No `Invoke-Expression` on input.
- A command returns nothing, one item or an array. Wrap it when you count: `@(Get-ChildItem -LiteralPath $dir).Count`.

## Vietnamese and Japanese text in 5.1

| What | Trap | Do |
|---|---|---|
| The `.ps1` file | UTF-8 without BOM is read in the ANSI code page, so accented or Japanese text in the script is damaged | Save it as UTF-8 with BOM, or keep the script ASCII and read the texts from a data file |
| `>`, `>>`, `Out-File` | write UTF-16LE | Name it: `Out-File -LiteralPath $f -Encoding utf8` (with BOM in 5.1, without in 7) |
| `Set-Content`, `Get-Content` | use the ANSI code page when nothing is named | Always `-Encoding utf8` |
| Another tool rejects the BOM | 5.1 has no name for UTF-8 without BOM | `[IO.File]::WriteAllText($full, $text, (New-Object Text.UTF8Encoding($false)))` with a full path |
| Text from a program | decoded with the console code page | Set `[Console]::OutputEncoding = [Text.Encoding]::UTF8` before the call, when the program writes UTF-8 |

PowerShell 7 reads and writes UTF-8 without BOM by default. A script that runs on both names the encoding everywhere.

## Writing and deleting

- Dry run by default: without `-Apply`, print what would change. (`SupportsShouldProcess` with `-WhatIf` works the other way round: it writes unless asked not to.)
- Before `Remove-Item -Recurse`, stop when the variable is empty: `if ([string]::IsNullOrWhiteSpace($dir)) { exit 2 }`.
- Clean up in `try { … } finally { … }`.

## A script that can run again

- Look at the state before you write: `if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }`.
- Write to a temporary file in the same folder, then `Move-Item -LiteralPath $new -Destination $out -Force`.
- Run it twice: the second run changes nothing and exits 0.
