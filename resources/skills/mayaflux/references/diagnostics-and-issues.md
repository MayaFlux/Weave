# Diagnostics, fixes, and issue preparation

Use the [project context reference](project-context.md) to identify the configured MayaFlux package and actual build. For a setup or package-manager failure, use Weave's own skill (`mayaflux-weave`, added with `Weave assist skill <claude|codex|copilot>`).

## Find the failing stage

Start with the user's symptom, the command or action that produced it, and the earliest relevant error. Read existing logs and project code before making changes. Find the smallest reproduction that distinguishes the suspected cause from secondary messages.

| Stage | Evidence and next check |
| --- | --- |
| Installation or environment | Weave's installer-stage output, the active process environment, and the package's files. Compare the environment of the editor or tool that ran it with a suitable new terminal. |
| Project configuration | Actual CMake preset, cache, compiler, generator, imported MayaFlux targets, dependencies and errors from `find_package`. |
| Compilation | First actionable compiler diagnostic, includes and declarations in the selected SDK, and the failing translation unit's flags. A newer online example may use an unavailable API. |
| Linking or loading | The referenced symbol, the target providing it, architecture, configuration and shared dependency paths. Compare headers and linked package version. |
| Assets | Log path, launch directory and the selected installed or project manifest. Locate all files in the asset entry, including licenses and companion configs. |
| Audio, graphics or runtime | The actual executable, project configuration, run report, thread, ownership and scheduling of the relevant objects, and a controlled input that reproduces the failure. |
| Live coding | Whether the active application includes the Lila host, the listener and editor connection, and the exact evaluation diagnostics. |

Keep a record of what each check establishes. Match the fix to the failing layer. For a build problem, the shortest next iteration is often recompiling the failed target after checking the declaration or target linkage. For a runtime problem, reduce the piece while preserving the behavior that fails.

## Build and diagnose the selected project

Use the existing CMake build and configuration initially. With Weave's ordinary scaffold, the commands from the project root are:

```sh
cmake --preset release
cmake --build --preset release
```

Use the corresponding preset in an existing project. When changing a compiler or SDK knowingly, use a separate build directory for comparison with the previous configuration. Rebuild after modifying the project's CMake integration. Leave a customized integration and the user's selected SDK intact unless changing it is part of the fix.

For setup problems run `Weave manage <project> --validate` on the selected project. Read the `[FIX]` findings and distinguish them from the inability to launch the validator. When Weave is unavailable, use the project's `./validate.sh` on macOS/Linux or `.\validate.bat` on Windows. A project without the generated scripts can be diagnosed through its normal CMake and runtime commands.

For a runtime reproduction, first read the existing `mayaflux_run.txt` and `data/log/mayaflux_report.log` if present. When the task involves running the application, use the built executable via `Weave manage <project> --run-report` and, as needed, `--configuration`, `--executable`, or `--mayaflux-root`. This runs from the project root. The direct scripts are `./run-report.sh` and `.\run-report.bat`. Preserve the same test input and configuration on retry. When stopping a run, use its normal stop/collect behavior where available and read the reported output locations. A forced or early exit may only produce the console log.

## Interpret common MayaFlux failures

- **Silence or missing output.** Check the configured device and channels, engine registration, block processing, source data and whether the last owner of a stream or processor expired when `compose()` returned. Check which objects are excluded from output and how their work is scheduled. Start at low output level when reproducing an unstable sound.
- **Blank window or missing shader.** Confirm the window is shown, the actual target and registered buffer are used for rendering, and the shader is found from the selected project's runtime location. Check shader compilation and descriptor or push-constant bindings against the relevant shader and C++ declarations. Use the renderer's actual log and configuration.
- **Missing model or font.** Match the reported path to the installed asset manifest. List candidates with `Weave manage <project> --list-assets` and a relevant `--tag` if useful. Fetch the confirmed IDs with repeatable `--asset` options. If reusing a local copy, preserve the complete compatible asset folder and companion files. See `Weave --help` for the asset options.
- **Intermittent or delayed errors.** Reproduce under the same input and configuration. Inspect where callbacks run and how owners and shared state survive shutdown. Check for blocking work on a real-time thread, missing completion ordering, or a use of data after its lifetime. Consult matching tests and source before altering a fundamental scheduling or ownership contract.
- **Worked in a tutorial, failed here.** Compare the page's compatibility label and code against the exact installed SDK. Search the implementation and tests at the package revision. Use an interface available to the project or explain the alternative's SDK requirement.
- **Unexpected live-code result.** Check the active Lila target and that the original object remains reachable. Check evaluation output and the current code's lifetime. Follow the plugin's commands for that editor. See [live coding](live-coding.md).

Causes found in the MayaFlux 0.6 source that produce confusing symptoms:

| Symptom | Likely cause |
| --- | --- |
| A part of the sound vanished after combining nodes, or a combination sounds twice | `a + b` and `a * b` route the result to the output by themselves and remove both operands; `a >> b` removes only `b` (the defaults of `Config::get_node_config()`, see [essentials](api-essentials.md)). Feed a buffer or filter from a directly built `CompositeOpNode` instead |
| A second channel is quieter, or one source is halved | `supply_buffer_to_channel` mixes and divides by the number of sources; it is not a copy |
| A callback registered in a loop fires once | Node hooks are de-duplicated by the lambda's type on one node |
| An old clock keeps running, or a new one replaced it | Tasks are keyed by name; scheduling an existing name replaces it, an empty name makes a new one each time |
| Graphics stutter, audio glitches when a callback runs | Default `schedule_*` tokens run on the audio thread; move graphics, IO and analysis to `FRAME_ACCURATE` or a worker |
| A written file is missing | A bare file name goes to the SDK's compiled output folder, or in a packaged 0.6.1 to the working directory (0.6.0 tries the build machine's path); write `data/out/name` |
| "no weights at 'data/tensors/...'" | Model paths are relative to the working directory; run from the project root or fetch with `Weave manage <project> --asset <id>` |
| "include not found for header name" | A shader named without `.spv` is compiled at run time without the library's include folder; name the CMake-built `.spv` and copy needed headers into `data/shaders/include/` |
| "mint: RenderConfig::target_window or target_images is required" (or evolve) | Pass `.render = { .target_window = window }` |
| OSC never arrives | Both `input.osc.enabled` and the network's `udp.enabled` are needed in `settings()` |
| Serial calls fail with "not enabled in GlobalInputConfig" | Enable `input.serial` in `settings()` |
| A dialog never appears, or a picker blocks | `choose_*`, path-less `read_*` and `read_midi(config)` open blocking pickers that need the engine started; pass a path or a binding instead |
| Settings changes have no effect, with a "while engine is running" warning | They were made after the engine started; set them in `settings()` or `mayaflux.json` |
| Nothing is logged | The journal's default severity is WARN; set INFO in `settings()` |
| The console went quiet after adding a log file | A file sink replaces console output; also call `Config::sink_journal_to_console()` |
| Nothing in `mayaflux.json` applies | One value of the wrong type voids the whole file (enums are integers); look for the ERROR line |

A project moving from 0.6.0 to 0.6.1 must be rebuilt, since the layout of several exported classes changed. It can then behave differently with no code change:

- Processors attached to an audio buffer before it is added now run once, not twice, so level or tone changes.
- A pipeline over the device's push constant limit is refused.
- Loops recorded against the frame clock play at true speed, which is faster where 0.6.0's clock ran slow.
- `get_random_engine().seed()` no longer reaches the `get_*_random` helpers.
- `open()` on a sound or video writer returning true means writing has started; a program that owns a writer and needs its file takes the future from `close()` before exiting.

Implement a focused fix and repeat the same check. Report the error, the cause demonstrated by the evidence, the change and the result. If the remaining cause is upstream or depends on a device or host you cannot use, preserve the relevant diagnostics and continue with a minimal reproduction or issue draft.

## Prepare an actionable issue

Choose the owning repository by the reproduced behavior.

| Problem | Repository |
| --- | --- |
| Weave project creation, templates, GUI, CLI, installer and asset acquisition | [Weave issues](https://github.com/MayaFlux/Weave/issues) |
| Engine, documented API, runtime behavior and framework implementation | [MayaFlux issues](https://github.com/MayaFlux/MayaFlux/issues) |
| Module, editor integration, or website | The repository that owns the affected component |

Use the [MayaFlux issue forms](https://github.com/MayaFlux/MayaFlux/issues/new/choose) or the target repository's applicable issue template when available. Search existing issues for the distinctive error and SDK version. If the cause is uncertain, describe the reproduction and evidence so maintainers can determine the boundary.

Prepare a draft that contains:

- A concise title naming the operation and observed failure.
- What the person expected and what actually happened.
- The smallest reproduction, exact configure/build/run commands, and essential source files or code.
- MayaFlux version, channel and revision if known, Weave version when relevant, operating system, architecture and relevant GPU/driver, compiler or device context.
- Relevant complete validation output, selected build output, or runtime report. Include `mayaflux_run.txt` and `data/log/mayaflux_report.log` when the latter was generated. Include the project's `mayaflux.json` when its settings affect the reproduction.
- What was tried, the result, whether the behavior is repeatable and any known working version or workaround.

Read the exact material intended for publication. Use relative example paths and omit credentials, private host names, personal paths or unrelated project files and recordings. Keep the evidence needed to reproduce the issue.

Read the target repository's current contribution rules before submitting. MayaFlux's policy requires a human author, review, ownership and submission of contributions. With the user's explicit request to file an issue and their authorization of the actual content, help them submit through an available authenticated GitHub integration or `gh`, subject to the repository's rules. When a repository requires direct human submission, provide the ready-to-paste draft and issue-form link. Never attribute contributed work to the agent. Verify the resulting issue URL if a submission was made. For a request to prepare or draft an issue, deliver the local title, body and relevant attachment paths.
