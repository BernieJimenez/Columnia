# Backs up and restores the real Columnia app data around native smokes.
# The smokes drive the installed-profile app, which writes to
# %APPDATA%\app.columnia.desktop; an aborted run used to leave synthetic
# projects or tasks in the person's catalog. The backup lives in the system
# temp directory, never under the repository, and is deleted after restoring.
# Restore only after every app process created by the smoke has exited.
#
# OPS-06: a pointer file records the pending backup, so a run killed before
# its restore is noticed by the next one instead of backing up the
# contaminated store as the "original". The backup is only deleted once the
# store matches it, and every failure names the backup path.

function Get-ColumniaAppDataGuardPointer {
    Join-Path ([System.IO.Path]::GetTempPath()) "columnia-appdata-guard.pending.json"
}

function Get-DirectoryFingerprint {
    param([string]$Path)
    $files = @(Get-ChildItem -LiteralPath $Path -Recurse -File -Force)
    $bytes = ($files | Measure-Object -Property Length -Sum).Sum
    return "$($files.Count) archivos, $([long]$bytes) bytes"
}

function Backup-ColumniaAppData {
    $source = Join-Path $env:APPDATA "app.columnia.desktop"
    $pointer = Get-ColumniaAppDataGuardPointer
    if (Test-Path -LiteralPath $pointer -PathType Leaf) {
        $pending = Get-Content -Encoding UTF8 -LiteralPath $pointer -Raw | ConvertFrom-Json
        if ($pending.source -eq $source -and (-not $pending.existed -or (Test-Path -LiteralPath $pending.backup))) {
            $fix = if ($pending.existed) { "la copia original está en '$($pending.backup)': restáurala a mano en '$source'" } else { "'$source' no existía antes: bórrala" }
            throw "Una ejecución anterior no restauró los datos de Columnia; $fix y borra '$pointer'."
        }
        Remove-Item -LiteralPath $pointer -Force
    }
    $running = @(Get-Process -Name "columnia" -ErrorAction SilentlyContinue | Where-Object {
        # Builds under src-tauri\target are the smokes' own; the preflight stops them.
        $_.Path -and $_.Path -notlike "*\src-tauri\target\*"
    })
    if ($running.Count -gt 0) {
        throw "Columnia está abierta ($($running[0].Path)); ciérrala antes del smoke para que la copia de sus datos sea coherente."
    }
    $backup = Join-Path ([System.IO.Path]::GetTempPath()) ("columnia-appdata-" + [Guid]::NewGuid().ToString("N"))
    $existed = Test-Path -LiteralPath $source -PathType Container
    if ($existed) {
        Copy-Item -LiteralPath $source -Destination $backup -Recurse -Force
        $expected = Get-DirectoryFingerprint $source
        $copied = Get-DirectoryFingerprint $backup
        if ($copied -ne $expected) {
            Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue
            throw "La copia de seguridad de los datos de Columnia quedó incompleta ($copied de $expected); no se ejecuta el smoke."
        }
    }
    [ordered]@{ source = $source; backup = $backup; existed = $existed } |
        ConvertTo-Json | Set-Content -LiteralPath $pointer -Encoding utf8
    return [pscustomobject]@{
        Source = $source
        Backup = $backup
        Existed = $existed
    }
}

# Every folder and file under a path. The time is part of a file's identity, so
# a restored store also passes Compare-ColumniaMachineState.
function Get-DirectoryManifest {
    param([string]$Path)
    $manifest = @{}
    foreach ($item in @(Get-ChildItem -LiteralPath $Path -Recurse -Force -ErrorAction Stop)) {
        $manifest[$item.FullName.Substring($Path.Length).TrimStart('\')] = if ($item.PSIsContainer) { "carpeta" } else {
            # Opening it alone also proves that nothing holds the file.
            $stream = [System.IO.File]::Open($item.FullName, "Open", "Read", "None")
            try { $hash = [BitConverter]::ToString([System.Security.Cryptography.SHA256]::Create().ComputeHash($stream)) }
            finally { $stream.Dispose() }
            "$($item.LastWriteTimeUtc.Ticks)|$hash"
        }
    }
    return $manifest
}

function Get-ManifestDifferences {
    param([hashtable]$Expected, [hashtable]$Actual)
    @(@($Expected.Keys) + @($Actual.Keys) | Sort-Object -Unique | Where-Object { $Expected[$_] -ne $Actual[$_] })
}

# The builds that the smokes launch.
$ColumniaSmokeExecutables = "*\src-tauri\target\*"

# Restores file by file and never moves or deletes the store folder. Under a
# packaged app (the Claude desktop app) %APPDATA% has two layers: moving the
# private folder uncovers the real one, left by a Columnia opened outside. The
# copy then landed inside it and the rollback deleted it (2026-12-25 and 27).
#
# Windows can keep a file of the store open for a moment after the app exits,
# and a late process can still write: it retries until the deadline, and only
# deletes the backup once the store has matched it twice in a row.
function Restore-ColumniaAppData {
    param([object]$Guard, [int]$TimeoutSeconds = 20)

    if ($null -eq $Guard) {
        return $false
    }
    $deadline = [DateTimeOffset]::UtcNow.AddSeconds($TimeoutSeconds)
    $matched = 0
    while ($matched -lt 2) {
        $reason = $null
        $retry = $true
        # A long copy that ends past the deadline still gets its check.
        $passStart = [DateTimeOffset]::UtcNow
        try {
            $running = @(Get-Process -Name "columnia" -ErrorAction SilentlyContinue | Where-Object { $_.Path -like $ColumniaSmokeExecutables })
            if ($running.Count -gt 0) { throw "Columnia sigue abierta ($($running[0].Path), proceso $($running[0].Id))" }

            $expected = @{}
            if ($Guard.Existed) {
                if (-not (Test-Path -LiteralPath $Guard.Backup -PathType Container)) {
                    $retry = $false
                    throw "no se encuentra la copia"
                }
                $expected = Get-DirectoryManifest $Guard.Backup
                [void][System.IO.Directory]::CreateDirectory($Guard.Source)
            }
            $actual = @{}
            if (Test-Path -LiteralPath $Guard.Source) { $actual = Get-DirectoryManifest $Guard.Source }
            $differences = @(Get-ManifestDifferences -Expected $expected -Actual $actual)
            if ($differences.Count -eq 0) {
                $matched++
            }
            else {
                $matched = 0
                $reason = "no coincide con la copia: $($differences -join ', ')"
                # Parents sort before their children: remove from the end, create from the start.
                foreach ($name in @($differences | Where-Object { $actual.ContainsKey($_) -and -not $expected.ContainsKey($_) } | Sort-Object -Descending)) {
                    Remove-Item -LiteralPath (Join-Path $Guard.Source $name) -Recurse -Force -ErrorAction Stop
                }
                foreach ($name in @($differences | Where-Object { $expected.ContainsKey($_) })) {
                    $target = Join-Path $Guard.Source $name
                    if ($expected[$name] -eq "carpeta") { [void][System.IO.Directory]::CreateDirectory($target) }
                    else { Copy-Item -LiteralPath (Join-Path $Guard.Backup $name) -Destination $target -Force -ErrorAction Stop }
                }
            }
        }
        catch {
            $matched = 0
            $reason = $_.Exception.Message
        }
        if ($null -ne $reason -and (-not $retry -or $passStart -ge $deadline)) {
            throw "No se pudieron restaurar los datos de Columnia: '$($Guard.Source)' sigue en uso tras $TimeoutSeconds segundos o no se pudo copiar ($reason). La copia original sigue en '$($Guard.Backup)'."
        }
        if ($matched -lt 2) { Start-Sleep -Milliseconds 250 }
    }
    if ($Guard.Existed) {
        Remove-Item -LiteralPath $Guard.Backup -Recurse -Force -ErrorAction SilentlyContinue
    }
    elseif (Test-Path -LiteralPath $Guard.Source) {
        # Empty by now: the store did not exist before the smoke.
        Remove-Item -LiteralPath $Guard.Source -Recurse -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath (Get-ColumniaAppDataGuardPointer) -Force -ErrorAction SilentlyContinue
    return $true
}
# OPS-02: the NSIS installer writes per-user keys and shortcuts that every
# Columnia install shares; the smoke must leave them as it found them.
$ColumniaRegistryKeys = @(
    "HKCU:\Software\columnia",
    "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Columnia"
)
$ColumniaShortcuts = @(
    (Join-Path ([Environment]::GetFolderPath("Programs")) "Columnia.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "Columnia.lnk")
)

function Get-ColumniaRegistrySnapshot {
    $lines = [System.Collections.Generic.List[string]]::new()
    foreach ($root in $ColumniaRegistryKeys) {
        if (-not (Test-Path -LiteralPath $root)) { continue }
        foreach ($key in @(Get-Item -LiteralPath $root) + @(Get-ChildItem -LiteralPath $root -Recurse)) {
            $lines.Add($key.Name)
            foreach ($valueName in $key.GetValueNames()) {
                $lines.Add("$($key.Name)\[$valueName]=$($key.GetValue($valueName))")
            }
        }
    }
    foreach ($shortcut in $ColumniaShortcuts) {
        if (Test-Path -LiteralPath $shortcut) { $lines.Add("shortcut:$shortcut") }
    }
    return $lines.ToArray()
}

# OPS-25: what a smoke must leave as it found it: the per-user registration,
# the shortcuts and %APPDATA%\app.columnia.desktop (path, size and time of
# every file, so a change of the same size is seen too).
function Get-ColumniaMachineState {
    $appData = Join-Path $env:APPDATA "app.columnia.desktop"
    $files = @()
    if (Test-Path -LiteralPath $appData -PathType Container) {
        $files = @(Get-ChildItem -LiteralPath $appData -Recurse -File -Force | ForEach-Object {
            "appdata:$($_.FullName.Substring($appData.Length).TrimStart('\'))|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)"
        })
    }
    return [pscustomobject]@{
        Lines = @(Get-ColumniaRegistrySnapshot) + $files
    }
}

function Compare-ColumniaMachineState {
    param([object]$Before, [object]$After)
    @($After.Lines | Where-Object { $Before.Lines -notcontains $_ } | ForEach-Object { "+ $_" }) +
        @($Before.Lines | Where-Object { $After.Lines -notcontains $_ } | ForEach-Object { "- $_" })
}

function Assert-NoInstalledColumniaRunning {
    $running = @(Get-Process -Name "columnia" -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and $_.Path -notlike "*\src-tauri\target\*"
    })
    if ($running.Count -gt 0) {
        throw "Columnia está abierta ($($running[0].Path)); ciérrala antes del smoke."
    }
}
