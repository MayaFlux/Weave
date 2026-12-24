#![cfg(target_os = "windows")]

use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "weave driver advisory {}",
            weave::filesystem::unique_id()
        ));
        fs::create_dir_all(&root).unwrap();
        let executable = std::env::var_os("WEAVE_TEST_EXECUTABLE")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_weave").into());
        let result = Command::new(executable)
            .args(["new", "DriverAdvisory"])
            .arg(&root)
            .arg("--no-vscode")
            .env("WEAVE_SKILL_OFFLINE", "1")
            .env("XDG_STATE_HOME", root.join("state"))
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        Self(root)
    }
    fn run(&self, body: &str) -> std::process::Output {
        fs::write(self.0.join("check.ps1"), format!("$ErrorActionPreference='Stop'\n. (Join-Path $PSScriptRoot 'DriverAdvisory/validate.ps1')\n{body}")).unwrap();
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(self.0.join("check.ps1"))
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn bundled_advisory_warns_only_for_one_adapter_with_a_known_driver_baseline() {
    let fixture = Fixture::new();
    let result = fixture.run(
        r#"
function Get-CimInstance { throw 'A supplied inventory must not query the host' }
$oldNvidia = @{ DeviceID='PCI\VEN_10DE&DEV_0001\1'; DriverProviderName='NVIDIA'; DriverVersion='32.0.15.7215' }
$currentNvidia = @{ DeviceID=$oldNvidia.DeviceID; DriverProviderName='NVIDIA'; DriverVersion='32.0.15.7216' }
$amd = @{ DeviceID='PCI\VEN_1002&DEV_0002\2'; DriverProviderName='Advanced Micro Devices, Inc.'; DriverVersion='32.0.21045.20006' }
$intel = @{ DeviceID='PCI\VEN_8086&DEV_0003\3'; DriverProviderName='Intel Corporation'; DriverVersion='32.0.101.9000' }
$unidentified = @{ DriverProviderName='Microsoft'; DriverVersion='1.0.0.0' }
$secondNvidia = @{ DeviceID='PCI\VEN_10DE&DEV_0001\2'; DriverProviderName='NVIDIA'; DriverVersion=$oldNvidia.DriverVersion }

foreach ($inventory in @(
    @{ Label='AMD integrated and NVIDIA discrete'; Drivers=@($amd,$currentNvidia) },
    @{ Label='NVIDIA discrete below cutoff and AMD integrated'; Drivers=@($oldNvidia,$amd) },
    @{ Label='AMD discrete and Intel integrated'; Drivers=@($intel,$amd) },
    @{ Label='two NVIDIA devices with the same driver'; Drivers=@($oldNvidia,$secondNvidia) },
    @{ Label='unidentified second adapter'; Drivers=@($oldNvidia,$unidentified) },
    @{ Label='conflicting driver records'; Drivers=@($oldNvidia,$currentNvidia) }
)) {
    if (@(Get-WeaveGraphicsDriverAdvisories -Drivers $inventory.Drivers | Where-Object Kind -eq outdated).Count) {
        throw "Ambiguous adapter inventory produced an update warning: $($inventory.Label)"
    }
}

$notice = @(Get-WeaveGraphicsDriverAdvisories -Drivers @($oldNvidia,$oldNvidia))
if ($notice.Count -ne 1 -or $notice[0].Kind -ne 'outdated' -or
    $notice[0].Message -notmatch '32\.0\.15\.7215' -or $notice[0].Url -ne 'https://www.nvidia.com/en-us/drivers/') {
    throw 'Expected one NVIDIA update warning with the installed version and download link.'
}
if (@(Get-WeaveGraphicsDriverAdvisories -Drivers @($currentNvidia)).Count) {
    throw 'The NVIDIA baseline version produced an advisory.'
}
foreach ($driver in @($amd,$intel)) {
    $notice = @(Get-WeaveGraphicsDriverAdvisories -Drivers @($driver))
    if ($notice.Count -ne 1 -or $notice[0].Kind -ne 'unknown' -or
        -not $notice[0].Message.Contains($driver.DriverVersion)) {
        throw "Expected driver version information for $($driver.DriverProviderName)."
    }
}
"#,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn bundled_advisory_handles_absence_and_inventory_failure_without_failing_validation() {
    let fixture = Fixture::new();
    let result = fixture.run(r#"
function Get-CimInstance { throw 'controlled inventory failure' }
if (@(Get-WeaveGraphicsDriverAdvisories -Drivers @()).Count -ne 0) { throw 'Absent drivers produced a notice' }
$script:validationIssues = 0
$script:validationWarnings = 0
Write-GraphicsDriverAdvisory
if ($script:validationIssues -ne 0) { throw 'Driver advice became a validation failure' }
if ($script:validationWarnings -ne 1) { throw 'Inventory failure was not reported' }
"#);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("could not be checked"));
}

#[test]
fn standalone_validation_exit_status_is_unchanged_by_old_drivers_or_inventory_failure() {
    let fixture = Fixture::new();
    for inventory in [
        "@{DriverProviderName='NVIDIA'; DriverVersion='32.0.15.7215'}",
        "throw 'controlled inventory failure'",
    ] {
        let result = fixture.run(&format!(
            r#"
function Get-CimInstance {{ {inventory} }}
function Get-ValidationEnvironment {{ return $null }}
function Invoke-ValidationSection {{ }}
$code = Invoke-InstallValidation -Root 'C:\Controlled MayaFlux'
if ($code -ne 0) {{ throw "Graphics advice changed exit status to $code" }}
if ($script:validationWarnings -ne 1) {{ throw 'Expected one advisory warning' }}
"#
        ));
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
