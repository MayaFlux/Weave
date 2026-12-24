# Weave for experienced developers

Much of Weave exists so that people can start with MayaFlux without first learning C++ tooling. That includes someone who has only programmed through creative or modular tools, such as Processing, p5.js, TouchDesigner, SuperCollider, Pure Data or Max. It also includes someone from science or machine learning who knows Python well, and may be at home in VS Code, but has never met C++ or CMake. Weave installs things, edits the shell environment, sets up an editor and answers build questions before they are asked.

Weave is still for you if you already work with C++, package managers and CMake. Use it as your project harness, from the command line, and take no part in the hand-holding you do not need.

## The command

The download is both the app and the CLI. Run it by its path, put it on your `PATH` yourself, or let `Weave install-cli` do that. On macOS the executable is `/Applications/Weave.app/Contents/MacOS/Weave`.

The command line covers what the app does. `Weave --help` lists every option.

## Your project harness

```sh
# Create a project, or one for each example in a folder
Weave new Sketch ~/code --no-vscode
Weave new --from ~/Downloads/examples ~/code --no-vscode

# Add what you need, when you need it
Weave manage ~/code/Sketch terrain_field,audio_tools   # community modules
Weave manage ~/code/Sketch --with-lila                 # live coding
Weave manage ~/code/Sketch --copy-shader-sources
Weave manage ~/code/Sketch --list-assets --tag pitch
Weave manage ~/code/Sketch --asset swiftf0
Weave manage ~/code/Sketch --fetch-docs

# Diagnose
Weave manage ~/code/Sketch --validate
Weave manage ~/code/Sketch --run-report

# Take in template changes after updating Weave
Weave manage ~/code/Sketch --refresh
Weave manage ~/code/Sketch --refresh-apply --refresh-skip CMakeLists.txt

# Write a module of your own
Weave community audio_tools ~/code/modules --with-gtest
```

A project is an ordinary CMake project and it is yours. Edit `CMakeLists.txt`, build with `cmake --preset release` and `cmake --build --preset release`, and use any tool you like. The MayaFlux integration sits in `cmake/`. `--refresh` lists what differs from the current templates, `--refresh-apply` backs up what it replaces, and `src/user_project.hpp` is never touched.

## Your own CMake

MayaFlux installs a CMake package, so you can write and manage the build yourself and use `find_package`. This much builds on macOS:

```cmake
cmake_minimum_required(VERSION 3.31)
project(sketch LANGUAGES C CXX)
set(CMAKE_CXX_STANDARD 23)
find_package(MayaFlux REQUIRED)
add_executable(sketch main.cpp)
target_link_libraries(sketch PRIVATE MayaFlux::MayaFluxLib)
target_precompile_headers(sketch PRIVATE "${MayaFlux_PCH_FILE}")
```

The precompiled header is required, because MayaFlux's headers rely on it. If CMake does not find the package, pass `-DCMAKE_PREFIX_PATH=<prefix>`, for example `C:/MayaFlux` on Windows.

| The package gives you | For |
| --- | --- |
| `MayaFlux::MayaFluxLib` | The library |
| `MayaFlux::MayaFluxHost` | Live coding with Lila, which it brings along. With Ninja or Makefiles it also precompiles the headers Lila needs |
| `MayaFlux_PCH_FILE` | The precompiled header |
| `MayaFlux_SHADER_DIR` | The installed, compiled shaders |
| `MayaFlux_INCLUDE_DIRS`, `MayaFlux_LIB_DIR` | Install paths |
| `MayaFlux_VERSION` | Version checks |

Compiling your own shaders, generating reflection sidecars and wiring community modules are not part of the package. A Weave project does them in `cmake/`, which you can read and copy from.

## Hand-holding you can skip

### Installing MayaFlux

Use your package manager on macOS and Linux. These are the commands `Weave install` runs, and Weave's project commands find an installation made this way.

macOS, on Apple Silicon with macOS 26 or later:

```sh
xcode-select --install
brew install mayaflux/mayaflux/mayaflux
```

If Homebrew refuses an untrusted formula, run `brew trust --formula mayaflux/mayaflux/stb` and install again. The formula brings in CMake, Ninja, LLVM, FFmpeg and Vulkan.

Arch:

```sh
git clone https://aur.archlinux.org/mayaflux-bin.git
cd mayaflux-bin && makepkg -si
```

Fedora:

```sh
sudo dnf copr enable ranjithshegde/spirv-cross
sudo dnf copr enable ranjithshegde/asio-standalone
sudo dnf copr enable ranjithshegde/mayaflux
sudo dnf install mayaflux
```

Ubuntu:

```sh
sudo add-apt-repository ppa:mayaflux/mayaflux
sudo apt-get update
sudo apt-get install mayaflux
```

For development builds use `mayaflux-dev` on macOS, `mayaflux-dev-bin` on Arch, the `ranjithshegde/mayaflux-dev` repository and `mayaflux-dev` package on Fedora, and `ppa:mayaflux/mayaflux-dev` with the `mayaflux-edge` package on Ubuntu.

On Windows, let `Weave install` do it. There is no package to use instead, and very little to gain by doing it by hand.

### The shell environment

On macOS, source MayaFlux's environment wherever you keep such things:

```sh
source "$(brew --prefix mayaflux)/env.sh"
```

`--validate` on macOS currently expects that line in `.zshenv`, written with the full path, and reports `[FIX]` if you source it some other way.

### Editor setup

Pass `--no-vscode`, or untick **VS Code setup**. Left on, it installs the C/C++ and CMake Tools extensions and turns CMake presets off inside VS Code, so that a first run asks no questions. Terminal builds still use the presets.

### Everything else

Live coding, shader sources, assets, documentation and the skill are off until you ask for them. `Weave assist` shows where an install stands, and `Weave assist skill <claude|codex|copilot>` adds the skill for every project.

## Changing MayaFlux itself

That is a different setup from using it. See [Dev Getting Started](https://github.com/MayaFlux/MayaFlux/blob/main/docs/Dev_Getting_Started.md) in the MayaFlux repository. To work on Weave, see [the development guide](develop.md).
