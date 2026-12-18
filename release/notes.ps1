# Writes the CHANGELOG.md section for one version to a file, for the release notes and the
# updater manifest. Fails when the section is missing or empty, so a release can't go out
# without notes (the app shows the same section in its "What's new" window).
param(
  [Parameter(Mandatory)][string]$Version,
  [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$changelog = Get-Content "$root/CHANGELOG.md" -Raw -Encoding UTF8
$pattern = '(?ms)^## \[?v?' + [regex]::Escape($Version) + '\b\]?[^\r\n]*(?:\r?\n|\z)(.*?)(?=^## |\z)'
$match = [regex]::Match($changelog, $pattern)
$notes = if ($match.Success) { $match.Groups[1].Value.Trim() } else { '' }
if (!$notes) { throw "CHANGELOG.md needs a '## $Version' section with the release notes." }
New-Item -ItemType Directory -Force (Split-Path $Out -Parent) | Out-Null
[IO.File]::WriteAllText($Out, $notes, (New-Object System.Text.UTF8Encoding $false))
