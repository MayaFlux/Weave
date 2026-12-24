#!/bin/bash
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
    echo "Usage: $0 <Weave-<version>-macOS-arm64.dmg>" >&2
    exit 2
fi
DMG_PATH="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
TEMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/weave-package-check.XXXXXX")"
MOUNT_POINT="$TEMP_DIR/mount"
mkdir -p "$MOUNT_POINT"
MOUNTED=0
GUI_OPEN_PID=""
cleanup() {
    if [[ -n "$GUI_OPEN_PID" ]] && kill -0 "$GUI_OPEN_PID" 2>/dev/null; then
        kill "$GUI_OPEN_PID" 2>/dev/null || true
        wait "$GUI_OPEN_PID" 2>/dev/null || true
    fi
    if [[ "$MOUNTED" -eq 1 ]]; then
        hdiutil detach "$MOUNT_POINT" -quiet \
            || hdiutil detach -force "$MOUNT_POINT" -quiet
        MOUNTED=0
    fi
    rm -rf "$TEMP_DIR"
}
trap cleanup EXIT

hdiutil verify "$DMG_PATH"
hdiutil attach "$DMG_PATH" -readonly -nobrowse -mountpoint "$MOUNT_POINT" -quiet
MOUNTED=1
APP_BUNDLE="$MOUNT_POINT/Weave.app"
EXECUTABLE="$APP_BUNDLE/Contents/MacOS/Weave"
CLI="$APP_BUNDLE/Contents/Resources/Weave"
PLIST="$APP_BUNDLE/Contents/Info.plist"

[[ -d "$APP_BUNDLE" && -x "$EXECUTABLE" && -x "$CLI" ]]
[[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$PLIST")" == "com.mayaflux.weave" ]]
[[ "$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$PLIST")" == "26.0" ]]
[[ "$(lipo -archs "$EXECUTABLE")" == "arm64" ]]
MIN_OS="$(otool -l "$EXECUTABLE" | awk '/cmd LC_BUILD_VERSION/ {build=1; next} build && /minos / {print $2; exit}')"
[[ "$MIN_OS" == "26.0" ]]
[[ -s "$APP_BUNDLE/Contents/Resources/templates/CMakeLists.txt" ]]
[[ -s "$APP_BUNDLE/Contents/Resources/templates/community/community.json" ]]
[[ -s "$APP_BUNDLE/Contents/Resources/LICENSE.txt" ]]

if codesign -dv "$APP_BUNDLE" >/dev/null 2>&1; then
    codesign --verify --deep --strict "$APP_BUNDLE"
else
    echo "App is unsigned; signature verification skipped."
fi

# Weave stops when run from the image itself, so check that and then work from a
# copy, as a person who dragged it to Applications would.
if "$CLI" --help > "$TEMP_DIR/from-image.txt" 2>&1; then
    echo "Weave ran from the disk image." >&2
    exit 1
fi
grep -q 'disk image' "$TEMP_DIR/from-image.txt"
"$CLI" --package-info > /dev/null
mkdir -p "$TEMP_DIR/Applications"
cp -R "$APP_BUNDLE" "$TEMP_DIR/Applications/Weave.app"
APP_BUNDLE="$TEMP_DIR/Applications/Weave.app"
EXECUTABLE="$APP_BUNDLE/Contents/MacOS/Weave"
CLI="$APP_BUNDLE/Contents/Resources/Weave"

# Exercise the packaged CLI from an unrelated working directory. Templates are
# embedded in the executable and the bundle also carries the resource snapshot.
# Project creation must not reach the VS Code of whoever runs this check.
export WEAVE_VSCODE_CLI="$TEMP_DIR/no-vscode"
# Nor your skill folders or the network.
export XDG_STATE_HOME="$TEMP_DIR/state" WEAVE_SKILL_OFFLINE=1
cd "$TEMP_DIR"
"$CLI" --help > "$TEMP_DIR/help.txt"
grep -q 'Weave community' "$TEMP_DIR/help.txt"
grep -q 'Weave manage' "$TEMP_DIR/help.txt"
! grep -q 'Weave update' "$TEMP_DIR/help.txt"
"$CLI" community package_smoke "$TEMP_DIR/modules"
[[ -s "$TEMP_DIR/modules/package_smoke/community.json" ]]
[[ -s "$TEMP_DIR/modules/package_smoke/CMakeLists.txt" ]]
mkdir -p "$TEMP_DIR/projects"
"$CLI" new PackageSmoke "$TEMP_DIR/projects"
[[ -s "$TEMP_DIR/projects/PackageSmoke/CMakeLists.txt" ]]
"$CLI" manage "$TEMP_DIR/projects/PackageSmoke" --with-skill codex
skills="$TEMP_DIR/projects/PackageSmoke/.agents/skills"
[[ -s "$skills/mayaflux-weave/SKILL.md" \
        && -s "$skills/mayaflux-weave/references/host-setup.md" \
        && -s "$skills/mayaflux-weave/references/project-workflows.md" \
        && -s "$skills/mayaflux-weave/.weave-skill.json" \
        && -s "$skills/mayaflux/.weave-skill.json" \
        && -s "$skills/mayaflux/SKILL.md" \
        && -s "$skills/mayaflux/LICENSE-CODE" \
        && -s "$skills/mayaflux/LICENSE-TEXT" \
        && -s "$skills/mayaflux/scripts/measure_audio.py" \
        && -s "$skills/mayaflux/references/api-essentials.md" \
        && -s "$skills/mayaflux/references/community.md" \
        && -s "$skills/mayaflux/references/community-export.md" \
        && -s "$skills/mayaflux/references/compute-and-analysis.md" \
        && -s "$skills/mayaflux/references/creative-projects.md" \
        && -s "$skills/mayaflux/references/diagnostics-and-issues.md" \
        && -s "$skills/mayaflux/references/graphics.md" \
        && -s "$skills/mayaflux/references/input-interface-network.md" \
        && -s "$skills/mayaflux/references/live-coding.md" \
        && -s "$skills/mayaflux/references/mayaflux-guide.md" \
        && -s "$skills/mayaflux/references/project-context.md" \
        && -s "$skills/mayaflux/references/verifying-a-piece.md" ]]

# Exercise successful module addition through the packaged CLI with a controlled
# registry and repository checkout. No live registry or repository is contacted.
UPDATE_ROOT="$TEMP_DIR/update-fixture"
MODULE_FIXTURE="$TEMP_DIR/module-fixture"
SHIMS="$TEMP_DIR/shims"
mkdir -p "$UPDATE_ROOT/lib/cmake/MayaFlux" "$MODULE_FIXTURE/src" "$SHIMS"
printf 'set(PACKAGE_VERSION "0.5.0")\n' \
    > "$UPDATE_ROOT/lib/cmake/MayaFlux/MayaFluxConfigVersion.cmake"
printf 'include(CMakeFindDependencyMacro)\n' \
    > "$UPDATE_ROOT/lib/cmake/MayaFlux/MayaFluxConfig.cmake"
printf 'set(MF_MIN_VERSION "0.5.0")\n' > "$MODULE_FIXTURE/package_smoke.cmake"
printf '{"name":"package_smoke","min_version":"0.5.0"}\n' \
    > "$MODULE_FIXTURE/community.json"
printf '[]\n' > "$MODULE_FIXTURE/src/placeholder.cpp"
printf '[{"name":"package_smoke","repo":"https://invalid.example/package_smoke","min_version":"0.5.0"}]\n' \
    > "$TEMP_DIR/registry.json"
cat > "$SHIMS/curl" <<'SH'
#!/bin/sh
cat "$WEAVE_TEST_REGISTRY"
SH
cat > "$SHIMS/git" <<'SH'
#!/bin/sh
if [ "${1:-}" != clone ]; then
    exit 2
fi
destination="${5:?Missing clone destination}"
mkdir -p "$destination"
cp -R "$WEAVE_TEST_MODULE_FIXTURE/." "$destination/"
SH
cat > "$SHIMS/brew" <<'SH'
#!/bin/sh
case "${1:-}" in
    list) printf 'mayaflux\n' ;;
    --prefix) printf '%s\n' "$WEAVE_TEST_MAYAFLUX_ROOT" ;;
    *) exit 2 ;;
esac
SH
cat > "$SHIMS/cmake" <<'SH'
#!/bin/sh
printf 'cmake version 3.31.0\n'
SH
cat > "$SHIMS/ninja" <<'SH'
#!/bin/sh
exit 0
SH
chmod +x "$SHIMS/curl" "$SHIMS/git" "$SHIMS/brew" "$SHIMS/cmake" "$SHIMS/ninja"
mkdir -p "$TEMP_DIR/home" "$TEMP_DIR/zdotdir"
printf 'export MAYAFLUX_ROOT=%s\n' "$UPDATE_ROOT" > "$UPDATE_ROOT/env.sh"
printf "# MayaFlux (installed via Homebrew)\nsource '%s/env.sh'\n" \
    "$UPDATE_ROOT" > "$TEMP_DIR/zdotdir/.zshenv"
export WEAVE_TEST_MAYAFLUX_ROOT="$UPDATE_ROOT"
env PATH="$SHIMS:$PATH" \
    HOME="$TEMP_DIR/home" \
    ZDOTDIR="$TEMP_DIR/zdotdir" \
    MAYAFLUX_ROOT="$UPDATE_ROOT" \
    WEAVE_TEST_REGISTRY="$TEMP_DIR/registry.json" \
    WEAVE_TEST_MODULE_FIXTURE="$MODULE_FIXTURE" \
    "$CLI" manage "$TEMP_DIR/projects/PackageSmoke" package_smoke
[[ -s "$TEMP_DIR/projects/PackageSmoke/community/package_smoke/package_smoke.cmake" ]]
grep -qx 'package_smoke' "$TEMP_DIR/projects/PackageSmoke/community.cmake"
validator_output="$(env HOME="$TEMP_DIR/home" ZDOTDIR="$TEMP_DIR/zdotdir" \
    MAYAFLUX_ROOT="$UPDATE_ROOT" WEAVE_TEST_MAYAFLUX_ROOT="$UPDATE_ROOT" \
    PATH="$SHIMS:$PATH" \
    "$TEMP_DIR/projects/PackageSmoke/validate.sh" 2>&1)" \
    || { printf '%s\n' "$validator_output" >&2; exit 1; }
if [[ "$validator_output" == *'.local/bin'* ]]; then
    echo "Packaged validator incorrectly requires a ~/.local/bin CLI or PATH entry." >&2
    exit 1
fi

# Exercise the packaged install command with an isolated Homebrew and shell setup.
INSTALL_FIXTURE="$TEMP_DIR/install-fixture"
mkdir -p "$INSTALL_FIXTURE/bin" "$INSTALL_FIXTURE/home" "$INSTALL_FIXTURE/zdotdir"
cat > "$INSTALL_FIXTURE/bin/brew" <<'SH'
#!/bin/sh
set -eu
cd "$WEAVE_TEST_INSTALL_FIXTURE"
case "$*" in
    'list --formula mayaflux') exit 1 ;;
    'list --formula mayaflux-dev') test -f installed ;;
    'trust --formula mayaflux/mayaflux/stb') touch trusted ;;
    'install mayaflux/mayaflux/mayaflux-dev')
        if [ ! -f trusted ]; then
            echo 'Error: Refusing to load formula mayaflux/mayaflux/stb from untrusted tap mayaflux/mayaflux.' >&2
            exit 1
        fi
        touch installed ;;
    '--prefix mayaflux-dev') printf '%s\n' "$WEAVE_TEST_MAYAFLUX_ROOT" ;;
    *) exit 2 ;;
esac
SH
chmod +x "$INSTALL_FIXTURE/bin/brew"
env PATH="$INSTALL_FIXTURE/bin:/usr/bin:/bin" \
    HOME="$INSTALL_FIXTURE/home" ZDOTDIR="$INSTALL_FIXTURE/zdotdir" \
    WEAVE_TEST_INSTALL_FIXTURE="$INSTALL_FIXTURE" \
    "$CLI" install development --no-cli
[[ -f "$INSTALL_FIXTURE/trusted" && -f "$INSTALL_FIXTURE/installed" ]]
grep -Fqs "source '$UPDATE_ROOT/env.sh'" \
    "$INSTALL_FIXTURE/zdotdir/.zshenv" "$INSTALL_FIXTURE/home/.zshenv"

# Ask Launch Services to launch the actual GUI app, copied out of the image.
open -n -W "$APP_BUNDLE" &
GUI_OPEN_PID=$!
sleep 3
osascript -e 'tell application id "com.mayaflux.weave" to quit' >/dev/null
wait "$GUI_OPEN_PID"
GUI_OPEN_PID=""

echo "macOS DMG package validation passed: arm64, minimum macOS $MIN_OS, CLI/templates, and GUI launch."
