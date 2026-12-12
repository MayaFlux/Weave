# Weave graphics driver advisory v1. Reads installed driver records only.
function Get-WeaveGraphicsDriverRules {
    @'
# @WEAVE_DRIVER_RULES@
'@ | ConvertFrom-Json -ErrorAction Stop
}

function Get-WeaveGraphicsDriverAdvisories {
    param([object[]]$Drivers)
    if (-not $PSBoundParameters.ContainsKey('Drivers')) {
        $Drivers = @(Get-CimInstance Win32_PnPSignedDriver -Filter "DeviceClass = 'DISPLAY'" -OperationTimeoutSec 10 -ErrorAction Stop)
    }
    if (-not $Drivers.Count) { return }
    $driver = $Drivers[0]
    # Windows driver records cannot tell us which adapter MayaFlux will select.
    # Treat matching records for the same device as one, and skip ambiguous inventories.
    if ($Drivers.Count -gt 1) {
        foreach ($other in $Drivers) {
            if ([string]::IsNullOrWhiteSpace($driver.DeviceID) -or
                $other.DeviceID -ne $driver.DeviceID -or
                $other.DriverProviderName -ne $driver.DriverProviderName -or
                $other.DriverVersion -ne $driver.DriverVersion) { return }
        }
    }
    $rules = Get-WeaveGraphicsDriverRules
    $provider = ([string]$driver.DriverProviderName).Trim()
    $rule = $rules.vendors | Where-Object { $provider -match $_.providerPattern } | Select-Object -First 1
    if (-not $rule) { return }
    $raw = ([string]$driver.DriverVersion).Trim()
    $version = $null
    $kind = 'unknown'
    if ($raw -notmatch '^\d+\.\d+\.\d+\.\d+$' -or -not [version]::TryParse($raw, [ref]$version)) {
        $message = "The installed $($rule.name) graphics driver version could not be read."
    }
    elseif (-not $rule.minimumWindowsVersion) {
        $message = "$($rule.name) graphics driver $raw is installed. This driver has no verified version cutoff in Weave."
    }
    elseif ($version -lt [version]$rule.minimumWindowsVersion) {
        $kind = 'outdated'
        $message = "Your $($rule.name) graphics driver is older than the MayaFlux driver baseline. Installed: $raw. Baseline: $($rule.minimumWindowsVersion) ($($rule.release)). Install the latest driver available for your system."
    }
    else { return }
    [pscustomobject]@{ Vendor = $rule.name; Kind = $kind; Message = $message; Url = $rule.downloadUrl }
}

function Write-GraphicsDriverAdvisory {
    try {
        $notices = @(Get-WeaveGraphicsDriverAdvisories)
        if ($notices.Count) { Write-Host "`nGraphics driver advice" }
        foreach ($notice in $notices) {
            $status = if ($notice.Kind -eq 'outdated') { 'WARN' } else { 'INFO' }
            Write-ValidationResult $status $notice.Message $notice.Url
        }
    }
    catch { Write-ValidationResult 'WARN' 'Installed graphics driver versions could not be checked.' 'Include the Graphics section when reporting a graphics problem.' }
}
