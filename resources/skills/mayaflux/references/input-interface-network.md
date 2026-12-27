# Keys, devices, interfaces and the network

Read [essentials](api-essentials.md) first. The installed guides `Forma.md`, `Forma-Bridge.md`, `Forma-Plot.md` and `Settings.md` go deeper. Facts here were read from MayaFlux 0.6.1.

## Keys and pointer

```cpp
on_key_pressed(window, IO::Keys::Space, [] { /* ... */ }, "fire");
on_key_pressed(window, IO::Keys::S | IO::Modifiers::Ctrl, [] { /* ... */ }, "save");
on_mouse_move(window, [window](double x, double y) {
    const glm::vec3 ndc = normalize_coords(x, y, window);
}, "hand");
```

Also `on_key_released(window, key, fn)`, `on_any_key(window, fn(IO::Keys))`, `on_mouse_pressed(window, IO::MouseButtons::Left, fn(x, y))`, `on_mouse_released`, `on_mouse_drag(window, button, fn, on_start, on_end, name)`, `on_scroll(window, fn(dx, dy))`, `cancel_event_handler(name)`. Callbacks run on the graphics thread, so they can touch graphics state directly; hand values to audio through node setters or typed controls. A bare key fires whatever modifiers are held; a modifier combination matches Shift, Ctrl, Alt and Super exactly (lock keys ignored). These handlers also fire on keys a camera preset or a focused Forma field is using. Pointer coordinates are window pixels from the top left; `normalize_coords` gives [-1, 1] with y up.

## MIDI, OSC, HID, serial, tablet

Each backend is off by default. Enable it in `settings()` as below, or in `mayaflux.json` with no rebuild ([essentials](api-essentials.md)):

```cpp
void settings()
{
    auto& input = Config::get_global_input_config();
    input.midi.enabled = true;
    input.osc.enabled = true;
    input.osc.receive_port = 8000;
    Config::get_global_network_config().udp.enabled = true;
}
```

OSC input opens a UDP endpoint through the network subsystem, so it also needs the network's UDP backend (`udp.enabled`, or `GlobalNetworkConfig::with_osc(8000, 9000)`). Presets: `GlobalInputConfig::with_midi()`, `with_osc(port)`, `with_gamepads()`, `with_tablet()`.

```cpp
auto keys = vega.read_midi(Nodes::Input::MIDIConfig {});
keys->on_note([tone](uint8_t note, uint8_t velocity, bool is_on) {
    if (is_on) {
        tone->set_frequency(static_cast<float>(440.0 * std::pow(2.0, (note - 69) / 12.0)));
    }
});

auto fader = vega.read_osc(Nodes::Input::OSCConfig::normalized(0.0, 127.0), bind_osc("/fader"));
fader->on_message([](const std::string& address, const auto& arguments) { /* ... */ });
```

- `vega.read_midi(config)` with no binding opens a device picker and blocks; it returns null if cancelled or no device exists. `vega.read_midi(config, bind_midi(device_id, channel))` binds directly; `bind_midi_cc(cc, channel)`, `bind_midi_note_on(channel)`. `MIDIConfig::cc(n)`, `note(n)`, `pitch_bend()`, `.on_channel(ch)`. MIDINode also has `on_cc(fn(cc, value))`, `on_pitch_bend(fn(bend))`, `note_held(ch, note)`, `held_notes(ch)`, `cc_value(ch, cc)`, and `signal(MIDIControl::cc(74))`, a node that follows one control.
- An input node is also a node: its sample output is the smoothed value, so it can modulate audio directly or be read with `get_current_value()`. Hooks: `on_input`, `on_value_change`, `on_threshold_rising/falling`, `on_range_enter/exit`, `on_button_press/release`.
- Input hooks run on the input thread, not the audio or graphics thread.
- Devices: `get_midi_devices()`, `get_hid_devices()`, `get_all_input_devices()`. HID: `vega.read_hid(config, bind_hid(vid, pid))`. Serial: `vega.read_serial(config)` asks for a port, baud and framing; `write_serial(id, text)` sends.

## Network

- Receive: `auto source = on_message_received(Core::EndpointInfo { ... }, [](const Core::NetworkMessage& m) { /* m.data, m.sender_address */ }, "name");` (runs on the network thread). Enable the transport in `get_global_network_config()` (`with_udp(recv, send)`, `with_tcp(port)`, `with_uds()`).
- Send: `Portal::Network::NetworkSink sink({ .endpoint = { .address = "127.0.0.1", .port = 9000 }, .transport = Portal::Network::NetworkTransportHint::UDP }); sink.send(bytes);` OSC bytes come from `Portal::Network::serialize_osc("/address", { 1.0F, std::string("x") })`.

## Forma: interfaces that are numbers too

Forma is not a widget kit. A surface is a window or image; an element is any shape that holds a value, draws or not, and can be bridged to nodes, shaders and buffers.

```cpp
auto surface = Portal::Forma::create_surface({ .title = "Controls", .width = 400, .height = 120 }, "controls");
auto level = Portal::Forma::create<float>(surface,
    Portal::Forma::Geometry::horizontal_fader({ .min = { -0.9F, -0.2F }, .max = { 0.9F, 0.2F } }, 0.08F), 0.5F);
auto gain = vega.Constant(0.5);
Portal::Forma::bridge().at(level.state).write(gain);
```

`horizontal_fader(bounds, handle_width, track_color, handle_color)` takes bounds in the surface's [-1, 1] space; `vertical_fader` and the other forms are in `Portal/Forma/Primitives/FormFactory.hpp`.

- `bridge().at(state)` links a value: `.bind(node)` (the element follows a node), `.bind(fn)`, `.write(constant_node)`, `.write(vkbuffer, "shader.frag.spv", offset)` (into shader bytes), `.write(fn(span<const float>))`.
- Element values belong to the graphics thread; from another thread send them through the bridge.
- `Portal::Forma::inspect(node)`, `inspect(buffer)`, `inspect_node_graph()`, `inspect_buffers()`, `inspect_scheduler()` open live inspectors, useful when diagnosing.
- Plots of buffers and analyses: see `Forma-Plot.md`.

Read `Forma.md` for the exact form builders before writing an interface; their parameters change more often than the rest of the API.

## Scenes, worlds and saved state

- A model file: `vega.read_mesh(path)` or `vega.read_mesh_network(path)` (see [graphics](graphics.md)). For a whole scene with cameras, lights and motion: `create_orchestrator()`, `orchestrate_chosen_model(orchestrator)` (picker) returns the assembly, its realization and rows; `present_realization(...)` draws it.
- Positioned entities and regions:

```cpp
auto& fabric = make_persistent(create_fabric("world"));
auto walker = std::make_shared<Nexus::Emitter>([](const Nexus::InfluenceContext&) { });
fabric->wire(walker).every(1.0 / 60.0).position_from([t = 0.0]() mutable {
    t += 1.0 / 60.0;
    return glm::vec3(0.5 * std::sin(t), 0.5 * std::cos(1.3 * t), 0.0);
}).finalise();
fabric->add_expanse(std::make_shared<Nexus::Expanse>(
    [](const glm::vec3& p) { return glm::length(p) < 0.3F; },
    [bell](uint32_t) { bell->excite(0.6); },
    [](uint32_t) { }));
fabric->commit_every(1.0 / 60.0, Vruta::ProcessingToken::SAMPLE_ACCURATE);
```

  An `Expanse` is a region with enter and leave callbacks; an `Emitter` carries a function of its influence context, which can light the lit shaders or drive anything else. A `Nexus::Presence(query_radius, perception, influence, radiate)` affects what is near it: wired like an emitter, it calls `radiate(id, weight)` for each neighbour, with a weight that is 1 at its position and falls to 0 at its radius.
- A wired entity can also be fired by input: `fabric->wire(entity).on(window, IO::Keys::K).finalise()`, and likewise mouse buttons, network sources and broadcast sources.
- `save_state(tapestry, "data/state")` and `load_state(...)` keep a world between runs.

The installed `Matrix-Mesh-Radiance.md` explains cameras, lights and meshes as numbers; read it before building a scene.
