> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# Reusable community modules and contributions

Use this when turning part of a project into something another project can consume, or helping the person prepare a contribution. Read [project context](project-context.md) to establish the SDK version and the project's CMake presets for common build commands.

## Existing work first

Before extracting or writing a module, look for one that exists: [community](community.md) covers the registry, community projects, unregistered work, and inspecting it for correctness and safety.

## Decide what to extract

Identify a specific useful component and what another person should be able to import and control. An instrument or graph factory, a buffer transform, a material generator, a scheduler pattern, a shader-backed operation, or a reusable analysis step can each have a different boundary. Agree the desired public inputs and outputs, parameters, ownership, threading or device requirements, and behavior on failure.

Trace its actual dependencies. Identify any registration or lifetime that the caller must own. Keep application-specific window, audio-device and launcher settings, main loops, private data and performance choices in the original piece or an example consumer. Where a private input is required, replace its path with a parameter or document the input contract.

Keep the original project runnable. Create a sibling module or another user-selected destination and copy the relevant implementation first. If the person wants the original piece to use the extracted module, make that change after the module is usable and retain a way to compare with the original behavior.

## Scaffold a module and declare its requirements

Use Weave's local scaffolder, for example:

```sh
Weave community phase_contour "/path/to/modules" --description "Folded periodic curve" --min-version 0.6.0
```

Choose a lowercase snake_case name beginning with a letter. `--min-version` defaults to 0.5.0; set it to the SDK the module was actually tested with. `--with-lila` enables the Lila requirement. Plain C++ tests are the default. Use `--with-gtest` when the test needs GoogleTest and it is available or the task authorizes acquiring it. Keep these files in the module root:

- `community.json` and `<module_name>.cmake`. The generated CMake contract defines a target named after the module. Its source files and public includes live in `src/`, with MayaFlux linked through its imported targets.
- Implementation and public headers under `src/`. Keep exported declarations in headers a consumer can include. Make lifecycle and execution requirements explicit.
- Tests under `test/`, including `test/test_<module_name>.cpp`. A standalone build must test the same implementation a consuming project builds.
- A README with what the module does, a short call example, build/test commands, required SDK and environment, asset acquisition and license information.

Read the [manifest contract](https://github.com/MayaFlux/Weave/blob/main/docs/community_manifest.md) and its [JSON schema](https://github.com/MayaFlux/Weave/blob/main/docs/community.schema.json) at the relevant Weave version. Use the installed version as the tested minimum unless an older supported version is established. Keep the manifest's `min_version` and `needs_lila` consistent with `MF_MIN_VERSION`, `MF_NEEDS_LILA` and the test build's link requirements.

The generated manifest includes metadata like this:

```json
{
  "schema_version": 1,
  "name": "phase_contour",
  "min_version": "0.6.0",
  "needs_lila": false,
  "licence": "GPLv3",
  "description": "Folded periodic curve"
}
```

Use the actual license chosen by the author and verify compatibility for anything shared. For modules that need shaders, weights, fonts, or assets, decide whether licensed material is included with the module or acquired through the manifest. Downloadable assets have a source, file destinations and a license notice. Use real source URLs or pinned Git commits and the declared sizes and checksums required by the schema. The manifest field for an asset license is `license`, and its notice should be among the declared files. Asset destinations default to the consuming project's `data/` directory, with `root: module` available for module-relative assets. Match runtime lookup to the selected destination. Keep shader bindings, companion parameters and includes with the implementation.

Declare relevant host packages, manual setup and environment requirements by platform and document how to fulfill them. Weave validates these declarations. They remain distinct from the module's verified file acquisition. Check the live schema and parser rules when generating a declaration.

## Work through an extraction

The [creative projects](creative-projects.md) reference contains a `contour(phase, fold)` function shared by two readings of numerical material. It can become a module with this public header under `src/phase_contour.hpp`:

```cpp
#pragma once

namespace phase_contour {
double contour(double phase, double fold);
}
```

Move the function's implementation into `src/phase_contour.cpp` with its required standard C++ includes. Keep the function in the module namespace and document that phase is measured in cycles and that fold controls the shape. The original audio stream and mesh generation can continue to call the shared function.

Check properties that matter to the consumer, such as the curve's range, periodicity and known values at selected phases. Use test checks that remain active in a Release build. Add a framework-specific test when the component has a MayaFlux ownership, scheduling, or GPU contract.

From the standalone module directory, with the matching installed SDK:

```sh
cmake --preset release
cmake --build --preset release
ctest --preset release
```

The optional GoogleTest scaffold can fetch its pinned source at configure time if an installed package is unavailable. For offline testing supply a local package or `-DFETCHCONTENT_SOURCE_DIR_GOOGLETEST=<local-source>`. On Windows the runtime must match the project's MSVC DLL runtime.

## Verify in an independent consumer

Create a fresh scratch Weave project. Place the module under its `community/phase_contour/` directory, copying the module's sources, manifest and CMake file. Add the module name on a line in the scratch project's `community.cmake`. Keep local build directories and temporary clones outside the copied module. For this local test, registry publication is unnecessary.

Include `phase_contour.hpp` and call `phase_contour::contour` from the existing project code, for example the synthetic audio stream in the creative reference. Preserve the project's own `settings()` and `compose()`. Configure and build the scratch consumer and run the relevant portion when practical. Verify the input and output contract, and check that the original piece remains buildable if it now consumes the module. Module tests establish behavior in the standalone harness. A scratch consumer also checks the public include path, CMake target and module integration.

Report the exported directory, public API, actual dependencies, minimum SDK declaration, and verification performed for both the module and consumer. Label unresolved hardware, platform or compatibility checks.

## Prepare a contribution

When the user wants to share the module, read the current registry and target repository contribution requirements. Prepare its local repository and the registry entry for the relevant source and tested compatibility. The registry describes modules using fields such as name, repository, minimum version, Lila requirement, license and description. Use the live contract for exact fields and submission steps. Check source and assets for redistribution permission.

If sharing a complete piece is the goal, use [community projects](https://github.com/MayaFlux/community-projects). Prepare the project in its own folder with source, a README, run and asset requirements, and `project.json` metadata from that repository's current schema. Include example recordings or images the user owns or can share. Preserve a working copy while preparing the contribution.

For upstream library changes, read `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `docs/Dev_Getting_Started.md` at the relevant source. The framework's tests are in its public tests submodule. Keep real-time contracts, build and test the change, document the behavior and provide any algorithm or code sources.

Local extraction and testing, repository publication and registry submission require the corresponding user request. MayaFlux's contribution policy requires human authorship, review and submission. Under an explicit user-directed publishing workflow, assist with the reviewed contribution and use the target repository's permitted process. For a direct human submission requirement, prepare the exact material and destination. Keep the user identified as author and never publish private project data or agent identities.
