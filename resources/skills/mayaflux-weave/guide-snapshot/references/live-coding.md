> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# Live coding with Lila

Read this when the person wants to change a running MayaFlux program, connect an editor to it, or diagnose a live evaluation. Lila is the C++ JIT that ships with MayaFlux. It compiles C++23 into the running process, so evaluated code shares the program's memory, objects and threads.

## What the program needs

Three things, and Weave does only the first:

1. **Link `MayaFlux::MayaFluxHost`.** `Weave new <name> --with-lila` or `Weave manage <project> --with-lila` adds `target_link_libraries(${PROJECT_NAME} PRIVATE MayaFlux::MayaFluxHost)` to the project's CMake. On Windows it also copies `MayaFluxHost.dll` beside the executable. Reconfigure and rebuild after adding it.
2. **Start a session from `compose()`.** Linking embeds the interpreter but starts nothing. Call `Host::start_session()` yourself.
3. **Define `MAYAFLUX_LIVE` before the first MayaFlux include** in one translation unit, so objects made with `make_persistent_shared` and `store("key", obj)` are published to the live arena where evaluated code can find them.

```cpp
#define MAYAFLUX_LIVE
#include "MayaFlux/MayaFlux.hpp"
#include "MayaFlux/Host/Session.hpp"

void settings() {}

void compose()
{
    if (auto started = Host::start_session(); !started) {
        MF_ERROR(Journal::Component::USER, Journal::Context::Init, "Lila: {}", started.error().message);
    }
    auto tone = store("tone", vega.Sine(220.0, 0.1) | Audio[{ 0, 1 }]);
}
```

`Host::start_session(const Lila::Address& where = Lila::UnixAddress {})` returns `std::expected<void, Host::Failure>`; a failure carries a message and the socket paths it tried. `Host::start_session(Lila::TcpAddress { .port = 9090 })` serves TCP instead. `Host::stop_session(bool clear_persistent_store = false)`, `Host::session_active()`, `Host::session_address()`, `Host::eval(code)`, `Host::eval_file(path)` and `Host::on_eval(observer)` are in the same header.

## Where the session listens

| Transport | Address |
| --- | --- |
| Default (`Lila::UnixAddress {}`) | A Unix domain socket named `mayaflux-lila.sock` in the first existing runtime directory: `$XDG_RUNTIME_DIR` then `/run/user/<uid>` on Linux, `$TMPDIR` on macOS, `%TEMP%` then `%TMP%` on Windows (AF_UNIX). The socket is restricted to the owner. |
| `Lila::UnixAddress { .path = ... }` | That socket path |
| `Lila::TcpAddress { .port = N }` | TCP, only when chosen explicitly |

The session logs `start_session: running on <address>` when it is up.

## The wire protocol

Each request is UTF-8 C++ text. The listener accumulates what it reads and treats a read that ends in a newline as one block, with trailing newlines trimmed. Reads are 16 KiB, so a larger block may split; blocks over 1 MiB are dropped. Each request gets one reply line: the evaluation's output (often an empty line) on success, or `{"status":"error","message":"..."}` on failure. Two control lines exist: `@ping` answers `{"status":"success","message":"pong"}`, and `@session <name>` labels the connection (it does not create a separate interpreter). Evaluated code's `stdout` stays in the program's own console; it is not sent back.

Because the protocol is that small, an agent can evaluate code without an editor. For example, on macOS or Linux with Python's standard library:

```python
import os, socket, sys
runtime = os.environ.get("XDG_RUNTIME_DIR") or os.environ.get("TMPDIR") or f"/run/user/{os.getuid()}"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(os.path.join(runtime, "mayaflux-lila.sock"))
s.sendall(sys.stdin.read().rstrip("\n").encode() + b"\n")
print(s.makefile().readline().rstrip("\n") or "ok")
```

Confirm the actual socket path from the program's log first. Evaluating code runs it inside the person's program, with their audio and devices: say what will be sent, keep levels low, and only evaluate when the person has asked for live changes.

## Writing code to evaluate

- The interpreter has already included `pch.h` and `MayaFlux/MayaFlux.hpp`, so `vega`, `Audio`, `schedule_metro`, `create_window` and the convenience namespaces work directly. Send other headers as their own evaluation (`#include "MayaFlux/WorkflowIncludes.hpp"`). Each evaluation is one C++ block: declarations, statements, function definitions (including coroutines such as `Vruta::SoundRoutine`) and `#include` lines are all accepted.
- The first evaluation is fast when the build produced the precompiled header (the SDK option `MAYAFLUX_LILA_PCH`, on by default, builds `lila.pch` for projects linking MayaFluxHost with the Ninja or Makefiles presets). A log line "Precompiled headers are out of date" means rebuild the project.
- State persists across evaluations: a variable or function defined in one evaluation is visible to the next. Give each new definition a fresh name rather than relying on redefinition.
- Reach objects the program made with `live_cast<T>("key")`, which returns `std::shared_ptr<T>`; check it before use. Keys come from `store("key", obj)`, or are generated by `make_persistent_shared<T>` as the short type name and a count, such as `Sine_0`. Name what live code will need explicitly with `store("name", obj)`.
- Typical edits: `live_cast<Nodes::Generator::Sine>("tone")->set_frequency(330.0F);`, a `schedule_metro` or `schedule_pattern` under an existing task name (it replaces the running one), `cancel_task("name")` to stop one, new nodes routed with `| Audio[...]`, `store("key", obj)` to hand a new object to later evaluations. `live_cast` works for your own structs, virtual classes, std containers, glm and Eigen types as well as MayaFlux nodes.
- `MayaFlux::Unblock();` evaluated live ends the program cleanly.
- Keep each evaluation small and self-contained, so a failure points at one change.

## Editor plugins

Both plugins in the MayaFlux organization exist only to send code to a running Lila session. Both require MayaFlux 0.6 or newer and default to the program's own socket.

| | lila.nvim (Neovim) | LilaCode (VS Code) |
| --- | --- | --- |
| Install | lazy.nvim spec `'MayaFlux/lila.nvim'` with `require('lila').setup()`; nvim-treesitter is needed only for node evaluation | The `mayaflux.lilacode` extension; VS Code 1.105 or newer, a trusted workspace |
| Default address | `auto`, the program's `mayaflux-lila.sock` | `lila.address` setting, default `auto` |
| Other addresses | `unix:<absolute path>`, `tcp:host:port` | `unix:/path`, `tcp:127.0.0.1:9090`, `tcp:[::1]:9090`, `pipe:<name>` on Windows (the host does not serve pipes) |
| Connect | `:LilaConnectHost` or `<leader>lh` | Lila: Connect, Lila: Connect to MayaFluxHost, Lila: Disconnect |
| Evaluate | `<leader>le` line or visual selection, `<leader>lb` buffer, `<leader>ln` treesitter node | Ctrl+Alt+E line, Ctrl+Alt+S selection, Ctrl+Alt+B buffer, Ctrl+Alt+N node |
| Output and status | `:LilaToggleOutput`, `:LilaStatus` | Lila: Show Output, Lila: Show Status, Ctrl+Alt+D docs for symbol |

In remote VS Code setups (SSH, containers, WSL) every address refers to the remote extension host. LilaCode rejects blocks over 16 KiB rather than risk a split. Read the plugin's README at its current `main` for anything beyond this table.

## lila_server, the legacy standalone

`lila_server` is a separate executable that listens only on TCP and has no access to a running program's state. It is useful for trying C++ in isolation, not for changing a piece. LilaCode can manage it (`lila.server.enabled`, `lila.serverPath`, an explicit `tcp:` address, Lila: Start Server); it passes the port with `-p` and waits for `LILA_SERVER_READY`. For live work on a piece, connect to the program's own session instead.

## Release differences

The MayaFlux development line after 0.6.0 reworked live code: the ORC runtime on every platform, live code on Linux and Windows, engine singletons (`ShaderFoundry`, `TextureLoom` and the writer registries among them) defined once so live code reaches the engine's own objects, static destructors of evaluated code run by `Host::stop_session(true)`, and `start_session` refusing to start when live code's headers disagree with the loaded library. The development line also rolls back a failed evaluation so later ones still link, returns the value of a trailing expression in the reply, and reports an exception thrown by live code as a failed evaluation. With 0.6.0, prefer the `MayaFlux::` API functions and objects you exposed yourself over calling `instance()` on engine singletons from evaluated code, restart the program if evaluations start failing to link after an error, and test the platform before promising live coding.

The MayaFlux repository's `tests/live/run_live.py` is a reference client in standard library Python: it starts a project with a TCP session, sends blocks, and reads the program's console for results. Identify the SDK with [project context](project-context.md).

## When it does not connect or evaluate

| Symptom | Check |
| --- | --- |
| Plugin cannot connect | The program is running, was built after `--with-lila`, calls `Host::start_session()`, and its log shows `start_session: running on ...`. Compare that path with the plugin's address. A second program may hold the default socket ("already in use"); `start_session` also refuses when a session is already running in the process. |
| `live_cast` returns null | `MAYAFLUX_LIVE` was defined before the MayaFlux include, and the key matches what `store` used. |
| Undefined symbol when evaluating | Live code can call only what the process exports. Reach the person's objects through `store` and `live_cast` rather than their free functions. The development line adds a `MAYAFLUX_LIVE_EXPORTS` CMake option (on by default) that exports executables linking MayaFluxHost; 0.6.0 does not have it. |
| Code ran but nothing changed | The object evaluated against is a copy, or a new object was created and never routed. Print from the program or check the Lila output for the reply. |
