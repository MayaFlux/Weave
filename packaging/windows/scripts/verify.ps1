param([Parameter(Mandatory)][string]$Package, [switch]$SkipGui, [switch]$AllowMissingGpu)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'Package validation requires Windows and PowerShell 7.' }
. (Join-Path $PSScriptRoot 'pe.ps1')
. (Join-Path $PSScriptRoot 'gui.ps1')
if ($SkipGui -and $AllowMissingGpu) { throw 'Choose either SkipGui or AllowMissingGpu.' }
$Package = (Resolve-Path -LiteralPath $Package).Path
$work = Join-Path ([IO.Path]::GetTempPath()) "weave-package-check-$([Guid]::NewGuid().ToString('N'))"
$unpacked = Join-Path $work 'standalone executable'
$gui = $null

function New-PackagedProcess([string[]]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($executable)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.WorkingDirectory = $work
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    foreach ($name in @($start.Environment.Keys | Where-Object { $_ -match '^(CARGO|RUST|SLINT|QT_|MAYAFLUX)' })) { $start.Environment.Remove($name) | Out-Null }
    # Run outside the checkout without Git, Cargo, compilers or installed tools
    # on PATH. Do not edit the machine/user environment or touch the registry.
    $start.Environment['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
    # Project creation must not reach the VS Code of whoever runs this check.
    $start.Environment['WEAVE_VSCODE_CLI'] = 'no-vscode-in-package-checks'
    $start.Environment['WEAVE_SKILL_OFFLINE'] = '1'
    $start.Environment['XDG_STATE_HOME'] = Join-Path $work 'state'
    $start.Environment['USERPROFILE'] = Join-Path $work 'profile'
    $start.Environment['HOME'] = Join-Path $work 'profile'
    $start.Environment['LOCALAPPDATA'] = Join-Path $work 'profile/Local'
    $start.Environment['APPDATA'] = Join-Path $work 'profile/Roaming'
    if ($env:WEAVE_TEST_MAYAFLUX_ROOT) { $start.Environment['MAYAFLUX_ROOT'] = $env:WEAVE_TEST_MAYAFLUX_ROOT }
    [Diagnostics.Process]::Start($start)
}

function Invoke-PackagedCli([string[]]$Arguments, [bool]$Success = $true) {
    $process = New-PackagedProcess $Arguments
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(30000)) { $process.Kill($true); throw "Packaged CLI timed out: $Arguments" }
        $text = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        if (($process.ExitCode -eq 0) -ne $Success) { throw "Packaged CLI returned $($process.ExitCode): $Arguments`n$text" }
        return $text
    } finally { $process.Dispose() }
}

try {
    New-Item -ItemType Directory -Path $unpacked, (Join-Path $work 'profile/Local'), (Join-Path $work 'profile/Roaming') -Force | Out-Null
    # Copy only the downloadable executable into an otherwise empty directory.
    # No source resources or sidecar metadata are available to the child.
    $executable = Join-Path $unpacked 'Weave.exe'
    Copy-Item -LiteralPath $Package -Destination $executable
    Assert-WeavePe $executable
    $metadata = Invoke-PackagedCli @('--package-info') | ConvertFrom-Json
    if ($metadata.architecture -ne 'x64' -or $metadata.minimumWindows -ne '10.0.19045' -or $metadata.runtime -ne 'static-msvc' -or $metadata.resources -ne 'embedded') { throw 'The executable support contract is incorrect.' }
    $license = Invoke-PackagedCli @('--license')
    if (!$license.Contains('GNU GENERAL PUBLIC LICENSE') -or !$license.Contains('Version 3, 29 June 2007')) { throw 'The embedded license is missing or incorrect.' }
    $help = Invoke-PackagedCli @('--help')
    foreach ($operation in @('Weave new','Weave manage','Weave community','Weave install')) {
        if (!$help.Contains($operation)) { throw "Packaged CLI help is missing $operation." }
    }
    if ($help.Contains('Weave update')) { throw 'Packaged CLI still advertises the retired update command.' }
    $projects = Join-Path $work 'generated projects'
    New-Item -ItemType Directory -Path $projects | Out-Null
    Invoke-PackagedCli @('new','PackageSmoke',$projects) | Write-Host
    $project = Join-Path $projects 'PackageSmoke'
    Invoke-PackagedCli @('manage',$project,'--with-skill','claude') | Write-Host
    $skills = Join-Path $project '.claude/skills'
    foreach ($resource in @('mayaflux-weave/SKILL.md',
        'mayaflux-weave/references/host-setup.md',
        'mayaflux-weave/references/project-workflows.md',
        'mayaflux-weave/.weave-skill.json',
        'mayaflux/.weave-skill.json',
        'mayaflux/SKILL.md',
        'mayaflux/LICENSE-CODE',
        'mayaflux/LICENSE-TEXT',
        'mayaflux/scripts/measure_audio.py',
        'mayaflux/references/api-essentials.md',
        'mayaflux/references/community.md',
        'mayaflux/references/community-export.md',
        'mayaflux/references/compute-and-analysis.md',
        'mayaflux/references/creative-projects.md',
        'mayaflux/references/diagnostics-and-issues.md',
        'mayaflux/references/graphics.md',
        'mayaflux/references/input-interface-network.md',
        'mayaflux/references/live-coding.md',
        'mayaflux/references/mayaflux-guide.md',
        'mayaflux/references/project-context.md',
        'mayaflux/references/verifying-a-piece.md')) {
        $path = Join-Path $skills $resource
        if (!(Test-Path -LiteralPath $path -PathType Leaf) -or !(Get-Item -LiteralPath $path).Length) {
            throw "Bundled skill is incomplete: $resource"
        }
    }
    Invoke-PackagedCli @('manage',$project,'--with-lila') | Write-Host
    $enabledCmake = Get-Content -Raw -LiteralPath (Join-Path $project 'cmake/mayaflux.cmake')
    if (!$enabledCmake.Contains('MayaFlux::MayaFluxHost') -or !$enabledCmake.Contains('runtime_dlls.cmake')) { throw 'Packaged Manage did not enable Lila integration.' }
    Invoke-PackagedCli @('manage',$project,'--with-lila') | Out-Null
    if ((Get-Content -Raw -LiteralPath (Join-Path $project 'cmake/mayaflux.cmake')) -cne $enabledCmake) { throw 'Repeated packaged Manage changed an already enabled project.' }
    foreach ($resource in @('CMakeLists.txt','CMakePresets.json','src/main.cpp','src/user_project.hpp',
        'cmake/mayaflux.cmake','cmake/runtime_dlls.cmake','cmake/shaders.cmake','cmake/build_community.cmake',
        '.vscode/settings.json','.vscode/tasks.json','.vscode/launch.json','.vscode/extensions.json',
        'validate.ps1','run-report.ps1','validate.bat','run-report.bat')) {
        if (!(Test-Path -LiteralPath (Join-Path $project $resource) -PathType Leaf)) { throw "Embedded project resource is missing: $resource" }
    }
    $presets = Get-Content -Raw -LiteralPath (Join-Path $project 'CMakePresets.json') | ConvertFrom-Json
    if (!$presets.configurePresets) { throw 'Generated presets are invalid.' }
    # Exercise the advisory shipped by this executable, without querying the host.
    $driverCheck = Join-Path $work 'check graphics driver advice.ps1'
    @'
param([string]$ValidationScript)
$ErrorActionPreference = 'Stop'
. $ValidationScript
$nvidia = @{ DeviceID = 'PCI\VEN_10DE&DEV_0001\1'; DriverProviderName = 'NVIDIA'; DriverVersion = '32.0.15.7215' }
$amd = @{ DeviceID = 'PCI\VEN_1002&DEV_0002\2'; DriverProviderName = 'Advanced Micro Devices, Inc.'; DriverVersion = '32.0.21045.20006' }
function Get-CimInstance { $fixtureDriverRecords }
$fixtureDriverRecords = @($nvidia, $amd)
$script:validationIssues = 0
$script:validationWarnings = 0
Write-GraphicsDriverAdvisory
if ($script:validationIssues -ne 0 -or $script:validationWarnings -ne 0) {
    throw 'Packaged validation warned about a driver on a multi-adapter system.'
}
$fixtureDriverRecords = @($nvidia)
$notices = @(Get-WeaveGraphicsDriverAdvisories)
if ($notices.Count -ne 1 -or $notices[0].Vendor -ne 'NVIDIA' -or
    $notices[0].Kind -ne 'outdated' -or $notices[0].Url -ne 'https://www.nvidia.com/en-us/drivers/') {
    throw 'Packaged graphics driver version advice or download link is incorrect.'
}
Write-GraphicsDriverAdvisory
if ($script:validationIssues -ne 0 -or $script:validationWarnings -ne 1) {
    throw 'Packaged graphics driver advice must remain a nonblocking warning.'
}
'@ | Set-Content -LiteralPath $driverCheck -Encoding utf8
    & "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $driverCheck (Join-Path $project 'validate.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'Packaged graphics driver advisory check failed.' }
    $modules = Join-Path $work 'generated modules'
    New-Item -ItemType Directory -Path $modules | Out-Null
    Invoke-PackagedCli @('community','package_smoke',$modules,'--description','Packaged resource check') | Write-Host
    foreach ($resource in @('community.json','CMakeLists.txt','package_smoke.cmake','CMakePresets.json','test/CMakeLists.txt')) {
        if (!(Test-Path -LiteralPath (Join-Path $modules "package_smoke/$resource") -PathType Leaf)) { throw "Embedded community resource is missing: $resource" }
    }
    Get-Content -Raw -LiteralPath (Join-Path $modules 'package_smoke/community.json') | ConvertFrom-Json | Out-Null

    # Check installed SDK aliases and explicitly selected project folders.
    $junctionTarget = Join-Path $work 'junction target'
    $junctionParent = Join-Path $work 'junction parent'
    New-Item -ItemType Directory -Path (Join-Path $junctionTarget 'project output') -Force | Out-Null
    New-Item -ItemType Junction -Path $junctionParent -Target $junctionTarget | Out-Null

    Invoke-PackagedCli @('new','LinkedProject',(Join-Path $junctionParent 'project output')) | Write-Host
    $linkedProject = Join-Path $junctionTarget 'project output/LinkedProject'
    if (!(Test-Path -LiteralPath (Join-Path $linkedProject 'CMakeLists.txt') -PathType Leaf)) {
        throw 'Project creation through a junction did not populate the selected target.'
    }

    $linkedCommunityDestination = Join-Path $junctionParent 'community output'
    $linkedCommunityOutput = Invoke-PackagedCli @('community','linked_module',$linkedCommunityDestination) $false
    if ($linkedCommunityOutput -notmatch 'reparse point') { throw "Community creation did not report the linked ancestor: $linkedCommunityOutput" }
    if (Test-Path -LiteralPath (Join-Path $junctionTarget 'community output')) { throw 'Community creation created its destination through a junction ancestor.' }

    $mayaFluxTarget = Join-Path $junctionTarget 'mayaflux'
    $shaderRoot = Join-Path $mayaFluxTarget 'share/MayaFlux/src/shaders'
    New-Item -ItemType Directory -Path $shaderRoot -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $shaderRoot 'test.frag') -Value 'shader fixture' -NoNewline
    $env:WEAVE_TEST_MAYAFLUX_ROOT = Join-Path $junctionParent 'mayaflux'
    try {
        Invoke-PackagedCli @('new','LinkedSdkShaders',$projects,'--copy-shader-sources') | Write-Host
    } finally {
        Remove-Item Env:WEAVE_TEST_MAYAFLUX_ROOT -ErrorAction SilentlyContinue
    }
    $aliasedSdkShader = Join-Path $projects 'LinkedSdkShaders/data/shaders/test.frag'
    if ((Get-Content -Raw -LiteralPath $aliasedSdkShader) -cne 'shader fixture') {
        throw 'Project creation did not copy the shader from the linked SDK.'
    }

    $plainMayaFluxRoot = Join-Path $work 'plain mayaflux root'
    $nestedShaderRoot = Join-Path $plainMayaFluxRoot 'share/MayaFlux/src/shaders'
    $externalShaders = Join-Path $work 'external shaders'
    New-Item -ItemType Directory -Path $nestedShaderRoot, $externalShaders -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $externalShaders 'linked.frag') -Value 'linked shader fixture' -NoNewline
    New-Item -ItemType Junction -Path (Join-Path $nestedShaderRoot 'linked') -Target $externalShaders | Out-Null
    $env:WEAVE_TEST_MAYAFLUX_ROOT = $plainMayaFluxRoot
    try {
        $linkedShaderDescendantOutput = Invoke-PackagedCli @('new','ShaderDescendantRejected',$projects,'--copy-shader-sources') $false
    } finally {
        Remove-Item Env:WEAVE_TEST_MAYAFLUX_ROOT -ErrorAction SilentlyContinue
    }
    if ($linkedShaderDescendantOutput -notmatch 'reparse point') { throw "Shader copying did not report the linked descendant: $linkedShaderDescendantOutput" }
    if (Test-Path -LiteralPath (Join-Path $projects 'ShaderDescendantRejected')) { throw 'Project creation copied shaders through a junction descendant.' }

    $projectAlias = Join-Path $work 'project alias'
    New-Item -ItemType Junction -Path $projectAlias -Target $linkedProject | Out-Null
    Invoke-PackagedCli @('manage',$projectAlias,'--with-lila') | Write-Host
    $linkedCmake = Get-Content -Raw -LiteralPath (Join-Path $linkedProject 'cmake/mayaflux.cmake')
    if (!$linkedCmake.Contains('MayaFlux::MayaFluxHost')) {
        throw 'Manage Project through a junction did not update the selected target.'
    }

    $externalSkills = Join-Path $work 'external agent files'
    New-Item -ItemType Directory -Path $externalSkills | Out-Null
    New-Item -ItemType Junction -Path (Join-Path $linkedProject '.agents') -Target $externalSkills | Out-Null
    $linkedSkillOutput = Invoke-PackagedCli @('manage',$projectAlias,'--with-agent-skill','codex') $false
    if ($linkedSkillOutput -notmatch 'reparse point.*[.]agents') {
        throw "Agent skill installation did not report the linked destination: $linkedSkillOutput"
    }
    if (@(Get-ChildItem -LiteralPath $externalSkills -Force).Count -ne 0) {
        throw 'Agent skill installation wrote through a junction inside the project.'
    }

    $before = (Get-FileHash -LiteralPath (Join-Path $project 'CMakeLists.txt')).Hash
    Invoke-PackagedCli @('new','PackageSmoke',$projects) $false | Out-Null
    Invoke-PackagedCli @('new','../escape',$projects) $false | Out-Null
    Invoke-PackagedCli @('manage',$project,'../unsafe') $false | Out-Null
    Invoke-PackagedCli @('install','nightly','--no-cli') $false | Out-Null
    if ((Test-Path -LiteralPath (Join-Path $work 'escape')) -or (Get-FileHash -LiteralPath (Join-Path $project 'CMakeLists.txt')).Hash -ne $before) { throw 'Invalid operations modified the package fixture.' }

    if (!$SkipGui) {
        if (!('WeavePackageWindow' -as [type])) {
            Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class WeavePackageWindow {
    private delegate bool Visitor(IntPtr window, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] private struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] private static extern bool EnumWindows(Visitor visitor, IntPtr data);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr window, out Rect rect);
    public static bool Exists(int process) {
        bool found = false;
        EnumWindows((window, data) => {
            uint pid; Rect rect; GetWindowThreadProcessId(window, out pid);
            if (pid == process && GetWindowRect(window, out rect) && rect.Right - rect.Left >= 500 && rect.Bottom - rect.Top >= 400) found = true;
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@
        }
        $gui = New-PackagedProcess @()
        $guiOutput = $gui.StandardOutput.ReadToEndAsync()
        $guiErrors = $gui.StandardError.ReadToEndAsync()
        $opened = $false
        for ($attempt = 0; $attempt -lt 40; $attempt++) {
            Start-Sleep -Milliseconds 200
            if ($gui.HasExited) {
                $outcome = Get-WeaveGuiExitOutcome -ExitCode $gui.ExitCode -ErrorText ($guiErrors.GetAwaiter().GetResult()) -AllowMissingGpu:$AllowMissingGpu
                if ($outcome -eq 'Unavailable') {
                    $notice = 'Windows package CLI, resources, architecture and runtime checks passed. GUI startup coverage is unavailable because the runner has no GPU adapter. Validate GUI startup on a Windows host with a supported GPU.'
                    Write-Warning $notice
                    if ($env:GITHUB_ACTIONS -eq 'true') {
                        Write-Host "::warning::$notice"
                        if ($env:GITHUB_STEP_SUMMARY) { Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Value $notice }
                    }
                    return
                }
            }
            if ([WeavePackageWindow]::Exists($gui.Id)) { $opened = $true; break }
        }
        if (!$opened) { throw 'The packaged GUI did not create its main window.' }
        Start-Sleep -Seconds 2
        if ($gui.HasExited) { throw "The packaged GUI failed after opening: $($guiErrors.GetAwaiter().GetResult())" }
        $gui.Kill($true)
        $gui.WaitForExit()
        Write-Host 'Packaged GUI launched with its normal GPU backend.'
    }
    if ($SkipGui) { Write-Host "Windows executable validation passed with GUI explicitly skipped: $Package" }
    else { Write-Host "Windows executable validation passed: $Package" }
} finally {
    if ($null -ne $gui) { if (!$gui.HasExited) { $gui.Kill($true); $gui.WaitForExit() }; $gui.Dispose() }
    $resolvedWork = [IO.Path]::GetFullPath($work)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($resolvedWork) -ne $tempRoot -or ![IO.Path]::GetFileName($resolvedWork).StartsWith('weave-package-check-')) { throw 'Invalid package validation cleanup path.' }
    if (Test-Path -LiteralPath $resolvedWork) { Remove-Item -LiteralPath $resolvedWork -Recurse -Force }
}
