[CmdletBinding()]
param(
    [switch]$RequireAuditTools
)

$ErrorActionPreference = "Stop"
Import-Module (Join-Path $PSScriptRoot "supply-chain.psm1") -Force
$ProjectRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
# OPS-24: the common evidence header (commit, tree, version, times).
Import-Module (Join-Path $PSScriptRoot "evidence.psm1") -Force
$EvidenceStartedAt = [DateTimeOffset]::UtcNow.ToString("o")
$TauriRoot = Join-Path $ProjectRoot "src-tauri"
$ProjectRootUri = [Uri]::new("$ProjectRoot\")
$Stamp = [DateTimeOffset]::UtcNow.ToString("yyyyMMddTHHmmssZ")
$EvidenceDirectory = Join-Path $ProjectRoot ".local\validation\supply-chain\$Stamp"
New-Item -ItemType Directory -Path $EvidenceDirectory -Force | Out-Null

function Relative-Path {
    param([string]$Path)
    $ProjectRootUri.MakeRelativeUri([Uri]$Path).ToString().Replace("%20", " ")
}

function Run-JsonCommand {
    param(
        [string]$Label,
        [string]$Executable,
        [string[]]$Arguments,
        [string]$WorkingDirectory,
        [string]$OutputPath
    )
    $SafeLabel = $Label -replace "[^a-zA-Z0-9.-]", "-"
    $StdoutPath = Join-Path $EvidenceDirectory "$SafeLabel.stdout.txt"
    $StderrPath = Join-Path $EvidenceDirectory "$SafeLabel.stderr.txt"
    Push-Location $WorkingDirectory
    try {
        $Process = Start-Process -FilePath $Executable -ArgumentList $Arguments -WorkingDirectory $WorkingDirectory `
            -RedirectStandardOutput $StdoutPath -RedirectStandardError $StderrPath -Wait -PassThru -NoNewWindow
        $ExitCode = $Process.ExitCode
    }
    finally {
        Pop-Location
    }
    $Stdout = if (Test-Path -LiteralPath $StdoutPath) { Get-Content -Encoding UTF8 -LiteralPath $StdoutPath -Raw } else { "" }
    $Stderr = if (Test-Path -LiteralPath $StderrPath) { Get-Content -Encoding UTF8 -LiteralPath $StderrPath -Raw } else { "" }
    [System.IO.File]::WriteAllText($OutputPath, ($Stdout + $Stderr), [System.Text.UTF8Encoding]::new($false))
    [ordered]@{
        status = if ($ExitCode -eq 0) { "passed" } else { "failed" }
        exitCode = $ExitCode
        evidence = Relative-Path $OutputPath
    }
}

$Results = [ordered]@{}
$FailureMessage = $null
try {
    $NpmAuditPath = Join-Path $EvidenceDirectory "npm-audit.json"
    $Results.npmAudit = Run-JsonCommand "npm audit" "npm.cmd" @("audit", "--json", "--omit=optional") $ProjectRoot $NpmAuditPath
    try {
        $NpmAudit = Get-Content -Encoding UTF8 -LiteralPath $NpmAuditPath -Raw | ConvertFrom-Json
        $Vulnerabilities = $NpmAudit.metadata.vulnerabilities
        $TotalVulnerabilities = @($Vulnerabilities.PSObject.Properties | ForEach-Object { [int]$_.Value } | Measure-Object -Sum).Sum
        $Results.npmAudit.vulnerabilityCount = [int]$TotalVulnerabilities
        if ($TotalVulnerabilities -gt 0) { throw "npm audit reporta $TotalVulnerabilities vulnerabilidad(es)." }
    }
    catch {
        $Results.npmAudit.parseError = $_.Exception.Message
    }
    # OPS-01: vulnerabilities, an unreadable report or a non-zero exit always fail.
    if ($Results.npmAudit.status -ne "passed" -or $Results.npmAudit.Contains("parseError")) {
        $Results.npmAudit.status = "failed"
        throw "npm audit falló (código $($Results.npmAudit.exitCode)). Evidencia: $($Results.npmAudit.evidence)"
    }

    $CargoAuditCommand = Get-Command cargo-audit -ErrorAction SilentlyContinue
    if ($null -eq $CargoAuditCommand) {
        $Results.cargoAudit = [ordered]@{ status = "unavailable"; reason = "cargo-audit no está instalado" }
        if ($RequireAuditTools) { throw "Falta cargo-audit. Instala cargo-audit o ejecuta sin -RequireAuditTools para conservar un estado no bloqueante." }
    }
    else {
        $CargoAuditPath = Join-Path $EvidenceDirectory "cargo-audit.json"
        # OPS-17: the same exceptions, each with its reason, as deny.toml.
        $DenyToml = Get-Content -Encoding UTF8 -LiteralPath (Join-Path $TauriRoot "deny.toml") -Raw
        $AuditArguments = @("audit", "--json")
        foreach ($Advisory in (Get-DenyIgnoredAdvisories $DenyToml)) {
            $AuditArguments += @("--ignore", $Advisory)
        }
        $Results.cargoAudit = Run-JsonCommand "cargo audit" "cargo.exe" $AuditArguments $TauriRoot $CargoAuditPath
        if ($Results.cargoAudit.status -ne "passed") { throw "cargo audit falló. Evidencia: $(Relative-Path $CargoAuditPath)" }
        $CargoAuditStdoutPath = Join-Path $EvidenceDirectory "cargo-audit.stdout.txt"
        try {
            $CargoAuditDocument = Get-Content -Encoding UTF8 -LiteralPath $CargoAuditStdoutPath -Raw | ConvertFrom-Json
            $Results.cargoAudit.vulnerabilityCount = @($CargoAuditDocument.vulnerabilities.list).Count
            $Results.cargoAudit.unmaintainedCount = @($CargoAuditDocument.warnings.unmaintained | Where-Object { $null -ne $_ }).Count
            $Results.cargoAudit.unsoundCount = @($CargoAuditDocument.warnings.unsound | Where-Object { $null -ne $_ }).Count
            $Results.cargoAudit.ignoredAdvisories = @($CargoAuditDocument.settings.ignore)
        }
        catch {
            throw "cargo audit no produjo JSON parseable. Evidencia: $(Relative-Path $CargoAuditPath)"
        }
    }

    $CargoDenyCommand = Get-Command cargo-deny -ErrorAction SilentlyContinue
    if ($null -eq $CargoDenyCommand) {
        $Results.cargoDeny = [ordered]@{ status = "unavailable"; reason = "cargo-deny no está instalado" }
        if ($RequireAuditTools) { throw "Falta cargo-deny. Instala cargo-deny o ejecuta sin -RequireAuditTools para conservar un estado no bloqueante." }
    }
    else {
        $CargoDenyPath = Join-Path $EvidenceDirectory "cargo-deny.log"
        $Results.cargoDeny = Run-JsonCommand "cargo deny" $CargoDenyCommand.Source @("--format", "json", "check") $TauriRoot $CargoDenyPath
        if ($Results.cargoDeny.status -ne "passed") { throw "cargo deny falló. Evidencia: $(Relative-Path $CargoDenyPath)" }
    }

    $SecretsPath = Join-Path $EvidenceDirectory "secrets.json"
    $SecretsScript = Join-Path $ProjectRoot "tools\check-secrets.ps1"
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $SecretsScript -OutputPath $SecretsPath
    if ($LASTEXITCODE -ne 0) { throw "El escaneo de secretos falló." }
    $Results.secrets = [ordered]@{ status = "passed"; evidence = Relative-Path $SecretsPath }

    $NoticesScript = Join-Path $ProjectRoot "tools\generate-third-party-notices.ps1"
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $NoticesScript -Check
    if ($LASTEXITCODE -ne 0) { throw "El inventario de third-party notices está desactualizado." }
    $Results.thirdPartyNotices = [ordered]@{ status = "passed"; path = "THIRD_PARTY_NOTICES.md" }

    $NetworkCheck = Join-Path $ProjectRoot "tools\check-network-policy.mjs"
    & node.exe $NetworkCheck
    if ($LASTEXITCODE -ne 0) { throw "La política de red/telemetría falló." }
    $Results.networkPolicy = [ordered]@{ status = "passed"; path = "tools/check-network-policy.mjs" }
}
catch {
    $FailureMessage = $_.Exception.Message
}

# OPS-01: the overall status comes from the partial results, and the summary
# is written whether the run passed or not.
$Overall = Get-SupplyChainStatus $Results $FailureMessage
$OverallStatus = $Overall.status
$FailedChecks = $Overall.failedChecks

$Document = [ordered]@{
    schemaVersion = 1
    status = $OverallStatus
    failedChecks = $FailedChecks
    skippedChecks = $Overall.skippedChecks
    failure = $FailureMessage
    requireAuditTools = [bool]$RequireAuditTools
    generatedAt = [DateTimeOffset]::UtcNow.ToString("o")
    results = $Results
    evidenceDirectory = Relative-Path $EvidenceDirectory
}
$SummaryPath = Join-Path $EvidenceDirectory "summary.json"
$Document | Add-EvidenceHeader -Root $ProjectRoot -StartedAt $EvidenceStartedAt | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $SummaryPath -Encoding utf8
if ($OverallStatus -eq "passed-with-skips") {
    # OPS-17: not a failure without -RequireAuditTools, but never worded as a full pass.
    Write-Host "Supply chain aprobado con omisiones: $($Overall.skippedChecks -join ', ') no se ejecutó. Evidencia: $(Relative-Path $SummaryPath)"
    exit 0
}
if ($OverallStatus -ne "passed") {
    $Reason = if ($null -ne $FailureMessage) { $FailureMessage } else { "fallaron: $($FailedChecks -join ', ')" }
    Write-Error "Supply chain falló: $Reason Evidencia: $(Relative-Path $SummaryPath)" -ErrorAction Continue
    exit 1
}
Write-Host "Supply chain aprobado. Evidencia: $(Relative-Path $SummaryPath)"
