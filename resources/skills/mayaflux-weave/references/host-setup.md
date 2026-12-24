# Host setup and shell diagnostics

## A failed install

Run `Weave assist` first. It names the step the install stopped at. The log holds every command and its output:

| OS | Install log |
| --- | --- |
| macOS | `~/Library/Logs/Weave/install.log` |
| Linux | `$XDG_STATE_HOME/weave/install.log`, else `~/.local/state/weave/install.log` |
| Windows | `%LOCALAPPDATA%\weave_install.log` |

In the log, a new attempt starts with `=== Weave`, each step with `Stage:`, and command output is indented under it. Read from the last `===`. Then check that step by hand, correct the cause and run the install again. Weave stops at the first failing step.

### macOS

| Stage | What Weave runs | Check by hand |
| --- | --- | --- |
| System check | Apple Command Line Tools, then Homebrew at `/opt/*/bin/brew`. Without Homebrew it downloads `Homebrew.pkg`, verifies it and opens Apple's Installer | `xcode-select -p`, `pkgutil --check-signature`, `ls /opt/*/bin/brew` |
| Install MayaFlux | `brew install mayaflux/mayaflux/mayaflux` or `mayaflux-dev` (`reinstall` for a stale development build). If Homebrew refuses the untrusted `stb` formula, `brew trust --formula mayaflux/mayaflux/stb` and again. The other edition is uninstalled only with `--replace-conflict` | `brew list --versions mayaflux mayaflux-dev`, `brew doctor`, the formula output in the log |
| Environment | A managed block in `.zshenv` that sources `$(brew --prefix <formula>)/env.sh` | See macOS below |

### Linux

Weave picks the distribution by the first of `pacman`, `dnf`, `apt-get`.

| Distribution | What Weave runs | Check by hand |
| --- | --- | --- |
| Arch | `git clone https://aur.archlinux.org/<package>.git`, `makepkg -si --noconfirm`; `mayaflux-bin` or `mayaflux-dev-bin` | `pacman -Q <package>`, run `makepkg` in a fresh clone |
| Fedora | `sudo dnf copr enable -y` for `ranjithshegde/spirv-cross`, `ranjithshegde/asio-standalone` and `ranjithshegde/mayaflux` or `mayaflux-dev`, then `sudo dnf install -y mayaflux` or `mayaflux-dev` | `rpm -q <package>`, `dnf copr list` |
| Ubuntu | `sudo add-apt-repository -y ppa:mayaflux/mayaflux` or `ppa:mayaflux/mayaflux-dev`, `sudo apt-get update`, `sudo apt-get install -y mayaflux` or `mayaflux-edge` | `dpkg-query -W <package>`, `apt-cache policy <package>` |

The System check stage needs `git`, `makepkg` and `sudo` on Arch, `rpm` and `sudo` on Fedora, `dpkg-query`, `add-apt-repository` and `sudo` on Ubuntu.

### Windows

| Stage | What Weave runs | Check by hand |
| --- | --- | --- |
| System check | Needs build 19045 or later. Installs 7-Zip and the Microsoft Build Tools through `winget` | `winget --version`, `winget source list` |
| Install MayaFlux | Downloads `MayaFlux-<version>-windows-x64.7z`, extracts it and replaces `C:\MayaFlux` | `C:\MayaFlux\bin\MayaFluxLib.dll` and `C:\MayaFlux\lib\cmake\MayaFlux\` exist |
| Dependencies | `winget` installs for the tools in the table below | `winget list --id <id>` |
| Environment | Machine environment variables | See Windows below |

Windows first reads the release from `https://api.github.com/repos/MayaFlux/MayaFlux/releases`, so a network or rate limit failure shows there. macOS and Linux install through their package managers.

The last step on every OS, Templates / CLI, checks Weave's own files.

### A failure not listed here

Weave is open source. Read the code for the stage that failed at https://github.com/MayaFlux/Weave: `src/operations/install/` for what is shared and `src/platform/<os>/` for each system. A fault in Weave itself belongs in its [issues](https://github.com/MayaFlux/Weave/issues), with `Weave assist report`.

## Install or repair

`Weave install stable` and `Weave install development` select the MayaFlux stream. Retry the same stream after fixing the stage named in the install output. A verified development payload can be reused if it is current and less than 24 hours old. Host dependency and environment checks still run. Use `--replace-conflict` only for an authorized stream replacement. `--no-cli` skips CLI setup. `Weave install-cli` changes CLI access independently of MayaFlux installation. Use the user's normal account and let Weave request native authorization where needed.

Weave itself has a separate release and version. Use `Weave --package-info` for Weave and the selected installation's `share/MayaFlux/.version` for MayaFlux.

## macOS

- Weave uses Apple Command Line Tools and Apple Silicon Homebrew. Check `xcode-select -p`, `command -v brew`, and `brew list --versions mayaflux mayaflux-dev`. If PATH misses Homebrew, check the installed Apple Silicon executable, commonly `/opt/homebrew/bin/brew`. The stable formula is `mayaflux`, and the development formula is `mayaflux-dev`. Use `brew --prefix <formula>` for the selected installation.
- Weave resolves `ZDOTDIR` through a zsh login shell. If it resolves to an existing directory, the managed block goes in its `.zshenv`. Otherwise Weave uses `~/.zshenv`. The block sources the selected formula's `env.sh`. Inspect that block and file if the formula is installed and the environment stage failed. Weave refuses to rewrite a symlinked startup file.
- Compare the environment in the terminal or editor doing the build with a fresh login shell. Check the actual process that runs CMake. An editor or tool opened from the desktop can have a different environment from Terminal.

```sh
command -v Weave
printf 'MAYAFLUX_ROOT=%s\n' "${MAYAFLUX_ROOT:-}"
/bin/zsh -lc 'printf "ZDOTDIR=%s\nMAYAFLUX_ROOT=%s\n" "${ZDOTDIR:-}" "${MAYAFLUX_ROOT:-}"; command -v brew; command -v Weave'
```

If needed for the current task, source the verified formula's `env.sh` in the same shell invocation that configures or builds the project. This loads the package's environment for that invocation. For a persistent setup issue, use Weave's install flow with the intended stream and review any startup-file error. The packaged CLI remains directly callable at `/Applications/Weave.app/Contents/MacOS/Weave`.

## Windows

Weave installs the MayaFlux payload under `C:\MayaFlux`. Launch Weave normally and let the installer request UAC. The install log is `%LOCALAPPDATA%\weave_install.log`. Follow its stage and restart advice. Run project creation, module acquisition, and project diagnostics from the ordinary user account.

### What Weave installs or verifies

| Requirement | What Weave checks or acquires |
|---|---|
| 7-Zip | `7zip.7zip` supplies `7z.exe` for extracting the MayaFlux package. |
| Microsoft x64 build support | Visual Studio Build Tools, MSVC x64 compiler and libraries, Windows SDK, and x64 VC runtime. Weave probes the compiler with `vswhere` and verifies SDK files and runtime separately. LLVM builds and Lila still need this Microsoft support. |
| Project tools | Exact WinGet IDs `Kitware.CMake`, `Git.Git`, `Ninja-build.Ninja`, `LLVM.LLVM`, and `KhronosGroup.VulkanSDK`. Vulkan SDK selection has to provide `glslc.exe`. |
| FFmpeg development package | `Gyan.FFmpeg.Shared`. Weave checks `ffmpeg.exe`, headers, import libraries, and the matching component DLLs. A standalone FFmpeg executable is insufficient for building against it. Weave normally acquires the shared package under `C:\Program Files\FFmpeg_Shared`. |

Use the installer output to identify the failing stage before retrying the requested stream. On Windows 11, Weave requests `Microsoft.VisualStudio.BuildTools`; on Windows 10 it requests `Microsoft.VisualStudio.2022.BuildTools`. Its installer selects x64 C++ tools, the 22621 Windows SDK component, and the VC runtime. Weave probes the result even if WinGet reports the package is installed. FFmpeg Shared is also checked after acquisition, and Weave can retain a verified existing copy if its refresh fails. A package listing or executable on PATH only proves part of the setup. Keep community `winget` and `vcpkg` declarations separate from these host dependencies. Weave validates those module declarations and users install or configure them according to the module README.

### Diagnose the active shell

Weave configures machine-level `MAYAFLUX_ROOT`, `VULKAN_SDK`, `VK_SDK_PATH`, `LLVM_ROOT`, `LLVM_DIR`, `Clang_DIR`, `FFMPEG_ROOT`, and the tool, include, and library paths (`PATH`, `CPATH`, `LIBRARY_PATH`, `INCLUDE`, `LIB`). `install-cli` uses the user's PATH and `%USERPROFILE%\.local\bin\Weave.exe`.

Run the following in the failing PowerShell and compare with a new terminal. Restart the editor as well if it was open during installation. A new editor terminal can inherit the old editor process environment.

```powershell
foreach ($name in 'MAYAFLUX_ROOT','FFMPEG_ROOT','VULKAN_SDK','LLVM_ROOT') {
    [pscustomobject]@{
        Name = $name
        Process = [Environment]::GetEnvironmentVariable($name, 'Process')
        User = [Environment]::GetEnvironmentVariable($name, 'User')
        Machine = [Environment]::GetEnvironmentVariable($name, 'Machine')
    }
}
Get-Command cmake.exe,ninja.exe,cl.exe,clang.exe,glslc.exe,ffmpeg.exe -All -ErrorAction SilentlyContinue
```

If machine values are present and the process is stale, reopen the parent terminal or editor before changing persistent settings. If CMake cannot find the compiler or SDK, configure and build from an **x64 Visual Studio Developer PowerShell** or **x64 Native Tools Command Prompt**. An existing CMake cache can retain an old compiler or MayaFlux path. Inspect it and use a fresh build directory when switching installations or toolchains. For example, configure with `cmake --preset release -B build-weave-check` and build that directory with `cmake --build build-weave-check`. Use project validation to distinguish an environment issue from an incomplete package.

## Linux

Use the distribution's supported Weave installation flow. Weave selects the Arch, Fedora, or Ubuntu package path via `pacman`, `dnf`, or `apt-get`. The AppImage requires FUSE. If MayaFlux discovery fails, inspect the configured CMake package, the active `MAYAFLUX_ROOT`, and the distro package before installing again.
