# Creative projects with MayaFlux

Read the [MayaFlux guide](mayaflux-guide.md), especially the first four sections, its subsystem map and execution constraints. Identify the [configured SDK](project-context.md) before introducing framework calls.

## Turn an idea into an experiment

Find the material and the experience the person wants. A recording can be cut, measured, reordered or read on several independent time maps. A surface can be generated from the relationship between two values, and those relationships can become sound or control. A rule can change a score by remembering the decisions it made. Offer possibilities in terms of what someone can hear, see, control or discover.

For an exploratory brief, offer two or three genuinely different treatments and let the person choose. For a specific brief, make a small working pass. Reuse their preferred inputs and project structure. Ask a focused question when the input, platform, or desired outcome changes the implementation materially.

Map the chosen experiment:

- **Material.** What numerical representation and scale does the work need? Could another representation reveal something interesting?
- **Transform.** Which operations turn that material into the desired behavior? Search Kinesis, Yantra, Nodes, Buffers and relevant guides before reimplementing library facilities.
- **Time.** Decide which values advance per sample, block, frame, event or completed operation. Choose the schedule that fits the material and actual execution constraints.
- **Lifetime and execution.** Follow the engine registration and ownership contract. Check the thread and device boundaries before sharing state across callbacks.
- **Feedback.** Decide what makes the first pass observable, such as an unchanged reading, a controlled input, a recording, a visual trace, or a repeatable seed. Expose controls named for the work, such as density, read speed, distortion, or spacing.

Start with a narrow experiment and extend it as the person discovers what matters. For a custom algorithm, create a small named function with parameters that express its effect. When a parameter changes in a running audio or graphics callback, check the SDK's synchronization and lifetime facilities.

## First build and feedback

Use the existing project's build conventions. For a new Weave project, use the flags needed for this experiment, for example docs or a selected asset. `Weave new <Name> <destination>` creates one; build with `cmake --preset release` and `cmake --build --preset release`. The normal scaffold calls `settings()` before engine initialization and `compose()` once after startup. Respect the active configuration and return control to the engine after constructing the work.

Include a minimal input that is available on the user's machine. For a problem involving a user's media, keep the original and make the experiment on a copy or with a reference input. You can generate synthetic values if that helps isolate the transform. Use the installed engine's plain C++ route unless the work calls for Lila. When working live, identify the target running process and objects available under the project's live exposure configuration.

Build before claiming the example works. Run the relevant experiment when the user wants to see, hear or test it and the hardware is available. Keep audio levels modest during initial tests, especially for feedback or extreme transformations. Give the user the runnable file, the exact build/run command, what they can change and how the experiment was verified.

## Working programs from the website

The persona pages hold complete programs, with their shaders, written for MayaFlux 0.6. When the idea is near one, read it before writing from nothing: it shows the calls working together. Take the technique, and make the material and the choices the person's own.

In a project that has fetched its docs ([project context](project-context.md)) a page is `docs/website/personas/<page>/index.md`. Otherwise it is `https://mayaflux.org/personas/<page>/index.md`.

| Page | What its programs do |
| --- | --- |
| `musician_starting/familiar` | Oscillator, noise, envelope, filter, delay, clock, sequence, live input, each in a few lines |
| `musician_starting/grains` | Cut a recording at its onsets, reorder and scatter it, answer a live voice |
| `musician_starting/lines` | Reed pipe and string models on patterns of their own, form with event chains, Nexus regions |
| `musician_starting/past` | Record into a ring and read it with moving taps that feed back |
| `musician_starting/words` | Rewriting grammars and relation networks driving resonators |
| `musician_starting/pictures` | A picture read as a spectrogram, or as patches of colour that each sound |
| `visual_artist_starting/ghosts` | The past of a film held in layers and read by courses, steered by sound |
| `visual_artist_starting/vision` | Vision models on camera or film: maps, outlines, grids of cells, pose |
| `visual_artist_starting/form` | Surfaces from functions, instances, points that catch each other, mesh networks, materials |
| `visual_artist_starting/influence` | One function read as light, height or sound, Nexus bodies, shadows |
| `visual_artist_starting/motion` | Imported animation read at several times, smoke in a fluid volume, a skinned body from a function, bodies that a grammar writes and voices |

A program on a page may need files or model assets that the page names, and settings it shows. A snippet may omit settings on purpose, since `mayaflux.json` can turn on audio input and input devices without a rebuild ([essentials](api-essentials.md)). Check that the project does one or the other.

## Examples to develop further

The following small projects illustrate two readings of one numerical gesture. They use the MayaFlux 0.6.0 API as a starting point. Check the installed declarations before adapting them to a different SDK. Each block is a complete replacement for a scratch project's `src/user_project.hpp`.

### One stream, two independent readings

Generate a second of numerical material using a folded curve as its amplitude shape. Two tap cursors read it at distinct rates and place the readings on separate output channels. Change `fold`, the carrier frequency or either tap speed to change their relationship. The synthetic source requires no downloaded model or audio file.

```cpp
#include "MayaFlux/MayaFlux.hpp"
#include <cmath>
#include <numbers>
#include <vector>

double contour(double phase, double fold)
{
    const double t = 2.0 * std::numbers::pi * phase;
    return 0.5 + 0.5 * std::sin(t + fold * std::sin(3.0 * t));
}

void settings() {}

void compose()
{
    using namespace MayaFlux;
    const auto rate = Config::get_sample_rate();
    constexpr double fold = 0.75;
    std::vector<double> samples(static_cast<size_t>(rate));

    for (size_t i = 0; i < samples.size(); ++i) {
        const double seconds = static_cast<double>(i) / rate;
        samples[i] = contour(seconds, fold)
            * std::sin(2.0 * std::numbers::pi * 120.0 * seconds);
    }

    auto stream = make_persistent_shared<Kakshya::DynamicSoundStream>(rate, 1);
    stream->append_frames(samples, 0);
    store(create_tap_set_from_stream(stream)
        .tap().speed(1.0).level(0.12).on_channel(0).loop()
        .tap().speed(1.5).level(0.12).on_channel(1).loop()
        .start());
}
```

The example assumes a stereo output configuration. Confirm the available output channels if the project configuration differs. Compare a constant amplitude shape with the folded shape and then compare equal reading speeds with the unequal ones. The [many readings of one sound](https://mayaflux.org/tutorials/sculpting-data/foundations/02-sampling-and-taps/) lesson develops independent taps, time maps and regions further.

### The same gesture as a surface

Use the same mathematical function to change the radius of a parameterized surface. Here it is evaluated along the circumference. The generator supplies mesh data, the registered mesh is rendered in a chosen window, and the view transform specifies how to see it.

```cpp
#include "MayaFlux/MayaFlux.hpp"
#include "MayaFlux/Buffers/Geometry/MeshBuffer.hpp"
#include "MayaFlux/Buffers/Shaders/RenderProcessor.hpp"
#include "MayaFlux/Kinesis/GeometryPrimitives.hpp"
#include "MayaFlux/Kinesis/MatrixTransforms.hpp"
#include <cmath>
#include <numbers>

double contour(double phase, double fold)
{
    const double t = 2.0 * std::numbers::pi * phase;
    return 0.5 + 0.5 * std::sin(t + fold * std::sin(3.0 * t));
}

void settings() {}

void compose()
{
    using namespace MayaFlux;
    Core::WindowCreateInfo config;
    config.title = "Folded contour";
    config.width = 900;
    config.height = 600;
    auto window = create_window(config);
    window->show();

    auto surface = std::make_shared<Buffers::MeshBuffer>(
        Kinesis::generate_parametric_surface([](float u, float v) {
            const float a = u * glm::two_pi<float>();
            const float r = 0.7F + 0.3F * static_cast<float>(contour(u, 0.75));
            return glm::vec3(r * std::cos(a), 1.4F * v - 0.7F, r * std::sin(a));
        }, 64, 32)) | Graphics;
    surface->setup_rendering({ .target_window = window });
    surface->get_render_processor()->set_view_transform(Kinesis::look_at_perspective(
        { 0.0F, 1.0F, 4.0F }, { 0.0F, 0.0F, 0.0F },
        glm::radians(45.0F), 900.0F / 600.0F, 0.1F, 100.0F));
}
```

Try different folds and sample counts to explore how the same curve reads under different representations. Read the installed `Matrix-Mesh-Radiance.md` and `Viewport.md` for rendering, view transforms and changing geometry.

### A drone whose tuning a rule rewrites, with an echo

Four partials summed into one node (built directly, so it is not routed to the output by itself) feed a block buffer, so the whole sound can be recorded into a ring and read back by two lagging taps, one per side. A pattern of uneven gaps rewrites the tuning from a rule of the step number.

```cpp
#include "MayaFlux/MayaFlux.hpp"

void settings() {}

void compose()
{
    auto p0 = vega.Sine(55.0, 0.05);
    auto p1 = vega.Sine(82.5, 0.04);
    auto p2 = vega.Sine(123.75, 0.03);
    auto p3 = vega.Sine(185.6, 0.02);
    auto& partials = make_persistent(std::vector { p0, p1, p2, p3 });

    auto sum = std::make_shared<Nodes::CompositeOpNode<4>>(
        std::vector<std::shared_ptr<Nodes::Node>> { p0, p1, p2, p3 },
        [](std::span<const double> in) { return in[0] + in[1] + in[2] + in[3]; });
    auto drone = vega.NodeBuffer(0, 512, sum) | Audio[0];
    auto right = vega.AudioBuffer() | Audio[1];
    attach_quick_process([drone](const std::shared_ptr<Buffers::AudioBuffer>& buffer) {
        buffer->get_data() = drone->get_data();
    }, right);

    schedule_pattern(
        [](uint64_t step) { return 55.0 * std::pow(1.0005, static_cast<double>(step % 17)); },
        [&partials](double root) {
            for (size_t i = 0; i < partials.size(); ++i) {
                partials[i]->set_frequency(static_cast<float>(root * std::pow(1.5, static_cast<double>(i))));
            }
        },
        { 3.0, 5.0, 4.0 }, "retune");

    auto ring = create_ring(4.0);
    make_persistent(record_into(ring, drone));
    make_persistent(create_tap_set_from_stream(ring)
            .tap().lag(0.7).level(0.3).on_channel(0)
            .tap().lag(1.1).level(0.3).on_channel(1)
            .start());
}
```

Change the rule, the gaps or the lags. To check it without listening, add the capture lines from [verifying a piece](verifying-a-piece.md) and measure: the two channels should correlate strongly but not perfectly, and the envelope should drift.

### Points that breathe with a sound

A silent slow sine is read every frame and pushes a field of two thousand points. Sound and picture share one number; no bridge is needed.

```cpp
#include "MayaFlux/MayaFlux.hpp"

void settings() {}

void compose()
{
    auto low = vega.Sine(0.2, 1.0);
    low | Audio[0];
    low->exclude_output_from_graph();

    auto window = create_window({ .title = "Field", .width = 900, .height = 900 });

    std::vector<Nodes::PointVertex> start(2000);
    for (auto& p : start) {
        p.position = glm::vec3(get_uniform_random(-1.0, 1.0), get_uniform_random(-1.0, 1.0), 0.0F);
        p.size = 3.0F;
    }
    auto cloud = vega.PointCollectionNode(start);
    auto shown = vega.GeometryBuffer(cloud) | Graphics;
    shown->setup_rendering({ .target_window = window });
    window->show();

    schedule_metro(1.0 / 60.0, [cloud, low] {
        const auto push = static_cast<float>(low->get_last_output());
        for (auto& p : cloud->get_points()) {
            const glm::vec2 at(p.position);
            const glm::vec2 flow(std::sin(3.0F * at.y + push), std::cos(3.0F * at.x - push));
            p.position += glm::vec3(0.004F * flow, 0.0F);
            p.position = glm::clamp(p.position, glm::vec3(-1.0F), glm::vec3(1.0F));
        }
        cloud->set_points(cloud->get_points());
    }, "drift", Vruta::ProcessingToken::FRAME_ACCURATE);
}
```

The frame task runs on the graphics thread and only reads the node's latest sample. Replace the sine with any node: an input listener's level, an analysis result, a MIDI controller.

### Develop the relationship

These two experiments can share one `contour` function in the same project or consume it from a small [reusable module](community-export.md). As a third experiment, choose one source of values and have two outputs consume it. The audio can read the shape as amplitude or position in a stream, while geometry uses it as a distance or color. A single expression evaluated on different domains is useful before introducing cross-thread state. To make the computation respond live, inspect the installed scheduling, buffer-sharing and renderer APIs.

For a shader that reads the current audio block, consult the installed `GPU-CPU-IO-Map.md` and [Sound moves the picture](https://mayaflux.org/tutorials/sculpting-data/foundations/04-sound-moves-the-picture/). That lesson uses storage-buffer binding and explicit renderer setup. Confirm the buffer shape, descriptor set and binding, and callback thread in the selected SDK. Add the visible effect with known input first, then experiment with a loop in which the resulting structure also influences future sound.

Try contrasting treatments of the same material. Use the user's reaction to decide what to keep. A finished example should explain the relationship between values and the output, and identify a couple of meaningful parameters for further exploration.
