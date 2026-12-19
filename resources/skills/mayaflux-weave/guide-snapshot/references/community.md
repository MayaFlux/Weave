> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# Community modules and projects

Use this before writing a component that someone may already have made, when the person asks what exists, or when a project needs a module. For turning the person's own work into a module, see [community exports](community-export.md).

## Ask and offer

When a request sounds like a reusable piece (an instrument, an analysis, a shader effect, a device bridge, a scene loader), say that MayaFlux has community work and offer to look before building. If the person names a module or project, start from it. If they prefer to build their own, do that.

## Where to look

**The module registry.** [community-sources-registry](https://github.com/MayaFlux/community-sources-registry) lists modules that Weave can add by name. Its machine-readable list is [registry.json](https://raw.githubusercontent.com/MayaFlux/community-sources-registry/main/registry.json); each entry has `name`, `repo`, `min_version`, `needs_lila`, `licence` and `description`. Fetch it and search by behaviour, material and name:

```sh
curl -fsSL https://raw.githubusercontent.com/MayaFlux/community-sources-registry/main/registry.json
```

**Community projects.** [community-projects](https://github.com/MayaFlux/community-projects) holds complete works in folders by author, each with a `project.json` (`name`, `themes`, `description`, `min_mayaflux_version`), a README and source. List and search them through the repository (a shallow clone, or the GitHub web or API), then read the matching README and source.

**Beyond the registry.** Not every module or project is registered. When the registered ones do not fit, search further:

- GitHub code and repository search for a `community.json` with a MayaFlux `min_version`, for code that includes `MayaFlux/MayaFlux.hpp`, or for the behaviour wanted together with "MayaFlux".
- The web, and the [Knowledge Index](https://mayaflux.org/knowledge/) and tutorials on mayaflux.org, which link example code.
- The person's own earlier projects on this machine, if they point you there.

Report which results are registered and which are not.

## Tell the person it is community work

Say this whenever you suggest or add community material, registered or not:

> This comes from the MayaFlux community. It is written and maintained by other people, and MayaFlux does not review or vouch for it. I have read it for correctness and safety as described below, but you decide whether to use it.

## Inspect before recommending or adding

Read the source yourself, then report what you checked and what you found.

- **Correctness.** Its `min_version` (or `min_mayaflux_version`) is compatible with the project's configured SDK ([project context](project-context.md)). The public interface does what the README claims. It builds against the project's SDK, and its tests pass where it has them. Check its calls against the installed headers like any other code.
- **Safety.** Before configuring, building, running or fetching anything, read its CMake files, scripts, shaders and any asset or package declarations in `community.json`. Look for downloads from unexpected hosts, commands run at configure or build time, network or file access unrelated to its purpose, prebuilt binaries without source, and credentials or personal paths. Flag anything doubtful and let the person decide.
- **Licence.** Its licence, and that of any assets it fetches, fits how the person plans to use and share the work.
- **Fit.** It respects the real-time rules (no blocking, allocation or file access on the audio thread), and its threading and lifetime contracts match how the project will use it ([essentials](api-essentials.md)).

## Add it

- A registered module: `Weave manage <project> <module_name>` checks its manifest and SDK compatibility, acquires the repository and assets, and registers it in `community.cmake`. Weave does not review the code, so the inspection above still applies. Rebuild and exercise the module in the project.
- An unregistered module with the module layout (`community.json` and `<name>.cmake` in its root): place it under `community/<name>/` and add `<name>` on its own line in `community.cmake`.
- Anything else, or a project to learn from: copy only the parts needed into `src/`, keep its licence notice, and say where it came from.
- A complete community project can be run on its own: clone it and make a project from its folder (`Weave new --from <folder> <destination>` where Weave is available).
