"""Export a bounded declarative scene on the Blender host."""

import json
from pathlib import Path
import bpy


def linear(x):
    return x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4


bpy.ops.wm.read_factory_settings(use_empty=True)
mesh = bpy.ops.mesh
builders = {
    "cube": mesh.primitive_cube_add,
    "sphere": mesh.primitive_uv_sphere_add,
    "cylinder": mesh.primitive_cylinder_add,
    "cone": mesh.primitive_cone_add,
    "torus": mesh.primitive_torus_add,
}
for item in json.loads(Path("scene.json").read_text()):
    builders[item["shape"]](location=item.get("position", [0, 0, 0]))
    obj = bpy.context.object
    obj.scale = item.get("scale", [1, 1, 1])
    color = item.get("color", "#FFFFFF")
    material = bpy.data.materials.new(color)
    material.diffuse_color = [
        linear(int(color[i : i + 2], 16) / 255) for i in (1, 3, 5)
    ] + [1]
    obj.data.materials.append(material)
bpy.ops.export_scene.gltf(
    filepath=str(Path("output.glb").absolute()), export_format="GLB"
)
