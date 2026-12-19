# Install or refresh the MayaFlux autonomous guide as the `mayaflux` skill beside this skill.
#
# Usage: powershell -ExecutionPolicy Bypass -File fetch-guide.ps1 [ref]
#   ref: a branch or tag of https://github.com/MayaFlux/autonomous-guide (default: main)
#
# Prints one of: "installed <sha>", "updated <old> -> <sha>", "current <sha>",
# "kept: ..." or "failed: ...". Exits non-zero only on failure. A `mayaflux`
# folder with no .guide-revision file was put there by hand and is kept.

param([string]$Ref = 'main')
$ErrorActionPreference = 'Stop'
$repository = 'MayaFlux/autonomous-guide'
$skills = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$target = Join-Path $skills 'mayaflux'
$marker = Join-Path $target '.guide-revision'

function Fail([string]$message) {
    Write-Output "failed: $message"
    exit 1
}

try {
    $sha = (Invoke-RestMethod -Uri "https://api.github.com/repos/$repository/commits/$Ref" `
        -Headers @{ Accept = 'application/vnd.github.sha' } -TimeoutSec 20).ToString().Trim()
} catch {
    Fail "could not reach GitHub for $Ref"
}
if ($sha -notmatch '^[0-9a-f]{40}$') { Fail "unexpected answer for $Ref" }

if ((Test-Path -LiteralPath $target -PathType Container) -and -not (Test-Path -LiteralPath $marker)) {
    Write-Output "kept: $target was installed by hand"
    exit 0
}
$previous = ''
if (Test-Path -LiteralPath $marker) { $previous = (Get-Content -LiteralPath $marker -Raw).Trim() }
if ($previous -eq $sha) {
    Write-Output "current $sha"
    exit 0
}

$work = Join-Path $skills (".mayaflux-guide." + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $archive = Join-Path $work 'guide.zip'
    try {
        Invoke-WebRequest -Uri "https://codeload.github.com/$repository/zip/$sha" -OutFile $archive -TimeoutSec 120 -UseBasicParsing
        Expand-Archive -LiteralPath $archive -DestinationPath $work
    } catch {
        Fail "download of $sha failed"
    }
    $source = Join-Path $work "autonomous-guide-$sha\mayaflux"
    if (-not (Test-Path -LiteralPath (Join-Path $source 'SKILL.md'))) { Fail 'the archive has no mayaflux/SKILL.md' }
    Set-Content -LiteralPath (Join-Path $source '.guide-revision') -Value $sha -NoNewline

    $aside = Join-Path $work 'previous'
    if (Test-Path -LiteralPath $target) { Move-Item -LiteralPath $target -Destination $aside }
    try {
        Move-Item -LiteralPath $source -Destination $target
    } catch {
        if (Test-Path -LiteralPath $aside) { Move-Item -LiteralPath $aside -Destination $target }
        Fail 'cannot put the guide in place'
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

if ($previous) { Write-Output "updated $previous -> $sha" } else { Write-Output "installed $sha" }
