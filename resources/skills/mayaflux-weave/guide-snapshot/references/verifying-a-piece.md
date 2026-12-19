> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# Verifying a piece without ears or eyes

An agent cannot hear the speakers or see the window. A build proves the code compiles; it proves nothing about the sound or picture. Use these to turn the piece's output into numbers and files you can check, and say which checks you ran. When the work is meant to be heard or seen, ask the person to listen or look too, and keep levels low on the first run.

## Record the output and stop by itself

Add a temporary capture to `compose()`, run the program from the project root, and read the file:

```cpp
const auto capture = get_io_manager()->capture_output("data/out/take.wav");
schedule_sequence({ { 10.0, [capture] {
    get_io_manager()->stop_audio_capture(capture);
    Unblock();
} } }, "measure_stop");
```

- `capture_output` records the engine's final output (after the engine's soft limiter), the same samples the device receives. Write into a folder that exists under the project (`data/out/`), never a bare file name.
- `Unblock()` ends `Await()`, so `main` calls `End()`, which also finalises any capture still running. A program killed with a signal may leave the file unfinished.
- Remove the temporary lines afterwards, or keep them behind a flag the person chooses.

Then measure it with the bundled script (Python standard library only):

```sh
python3 <skill-dir>/scripts/measure_audio.py data/out/take.wav --window 0.5
```

It prints duration, per channel peak, RMS, DC offset, clipped samples and the longest silence, the correlation between the first two channels, and an RMS envelope. Read it against what the piece should do: silence where sound was expected, a peak at 0 dBFS (clipping or the limiter working hard), identical channels where they should differ, a flat envelope where something should change, a DC offset. A program with no randomness produces the same file each run, so compare a new take with an old one byte for byte before arguing about small differences.

## Check pictures

- Save what a buffer or image target holds: `get_io_manager()->save_image(texture_buffer_or_image, "data/out/frame.png")` from a frame task, then `get_io_manager()->wait_for_pending_saves()` before stopping. To check a window's content, render the same buffers into an image target as well (`.target_images = { target }`) and save `target->image()`.
- Inspect a PNG by reading it (agents with image input can view it), or compute simple statistics: mean brightness, how many pixels differ from the clear colour, whether consecutive frames differ.
- `Kakshya::WindowContainer(window)` captures presented frames for analysis when the window's swapchain exists.
- Text in logs is often enough: log positions, counts or values from a frame task with `MF_INFO` at a low rate.

## Read the logs

- Set `Config::set_journal_severity(Journal::Severity::INFO)` in `settings()` and `Config::store_journal_entries("piece.log")` to keep a log under `data/log/` (this raises the severity to TRACE).
- Weave's run and report flow does this for you: `Weave manage <project> --run-report` (or `./run-report.sh`, `.\run-report.bat`) runs the built program from the project folder with a report configuration (Vulkan validation on, TRACE journal) and writes `mayaflux_run.txt` (console) and `data/log/mayaflux_report.log` (journal). Read both. A missing report log means the program stopped before logging began.
- Search the logs for `ERROR`, `WARN`, `shader`, `not found`, `underrun`, `Frame lag`.

## Inspect while running

`Portal::Forma::inspect_node_graph()`, `inspect_buffers()`, `inspect_scheduler()` and `inspect(node)` open live inspector windows for the person. With live coding ([live coding](live-coding.md)), evaluate small probes such as `std::cout << live_cast<Nodes::Generator::Sine>("tone")->get_frequency() << std::endl;` and read the program's console.

## Report honestly

State what was built, what was run, which measurements you took and what they showed, and what nobody has heard or seen yet. A measurement shows that sound or pixels exist and behave as numbers; it does not show that the piece sounds or looks the way the person wants.
