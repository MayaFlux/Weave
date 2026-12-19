> **SNAPSHOT, MAY LAG BEHIND.** This is a copy of the MayaFlux autonomous guide bundled with Weave for use without a network. If a `mayaflux` skill is installed in this project, use that instead. The current guide is https://github.com/MayaFlux/autonomous-guide; the Weave skill's `SKILL.md` says how to fetch it.

# Windows, geometry, images and shaders

Read [essentials](api-essentials.md) first for creation, lifetime and threads. The installed guides `Matrix-Mesh-Radiance.md`, `Viewport.md`, `GPU-CPU-IO-Map.md` and `Portal-Text.md` go deeper. Facts here were read from MayaFlux 0.6.0.

## The render path

Every visible thing is a buffer with a render processor drawing into a window or image target:

```cpp
auto window = create_window({ .title = "Field", .width = 900, .height = 900 });
auto cloud = vega.PointCollectionNode(points);
auto shown = vega.GeometryBuffer(cloud) | Graphics;
shown->setup_rendering({ .target_window = window });
window->show();
```

1. Create the window (`WindowCreateInfo`: title, width, height, fullscreen, resizable, decorated, transparent, floating, clear_color, monitor_id). Two windows must have different titles.
2. Register the buffer with `| Graphics` before `setup_rendering`.
3. `setup_rendering(RenderConfig)` attaches the render processor. Without `target_window` or `target_images` nothing draws; `vega.mint` and `vega.evolve` refuse with an error.
4. Show the window. A hidden window, or one with no rendering buffers, is not presented.

`RenderConfig` fields: `target_window`, `target_images`, `vertex_shader`, `fragment_shader`, `geometry_shader`, `topology` (default POINT_LIST), `polygon_mode`, `cull_mode`, `depth_test`, `depth_write`, `additional_textures`, `scissor`, `draw_band` (BACKDROP, BASE, TRANSLUCENT, OVERLAY, FOREMOST), `draw_priority`, `default_sampler`. Leave shader names empty to get each buffer's defaults.

After `setup_rendering`, `buffer->get_render_processor()` gives the knobs: `set_view_transform(Kinesis::look_at_perspective(eye, target, fov_radians, aspect, near, far))`, `set_view_transform_source(fn)`, `enable_depth_test()`, `enable_alpha_blending()`, `set_blend_attachment(...)`, `set_transparent(bool)`, `set_geometry_transform(mat4)`, `set_instance_count(n)`, `set_push_constant_data(struct)`, `set_specialization_constant(id, value)`, `bind_texture({ .name, .image })`, `set_visible(bool, buffer)`, `add_target_window(window, buffer)`.

Camera controls without writing them: `bind_viewport_preset(window, render_processor, ViewportPresetMode::Orbit)` (also Fly with WASD/QE and right drag, PanZoom2D, Screenspace), or `bind_orbit_preset(window)` / `bind_fly_preset(window)` for every buffer drawing into the window.

Window state: `window->get_state().current_width` and `current_height` (logical size; on macOS the framebuffer is larger on a scaled display), `normalize_coords(x, y, window)` turns pointer coordinates into NDC, `aspect_ratio(window)`.

## Geometry

| Want | Use | Default shaders |
| --- | --- | --- |
| Points you set from code | `vega.PointCollectionNode(vector<PointVertex>)` in `vega.GeometryBuffer(node)` | `point.vert.spv`, `point.frag.spv` |
| Lines | `vega.LineSegmentsNode()` with `add_line(a, b)`; `PathGeneratorNode` for curves | `line.vert.spv`, `line.geom.spv`, `line.frag.spv` |
| A mesh from a function | `vega.mint(StructureConfig::Object { .mesh = Kinesis::generate_parametric_surface(fn, u, v), .render = { .target_window = window } })` or `std::make_shared<Buffers::MeshBuffer>(mesh) \| Graphics` | `triangle.vert.spv`, `triangle.frag.spv` (`mesh_textured.frag.spv` with a texture) |
| A mesh you rewrite | `vega.MeshWriterNode()` with `set_mesh(...)`, in `vega.MeshBuffer(node)` or a `MeshNetwork` slot | as above |
| Many copies | `vega.mint(StructureConfig::Instances { ... })` or `InstanceNetwork` | instance shaders |
| A model file | `auto meshes = vega.read_mesh("data/model.glb") \| Graphics;` then `setup_rendering` on each; `vega.read_mesh_network(path)` keeps parts | layered when the file has materials |
| A particle or point system | `vega.ParticleNetwork(n, min, max) \| Graphics` with `create_operator<Nodes::Network::PhysicsOperator>()`, drawn by `vega.NetworkGeometryBuffer(net)`; or `vega.evolve(network, SpatialFieldConfig, binder, render)` | network geometry shaders |

`PointVertex` holds `position`, `color` (vec4, default white), `size` (default 10), `uv`, `normal`, `tangent`, `group`. Update points every frame from a `FRAME_ACCURATE` task: edit `cloud->get_points()` and call `cloud->set_points(...)` or `update_point(i, p)`, which mark the data for upload. Editing through `get_points()` alone does not.

Coordinates: with no view transform, geometry is in normalized device coordinates ([-1, 1] on both axes, y up). Give a view transform for 3D.

## Images, video, camera, text

```cpp
auto image = vega.read_image("data/photo.png") | Graphics;
image->setup_rendering({ .target_window = window });
```

- `vega.read_image()` with no path opens a dialog; `choose_image()` returns a `TextureBuffer` whose `get_pixel_data()` and `get_width()` give CPU pixels for analysis.
- `TextureBuffer(w, h, ImageFormat, pixels)`: `set_pixel_data(data, size)` re-uploads; `set_gpu_texture(image)` swaps in a GPU image. Its fragment shader samples `texSampler` at set 0 binding 1; `additional_textures` take bindings 2, 3 and so on. Only TRIANGLE_STRIP topology.
- Video: `auto [film, sound] = choose_video({ .target_width = 640, .target_height = 360 }); film->set_looping(true); auto frames = get_io_manager()->hook_video_container_to_buffer(film);` then `frames->setup_rendering({ .target_window = window })`. A video buffer removes itself at the end unless looping.
- Camera: `vega.read_camera()` (picker) `| Graphics`, then `get_associated_buffer` for the buffer to render.
- Layered history of frames: `create_chimera({ .width, .height, .ring_frames }, { .target_window = window, .fragment_shader = "layers.frag.spv" })`, then `builder.layer().from(collection).lag(seconds)` per layer and `store(builder.start())`. The fragment shader reads a `sampler2DArray` at binding 1 and a push block with a buffer reference to layer weights.
- Text: `vega.GlyphGeometryNode(text)` for outlines as geometry; the `Portal::Text` press functions for text as an image (see `Portal-Text.md`).
- Procedural pixels: `vega.ProceduralTextureNode(w, h, fn)` in `vega.NodeTextureBuffer(node)`.

## Image targets and multiple passes

`auto target = Portal::Graphics::get_texture_manager().create_image_target({ .width = 1280, .height = 720, .continuous = true });` gives an offscreen image. Render buffers into it with `.target_images = { target }`, then sample `target->image()` in a later pass: a `TextureBuffer` whose `set_gpu_texture(target->image())` is drawn to the window with your fragment shader. A target that another target's pass samples is drawn first. A non-continuous target redraws only when its content changes or `request_redraw()` is called.

## Shaders in a project

- Put GLSL in `data/shaders/` (`.vert .frag .comp .geom` and the others). The project's CMake compiles each to `<name>.spv` beside it with `glslc`, so `data/shaders/glow.frag` is referred to as `"glow.frag.spv"`.
- A shader name is looked up as given, then in the project's `data/shaders`, `./shaders`, `./data/shaders` and parent equivalents, then in the library's installed shaders. Library shaders are used by name without copying (`"point.frag.spv"`, `"texture.frag.spv"`, `"instance_layered.frag.spv"` and the rest of `<prefix>/share/MayaFlux/runtime/shaders`). A project file with the same name shadows the library's, with a warning.
- Prefer the `.spv` name. A name without it (`"glow.frag"`) is compiled from GLSL at run time; that works for a self-contained shader, but in a packaged SDK the runtime compiler cannot find the library's include folder, so any `#include` fails there while the CMake-compiled `.spv` of the same file works.
- To use the library's GLSL headers (`include/lighting.glsl`, `include/noise.glsl`, `include/map_uvs.glsl`, ...), copy the needed files from `<prefix>/share/MayaFlux/src/shaders/include/` into `data/shaders/include/` and write `#include "include/noise.glsl"` with `#extension GL_GOOGLE_include_directive : enable`. The project's glslc already searches `data/shaders` and `data/shaders/include`. Do not edit the CMake for this. `--copy-shader-sources` copies every library shader, which then compile in the project and shadow the library's; it is not the way to get only the headers.
- Vertex shaders receive set 0 binding 0 `uniform RenderTransformBlock { mat4 view; mat4 projection; mat4 geometry; }`. Point vertex inputs: location 0 position, 1 color, 2 size, 3 uv. Read the matching library shader in `share/MayaFlux/src/shaders/` before writing a replacement so inputs and bindings line up.
- The library's lit shaders own specialization constants 9 to 12 and 18; use other ids for your own.
- Shader edits are picked up by rebuilding; `hot_reload_shader()` on a processor reloads at run time.

## Saving what is drawn

- `get_io_manager()->save_image(texture_buffer or target->image(), "data/out/frame.png")` downloads and encodes on a background task; `wait_for_pending_saves()` waits. Writers: png, jpg, bmp, tga, tif, webp, hdr, exr. Use a path whose folder exists.
- `get_io_manager()->capture_window(window, ...)` records a window to video; `stop_capture(window)`.
- `Kakshya::WindowContainer(window)` keeps the window's recent frames for analysis (`to_image()`, `image_at(i)`).

## Common mistakes

- Blank window: the window was not shown, the buffer was not registered before `setup_rendering`, `target_window` was missing, the shader name lacked `.spv` or does not exist (check the log for "shader"), or the geometry is outside [-1, 1] with no view transform.
- One translucent material makes a whole `MeshNetworkBuffer` draw transparent; split parts that need different treatment.
- `TextureBuffer::set_sampler` before `setup_rendering` does nothing.
