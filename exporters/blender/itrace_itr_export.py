bl_info = {
    "name": "iTrace (.itr) Exporter",
    "author": "",
    "version": (0, 2, 0),
    "blender": (4, 0, 0),
    "location": "File > Export > iTrace (.itr)",
    "description": "Export the current Blender scene to iTrace YAML (.itr) + OBJ mesh",
    "category": "Import-Export",
}

import math
import os
from dataclasses import dataclass

import bpy
from bpy_extras.io_utils import ExportHelper
from bpy.props import BoolProperty, IntProperty, StringProperty, EnumProperty, FloatProperty, FloatVectorProperty
from mathutils import Matrix, Vector


@dataclass
class ExportPaths:
    itr_path: str
    obj_path: str


@dataclass
class ItrExportSettings:
    use_selection: bool

    aa_min: int
    aa_max: int
    aa_samples: int
    aa_jitter: bool
    filter_name: str

    bucket_size: int
    bucket_order: str
    bucket_reverse: bool

    depths_diffuse: int
    depths_reflection: int
    depths_refraction: int

    gi_engine: str
    gi_samples: int

    gi_ambocc_bright: tuple[float, float, float]
    gi_ambocc_dark: tuple[float, float, float]
    gi_ambocc_samples: int
    gi_ambocc_maxdist: float

    gi_fake_sky: tuple[float, float, float]
    gi_fake_ground: tuple[float, float, float]

    gi_igi_samples: int
    gi_igi_sets: int
    gi_igi_bias: float
    gi_igi_bias_samples: int

    gi_irr_samples: int
    gi_irr_tolerance: float
    gi_irr_min_spacing: float
    gi_irr_max_spacing: float

    export_lights: bool
    convert_spot_to_directional: bool
    light_samples: int

    export_sunsky: bool
    sun_turbidity: float
    sun_samples: int
    sun_extend_sky: bool

    export_ibl: bool
    ibl_samples: int
    ibl_fixed: bool

    export_mesh_lights: bool
    mesh_light_samples: int
    mesh_light_radiance: float
    mesh_light_emission_threshold: float

    export_particles: bool
    particle_radius: float

    export_hair: bool
    hair_width: float

    auto_fix_camera_inside_bounds: bool
    auto_fallback_light: bool

    camera_mode: str
    thinlens_focus_distance: float
    thinlens_lens_radius: float
    thinlens_sides: int
    thinlens_rotation: float


def _safe_float(v: float) -> str:
    """Format as a YAML float.

    Important: YAML will parse bare integers (e.g. `0`) as INT, which then
    triggers parameter-type warnings in iTrace when a FLOAT is requested.
    Ensure we always emit a float literal (e.g. `0.0`).
    """
    if v is None:
        return "0.0"
    s = f"{float(v):.9g}"
    if ("." in s) or ("e" in s) or ("E" in s) or ("nan" in s) or ("inf" in s):
        return s
    return s + ".0"


def _yaml_quote(s: str) -> str:
    # YAML-safe minimal quoting.
    if s is None:
        return "''"
    s = str(s)
    if s == "":
        return "''"
    if any(c in s for c in [":", "#", "{", "}", "[", "]", ",", "\"", "'", "\\", "\n", "\r", "\t", " "]):
        return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""
    return s


def _render_resolution(scene: bpy.types.Scene) -> tuple[int, int]:
    r = scene.render
    scale = r.resolution_percentage / 100.0
    return max(1, int(r.resolution_x * scale)), max(1, int(r.resolution_y * scale))


def _camera_lookat(scene: bpy.types.Scene):
    cam_obj = scene.camera
    if cam_obj is None or cam_obj.type != 'CAMERA':
        return None

    mw = cam_obj.matrix_world
    eye = mw.translation

    # Blender camera looks along local -Z, up is local +Y
    forward = (mw.to_3x3() @ Vector((0.0, 0.0, -1.0))).normalized()
    up = (mw.to_3x3() @ Vector((0.0, 1.0, 0.0))).normalized()

    target = eye + forward

    cam = cam_obj.data
    # `angle` is horizontal FOV in radians.
    fov_deg = math.degrees(getattr(cam, "angle", math.radians(50.0)))

    return {
        "eye": (eye.x, eye.y, eye.z),
        "target": (target.x, target.y, target.z),
        "up": (up.x, up.y, up.z),
        "fov": fov_deg,
        "shift_x": float(getattr(cam, "shift_x", 0.0)),
        "shift_y": float(getattr(cam, "shift_y", 0.0)),
    }


def _blender_to_obj_matrix(m: Matrix) -> Matrix:
    """Convert a Blender world-space transform into OBJ-space.

    Must match `_blender_to_obj_axes()` and the OBJ export axis settings.
    For points/vectors: (x, y, z)_blender -> (x, z, -y)_obj.

    For a camera/world transform, we only convert the *world* axes, which is
    equivalent to left-multiplying by the conversion matrix.
    """
    c = Matrix((
        (1.0, 0.0, 0.0, 0.0),
        (0.0, 0.0, 1.0, 0.0),
        (0.0, -1.0, 0.0, 0.0),
        (0.0, 0.0, 0.0, 1.0),
    ))
    return c @ m


def _blender_to_obj_axes(v: tuple[float, float, float]) -> tuple[float, float, float]:
    """Match Blender's OBJ export default axis conversion.

    Blender scenes are typically Z-up.
    Blender's OBJ exporter (default settings) writes Y-up with a handedness-preserving flip:

      (x, y, z)_blender -> (x, z, -y)_obj

    We emit .itr values in the same coordinate system as the exported OBJ so the camera/light
    align with the mesh.
    """
    x, y, z = v
    return (x, z, -y)


def _find_sun_direction(scene: bpy.types.Scene):
    # If there's any SUN light, use its direction.
    for obj in scene.objects:
        if obj.type != 'LIGHT':
            continue
        if obj.data.type != 'SUN':
            continue
        # Light points along local -Z.
        d = (obj.matrix_world.to_3x3() @ Vector((0.0, 0.0, -1.0))).normalized()
        return (d.x, d.y, d.z)
    return None


def _find_world_environment_texture(scene: bpy.types.Scene) -> str | None:
    world = scene.world
    if world is None or not world.use_nodes or world.node_tree is None:
        return None
    for node in world.node_tree.nodes:
        if node is None:
            continue
        if node.type != 'TEX_ENVIRONMENT':
            continue
        img = getattr(node, "image", None)
        if img is None:
            continue
        fp = getattr(img, "filepath", None)
        if not fp:
            continue
        # Use absolute path so renderer can load without needing extra texture_path entries.
        return bpy.path.abspath(fp)
    return None


def _objects_in_export_scope(context: bpy.types.Context, *, use_selection: bool) -> list[bpy.types.Object]:
    if use_selection:
        return list(context.selected_objects)
    return list(context.scene.objects)


def _mesh_objects_in_export_scope(context: bpy.types.Context, *, use_selection: bool) -> list[bpy.types.Object]:
    objs = _objects_in_export_scope(context, use_selection=use_selection)
    return [o for o in objs if o.type == 'MESH']


def _has_light_in_export_scope(context: bpy.types.Context, *, use_selection: bool) -> bool:
    return any(o.type == 'LIGHT' for o in _objects_in_export_scope(context, use_selection=use_selection))


def _light_objects_in_export_scope(context: bpy.types.Context, *, use_selection: bool) -> list[bpy.types.Object]:
    return [o for o in _objects_in_export_scope(context, use_selection=use_selection) if o.type == 'LIGHT']


def _color_triplet_to_yaml(c: tuple[float, float, float]) -> str:
    r, g, b = c
    return f"{{ r: {_safe_float(r)}, g: {_safe_float(g)}, b: {_safe_float(b)} }}"


def _export_lights_yaml(
    scene: bpy.types.Scene,
    context: bpy.types.Context,
    settings: ItrExportSettings,
    *,
    bounds_obj: tuple[Vector, Vector] | None,
    cam_eye_obj: Vector | None,
    cam_forward_obj: Vector | None,
    extra_lights_present: bool = False,
) -> list[str]:
    lines: list[str] = []

    # Optional IBL from world environment texture.
    if settings.export_ibl:
        env = _find_world_environment_texture(scene)
        if env:
            lines.append("  - type: ibl")
            lines.append("    values:")
            lines.append("      name: ibl")
            lines.append(f"      texture: {_yaml_quote(env)}")
            lines.append("      center: { x: 0.0, y: 0.0, z: 0.0 }")
            lines.append("      up: { x: 0.0, y: 1.0, z: 0.0 }")
            lines.append(f"      fixed: {'true' if settings.ibl_fixed else 'false'}")
            lines.append(f"      samples: {int(settings.ibl_samples)}")

    # Optional SunSky environment.
    if settings.export_sunsky:
        sun_dir = _find_sun_direction(scene)
        if sun_dir is None:
            sun_dir = (0.3, 0.2, 1.0)
        sun_dir = _blender_to_obj_axes(sun_dir)

        lines.append("  - type: sunsky")
        lines.append("    values:")
        lines.append("      name: sunsky")
        lines.append("      up: { x: 0.0, y: 1.0, z: 0.0 }")
        lines.append("      east: { x: 1.0, y: 0.0, z: 0.0 }")
        # iTrace accepts both legacy `sundir` and the structured `sunDirection` form.
        lines.append("      sunDirection:")
        lines.append(f"        x: {_safe_float(sun_dir[0])}")
        lines.append(f"        y: {_safe_float(sun_dir[1])}")
        lines.append(f"        z: {_safe_float(sun_dir[2])}")
        lines.append(f"      turbidity: {_safe_float(settings.sun_turbidity)}")
        lines.append(f"      samples: {int(settings.sun_samples)}")
        lines.append(f"      extendSky: {'true' if settings.sun_extend_sky else 'false'}")
        lines.append("      groundColor: null")

    if not settings.export_lights:
        return lines

    light_objs = _light_objects_in_export_scope(context, use_selection=settings.use_selection)
    diag = None
    if bounds_obj is not None:
        aabb_min, aabb_max = bounds_obj
        diag = (aabb_max - aabb_min).length

    for obj in light_objs:
        ldata = obj.data
        if ldata is None:
            continue

        # Common transforms.
        pos_w = obj.matrix_world.translation
        px, py, pz = _blender_to_obj_axes((pos_w.x, pos_w.y, pos_w.z))

        col = getattr(ldata, "color", (1.0, 1.0, 1.0))
        r = float(col[0])
        g = float(col[1])
        b = float(col[2])
        energy = float(getattr(ldata, "energy", 1.0))

        name = obj.name
        ltype = getattr(ldata, "type", "")

        # Blender camera/light forward is -Z.
        forward_w = (obj.matrix_world.to_3x3() @ Vector((0.0, 0.0, -1.0))).normalized()
        forward_obj = _vector_blender_to_obj(forward_w)

        if ltype == 'POINT':
            # iTrace point light expects a color `power`.
            power_scale = energy
            lines.append("  - type: point")
            lines.append("    values:")
            lines.append(f"      name: {_yaml_quote(name)}")
            lines.append(f"      center: {{ x: {_safe_float(px)}, y: {_safe_float(py)}, z: {_safe_float(pz)} }}")
            lines.append(f"      power: {{ r: {_safe_float(r * power_scale)}, g: {_safe_float(g * power_scale)}, b: {_safe_float(b * power_scale)} }}")

        elif ltype == 'SUN':
            # Export as a directional spotlight with a footprint large enough to cover the scene.
            radius = 1.0
            if diag is not None and diag > 0.0:
                radius = diag * 0.75
            lines.append("  - type: directional")
            lines.append("    values:")
            lines.append(f"      name: {_yaml_quote(name)}")
            lines.append(f"      source: {{ x: {_safe_float(px)}, y: {_safe_float(py)}, z: {_safe_float(pz)} }}")
            lines.append(f"      dir: {{ x: {_safe_float(forward_obj.x)}, y: {_safe_float(forward_obj.y)}, z: {_safe_float(forward_obj.z)} }}")
            lines.append(f"      radius: {_safe_float(radius)}")
            # Use radiance color (not power). Energy is treated as a multiplier.
            lines.append(f"      radiance: {{ r: {_safe_float(r * energy)}, g: {_safe_float(g * energy)}, b: {_safe_float(b * energy)} }}")

        elif ltype == 'SPOT' and settings.convert_spot_to_directional:
            radius = 1.0
            if diag is not None and diag > 0.0:
                radius = diag * 0.25
            lines.append("  - type: directional")
            lines.append("    values:")
            lines.append(f"      name: {_yaml_quote(name)}")
            lines.append(f"      source: {{ x: {_safe_float(px)}, y: {_safe_float(py)}, z: {_safe_float(pz)} }}")
            lines.append(f"      dir: {{ x: {_safe_float(forward_obj.x)}, y: {_safe_float(forward_obj.y)}, z: {_safe_float(forward_obj.z)} }}")
            lines.append(f"      radius: {_safe_float(radius)}")
            lines.append(f"      radiance: {{ r: {_safe_float(r * energy)}, g: {_safe_float(g * energy)}, b: {_safe_float(b * energy)} }}")

        elif ltype == 'AREA':
            # Approximate area light as a sphere light.
            size = float(getattr(ldata, "size", 1.0))
            size_y = float(getattr(ldata, "size_y", size))
            radius = max(0.01, 0.25 * (size + size_y) * 0.5)
            lines.append("  - type: sphere")
            lines.append("    values:")
            lines.append(f"      name: {_yaml_quote(name)}")
            lines.append(f"      center: {{ x: {_safe_float(px)}, y: {_safe_float(py)}, z: {_safe_float(pz)} }}")
            lines.append(f"      radius: {_safe_float(radius)}")
            lines.append(f"      samples: {int(max(1, settings.light_samples))}")
            lines.append(f"      color: {{ r: {_safe_float(r)}, g: {_safe_float(g)}, b: {_safe_float(b)} }}")
            lines.append(f"      radiance: {_safe_float(energy)}")

        else:
            # Fallback: export as point light.
            power_scale = energy
            lines.append("  - type: point")
            lines.append("    values:")
            lines.append(f"      name: {_yaml_quote(name)}")
            lines.append(f"      center: {{ x: {_safe_float(px)}, y: {_safe_float(py)}, z: {_safe_float(pz)} }}")
            lines.append(f"      power: {{ r: {_safe_float(r * power_scale)}, g: {_safe_float(g * power_scale)}, b: {_safe_float(b * power_scale)} }}")

    # Optional fallback emissive sphere if there are no lights at all.
    if settings.auto_fallback_light and (not _has_light_in_export_scope(context, use_selection=settings.use_selection)) and (not extra_lights_present):
        # Place near camera if available; else above scene center.
        light_center = None
        light_radius = 0.5
        light_radiance = 50.0
        light_samples = max(1, int(settings.light_samples))

        if bounds_obj is not None:
            aabb_min, aabb_max = bounds_obj
            center = (aabb_min + aabb_max) * 0.5
            diag2 = (aabb_max - aabb_min).length
            if diag2 > 0.0:
                light_radius = max(0.25, diag2 * 0.005)
                if cam_eye_obj is not None and cam_forward_obj is not None:
                    light_center = cam_eye_obj + cam_forward_obj * (light_radius * 2.0) + Vector((0.0, light_radius * 2.0, 0.0))
                else:
                    light_center = center + Vector((0.0, diag2 * 0.5, 0.0))
        elif cam_eye_obj is not None and cam_forward_obj is not None:
            light_center = cam_eye_obj + cam_forward_obj * 1.0 + Vector((0.0, 1.0, 0.0))
        else:
            light_center = Vector((0.0, 2.0, 5.0))

        lines.append("")
        lines.append("  - type: sphere")
        lines.append("    values:")
        lines.append("      name: auto_light")
        lines.append(f"      center: {{ x: {_safe_float(light_center.x)}, y: {_safe_float(light_center.y)}, z: {_safe_float(light_center.z)} }}")
        lines.append(f"      radius: {_safe_float(light_radius)}")
        lines.append(f"      samples: {int(light_samples)}")
        lines.append("      color: { r: 1.0, g: 1.0, b: 1.0 }")
        lines.append(f"      radiance: {_safe_float(light_radiance)}")

    return lines


def _material_emission_hint(mat: bpy.types.Material) -> tuple[tuple[float, float, float], float] | None:
    """Return (rgb, strength) if the material appears emissive."""
    if mat is None or not getattr(mat, "use_nodes", False) or mat.node_tree is None:
        return None

    best_strength = 0.0
    best_rgb = (1.0, 1.0, 1.0)

    for node in mat.node_tree.nodes:
        if node is None:
            continue
        # Emission node
        if node.type == 'EMISSION':
            try:
                c = node.inputs.get("Color")
                s = node.inputs.get("Strength")
                if s is None or c is None:
                    continue
                strength = float(getattr(s, "default_value", 0.0))
                col = getattr(c, "default_value", (1.0, 1.0, 1.0, 1.0))
                rgb = (float(col[0]), float(col[1]), float(col[2]))
                if strength > best_strength:
                    best_strength = strength
                    best_rgb = rgb
            except Exception:
                pass

        # Principled BSDF (best-effort)
        if node.type == 'BSDF_PRINCIPLED':
            try:
                c = node.inputs.get("Emission Color") or node.inputs.get("Emission")
                s = node.inputs.get("Emission Strength")
                if s is None or c is None:
                    continue
                strength = float(getattr(s, "default_value", 0.0))
                col = getattr(c, "default_value", (0.0, 0.0, 0.0, 1.0))
                rgb = (float(col[0]), float(col[1]), float(col[2]))
                if strength > best_strength:
                    best_strength = strength
                    best_rgb = rgb
            except Exception:
                pass

    if best_strength <= 0.0:
        return None
    return best_rgb, best_strength


def _mesh_light_candidates(context: bpy.types.Context, *, use_selection: bool, threshold: float) -> list[tuple[bpy.types.Object, tuple[float, float, float], float]]:
    out: list[tuple[bpy.types.Object, tuple[float, float, float], float]] = []
    for obj in _mesh_objects_in_export_scope(context, use_selection=use_selection):
        mats = [slot.material for slot in getattr(obj, "material_slots", []) if getattr(slot, "material", None) is not None]
        for mat in mats:
            hint = _material_emission_hint(mat)
            if hint is None:
                continue
            rgb, strength = hint
            if float(strength) >= float(threshold):
                out.append((obj, rgb, float(strength)))
                break
    return out


def _extract_mesh_triangles_obj_space(obj: bpy.types.Object, depsgraph) -> tuple[list[float], list[int]] | None:
    """Return (points, triangles) in OBJ-space world coordinates."""
    try:
        obj_eval = obj.evaluated_get(depsgraph)
        mesh = obj_eval.to_mesh()
    except Exception:
        return None

    try:
        mesh.calc_loop_triangles()
        points: list[float] = []
        # Vertex positions
        for v in mesh.vertices:
            p_world = obj_eval.matrix_world @ v.co
            x, y, z = _blender_to_obj_axes((p_world.x, p_world.y, p_world.z))
            points.extend([float(x), float(y), float(z)])

        triangles: list[int] = []
        for tri in mesh.loop_triangles:
            a, b, c = tri.vertices
            triangles.extend([int(a), int(b), int(c)])
        return points, triangles
    finally:
        try:
            obj_eval.to_mesh_clear()
        except Exception:
            pass


def _export_mesh_lights_yaml(scene: bpy.types.Scene, context: bpy.types.Context, settings: ItrExportSettings) -> tuple[list[str], int]:
    if not settings.export_mesh_lights:
        return [], 0

    depsgraph = context.evaluated_depsgraph_get() if hasattr(context, "evaluated_depsgraph_get") else None
    if depsgraph is None:
        return [], 0

    lines: list[str] = []
    count = 0
    candidates = _mesh_light_candidates(context, use_selection=settings.use_selection, threshold=settings.mesh_light_emission_threshold)
    for idx, (obj, rgb, strength) in enumerate(candidates):
        geom = _extract_mesh_triangles_obj_space(obj, depsgraph)
        if geom is None:
            continue
        points, triangles = geom
        if not points or not triangles:
            continue

        name = f"meshlight_{idx}_{obj.name}".replace(" ", "_")
        emit_r, emit_g, emit_b = rgb
        # Keep legacy behavior: radiance color = emit * radiance_scalar.
        radiance_scalar = float(settings.mesh_light_radiance) * max(0.0, float(strength))

        lines.append("  - type: light:triangle_mesh")
        lines.append("    values:")
        lines.append(f"      name: {_yaml_quote(name)}")
        lines.append(f"      samples: {int(max(1, settings.mesh_light_samples))}")
        lines.append(f"      emit: {{ r: {_safe_float(emit_r)}, g: {_safe_float(emit_g)}, b: {_safe_float(emit_b)} }}")
        lines.append(f"      radiance: {_safe_float(radiance_scalar)}")
        lines.append("      points:")
        lines.append("        interp: vertex")
        lines.append(f"        data: [{', '.join(_safe_float(v) for v in points)}]")
        lines.append(f"      triangles: [{', '.join(str(int(i)) for i in triangles)}]")
        count += 1

    return lines, count


def _export_particles_and_hair_yaml(scene: bpy.types.Scene, context: bpy.types.Context, settings: ItrExportSettings) -> list[str]:
    lines: list[str] = []
    depsgraph = context.evaluated_depsgraph_get() if hasattr(context, "evaluated_depsgraph_get") else None

    exported_particle_shader = False

    def ensure_particle_shader():
        nonlocal exported_particle_shader
        if exported_particle_shader:
            return
        # Minimal shader so particle_surface instances render.
        lines.append("  - type: diffuse_shader")
        lines.append("    values:")
        lines.append("      name: particles_default")
        lines.append("      diffuse: { r: 0.8, g: 0.8, b: 0.8 }")
        exported_particle_shader = True

    for obj in _objects_in_export_scope(context, use_selection=settings.use_selection):
        if not hasattr(obj, "particle_systems"):
            continue
        if obj.type not in {'MESH'}:
            continue
        for psys in obj.particle_systems:
            if psys is None or psys.settings is None:
                continue
            stype = getattr(psys.settings, "type", None)
            if stype is None:
                continue

            # Emitter particles -> particle_surface
            if settings.export_particles and str(stype) == 'EMITTER':
                parts = getattr(psys, "particles", [])
                if not parts:
                    continue
                points: list[float] = []
                for p in parts:
                    try:
                        loc = p.location
                        p_world = obj.matrix_world @ loc
                        x, y, z = _blender_to_obj_axes((p_world.x, p_world.y, p_world.z))
                        points.extend([float(x), float(y), float(z)])
                    except Exception:
                        continue
                if not points:
                    continue

                ensure_particle_shader()
                name = f"particles_{obj.name}_{psys.name}".replace(" ", "_")
                lines.append("  - type: particle_surface")
                lines.append("    values:")
                lines.append(f"      name: {_yaml_quote(name)}")
                lines.append(f"      radius: {_safe_float(settings.particle_radius)}")
                lines.append(f"      num: {int(len(points) // 3)}")
                lines.append("      particles:")
                lines.append("        interp: vertex")
                lines.append(f"        data: [{', '.join(_safe_float(v) for v in points)}]")
                lines.append("  - type: instance")
                lines.append("    values:")
                lines.append(f"      name: {_yaml_quote(name + '_inst')}")
                lines.append(f"      geometry: {_yaml_quote(name)}")
                lines.append("      shaders: [particles_default]")

            # Hair particles -> hair primitive
            if settings.export_hair and str(stype) == 'HAIR':
                parts = getattr(psys, "particles", [])
                if not parts:
                    continue

                # Determine segments from first particle hair keys.
                first = parts[0]
                keys = getattr(first, "hair_keys", None)
                if not keys:
                    continue
                keys_per_hair = len(keys)
                if keys_per_hair < 2:
                    continue
                segments = keys_per_hair - 1

                points: list[float] = []
                for p in parts:
                    hk = getattr(p, "hair_keys", None)
                    if not hk or len(hk) != keys_per_hair:
                        continue
                    for k in hk:
                        try:
                            p_world = obj.matrix_world @ k.co
                            x, y, z = _blender_to_obj_axes((p_world.x, p_world.y, p_world.z))
                            points.extend([float(x), float(y), float(z)])
                        except Exception:
                            pass

                if not points:
                    continue

                name = f"hair_{obj.name}_{psys.name}".replace(" ", "_")
                lines.append("  - type: hair")
                lines.append("    values:")
                lines.append(f"      name: {_yaml_quote(name)}")
                lines.append(f"      segments: {int(segments)}")
                lines.append("      points:")
                lines.append("        interp: vertex")
                lines.append(f"        data: [{', '.join(_safe_float(v) for v in points)}]")
                # Constant width (interp: none) to keep output size manageable.
                lines.append("      widths:")
                lines.append("        interp: none")
                lines.append(f"        data: [{_safe_float(settings.hair_width)}]")
                lines.append("  - type: instance")
                lines.append("    values:")
                lines.append(f"      name: {_yaml_quote(name + '_inst')}")
                lines.append(f"      geometry: {_yaml_quote(name)}")

    return lines


def _compute_bounds_obj_space(mesh_objects: list[bpy.types.Object]) -> tuple[Vector, Vector] | None:
    if not mesh_objects:
        return None

    inf = float("inf")
    min_v = Vector((inf, inf, inf))
    max_v = Vector((-inf, -inf, -inf))

    for obj in mesh_objects:
        # Use the object's bound_box to stay fast (8 points/object).
        # This may be slightly off with modifiers, but is sufficient for camera safety positioning.
        for corner in obj.bound_box:
            p_world = obj.matrix_world @ Vector(corner)
            x, y, z = _blender_to_obj_axes((p_world.x, p_world.y, p_world.z))
            p_obj = Vector((x, y, z))
            min_v.x = min(min_v.x, p_obj.x)
            min_v.y = min(min_v.y, p_obj.y)
            min_v.z = min(min_v.z, p_obj.z)
            max_v.x = max(max_v.x, p_obj.x)
            max_v.y = max(max_v.y, p_obj.y)
            max_v.z = max(max_v.z, p_obj.z)

    if not all(math.isfinite(v) for v in (min_v.x, min_v.y, min_v.z, max_v.x, max_v.y, max_v.z)):
        return None

    return min_v, max_v


def _aabb_contains(p: Vector, aabb_min: Vector, aabb_max: Vector) -> bool:
    return (
        aabb_min.x <= p.x <= aabb_max.x
        and aabb_min.y <= p.y <= aabb_max.y
        and aabb_min.z <= p.z <= aabb_max.z
    )


def _camera_forward_world(cam_obj: bpy.types.Object) -> Vector:
    # Blender camera looks along local -Z.
    return (cam_obj.matrix_world.to_3x3() @ Vector((0.0, 0.0, -1.0))).normalized()


def _vector_blender_to_obj(v: Vector) -> Vector:
    x, y, z = _blender_to_obj_axes((v.x, v.y, v.z))
    out = Vector((x, y, z))
    if out.length > 0.0:
        out.normalize()
    return out


def _push_point_out_of_aabb(p: Vector, direction: Vector, aabb_min: Vector, aabb_max: Vector, *, margin: float) -> Vector:
    # Expand AABB by margin.
    mn = aabb_min - Vector((margin, margin, margin))
    mx = aabb_max + Vector((margin, margin, margin))

    d = direction.copy()
    if d.length == 0.0:
        d = Vector((0.0, 0.0, 1.0))
    else:
        d.normalize()

    # If already outside, keep as-is.
    if not _aabb_contains(p, mn, mx):
        return p

    eps = 1e-8
    candidates: list[float] = []
    for axis in range(3):
        di = d[axis]
        if abs(di) < eps:
            continue
        boundary = mx[axis] if di > 0.0 else mn[axis]
        t = (boundary - p[axis]) / di
        if t > 0.0:
            candidates.append(t)

    if not candidates:
        return p + d * (margin * 2.0 + 1.0)

    t_exit = min(candidates)
    return p + d * (t_exit + margin * 0.02 + 1e-4)


def _write_itr_yaml(
    scene: bpy.types.Scene,
    context: bpy.types.Context,
    paths: ExportPaths,
    obj_filename: str,
    *,
    settings: ItrExportSettings,
):
    res_x, res_y = _render_resolution(scene)
    aspect = res_x / float(res_y) if res_y else 1.77778

    cam = _camera_lookat(scene)
    if cam is None:
        # Fallback: a simple default camera (in OBJ/exported coordinates: Y-up, -Z forward).
        cam = {
            "eye": (0.0, 2.0, 5.0),
            "target": (0.0, 2.0, 4.0),
            "up": (0.0, 1.0, 0.0),
            "fov": 60.0,
            "shift_x": 0.0,
            "shift_y": 0.0,
        }

    cam_obj = scene.camera
    cam_transform_obj = None
    cam_eye_obj = None
    cam_forward_obj = None

    mesh_objs = _mesh_objects_in_export_scope(context, use_selection=settings.use_selection)
    bounds = _compute_bounds_obj_space(mesh_objs)

    if cam_obj is not None and cam_obj.type == 'CAMERA':
        cam_transform_obj = _blender_to_obj_matrix(cam_obj.matrix_world)
        # Eye/forward in OBJ space (for optional camera safety positioning and debug light placement).
        cam_eye_obj = Vector(_blender_to_obj_axes((cam_obj.matrix_world.translation.x, cam_obj.matrix_world.translation.y, cam_obj.matrix_world.translation.z)))
        cam_forward_obj = _vector_blender_to_obj(_camera_forward_world(cam_obj))

        # If the camera is inside the exported mesh bounds, move it just outside along -forward.
        if settings.auto_fix_camera_inside_bounds and bounds is not None and cam_eye_obj is not None and cam_forward_obj is not None:
            aabb_min, aabb_max = bounds
            diag = (aabb_max - aabb_min).length
            if diag > 0.0:
                margin = diag * 0.05
                if _aabb_contains(cam_eye_obj, aabb_min, aabb_max):
                    new_eye = _push_point_out_of_aabb(cam_eye_obj, -cam_forward_obj, aabb_min, aabb_max, margin=margin)
                    cam_transform_obj[0][3] = new_eye.x
                    cam_transform_obj[1][3] = new_eye.y
                    cam_transform_obj[2][3] = new_eye.z
                    cam_eye_obj = new_eye

    out_dir = os.path.dirname(paths.itr_path)

    # Minimal iTrace `.itr` document. Mesh materials are handled via OBJ+MTL.
    lines: list[str] = []
    lines.append(f"name: {_yaml_quote(scene.name)}")
    lines.append("")
    lines.append("image:")
    lines.append(f"  resolutionX: {res_x}")
    lines.append(f"  resolutionY: {res_y}")
    lines.append(f"  aaMin: {int(settings.aa_min)}")
    lines.append(f"  aaMax: {int(settings.aa_max)}")
    lines.append(f"  aaSamples: {int(settings.aa_samples)}")
    lines.append(f"  aa.jitter: {'true' if settings.aa_jitter else 'false'}")
    lines.append(f"  filter: {settings.filter_name}")

    lines.append(f"  bucket.size: {int(settings.bucket_size)}")
    bucket_order = settings.bucket_order
    if settings.bucket_reverse:
        bucket_order = f"reverse {bucket_order}"
    lines.append(f"  bucket.order: {_yaml_quote(bucket_order)}")

    lines.append(f"  depths.diffuse: {int(settings.depths_diffuse)}")
    lines.append(f"  depths.reflection: {int(settings.depths_reflection)}")
    lines.append(f"  depths.refraction: {int(settings.depths_refraction)}")

    lines.append(f"  gi.engine: {settings.gi_engine}")
    lines.append(f"  gi.samples: {int(settings.gi_samples)}")
    if settings.gi_engine == 'path':
        lines.append(f"  gi.path.samples: {int(settings.gi_samples)}")
    elif settings.gi_engine == 'ambocc':
        lines.append(f"  gi.ambocc.bright: {_color_triplet_to_yaml(settings.gi_ambocc_bright)}")
        lines.append(f"  gi.ambocc.dark: {_color_triplet_to_yaml(settings.gi_ambocc_dark)}")
        lines.append(f"  gi.ambocc.samples: {int(settings.gi_ambocc_samples)}")
        lines.append(f"  gi.ambocc.maxdist: {_safe_float(settings.gi_ambocc_maxdist)}")
    elif settings.gi_engine == 'fake':
        lines.append(f"  gi.fake.up: {{ x: 0.0, y: 1.0, z: 0.0 }}")
        lines.append(f"  gi.fake.sky: {_color_triplet_to_yaml(settings.gi_fake_sky)}")
        lines.append(f"  gi.fake.ground: {_color_triplet_to_yaml(settings.gi_fake_ground)}")
    elif settings.gi_engine == 'igi':
        lines.append(f"  gi.igi.samples: {int(settings.gi_igi_samples)}")
        lines.append(f"  gi.igi.sets: {int(settings.gi_igi_sets)}")
        lines.append(f"  gi.igi.bias: {_safe_float(settings.gi_igi_bias)}")
        lines.append(f"  gi.igi.bias_samples: {int(settings.gi_igi_bias_samples)}")
    elif settings.gi_engine == 'irr-cache':
        lines.append(f"  gi.irr-cache.samples: {int(settings.gi_irr_samples)}")
        lines.append(f"  gi.irr-cache.tolerance: {_safe_float(settings.gi_irr_tolerance)}")
        lines.append(f"  gi.irr-cache.min_spacing: {_safe_float(settings.gi_irr_min_spacing)}")
        lines.append(f"  gi.irr-cache.max_spacing: {_safe_float(settings.gi_irr_max_spacing)}")
    lines.append("")

    lines.append("include_path:")
    lines.append(f"  - {_yaml_quote(out_dir)}")
    lines.append("")

    lines.append("texture_path:")
    lines.append(f"  - {_yaml_quote(out_dir)}")
    lines.append("")

    lines.append("scene:")

    # Camera
    cam_type = "pinhole"
    if settings.camera_mode == 'THINLENS':
        cam_type = "thinlens"
    elif settings.camera_mode == 'AUTO':
        if cam_obj is not None and cam_obj.type == 'CAMERA':
            cam_data = cam_obj.data
            if getattr(cam_data, "dof", None) is not None and getattr(cam_data.dof, "use_dof", False):
                cam_type = "thinlens"

    lines.append(f"  - type: {cam_type}")
    lines.append("    values:")
    lines.append("      name: camera")
    # If we have a real Blender camera, we emit an explicit OBJ-space transform.
    # Otherwise (no camera in scene), fall back to eye/target/up in OBJ-space.
    if cam_transform_obj is None:
        lines.append("      eye:")
        lines.append(f"        x: {_safe_float(cam['eye'][0])}")
        lines.append(f"        y: {_safe_float(cam['eye'][1])}")
        lines.append(f"        z: {_safe_float(cam['eye'][2])}")
        lines.append("      target:")
        lines.append(f"        x: {_safe_float(cam['target'][0])}")
        lines.append(f"        y: {_safe_float(cam['target'][1])}")
        lines.append(f"        z: {_safe_float(cam['target'][2])}")
        lines.append("      up:")
        lines.append(f"        x: {_safe_float(cam['up'][0])}")
        lines.append(f"        y: {_safe_float(cam['up'][1])}")
        lines.append(f"        z: {_safe_float(cam['up'][2])}")
    lines.append(f"      fov: {_safe_float(cam['fov'])}")
    lines.append(f"      aspect: {_safe_float(aspect)}")
    lines.append("      shutter.open: 0.0")
    lines.append("      shutter.close: 0.0")
    # Use dotted names expected by the pinhole lens.
    lines.append(f"      shift.x: {_safe_float(cam['shift_x'])}")
    lines.append(f"      shift.y: {_safe_float(cam['shift_y'])}")
    if cam_type == "thinlens":
        focus = settings.thinlens_focus_distance
        if focus <= 0.0 and cam_obj is not None and cam_obj.type == 'CAMERA':
            cam_data = cam_obj.data
            if getattr(cam_data, "dof", None) is not None:
                focus = float(getattr(cam_data.dof, "focus_distance", 0.0))
        if focus <= 0.0:
            focus = 1.0
        lines.append(f"      focus.distance: {_safe_float(focus)}")
        lines.append(f"      lens.radius: {_safe_float(settings.thinlens_lens_radius)}")
        lines.append(f"      lens.sides: {int(settings.thinlens_sides)}")
        lines.append(f"      lens.rotation: {_safe_float(settings.thinlens_rotation)}")
    if cam_transform_obj is not None:
        # Emit an explicit transform matrix (OBJ-space) so iTrace doesn't need to
        # synthesize a look-at from eye/target/up.
        lines.append("      transform:")
        lines.append(f"        m00: {_safe_float(cam_transform_obj[0][0])}")
        lines.append(f"        m01: {_safe_float(cam_transform_obj[0][1])}")
        lines.append(f"        m02: {_safe_float(cam_transform_obj[0][2])}")
        lines.append(f"        m03: {_safe_float(cam_transform_obj[0][3])}")
        lines.append(f"        m10: {_safe_float(cam_transform_obj[1][0])}")
        lines.append(f"        m11: {_safe_float(cam_transform_obj[1][1])}")
        lines.append(f"        m12: {_safe_float(cam_transform_obj[1][2])}")
        lines.append(f"        m13: {_safe_float(cam_transform_obj[1][3])}")
        lines.append(f"        m20: {_safe_float(cam_transform_obj[2][0])}")
        lines.append(f"        m21: {_safe_float(cam_transform_obj[2][1])}")
        lines.append(f"        m22: {_safe_float(cam_transform_obj[2][2])}")
        lines.append(f"        m23: {_safe_float(cam_transform_obj[2][3])}")
        lines.append(f"        m30: {_safe_float(cam_transform_obj[3][0])}")
        lines.append(f"        m31: {_safe_float(cam_transform_obj[3][1])}")
        lines.append(f"        m32: {_safe_float(cam_transform_obj[3][2])}")
        lines.append(f"        m33: {_safe_float(cam_transform_obj[3][3])}")

    # Lights (SunSky/IBL/Blender lamps/fallback light)
    mesh_light_lines, mesh_light_count = _export_mesh_lights_yaml(scene, context, settings)
    if mesh_light_lines:
        lines.extend(mesh_light_lines)

    light_lines = _export_lights_yaml(
        scene,
        context,
        settings,
        bounds_obj=bounds,
        cam_eye_obj=cam_eye_obj,
        cam_forward_obj=cam_forward_obj,
        extra_lights_present=(mesh_light_count > 0),
    )
    if light_lines:
        lines.extend(light_lines)

    # Particle systems / hair (exported as native primitives)
    extra_geom = _export_particles_and_hair_yaml(scene, context, settings)
    if extra_geom:
        lines.extend(extra_geom)

    # Geometry
    lines.append("  - type: file_mesh")
    lines.append("    values:")
    lines.append("      name: scene_mesh")
    lines.append(f"      filename: {_yaml_quote(obj_filename)}")
    lines.append("      smooth_normals: true")
    lines.append("      instance:")
    lines.append("        name: scene_mesh.instance")
    lines.append("        geometry: scene_mesh")

    text = "\n".join(lines) + "\n"
    with open(paths.itr_path, "w", encoding="utf-8") as f:
        f.write(text)


def _export_obj(filepath: str, *, use_selection: bool) -> None:
    # Blender 4.x uses `wm.obj_export`.
    if hasattr(bpy.ops.wm, "obj_export"):
        # Try to lock axes so camera/light conversion matches the mesh.
        # Convention: Y-up, -Z forward.
        try:
            bpy.ops.wm.obj_export(
                filepath=filepath,
                export_selected_objects=use_selection,
                export_materials=True,
                export_uv=True,
                export_normals=True,
                apply_modifiers=True,
                forward_axis='NEGATIVE_Z',
                up_axis='Y',
            )
        except TypeError:
            bpy.ops.wm.obj_export(
                filepath=filepath,
                export_selected_objects=use_selection,
                export_materials=True,
                export_uv=True,
                export_normals=True,
                apply_modifiers=True,
            )
        return

    # Blender 2.8-3.x legacy OBJ exporter.
    if hasattr(bpy.ops.export_scene, "obj"):
        # Legacy exporter parameter names differ.
        try:
            bpy.ops.export_scene.obj(
                filepath=filepath,
                use_selection=use_selection,
                use_materials=True,
                use_uvs=True,
                use_normals=True,
                use_mesh_modifiers=True,
                keep_vertex_order=True,
                axis_forward='-Z',
                axis_up='Y',
            )
        except TypeError:
            bpy.ops.export_scene.obj(
                filepath=filepath,
                use_selection=use_selection,
                use_materials=True,
                use_uvs=True,
                use_normals=True,
                use_mesh_modifiers=True,
                keep_vertex_order=True,
            )
        return

    raise RuntimeError("No OBJ export operator found in this Blender build")


class EXPORT_SCENE_OT_itrace_itr(bpy.types.Operator, ExportHelper):
    bl_idname = "export_scene.itrace_itr"
    bl_label = "Export iTrace (.itr)"
    bl_options = {'PRESET'}

    filename_ext = ".itr"
    filter_glob: StringProperty(default="*.itr", options={'HIDDEN'})

    use_selection: BoolProperty(
        name="Selection Only",
        description="Export only selected mesh objects",
        default=False,
    )

    aa_max: IntProperty(
        name="AA Max",
        description="Maximum AA level (matches iTrace aa.max)",
        default=1,
        min=0,
        max=4,
    )

    aa_min: IntProperty(
        name="AA Min",
        description="Minimum AA level (matches iTrace aa.min)",
        default=0,
        min=0,
        max=4,
    )

    aa_samples: IntProperty(
        name="AA Samples",
        description="AA samples per pixel at fixed AA levels",
        default=4,
        min=1,
        max=256,
    )

    aa_jitter: BoolProperty(
        name="AA Jitter",
        description="Enable subpixel jitter",
        default=False,
    )

    filter_name: EnumProperty(
        name="Filter",
        description="Reconstruction filter",
        items=[
            ('box', 'Box', ''),
            ('gaussian', 'Gaussian', ''),
            ('mitchell', 'Mitchell', ''),
            ('triangle', 'Triangle', ''),
            ('catmull-rom', 'Catmull-Rom', ''),
            ('blackman-harris', 'Blackman-Harris', ''),
            ('sinc', 'Sinc', ''),
            ('lanczos', 'Lanczos', ''),
        ],
        default='gaussian',
    )

    bucket_size: IntProperty(
        name="Bucket Size",
        description="Bucket renderer tile size",
        default=32,
        min=8,
        max=256,
    )

    bucket_order: EnumProperty(
        name="Bucket Order",
        description="Bucket traversal order",
        items=[
            ('hilbert', 'Hilbert', ''),
            ('spiral', 'Spiral', ''),
            ('column', 'Column', ''),
            ('row', 'Row', ''),
            ('diagonal', 'Diagonal', ''),
            ('random', 'Random', ''),
        ],
        default='hilbert',
    )

    bucket_reverse: BoolProperty(
        name="Reverse Bucket Order",
        description="Reverse the chosen bucket traversal order",
        default=False,
    )

    depths_diffuse: IntProperty(
        name="Diffuse Depth",
        description="Maximum diffuse bounce depth",
        default=1,
        min=0,
        max=64,
    )

    depths_reflection: IntProperty(
        name="Reflection Depth",
        description="Maximum reflection depth",
        default=4,
        min=0,
        max=64,
    )

    depths_refraction: IntProperty(
        name="Refraction Depth",
        description="Maximum refraction depth",
        default=4,
        min=0,
        max=64,
    )

    gi_samples: IntProperty(
        name="GI Samples",
        description="Path GI samples (matches iTrace gi.samples)",
        default=16,
        min=0,
        max=4096,
    )

    gi_engine: EnumProperty(
        name="GI Engine",
        description="Global illumination engine",
        items=[
            ('none', 'None', ''),
            ('path', 'Path Tracing', ''),
            ('ambocc', 'Ambient Occlusion', ''),
            ('fake', 'Fake', ''),
            ('igi', 'Instant GI', ''),
            ('irr-cache', 'Irradiance Cache', ''),
        ],
        default='path',
    )

    gi_ambocc_bright: FloatVectorProperty(
        name="AO Bright",
        subtype='COLOR',
        size=3,
        min=0.0,
        max=1.0,
        default=(1.0, 1.0, 1.0),
    )
    gi_ambocc_dark: FloatVectorProperty(
        name="AO Dark",
        subtype='COLOR',
        size=3,
        min=0.0,
        max=1.0,
        default=(0.0, 0.0, 0.0),
    )
    gi_ambocc_samples: IntProperty(
        name="AO Samples",
        default=32,
        min=0,
        max=4096,
    )
    gi_ambocc_maxdist: FloatProperty(
        name="AO Max Distance",
        default=3.0,
        min=0.0,
        max=1e6,
    )

    gi_fake_sky: FloatVectorProperty(
        name="Fake Sky",
        subtype='COLOR',
        size=3,
        min=0.0,
        max=1.0,
        default=(1.0, 0.95, 0.65),
    )
    gi_fake_ground: FloatVectorProperty(
        name="Fake Ground",
        subtype='COLOR',
        size=3,
        min=0.0,
        max=1.0,
        default=(0.5, 0.8, 1.0),
    )

    gi_igi_samples: IntProperty(name="IGI Samples", default=64, min=0, max=4096)
    gi_igi_sets: IntProperty(name="IGI Sets", default=1, min=1, max=128)
    gi_igi_bias: FloatProperty(name="IGI Bias", default=0.01, min=0.0, max=10.0)
    gi_igi_bias_samples: IntProperty(name="IGI Bias Samples", default=0, min=0, max=4096)

    gi_irr_samples: IntProperty(name="IrrCache Samples", default=512, min=0, max=8192)
    gi_irr_tolerance: FloatProperty(name="IrrCache Tolerance", default=0.01, min=0.0, max=1.0)
    gi_irr_min_spacing: FloatProperty(name="IrrCache Min Spacing", default=0.05, min=0.0, max=1e6)
    gi_irr_max_spacing: FloatProperty(name="IrrCache Max Spacing", default=5.0, min=0.0, max=1e6)

    export_lights: BoolProperty(
        name="Export Blender Lights",
        description="Export Blender light objects into .itr",
        default=True,
    )

    convert_spot_to_directional: BoolProperty(
        name="Convert Spots to Directional",
        description="Export spot lights as directional footprint lights (approximation)",
        default=True,
    )

    light_samples: IntProperty(
        name="Light Samples",
        description="Samples for soft light sources (sphere light approximations / fallback light)",
        default=16,
        min=1,
        max=4096,
    )

    export_sunsky: BoolProperty(
        name="Export SunSky",
        description="Add a SunSky environment light",
        default=True,
    )
    sun_turbidity: FloatProperty(name="Sun Turbidity", default=3.0, min=1.0, max=64.0)
    sun_samples: IntProperty(name="Sun Samples", default=64, min=1, max=4096)
    sun_extend_sky: BoolProperty(name="Extend Sky", default=False)

    export_ibl: BoolProperty(
        name="Export IBL (World HDR)",
        description="If the World uses an Environment Texture, export it as an IBL light",
        default=False,
    )
    ibl_samples: IntProperty(name="IBL Samples", default=32, min=1, max=4096)
    ibl_fixed: BoolProperty(
        name="IBL Fixed",
        description="Fix IBL orientation (disables importance sampling in some pipelines)",
        default=False,
    )

    export_mesh_lights: BoolProperty(
        name="Export Mesh Lights",
        description="Convert emissive materials into triangle-mesh area lights (inlines triangles into .itr)",
        default=False,
    )
    mesh_light_samples: IntProperty(
        name="Mesh Light Samples",
        default=16,
        min=1,
        max=4096,
    )
    mesh_light_radiance: FloatProperty(
        name="Mesh Light Radiance",
        description="Radiance scalar multiplier for mesh lights",
        default=50.0,
        min=0.0,
        max=1e9,
    )
    mesh_light_emission_threshold: FloatProperty(
        name="Emission Threshold",
        description="Minimum emission strength to consider a mesh emissive",
        default=0.001,
        min=0.0,
        max=1e6,
    )

    export_particles: BoolProperty(
        name="Export Particles",
        description="Export particle emitters as particle_surface primitives",
        default=False,
    )
    particle_radius: FloatProperty(
        name="Particle Radius",
        description="Radius for particle_surface spheres",
        default=0.02,
        min=0.0,
        max=1e6,
    )

    export_hair: BoolProperty(
        name="Export Hair (Particles)",
        description="Export particle hair systems as hair primitives",
        default=False,
    )
    hair_width: FloatProperty(
        name="Hair Width",
        description="Constant hair width (world units in OBJ-space)",
        default=0.002,
        min=0.0,
        max=1e3,
    )

    auto_fix_camera_inside_bounds: BoolProperty(
        name="Auto-Fix Camera Inside Mesh",
        description="If the exported camera position is inside the mesh bounds, move it just outside",
        default=True,
    )

    auto_fallback_light: BoolProperty(
        name="Auto Light if No Lights",
        description="If the scene has no Blender lights, inject a small emissive sphere light",
        default=True,
    )

    camera_mode: EnumProperty(
        name="Camera Mode",
        description="Choose camera lens type",
        items=[
            ('AUTO', 'Auto', 'Use ThinLens when DOF is enabled, otherwise Pinhole'),
            ('PINHOLE', 'Pinhole', 'Always export a pinhole lens'),
            ('THINLENS', 'ThinLens', 'Always export a thin lens (DOF) camera'),
        ],
        default='AUTO',
    )

    thinlens_focus_distance: FloatProperty(
        name="Focus Distance",
        description="ThinLens focus distance (0 = use camera DOF focus distance)",
        default=0.0,
        min=0.0,
        max=1e9,
    )
    thinlens_lens_radius: FloatProperty(
        name="Lens Radius",
        description="ThinLens lens radius (aperture). 0 disables blur.",
        default=0.0,
        min=0.0,
        max=1e6,
    )
    thinlens_sides: IntProperty(
        name="Lens Sides",
        description="0/1/2 = circular aperture; >=3 = N-gon aperture",
        default=0,
        min=0,
        max=64,
    )
    thinlens_rotation: FloatProperty(
        name="Lens Rotation",
        description="N-gon aperture rotation (degrees)",
        default=0.0,
        min=-360.0,
        max=360.0,
    )

    def draw(self, context):
        layout = self.layout
        layout.prop(self, "use_selection")

        box = layout.box()
        box.label(text="Image")
        row = box.row(align=True)
        row.prop(self, "aa_min")
        row.prop(self, "aa_max")
        box.prop(self, "aa_samples")
        box.prop(self, "aa_jitter")
        box.prop(self, "filter_name")

        box = layout.box()
        box.label(text="Bucket")
        box.prop(self, "bucket_size")
        row = box.row(align=True)
        row.prop(self, "bucket_order")
        row.prop(self, "bucket_reverse")

        box = layout.box()
        box.label(text="Trace Depths")
        row = box.row(align=True)
        row.prop(self, "depths_diffuse")
        row.prop(self, "depths_reflection")
        row.prop(self, "depths_refraction")

        box = layout.box()
        box.label(text="GI")
        box.prop(self, "gi_engine")
        box.prop(self, "gi_samples")
        if self.gi_engine == 'ambocc':
            box.prop(self, "gi_ambocc_bright")
            box.prop(self, "gi_ambocc_dark")
            box.prop(self, "gi_ambocc_samples")
            box.prop(self, "gi_ambocc_maxdist")
        elif self.gi_engine == 'fake':
            box.prop(self, "gi_fake_sky")
            box.prop(self, "gi_fake_ground")
        elif self.gi_engine == 'igi':
            box.prop(self, "gi_igi_samples")
            box.prop(self, "gi_igi_sets")
            box.prop(self, "gi_igi_bias")
            box.prop(self, "gi_igi_bias_samples")
        elif self.gi_engine == 'irr-cache':
            box.prop(self, "gi_irr_samples")
            box.prop(self, "gi_irr_tolerance")
            box.prop(self, "gi_irr_min_spacing")
            box.prop(self, "gi_irr_max_spacing")

        box = layout.box()
        box.label(text="Camera")
        box.prop(self, "camera_mode")
        if self.camera_mode in {'AUTO', 'THINLENS'}:
            box.prop(self, "thinlens_focus_distance")
            box.prop(self, "thinlens_lens_radius")
            row = box.row(align=True)
            row.prop(self, "thinlens_sides")
            row.prop(self, "thinlens_rotation")

        box = layout.box()
        box.label(text="Lighting")
        box.prop(self, "export_lights")
        box.prop(self, "convert_spot_to_directional")
        box.prop(self, "light_samples")
        box.prop(self, "export_sunsky")
        if self.export_sunsky:
            row = box.row(align=True)
            row.prop(self, "sun_turbidity")
            row.prop(self, "sun_samples")
            box.prop(self, "sun_extend_sky")
        box.prop(self, "export_ibl")
        if self.export_ibl:
            row = box.row(align=True)
            row.prop(self, "ibl_samples")
            row.prop(self, "ibl_fixed")
        box.prop(self, "auto_fallback_light")
        box.prop(self, "auto_fix_camera_inside_bounds")

        box = layout.box()
        box.label(text="Geometry Extras")
        box.prop(self, "export_mesh_lights")
        if self.export_mesh_lights:
            box.prop(self, "mesh_light_emission_threshold")
            row = box.row(align=True)
            row.prop(self, "mesh_light_samples")
            row.prop(self, "mesh_light_radiance")
        box.prop(self, "export_particles")
        if self.export_particles:
            box.prop(self, "particle_radius")
        box.prop(self, "export_hair")
        if self.export_hair:
            box.prop(self, "hair_width")

    def execute(self, context):
        scene = context.scene

        itr_path = self.filepath
        if not itr_path.lower().endswith(".itr"):
            itr_path += ".itr"

        base, _ = os.path.splitext(itr_path)
        obj_path = base + ".obj"
        obj_filename = os.path.basename(obj_path)

        paths = ExportPaths(itr_path=itr_path, obj_path=obj_path)

        # Export OBJ first (so users can manually inspect it if needed).
        try:
            _export_obj(paths.obj_path, use_selection=self.use_selection)
        except Exception as e:
            self.report({'ERROR'}, f"OBJ export failed: {e}")
            return {'CANCELLED'}

        try:
            settings = ItrExportSettings(
                use_selection=self.use_selection,
                aa_min=int(self.aa_min),
                aa_max=int(self.aa_max),
                aa_samples=int(self.aa_samples),
                aa_jitter=bool(self.aa_jitter),
                filter_name=str(self.filter_name),
                bucket_size=int(self.bucket_size),
                bucket_order=str(self.bucket_order),
                bucket_reverse=bool(self.bucket_reverse),
                depths_diffuse=int(self.depths_diffuse),
                depths_reflection=int(self.depths_reflection),
                depths_refraction=int(self.depths_refraction),
                gi_engine=str(self.gi_engine),
                gi_samples=int(self.gi_samples),
                gi_ambocc_bright=(float(self.gi_ambocc_bright[0]), float(self.gi_ambocc_bright[1]), float(self.gi_ambocc_bright[2])),
                gi_ambocc_dark=(float(self.gi_ambocc_dark[0]), float(self.gi_ambocc_dark[1]), float(self.gi_ambocc_dark[2])),
                gi_ambocc_samples=int(self.gi_ambocc_samples),
                gi_ambocc_maxdist=float(self.gi_ambocc_maxdist),
                gi_fake_sky=(float(self.gi_fake_sky[0]), float(self.gi_fake_sky[1]), float(self.gi_fake_sky[2])),
                gi_fake_ground=(float(self.gi_fake_ground[0]), float(self.gi_fake_ground[1]), float(self.gi_fake_ground[2])),
                gi_igi_samples=int(self.gi_igi_samples),
                gi_igi_sets=int(self.gi_igi_sets),
                gi_igi_bias=float(self.gi_igi_bias),
                gi_igi_bias_samples=int(self.gi_igi_bias_samples),
                gi_irr_samples=int(self.gi_irr_samples),
                gi_irr_tolerance=float(self.gi_irr_tolerance),
                gi_irr_min_spacing=float(self.gi_irr_min_spacing),
                gi_irr_max_spacing=float(self.gi_irr_max_spacing),
                export_lights=bool(self.export_lights),
                convert_spot_to_directional=bool(self.convert_spot_to_directional),
                light_samples=int(self.light_samples),
                export_sunsky=bool(self.export_sunsky),
                sun_turbidity=float(self.sun_turbidity),
                sun_samples=int(self.sun_samples),
                sun_extend_sky=bool(self.sun_extend_sky),
                export_ibl=bool(self.export_ibl),
                ibl_samples=int(self.ibl_samples),
                ibl_fixed=bool(self.ibl_fixed),
                export_mesh_lights=bool(self.export_mesh_lights),
                mesh_light_samples=int(self.mesh_light_samples),
                mesh_light_radiance=float(self.mesh_light_radiance),
                mesh_light_emission_threshold=float(self.mesh_light_emission_threshold),
                export_particles=bool(self.export_particles),
                particle_radius=float(self.particle_radius),
                export_hair=bool(self.export_hair),
                hair_width=float(self.hair_width),
                auto_fix_camera_inside_bounds=bool(self.auto_fix_camera_inside_bounds),
                auto_fallback_light=bool(self.auto_fallback_light),
                camera_mode=str(self.camera_mode),
                thinlens_focus_distance=float(self.thinlens_focus_distance),
                thinlens_lens_radius=float(self.thinlens_lens_radius),
                thinlens_sides=int(self.thinlens_sides),
                thinlens_rotation=float(self.thinlens_rotation),
            )

            _write_itr_yaml(scene, context, paths, obj_filename, settings=settings)
        except Exception as e:
            self.report({'ERROR'}, f".itr write failed: {e}")
            return {'CANCELLED'}

        self.report({'INFO'}, f"Exported {os.path.basename(paths.itr_path)} + {os.path.basename(paths.obj_path)}")
        return {'FINISHED'}


def menu_func_export(self, context):
    self.layout.operator(EXPORT_SCENE_OT_itrace_itr.bl_idname, text="iTrace (.itr)")


classes = (
    EXPORT_SCENE_OT_itrace_itr,
)


def register():
    for c in classes:
        bpy.utils.register_class(c)
    bpy.types.TOPBAR_MT_file_export.append(menu_func_export)


def unregister():
    bpy.types.TOPBAR_MT_file_export.remove(menu_func_export)
    for c in reversed(classes):
        bpy.utils.unregister_class(c)


if __name__ == "__main__":
    register()
