# MayaFlux essentials: the program, time, sound and files

Facts here were read from MayaFlux 0.6.1 (headers, implementation and tests) and from example programs that build on a stock Weave project. Confirm names against the project's installed headers before relying on them ([project context](project-context.md)); the development line can differ where marked. Snippets are the inside of `compose()` with `#include "MayaFlux/MayaFlux.hpp"`, whose convenience header opens the `MayaFlux`, `Nodes`, `Buffers`, `Kriya`, `Kakshya` and node sub-namespaces. That header does not reach every type: `WorkflowIncludes.hpp` and `SimulationIncludes.hpp` add the analysis and simulation sets, and some types need their own header, such as `Kinesis/Vision/PixelOps.hpp` or `Kinesis/MatrixTransforms.hpp`. On 0.6.0 `Kakshya/Source/TextureCollection.hpp`, `Nexus/Pheme/InfluenceList.hpp`, `Buffers/Textures/LayerTable.hpp` and the stochastic `Sequences.hpp` and `Directions.hpp` must be included too; from 0.6.1 `MayaFlux.hpp` brings them. When a name is undeclared, grep the installed headers for it and include what declares it.

## The program

A Weave project's `main.cpp` loads `mayaflux.json` from the project folder if present, calls `settings()`, then `Init()`, `Start()`, then `compose()` once, then blocks in `Await()` until Ctrl-C or `Unblock()`, then `End()`. `compose()` is not a loop: it builds the work and returns. An exception thrown from either function is logged and the program continues.

- `settings()` runs before `Init()`. Set configuration there: `Config::get_global_stream_info()` (`sample_rate` 48000, `buffer_size` 512, `output.channels` 2, `input.enabled` false, `input.channels`), `get_global_graphics_config()` (`target_frame_rate` 60, `windowing_backend`, `backend_info.enable_validation`), `get_global_input_config()` (MIDI, OSC, HID, serial, tablet, all off by default), `get_global_network_config()`. Reaching them after the engine has started logs a warning ("may lead to inconsistent state"); the engine was built from the values present at `Init()`.
- `mayaflux.json` in the project folder sets the same things with no rebuild. Its keys are `stream`, `graphics`, `input`, `network` and `journal`, and whatever a file leaves out keeps its default, so `{ "stream": { "input": { "enabled": true } }, "input": { "midi": { "enabled": true } } }` is a whole file that turns on audio input and MIDI. `journal` holds `severity`, `sink_to_console`, `log_file`, `disable_components` and `disable_contexts`. Enum values are written as their integers, and one value of the wrong type anywhere makes the whole file apply nothing, with a single ERROR. `--config path` names another file. The file is read before `settings()`, so values set there win; `--config-override` reverses that, and the file then replaces the stream, graphics, input and network sections whole. A program that omits these settings may rely on the file, so read it before deciding something is off. `Settings.md` in the installed guides lists every field.
- `Config::get_sample_rate()` and friends return the defaults (48000, 512, 2) with a warning if asked before the engine is configured.
- `Config::set_journal_severity(Journal::Severity::INFO)` (default WARN), `Config::sink_journal_to_console()`, `Config::store_journal_entries("name.log")` (a bare name goes to `data/log/`; this also raises severity to TRACE). Once a log file is added, by either route, journal lines stop appearing in the console unless `Config::sink_journal_to_console()` is added too. The file is appended to across runs.
- The config cannot choose an audio device: `device_id` has no effect and the system default is used (only PipeWire reads `device_name`).
- Log from user code with `MF_INFO(Journal::Component::USER, Journal::Context::Runtime, "x = {}", x)`, also `MF_WARN`, `MF_ERROR`, `MF_TRACE`, `MF_PRINT(fmt, ...)`. Inside audio-thread code use `MF_RT_TRACE`, `MF_RT_DEBUG`, `MF_RT_WARN` or `MF_RT_ERROR` (there is no `MF_RT_INFO`), which go through a lock-free ring.

## Creating, registering, keeping

`vega.X(args)` makes an object; `| Audio`, `| Audio[ch]`, `| Audio[{ 0, 1 }]` or `| Graphics` registers it and says where it runs. Registration is what makes it process. The creators: generators `Sine`, `Phasor`, `Impulse` (each optionally with frequency or amplitude modulator nodes), `Random(Kinesis::Stochastic::Algorithm)`, `Counter(modulo, step)`, `Constant`, `Logic` (threshold or function forms), `Polynomial` (coefficients or a function of x), filters `IIR(input, a, b)`, `FIR(input, taps)`; networks `ModalNetwork`, `WaveguideNetwork`, `ResonatorNetwork`, `DuctNetwork`, `RelationNetwork`, `ParticleNetwork`, `PointCloudNetwork`, `MeshNetwork`, `InstanceNetwork`, `AssemblyNetwork`; geometry nodes `PointCollectionNode`, `LineSegmentsNode`, `PathGeneratorNode`, `TopologyGeneratorNode`, `MeshWriterNode`, `GlyphGeometryNode`, `SDFNode`, `ProceduralTextureNode`, `StreamReaderNode`; buffers `AudioBuffer`, `NodeBuffer(channel, samples, node)`, `NetworkAudioBuffer`, `FeedbackBuffer`, `TextureBuffer`, `GeometryBuffer(node)`, `MeshBuffer`, `NetworkGeometryBuffer`, `InstanceNetworkBuffer` and others; plus `vega.mint`, `vega.evolve`, `vega.read_audio/read_image/read_mesh/read_mesh_network/read_volume/read_file/read_camera/read_midi/read_osc/read_hid/read_serial/read_tablet`. A `read_*()` with no path opens a dialog.

What `|` does: a node is added to each named channel's output root (channel 0 if none). A network registered to `Audio` is switched to audio output, one registered to `Graphics` to graphics binding. An `AudioBuffer` with a channel list is registered on the first channel and cloned to the others named. 0.6.0 cloned to channels numbered by position in the list (1, 2, ...), so there only lists like `{ 0, 1 }` land as written: register on one channel and clone the rest, as in `auto buffer = vega.AudioBuffer() | Audio[2];` then `clone_buffer_to_channels(buffer, { 3 });`. A video or camera container `| Graphics` is hooked to a texture buffer.

Node arithmetic: `a >> b` chains (b reads a), `a + b` and `a * b` combine sample by sample. The result is put on the output at once, even without `| Audio`, and by default it takes over there. `+` and `*` go on the operands' channels, or channel 0, and remove both operands: `(low + high) | Audio[0]` sounds the sum once, and an operand that was already routed stops sounding on its own. `>>` goes on `b`'s channels, or channel 0, and removes only `b`, so an `a` that was already routed keeps sounding. These are the defaults of `Config::get_node_config()`. `chain_semantics` is `REPLACE_TARGET`, or `ONLY_CHAIN`, which removes every node of the chain, or `PRESERVE_BOTH`, which removes none. `binary_op_semantics` is `REPLACE`, or `KEEP`. Set them in `settings()`, or later for combinations made afterwards; `mayaflux.json` does not carry them. To use a combination only as an input (to a `NodeBuffer`, a filter, a modulator), build it directly instead, for example `std::make_shared<Nodes::CompositeOpNode<N>>(std::vector<std::shared_ptr<Nodes::Node>> { a, b }, [](std::span<const double> in) { return in[0] * in[1]; })`.

**Lifetime.** Anything held only by a local in `compose()` is gone when it returns unless the engine holds it. Registered nodes, buffers and scheduled tasks are held by the engine. Everything else (stream containers, pipelines, tap sets, chains, your own state) must be kept:

| Call | Gives | Notes |
| --- | --- | --- |
| `make_persistent(value)` | `T&` to a kept copy | `auto& count = make_persistent(0);` captured by reference in callbacks |
| `make_persistent<T>(args...)` | `T&` to a kept new object | `make_persistent<Kriya::EventChain>(get_scheduler(), "name")` |
| `make_persistent_shared<T>(args...)` | `std::shared_ptr<T>` | Also published to live code under an automatic key |
| `store(ptr)` / `store("key", ptr)` | the same pointer | The keyed form publishes it to live code as `key` |

Kept objects live until `End()`, which clears the store.

## Nodes

- Generators: `set_frequency(float)`, `set_amplitude(double)`, `get_last_output()` (the latest sample, readable from a frame callback to let sound drive a picture).
- Hooks run where the node runs: `on_tick(fn(NodeContext&))`, `on_tick_if(cond, fn)`, `Impulse::on_impulse(fn)`, `Logic::on_change_to(bool, fn)`, `on_change(fn)`. Hooks are de-duplicated by the callable's type: the same lambda expression registered twice on one node is kept once. `remove_hook(fn)`, `unhook(id)`, `remove_all_hooks()`.
- `exclude_output_from_graph()`: the node still runs and fires hooks but adds nothing to the channel. Use it for control signals and silent clocks.
- Networks take typed controls in one call: `net->set({ .frequency = 220.0, .decay = 2.0 })`. Only the members given change; a node assigned to a control is read every block and followed. `net->get()` reads them back. `ModalNetwork(modes, fundamental, Spectrum::HARMONIC | INHARMONIC | STRETCHED)` with `excite(strength)`; `WaveguideNetwork(WaveguideType::STRING | TUBE, hz)` with `pluck(position, strength)` and `strike(...)`; `DuctNetwork(length, radius)` with `set({ .pressure = ... })` and `set_length(...)`; `ResonatorNetwork(n, FormantPreset)`; `RelationNetwork` with rewrite and step operators (see the installed `Relations.md`).
- Filters: coefficients come from `Kinesis::Discrete` (`biquad_lowpass(hz, q, sample_rate, a, b)`, highpass, bandpass, notch, allpass, peaking, shelves, `one_pole`, `resonator`, `dc_block`), then `vega.IIR(input, a, b)`.

## Buffers and routing

- `vega.NodeBuffer(channel, 512, node) | Audio[channel]` turns a node's samples into a block buffer that can be recorded, processed or copied.
- `attach_quick_process(fn, buffer)` adds a per-block function; for an `AudioBuffer` the function takes `const std::shared_ptr<Buffers::AudioBuffer>&` and edits `get_data()`. To copy one channel's block to another, give the second channel its own `vega.AudioBuffer() | Audio[1]` and copy in its quick process.
- `supply_buffer_to_channel(buffer, ch, mix)` adds a buffer to a channel's mix, which divides the channel by its number of sources. It is not a copy. `set_mix_normalization_for_channel(ch, false)` makes the channel sum its sources instead.
- `create_input_listener_buffer(ch, add_to_output)` listens to an input channel (enable `input` first, in `settings()` or `mayaflux.json`).
- `get_buffer_manager()`, `add_processor(proc, buffer)`, `create_processor<P>(buffer, args)` for anything beyond a quick function.

Every output sample is soft limited and clamped to [-1, 1] by the engine before it reaches the device.

## Time

| Call | What it does |
| --- | --- |
| `schedule_metro(seconds, fn, "name", token)` | Calls `fn` at once, then every interval |
| `schedule_sequence({ { s, fn }, ... }, "name", token)` | Each delay counts from the previous event |
| `schedule_pattern(values, fn(value), durations, "name", token)` | `values`: `Kriya::recurring(vector)` loops, a vector plays once, or `fn(uint64_t step)`; durations cycle, or a `Kinesis::TimeMaps` curve |
| `schedule_line(from, to, seconds, step, retain, "name")` and `get_line_value("name")` | A ramp you read as `float*` |
| `make_persistent<Kriya::EventChain>(get_scheduler(), "name").then(fn, delay)...forever().start()` | `then`, `wait`, `every`, `times`, `repeat`, `until`, `when`, `parallel`, `fork`, `on_complete`, `cancel` |
| `schedule_task("name", Kriya::each_cycle(fn))` | Calls `fn` once a frame, with no interval to round |
| `schedule_task("name", routine)` | Your own coroutine: `Vruta::SoundRoutine` with `co_await Kriya::SampleDelay{n}` or `BufferDelay{n}`, `Vruta::GraphicsRoutine` with `FrameDelay{n}`, reached through `co_await Kriya::GetAudioPromise{}` (check `p.should_terminate`) |
| `cancel_task("name")`, `restart_task("name")` | By name |

Scheduling a task under a name that already exists replaces the old one, which is how a running clock is changed, including from live code. Name every task.

Tokens (`Vruta::ProcessingToken`): `SAMPLE_ACCURATE` is the default of every helper above and runs on the audio thread; `FRAME_ACCURATE` runs on the graphics thread once per frame; `CONDITIONAL` runs on a worker thread with wall-clock waits. With no window the frame clock still exists but keep clocks that must keep time on the sample clock. An interval shorter than one clock unit is clamped to one unit.

On the frame clock an interval is cut down to whole frames (1/24 s at 60 is 2 frames) and a task resumes at most once per drawn frame, so below the target rate a metro falls behind. 0.6.0's frame clock also ran slow when the display paced the loop (a 1/60 metro at about 0.6 of real time on one machine). There is no elapsed time call: `get_scheduler()->current_units(Vruta::ProcessingToken::FRAME_ACCURATE)` gives the frames since start, to divide by the target frame rate.

`seconds_to_samples`, `seconds_to_blocks`, `samples_to_seconds` convert.

## Which thread runs what

| Work | Thread |
| --- | --- |
| Audio nodes, audio buffers and their processors, `SAMPLE_ACCURATE` tasks (default metro, sequence, pattern, chains) | Audio callback |
| Graphics nodes and buffers, render and compute processors, `FRAME_ACCURATE` tasks, window events (`on_key_pressed`, `on_mouse_move`, ...) | Graphics thread |
| MIDI, OSC, HID, serial and tablet node hooks (`on_note`, `on_cc`, `on_message`, ...) | Input manager thread |
| Network receive callbacks | Network IO thread |
| `CONDITIONAL` tasks, `*_async` analysis results | Worker threads |
| `compose()`, `settings()` | Main thread (on macOS the main thread then runs the event loop) |

On the audio thread: no blocking, file IO, GPU readback, model inference or unbounded allocation. Pass values across threads through a node's own state (`get_last_output()`, `set_frequency`), typed network controls, or the lock-free helpers in `Transitive/Memory` (`SnapshotCell`, `OwnedCell`, `RingBuffer`). Plain `shared_ptr` captured state is fine when only one clock touches it.

## Sound material

```cpp
auto& kick = make_persistent(create_sampler("data/kick.wav"));
kick->play(0, kick->slice_from_stream());

auto ring = create_ring(4.0);
make_persistent(record_into(ring, create_input_listener_buffer(0, false)));
make_persistent(create_tap_set_from_stream(ring)
        .tap().lag(0.35).level(0.6).on_channels({ 0, 1 })
        .tap().lag(Kinesis::TimeMaps::triangle(1.0, 5.0, 0.21, 1.0)).level(0.4).on_channel(1)
        .start());
```

- `create_sampler(path)` (or no path for a dialog) gives a `SamplingPipeline`: `load(i, slice).speed = 0.5`, `play(i)`, `play_continuous(i)`, `trigger(i)`, `start(region, offset, level)` takes a free voice, `stop(i)`. Load the slots you will need before the sound runs, since `load` of a new index resizes the voice list the audio thread reads; change a loaded voice through `slice(i)`.
- `Kriya::slice_pattern` starts readings from voice pools on the frame each step names, for rhythms cut from a recording (see the example in `Kriya/SlicePattern.hpp`).
- `create_tap_set_from_stream(stream)` reads one stream with many cursors: `.tap().speed(s).lag(seconds or TimeMap).level(l).on_channel(c)` or `.on_channels({...})`, `.loop()`, then `.start()`. Keep the result.
- `create_ring(seconds, channels)` is a circular stream; `record_into(stream, buffer)` writes a buffer into it. `make_persistent_shared<Kakshya::DynamicSoundStream>(rate, channels)` plus `append_frames(samples, channel)` holds computed sound.
- `choose_audio_bounded(max_frames, truncate)` picks and loads a file (blocks on a dialog). `get_io_manager()->load_audio_bounded(path, frames, truncate)` loads without one.
- Recording the output: `get_io_manager()->capture_output("data/out/take.wav")` returns an id; `stop_audio_capture(id)` finalises. A capture still running at `End()` is finalised there. See [verifying a piece](verifying-a-piece.md).

## Files and paths

- Reading: a relative path is tried as given (from the working directory), then under the project root. Weave sets the project root to the project folder.
- Writing: a path with a folder resolves under the project root (`data/out/x.wav`); a bare file name goes to the SDK's compiled output folder. In a packaged SDK that folder is on the build machine: 0.6.1 writes to the working directory instead, 0.6.0 tries the missing path. Write with a folder that exists, preferably under `data/`.
- Model weights are looked up relative to the process working directory, not the project root. Run from the project root (Weave's run/report scripts do), or give an absolute `weights_path`.
- Dialogs (`choose_*`, `read_*()` without a path, `read_midi(config)` without a binding) block until answered and need the engine started.

## Randomness

`get_uniform_random(lo, hi)`, `get_gaussian_random`, `get_exponential_random`, `get_poisson_random` and `get_brownian_motion` give quick numbers. Each thread has its own, and they cannot be seeded (`get_random_engine().seed()` does not reach them). In 0.6.0 they shared one generator, so after a gaussian call uniform draws came out gaussian too, and threads raced on it. For a run that repeats, keep a `Kinesis::Stochastic::Stochastic draw(Algorithm::PINK)` (or `(algorithm, seed)` to repeat): `draw(min, max)`, `draw.unit()`, `draw.index(n)`, `draw.shuffle(span)`, `draw.at(x, y, z)` for noise fields. Algorithms: UNIFORM, NORMAL, EXPONENTIAL, POISSON, PERLIN, GENDY, BROWNIAN, PINK, BLUE. Use one generator per thread.

## Shape of a larger piece

Keep `user_project.hpp` short and call into files under `src/` (any `.cpp` there is built). A common shape: one namespace per piece; a `Piece` class made with `make_persistent_shared<Piece>()` whose `start()` builds the parts, opens windows, binds keys, then one `schedule()` that holds every named clock so a reader sees them in one place.
