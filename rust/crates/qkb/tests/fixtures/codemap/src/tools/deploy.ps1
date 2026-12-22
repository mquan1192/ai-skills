param([string]$Target)

function Get-Thing {
    param([int]$Id)
    # comment with { brace
    $s = "text } here"
    return $Id
}

function Set-Thing($Name) {
    Write-Host $Name
}
