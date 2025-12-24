## Blender → iTrace (.itr) exporter

This folder contains a Blender add-on that exports the current scene to iTrace YAML `.itr` plus an `.obj` mesh.

### Install

1. In Blender: **Edit → Preferences → Add-ons → Install…**
2. Pick the file: `Rust_from_Java/exporters/blender/itrace_itr_export.py`
3. Enable the add-on: **iTrace (.itr) Exporter**

### Use

- **File → Export → iTrace (.itr)**
- Choose an output path like `my_scene.itr`

The exporter writes:
- `my_scene.itr`
- `my_scene.obj` (+ `my_scene.mtl` if Blender emits materials)

### Notes / current limitations

- Meshes are exported via Blender’s built-in OBJ exporter.
- Materials are handled through the generated `.mtl` file. iTrace’s `file_mesh` loader reads MTL and creates shaders automatically.
- Render settings: exports AA, filter, bucket settings, trace depths, and GI engine options into the `.itr` `image:` section.
- Camera: exports an explicit camera transform matrix in OBJ-space. Optionally auto-moves the camera if it ends up inside the exported mesh bounds.
- Lights:
	- Can export Blender light objects as iTrace lights (point / directional / sphere approximations).
	- Optional `sunsky` environment light (uses a Blender **Sun** light direction if present).
	- Optional IBL light when the World uses an Environment Texture.
	- Optional mesh lights: emissive materials can be converted to `light:triangle_mesh` area lights (triangles are inlined into the `.itr`).
	- Optional particles: particle emitters can be exported as `particle_surface`.
	- Optional hair (particle hair): hair particle systems can be exported as the `hair` primitive.
	- Optional fallback emissive sphere light if there are no Blender lights.
- Coordinate system: the exporter locks OBJ axes to **Y-up, -Z forward** (when Blender exposes those options) and emits the `.itr` camera/light in the same axes so geometry shows up (not just the sky).

### Parity notes vs legacy `sunflow_export.py`

This exporter targets iTrace's `.itr` format and iTrace's plugin set. Some legacy Sunflow exporter features cannot be matched 1:1:

- Camera models: iTrace currently supports `pinhole` and `thinlens` (no spherical/fisheye cameras).
- Full Blender shader graph parity is not possible: this exporter primarily relies on OBJ/MTL for surface appearance (iTrace shaders/modifiers are a smaller set).

If you want, tell me which missing legacy feature matters most and I’ll either implement it (if iTrace supports it) or map it to the closest supported equivalent.
