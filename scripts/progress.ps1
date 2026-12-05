[CmdletBinding()]
param(
    # Fail (exit 1) instead of writing when generated progress files are stale.
    [switch]$Check,
    # Print FUN_ citations that do not match any retail function start.
    [switch]$ListUnresolved
)

# Regenerates RE-progress numbers from function citations in the port and notes.
# Inputs: docs/progress/retail-functions.csv (complete retail function census)
# and docs/progress/status.csv (manual per-function status overrides).
# docs/progress/validated.csv lists the functions an audit against retail
# compared (exported from the private audit; addresses only).
# Outputs: docs/progress/README.md, docs/progress/map.svg and the README.md
# block between the progress markers. Output is deterministic: no timestamps.

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$inv = [Globalization.CultureInfo]::InvariantCulture
$utf8 = New-Object Text.UTF8Encoding($false)

# Compare and generate with LF line endings: Windows checkouts may convert to CRLF.
function Read-Text([string]$Path) { [IO.File]::ReadAllText($Path, $utf8).Replace("`r`n", "`n") }

# ── Retail function census ─────────────────────────────────────────────────
$functions = @{}
foreach ($line in [IO.File]::ReadAllLines((Join-Path $root 'docs/progress/retail-functions.csv'), $utf8)) {
    if ($line -match '^\s*#' -or $line -match '^address,' -or -not $line.Trim()) { continue }
    $parts = $line.Split(',')
    $address = [Convert]::ToUInt32($parts[0].Substring(2), 16)
    $functions[$address] = $parts[2]
}
$game = @($functions.Keys | Where-Object { $functions[$_] -eq 'game' })

# ── Manual statuses ────────────────────────────────────────────────────────
$validStatuses = @('implemented', 'approximated', 'documented', 'not-needed')
$status = @{}
$statusNotes = @{}
$statusPath = Join-Path $root 'docs/progress/status.csv'
foreach ($line in [IO.File]::ReadAllLines($statusPath, $utf8)) {
    if ($line -match '^\s*#' -or $line -match '^address,' -or -not $line.Trim()) { continue }
    $parts = $line.Split(',', 3)
    $address = [Convert]::ToUInt32($parts[0].Trim().Substring(2), 16)
    $value = $parts[1].Trim()
    if ($validStatuses -notcontains $value) { throw "status.csv: unknown status '$value' for $($parts[0])" }
    if (-not $functions.ContainsKey($address)) { throw "status.csv: $($parts[0]) is not a retail function start" }
    $status[$address] = $value
    $statusNotes[$address] = if ($parts.Count -gt 2) { $parts[2].Trim() } else { '' }
}

$validated = New-Object 'Collections.Generic.HashSet[uint32]'
foreach ($line in [IO.File]::ReadAllLines((Join-Path $root 'docs/progress/validated.csv'), $utf8)) {
    if ($line -match '^\s*#' -or -not $line.Trim()) { continue }
    $address = [Convert]::ToUInt32($line.Trim().Substring(2), 16)
    if (-not $functions.ContainsKey($address)) { throw "validated.csv: $($line.Trim()) is not a retail function start" }
    [void]$validated.Add($address)
}

# ── Citations ──────────────────────────────────────────────────────────────
# FUN_0042D030, 0x0042D030 or a bare 0042D030; DAT_/LAB_ and longer hex are not
# function citations.
$citation = [regex]'(?<![0-9A-Za-z_])(FUN_|0x)?00(4[0-9A-Fa-f]{5})(?![0-9A-Fa-f])'
function Get-Citations([string[]]$Files) {
    $found = New-Object 'Collections.Generic.HashSet[uint32]'
    $unresolved = New-Object 'Collections.Generic.SortedSet[string]'
    # address -> file name -> occurrences, for the map's groups
    $byAddress = @{}
    foreach ($file in $Files) {
        $name = [IO.Path]::GetFileNameWithoutExtension($file)
        foreach ($match in $citation.Matches((Read-Text $file))) {
            $address = [Convert]::ToUInt32('004' + $match.Groups[2].Value.Substring(1), 16)
            if ($functions.ContainsKey($address)) {
                [void]$found.Add($address)
                if (-not $byAddress.ContainsKey($address)) { $byAddress[$address] = @{} }
                $byAddress[$address][$name] = 1 + [int]$byAddress[$address][$name]
            }
            elseif ($match.Groups[1].Value -eq 'FUN_') {
                [void]$unresolved.Add(('0x{0:X8}' -f $address) + "  " + $file.Substring($root.Length + 1))
            }
        }
    }
    return @{ Found = $found; Unresolved = $unresolved; ByAddress = $byAddress }
}
$codeFiles = @(Get-ChildItem (Join-Path $root 'crates') -Recurse -Filter *.rs | ForEach-Object FullName)
$docFiles = @(Get-ChildItem (Join-Path $root 'docs/re') -Filter *.md | ForEach-Object FullName)
$code = Get-Citations $codeFiles
$docs = Get-Citations $docFiles

$notNeeded = @($game | Where-Object { $status[$_] -eq 'not-needed' })
$scope = @($game | Where-Object { $status[$_] -ne 'not-needed' })
$codeCount = @($scope | Where-Object { $code.Found.Contains($_) }).Count
$anyCount = @($scope | Where-Object { $code.Found.Contains($_) -or $docs.Found.Contains($_) }).Count
$statusCounts = @{}
foreach ($name in $validStatuses) { $statusCounts[$name] = @($game | Where-Object { $status[$_] -eq $name }).Count }
$unresolved = @($code.Unresolved) + @($docs.Unresolved)

function Format-Count([int]$Value) { $Value.ToString('N0', $inv) }
function Format-Percent([int]$Part, [int]$Whole) {
    if ($Whole -eq 0) { return '0.0%' }
    (100.0 * $Part / $Whole).ToString('0.0', $inv) + '%'
}
$codePct = Format-Percent $codeCount $scope.Count
$anyPct = Format-Percent $anyCount $scope.Count

# ── Map ────────────────────────────────────────────────────────────────────
# Each game function belongs to the RE note that cites it most often (ties:
# the note citing fewer functions, then the name); catalog notes own nothing,
# and a function only they cite takes its nearest owned neighbour's note.
$catalogs = @('SMALL_FUNCTIONS', 'INFESTATION_CROSS_REFERENCE', 'PORT_FIDELITY_GAPS')
$noteTotals = @{}
foreach ($entry in $docs.ByAddress.Values) {
    foreach ($note in $entry.Keys) { $noteTotals[$note] = 1 + [int]$noteTotals[$note] }
}
$sortedGame = @($game | Sort-Object)
$owner = @{}
$adopted = New-Object 'Collections.Generic.HashSet[uint32]'
foreach ($address in $sortedGame) {
    if (-not $docs.ByAddress.ContainsKey($address)) { continue }
    $entry = $docs.ByAddress[$address]
    $best = @($entry.Keys | Where-Object { $catalogs -notcontains $_ } |
        Sort-Object @{ Expression = { $entry[$_] }; Descending = $true }, @{ Expression = { $noteTotals[$_] } }, @{ Expression = { $_ } })
    if ($best.Count -gt 0) { $owner[$address] = $best[0] }
}
$previous = $null
foreach ($address in $sortedGame) {
    if ($owner.ContainsKey($address)) { $previous = $owner[$address] } elseif ($previous) { $owner[$address] = $previous; [void]$adopted.Add($address) }
}
$next = $null
foreach ($address in ($sortedGame | Sort-Object -Descending)) {
    if ($owner.ContainsKey($address)) { $next = $owner[$address] } elseif ($next) { $owner[$address] = $next; [void]$adopted.Add($address) }
}
function Get-State([uint32]$Address) {
    if ($status[$Address] -eq 'not-needed') { 'omitted' }
    elseif ($code.Found.Contains($Address)) { 'code' }
    elseif ($docs.Found.Contains($Address)) { 'notes' }
    else { 'none' }
}
$groups = @{}
foreach ($address in $sortedGame) {
    $name = $owner[$address]
    if (-not $groups.ContainsKey($name)) { $groups[$name] = @{ Functions = @{}; Adopted = 0 } }
    $state = Get-State $address
    if ($adopted.Contains($address) -and ($state -eq 'notes' -or $state -eq 'none')) { $groups[$name].Adopted++ }
    $groups[$name].Functions[$state] = 1 + [int]$groups[$name].Functions[$state]
}
function Format-Group([string]$Note) {
    $text = ($Note -replace '_RUNTIME$', '').Replace('_', ' ').ToLowerInvariant()
    $text.Substring(0, 1).ToUpperInvariant() + $text.Substring(1)
}

# Tile map: one square per game function, a group per owning RE note, address
# order inside it, in the style of AnyPS5's progress.svg.
$tile = 8; $pitch = 10; $mapWidth = 1200; $groupGap = 14; $labelHeight = 12
$colors = [ordered]@{ validated = '#388bfd'; ported = '#2ea043'; none = '#30363d'; skipped = '#8e3b46' }
$legend = [ordered]@{ validated = 'validated against retail'; ported = 'ported (referenced by port code)'; none = 'not looked into'; skipped = 'skipped (status.csv not-needed)' }
$tileCounts = @{ validated = 0; ported = 0; none = 0; skipped = 0 }
$groupTiles = @{}
foreach ($address in $sortedGame) {
    $state = if ($status[$address] -eq 'not-needed') { 'skipped' }
    elseif ($validated.Contains($address)) { 'validated' }
    elseif ($code.Found.Contains($address)) { 'ported' }
    else { 'none' }
    $tileCounts[$state]++
    $name = $owner[$address]
    if (-not $groupTiles.ContainsKey($name)) { $groupTiles[$name] = New-Object 'Collections.Generic.List[string]' }
    $groupTiles[$name].Add($state)
}
$notesOnly = @($scope | Where-Object { -not $code.Found.Contains($_) -and -not $validated.Contains($_) -and $docs.Found.Contains($_) }).Count
function Format-Xml([string]$Text) { [Security.SecurityElement]::Escape($Text) }

# Shelf packing: biggest groups first, left to right, a new shelf when the row is full.
$blocks = @($groupTiles.Keys | ForEach-Object {
        $count = $groupTiles[$_].Count
        $cols = [Math]::Max(1, [int][Math]::Ceiling([Math]::Sqrt($count * 1.5)))
        $label = Format-Group $_
        [pscustomobject]@{ Name = $_; Count = $count; Cols = $cols; Rows = [int][Math]::Ceiling($count / $cols)
            Width = [Math]::Max($cols * $pitch, [Math]::Min(14, $label.Length) * 5.5) }
    } | Sort-Object @{ Expression = { $_.Count }; Descending = $true }, Name)
$headerHeight = 62
$x = 0.0; $y = [double]$headerHeight; $shelf = 0.0
$body = New-Object Text.StringBuilder
foreach ($block in $blocks) {
    if ($x -gt 0 -and $x + $block.Width -gt $mapWidth - 16) { $x = 0.0; $y += $shelf + $groupGap; $shelf = 0.0 }
    $name = $block.Name
    $nValidated = @($groupTiles[$name] | Where-Object { $_ -eq 'validated' }).Count
    $nInScope = @($groupTiles[$name] | Where-Object { $_ -ne 'skipped' }).Count
    $title = Format-Xml ("$(Format-Group $name): $nValidated/$nInScope validated")
    $gx = 8 + $x
    [void]$body.Append("<g><title>$title</title>`n")
    $label = Format-Group $name
    if ($label.Length -gt 14) { $label = $label.Substring(0, 13) + [char]0x2026 }
    [void]$body.Append("<text x=`"$gx`" y=`"$($y + 9)`" fill=`"#8b949e`" font-size=`"9`">$(Format-Xml $label)</text>`n")
    for ($i = 0; $i -lt $block.Count; $i++) {
        $tx = $gx + ($i % $block.Cols) * $pitch
        $ty = $y + $labelHeight + [Math]::Floor($i / $block.Cols) * $pitch
        [void]$body.Append("<rect x=`"$tx`" y=`"$ty`" width=`"$tile`" height=`"$tile`" fill=`"$($colors[$groupTiles[$name][$i]])`"/>`n")
    }
    [void]$body.Append("</g>`n")
    $shelf = [Math]::Max($shelf, $labelHeight + $block.Rows * $pitch)
    $x += $block.Width + $groupGap
}
$mapHeight = [int]($y + $shelf + 12)
$svg = New-Object Text.StringBuilder
[void]$svg.Append("<svg xmlns=`"http://www.w3.org/2000/svg`" width=`"$mapWidth`" height=`"$mapHeight`" viewBox=`"0 0 $mapWidth $mapHeight`" font-family=`"Segoe UI, Helvetica, Arial, sans-serif`" font-size=`"12`">`n")
[void]$svg.Append("<rect width=`"$mapWidth`" height=`"$mapHeight`" fill=`"#0d1117`"/>`n")
[void]$svg.Append("<text x=`"8`" y=`"18`" fill=`"#e6edf3`" font-size=`"13`">V2000: $(Format-Count $game.Count) retail functions, one square each, grouped by owning RE note</text>`n")
# A state no square has drops out of the counts and the legend.
$shown = @($legend.Keys | Where-Object { $tileCounts[$_] -gt 0 })
$short = @{ validated = 'validated'; ported = 'ported'; none = 'not looked into'; skipped = 'skipped' }
[void]$svg.Append("<text x=`"8`" y=`"36`" fill=`"#8b949e`">$(($shown | ForEach-Object { "$(Format-Count $tileCounts[$_]) $($short[$_])" }) -join ', ')</text>`n")
$legendX = 8
foreach ($state in $shown) {
    [void]$svg.Append("<rect x=`"$legendX`" y=`"44`" width=`"$tile`" height=`"$tile`" fill=`"$($colors[$state])`"/>")
    [void]$svg.Append("<text x=`"$($legendX + 14)`" y=`"52`" fill=`"#8b949e`" font-size=`"11`">$(Format-Xml $legend[$state])</text>`n")
    $legendX += 40 + 6 * $legend[$state].Length
}
[void]$svg.Append($body.ToString())
[void]$svg.Append("</svg>`n")

# The groups with the most functions the code doesn't reference yet.
$gaps = @($groups.Keys | ForEach-Object {
        [pscustomobject]@{ Name = $_; Left = [int]$groups[$_].Functions['notes'] + [int]$groups[$_].Functions['none']; Adopted = $groups[$_].Adopted; Code = [int]$groups[$_].Functions['code'] }
    } | Where-Object { $_.Left -gt 0 } | Sort-Object @{ Expression = { $_.Left }; Descending = $true }, Name | Select-Object -First 10)
$gapRows = ($gaps | ForEach-Object {
        "| [$(Format-Group $_.Name)](../re/$($_.Name).md) | $(Format-Count $_.Left) | $(Format-Count $_.Adopted) | $(Format-Count $_.Code) |"
    }) -join "`n"
$omittedReasons = @($notNeeded | Group-Object { $statusNotes[$_] } | Sort-Object @{ Expression = { $_.Count }; Descending = $true }, Name)
$omittedRows = if ($omittedReasons.Count -gt 0) {
    ($omittedReasons | ForEach-Object { "| $($_.Name) | $(Format-Count $_.Count) |" }) -join "`n"
} else { '| (none) | 0 |' }

# ── Generated outputs ──────────────────────────────────────────────────────
# A static shields.io badge with the numbers in its URL: it needs no fetch from
# the repository, so it also renders while the repository is private.
function Format-BadgePart([string]$Text) { [uri]::EscapeDataString($Text).Replace('-', '--') }
$badgeUrl = 'https://img.shields.io/badge/' + (Format-BadgePart 'RE coverage') + '-' +
    (Format-BadgePart "$codePct code / $anyPct notes") + '-orange'
$block = @"
<!-- progress:start -->
[![RE coverage]($badgeUrl)](docs/progress/README.md)

Of the **$(Format-Count $scope.Count)** game functions in retail ``V2000.EXE`` the port
covers ([$(Format-Count $notNeeded.Count) omitted](docs/progress/README.md#omitted)),
**$(Format-Count $codeCount) ($codePct)** are referenced by the port's code and
**$(Format-Count $anyCount) ($anyPct)** by its code or RE notes.
[How this is measured](docs/progress/README.md).

[![Map of the retail functions, one square each](docs/progress/map.svg)](docs/progress/README.md#map)
<!-- progress:end -->
"@

$report = @"
# Reverse-engineering progress

> Generated by ``scripts/progress.ps1``. Do not edit by hand.

OpenV2K is a reimplementation in Rust: none of it is recompiled into the
original binary. A separate, unpublished matching decompilation does that: it
rebuilds ``V2000.EXE`` from C with Frontier's compiler (Visual C++ 5.0). As of
2026-12-05, 1,742 game functions compile byte-identical to retail and 549 more
are close but not exact; the other 112 still run from retail's bytes. Relinking
retail with the exact matches swapped in gives a byte-identical executable. The
port is checked against it, but it isn't counted below. This report counts which
retail functions the port's code and RE notes cite by address (for example
``FUN_0042D030``), as OpenInfestation's report does for Infestation.

| Measure | Functions | Share |
|---|---:|---:|
| Game functions in retail ``V2000.EXE`` | $(Format-Count $game.Count) | |
| Marked not needed (excluded below) | $(Format-Count $notNeeded.Count) | |
| Validated against retail (not skipped) | $(Format-Count $tileCounts['validated']) | |
| **Referenced by port code** | **$(Format-Count $codeCount)** | **$codePct** |
| Referenced by code or RE notes | $(Format-Count $anyCount) | $anyPct |
| Library functions (CRT, DirectX stubs; not counted) | $(Format-Count ($functions.Count - $game.Count)) | |

Manual statuses from [``status.csv``](status.csv):

| Status | Functions |
|---|---:|
| implemented | $(Format-Count $statusCounts['implemented']) |
| approximated | $(Format-Count $statusCounts['approximated']) |
| documented | $(Format-Count $statusCounts['documented']) |
| not-needed | $(Format-Count $statusCounts['not-needed']) |

$(Format-Count $unresolved.Count) ``FUN_`` citations don't match a retail function
start. Run ``scripts/progress.ps1 -ListUnresolved`` to list them.

## Map

![Map of retail V2000.EXE's game functions, one square each](map.svg)

Each square is one retail function, in address order inside the RE note that
cites its functions most often (hover a group for its validated count).
Blue is validated against retail, green is ported (referenced by port code),$(if ($tileCounts['none'] -gt 0) { "`ngray is not looked into," }) and muted red is skipped (``not-needed``). Validated
means a private audit compared the function with retail and no open divergence
still cites it ([``validated.csv``](validated.csv)).$(if ($notesOnly -gt 0) { " $(Format-Count $notesOnly) functions that only RE notes cite show as gray." }) A function only catalog notes cite (small functions,
the Infestation cross-reference, the fidelity-gap list) joins its nearest
neighbour's note.

Where the code's references are thinnest:

| Note | Not referenced by code | Of them, its neighbours | Referenced |
|---|---:|---:|---:|
$gapRows

## Omitted

Functions marked ``not-needed`` in [``status.csv``](status.csv) leave the
denominator, each with its reason: the never-installed
[Direct3D table](../re/DIRECT3D_TABLE.md), FGDK
[module glue](../re/PLATFORM_RUNTIME.md#modules), the platform layer
[the port replaces](../re/PLATFORM_RUNTIME.md#what-the-port-replaces) and
[census entries that are not routines](../re/SMALL_FUNCTIONS.md#census-artifacts):

| Reason | Functions |
|---|---:|
$omittedRows

## Method

- [``retail-functions.csv``](retail-functions.csv) lists every function start in
  the retail executable. It comes from a Ghidra census that combines
  auto-analysis with seeding from callback tables, already-cited addresses and
  uncovered code gaps, plus a few handlers seeded by hand. Functions
  cover 96% of ``.text``; most of the rest is padding or data tables, and the
  census extends fallthrough tails before sizing them (see
  [`SMALL_FUNCTIONS.md`](../re/SMALL_FUNCTIONS.md#census-artifacts)). Everything
  from the first linker-placed library import stub (``0x004AC5A0``) onward
  counts as library code.
- A function counts as *referenced* when a Rust source file under ``crates/``
  (for code) or a note under ``docs/re/`` cites its start address. A citation
  means the port or the notes deal with that function. It doesn't prove that
  every behavior of the function is reproduced. Addresses in the demo
  executable are written ``DEMO_0040C6C0``, which the count skips.
- ``status.csv`` records judgments the citation count can't make:
  ``implemented``, ``approximated``, ``documented`` and ``not-needed``.
  ``not-needed`` removes a function from the denominator, for example code
  retail never runs or the platform code SDL replaces.
- The numbers are regenerated on every commit by the ``.githooks/pre-commit``
  hook. ``scripts/check.ps1`` runs ``scripts/progress.ps1 -Check`` and fails if they are stale.
"@

$readmePath = Join-Path $root 'README.md'
$readme = Read-Text $readmePath
$markers = [regex]'(?s)<!-- progress:start -->.*?<!-- progress:end -->'
if (-not $markers.IsMatch($readme)) { throw 'README.md is missing the progress markers' }
$newReadme = $markers.Replace($readme, { param($m) $block.Replace("`r`n", "`n") }, 1)

$outputs = [ordered]@{
    'docs/progress/README.md' = $report.Replace("`r`n", "`n") + "`n"
    'docs/progress/map.svg' = $svg.ToString()
    'README.md' = $newReadme
}

if ($ListUnresolved) { $unresolved | ForEach-Object { Write-Output $_ } }

$stale = @()
foreach ($relative in $outputs.Keys) {
    $path = Join-Path $root $relative
    $current = if (Test-Path -LiteralPath $path) { Read-Text $path } else { '' }
    if ($current -ne $outputs[$relative]) {
        $stale += $relative
        if (-not $Check) { [IO.File]::WriteAllText($path, $outputs[$relative], $utf8) }
    }
}
if ($Check) {
    if ($stale.Count -gt 0) {
        Write-Error ("Progress numbers are stale: " + ($stale -join ', ') + ". Run scripts/progress.ps1 and commit the result.")
        exit 1
    }
    Write-Output "Progress up to date: code $codePct, code or notes $anyPct."
}
else {
    # One changed path per line, consumed by the pre-commit hook.
    $stale | ForEach-Object { Write-Output $_ }
}
