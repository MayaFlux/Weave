# Computation, analysis, models and simulation

Read [essentials](api-essentials.md) first. The installed guides `GPGPU-Guide.md`, `Granular-Guide.md`, `Vision.md`, `GPU-CPU-IO-Map.md` and `Relations.md` explain the design in depth. Facts here were read from MayaFlux 0.6.1. Analysis and model headers come from `#include "MayaFlux/WorkflowIncludes.hpp"`; fields, grids and volumes from `#include "MayaFlux/SimulationIncludes.hpp"` (both after `MayaFlux.hpp`).

## Choose the layer

| Need | Reach for |
| --- | --- |
| A formula over a span of numbers (samples, pixels, positions) | `Kinesis` free functions, called anywhere |
| Cut, measure, sort and rebuild a recording | `Yantra::Granular::Grains` |
| A named analysis with a typed result | Yantra analyzers and extractors |
| Your own GPU kernel on a buffer | `ComputeProcessor` with a `.comp` in `data/shaders`, or a generated `ShaderSpec` |
| A per-vertex or per-instance function on the GPU from one C++ lambda | `MF_FIELD` with `GpuFieldOperator` |
| Cellular rules, reaction diffusion, fluids | `vega.evolve` |
| Speech, pitch, pose, vision models | The model analyzers, with weights fetched by Weave |

## Kinesis: mathematics with no medium

Look here before writing any algorithm. In `Kinesis::Discrete`: spectra (`accumulate_spectrum`, `normalise_overlap`, `frequency_shift`, `phase_vocoder_*`), transforms (`linear`, `normalize`, `fade`, `quantize`, interpolation), filter coefficients (`biquad_*`, `one_pole`, `resonator`, `dc_block`), analysis (`rms`, `mean`, `median`, `entropy`, `estimate_frequency`, `onset_positions`), tapers (`hann`, `hamming`, `blackman`), `resample(src, from_rate, to_rate)`, convolution and correlation, sorting, kernels (Lorenz, Kuramoto, coupled map lattices, Chebyshev and Fourier series), Boolean logic (LFSRs, comparators, clocked registers), rhythm (`maximally_even_sequence`, `onset_gaps`). In `Kinesis`: `soft_limit`, `soft_clip`, `map`, `smoothstep`, easing, `generate_parametric_surface` and other geometry generators, view math (`look_at_perspective`). `Kinesis::TimeMaps` (linear, exponential, triangle, piecewise_linear) drive pattern durations and tap lags. `Kinesis::Vision` has CPU pixel operations (`rgba_to_gray`, `rgba_to_hsv`, thresholds, `sobel`, `canny`, `gaussian_blur`, `connected_components`, optical flow). `Kinesis::Stochastic` is randomness.

## Granular work on a recording

```cpp
using namespace MayaFlux::Yantra;
const auto sound = choose_audio_bounded(30 * Config::get_sample_rate(), true);
if (!sound) {
    return;
}
FeatureExtractorConfig onsets;
onsets.method = ExtractionMethod::ONSET_PIECES;
const auto made = Granular::Grains(sound).cut(onsets).select().joined().to_stream();
make_persistent(create_tap_set_from_stream(made).tap().on_channels({ 0, 1 }).start());
```

Stages must come in order: `cut(config)` or `windows(size, hop)` first; then any of `select`, `select_by(measures)`, `sort`, `order(GrainSorterConfig)`; then exactly one of `contour`, `scatter`, `joined()`, `spaced(seconds)`; then `to_stream()`, `to_container()` or `found()`. Out-of-order stages throw `std::logic_error` with a plain message. The synchronous calls run on the calling thread (fine in `compose()` for a short file; never on the audio thread); `to_stream_async(work, done)` runs on a worker and calls `done` there. `ExtractionMethod`: HIGH_ENERGY_DATA, PEAK_DATA, OUTLIER_DATA, HIGH_SPECTRAL_DATA, ABOVE_MEAN_DATA, OVERLAPPING_WINDOWS, ZERO_CROSSING_DATA, SILENCE_DATA, ONSET_DATA, ONSET_PIECES, QUIET_PIECES. Orders include WALK, SHUFFLE, LIKENESS, FOLLOW, INTERLEAVE, REPEAT, MIRROR, THIN.

## Analyzers

Each analyzer has aliases by input: `Standard...` takes `std::vector<Kakshya::DataVariant>`, `Container...` takes a sound container, `Region...` a region. For example `Yantra::ContainerEnergyAnalyzer` with `EnergyAnalyzerConfig { .method = EnergyMethod::RMS }` and `analyze_energy(container)` returns per-channel `energy_values`, `window_positions`, `event_positions` and statistics. Others: spectral, statistical, waveform, windowed kernel, feature extractors (`ContainerGroupFeatureExtractor` returns a `RegionGroup`), and GPU variants. `Yantra::ComputeMatrix::create()` runs operations by type or name, synchronously, as `std::future`s, in parallel or chained.

`Kriya::Earshot` (`create_earshot(input_channel)`) listens to live input and hands spans to a handler or a model analyzer on a worker thread (`on_span(analyzer, handler, max_seconds)`).

## Vision on film and camera

- `create_vision_workflow()` runs analysis against frames. Keep it (`store`): destroying it stops every run.
- `Kinesis::Vision::VisionQuery` switches work on by intent. `classify` and `embed` need their params set explicitly (`.classify = Kinesis::Vision::ClassifyParams {}`).
- The optical flow colour picture is off unless asked: `.estimate_motion = Kinesis::Vision::EstimateMotionParams { .flow = { .visualize = true } }`. Soft, textureless footage can give an almost empty motion picture at the default `eigen_threshold` of 1e-3; try 1e-4.
- Read depth and anomaly results from `analysis().depth` and `analysis().anomaly`; `result(intent)` returns nothing for them.
- The installed `Vision.md` and the website's [vision programs](creative-projects.md#working-programs-from-the-website) show complete routes.

## Models and their weights

| Asset id (Weave) | Used by | Default weights path |
| --- | --- | --- |
| `swiftf0` | `StandardPitchAnalyzer`, Voiced | `data/tensors/swiftf0/weights.pt` |
| `silero_vad` | `StandardVadAnalyzer`, speech segmenter | `data/tensors/silero/silero_vad_16k.safetensors` |
| `hubert_phoneme_en` | phoneme analyzer and extractor (with `silero_vad`) | `data/tensors/hubert_phoneme/...` |
| `dinov2_vits14`, `ade20k_labels`, `trackon2_dinov2` | `VisionAnalyzer` (classify, segment, depth, track) | `data/tensors/dinov2_vits14/...` |
| `vitpose_plus_small`, `vitpose_plus_small_wholebody` | `PoseAnalyzer` | `data/tensors/vitpose_plus_small/...` |

- Fetch with `Weave manage <project> --asset swiftf0` (or `--list-assets --tag speech`). Files land under the project's `data/`.
- The default paths are relative to the process's working directory. Run the program from the project root, or set `config.weights_path` to an absolute path. A missing file throws `std::runtime_error` naming the path and suggesting Weave.
- The pitch model runs at 16 kHz: a config sample rate other than that throws `std::invalid_argument`; resample first (`Kinesis::Discrete::resample`).
- Model runs never belong on the audio thread: use `Earshot`, an async call, or a `CONDITIONAL` task, and bring results back through a lock-free cell or a scheduled frame task.

## Your own GPU computation

A compute shader in `data/shaders/blur.comp` is compiled by the project to `blur.comp.spv`:

```cpp
auto processor = std::make_shared<Buffers::ComputeProcessor>("blur.comp.spv", 256);
add_processor(processor, buffer, Buffers::ProcessingToken::GRAPHICS_BACKEND);
processor->bind_buffer("params", params_buffer);
processor->set_push_constant_data(MyPush { .time = 0.0F });
```

- The processed buffer binds first as `input`, then `output`, then `buffer_N`; `bind_buffer(name, buffer)` with no declared binding takes the next free binding in set 1 as a storage buffer. Declare explicit bindings through `ShaderConfig` when the shader's layout differs.
- Dispatch defaults to one thread per element over `workgroup_x`; `set_manual_dispatch(x, y, z)`, `set_workgroup_size`, `set_iteration_count(n)`.
- Each run waits for the GPU by default (`set_deferred_submission(true)` to overlap). It runs on the graphics thread for graphics buffers. `AudioComputeProcessor` runs a kernel over audio blocks on the AUDIO_PARALLEL path. 0.6.1 buffers those blocks and starts output a few blocks late; 0.6.0 repeated or lost blocks between the graphics and audio threads.
- `ShaderSpec::Assemble{}.tmpl(KernelTemplate::Stencil).ssbo("state_in", ...).pc("rate", ...).op(KernelOp::WeightedBlend).workgroup(16, 16).build()` writes a kernel from code.
- `MF_FIELD(name, [](glm::vec3 p) { ... })` produces C++ and shader text from one lambda; bind it with `GpuFieldOperator::bind(FieldTarget::POSITION or COLOR, field)` and tune it with `set({ .params = glm::vec4(...) })`.
- Reading GPU data back (`download_bound`, `download_from_gpu`, `VolumeGridBuffer::read_field`) waits for the GPU: do it on the graphics thread or a worker, sparingly.

## Simulations

`vega.evolve(...)` builds and draws a simulation in one call and needs `render.target_window` or `target_images`:

- Grids: `RelaxationGridBuffer::GridConfig { .width, .height, .rule = { .state = GpuDataFormat::UINT32, .shader = "relax_conway_rule.comp" }, .emit = { .shader = "relax_vertex_emit.comp" } }` with a seed function `(x, y) -> cell`. Library rules include Conway and Gray-Scott (`relax_gray_scott_rule.comp`, constants such as `{ 0.06F, 0.062F }`); the seed's cell type must match the rule's cell format.
- Fluids: `vega.evolve(volume, VolumeGridBuffer::FlowConfig { .time_step, .viscosity, .jacobi_iterations, .carried = {...}, .buoyancy = ... }, render)` with a `VolumeGridBuffer(Kinesis::Lattice3D, fields)`; missing fields are declared for you.
- Fields over particles: `vega.evolve(particle_network, SpatialFieldConfig {...}, [](auto& field) { field->bind(...); }, render)`.

## Data at rest

`Kakshya::DynamicSoundStream` (growable or circular sound), `SoundFileContainer` (a loaded file), regions and region groups (spans of any container), `TextureCollection` (a stack of images on the GPU), `CompositeContainer` (rows from CSV, TSV or XML via `vega.read_file(path)` or `choose_composite()`), tensors via `get_io_manager()->load_tensors(path)`. Plain `std::vector<double>` is fine wherever a span of numbers is enough.
