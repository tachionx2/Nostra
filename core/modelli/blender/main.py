"""@NOME@: crea il modello in Blender e lo salva nella cartella uscita."""
import math
import os

import bpy

USCITA = os.environ.get("NOSTRA_USCITA", os.path.join(os.getcwd(), "uscita"))
os.makedirs(USCITA, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)

bpy.ops.mesh.primitive_torus_add(major_radius=1.0, minor_radius=0.35, major_segments=96, minor_segments=48)
oggetto = bpy.context.object
materiale = bpy.data.materials.new("Materiale")
materiale.use_nodes = True
b = next(n for n in materiale.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
b.inputs["Base Color"].default_value = (0.05, 0.36, 0.33, 1)
b.inputs["Roughness"].default_value = 0.3
oggetto.data.materials.append(materiale)
bpy.ops.object.shade_smooth()

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(USCITA, "modello.blend"))
bpy.ops.export_scene.gltf(filepath=os.path.join(USCITA, "modello.glb"), export_format="GLB")

# anteprima
bpy.ops.object.light_add(type="AREA", location=(3, -3, 4))
bpy.context.object.data.energy = 600
bpy.context.object.data.size = 3
bpy.context.object.rotation_euler = (math.radians(45), 0, math.radians(45))
bpy.ops.object.camera_add(location=(3.2, -3.2, 2.6), rotation=(math.radians(60), 0, math.radians(45)))
scena = bpy.context.scene
scena.camera = bpy.context.object
scena.render.engine = "CYCLES"
scena.cycles.samples = 24
scena.cycles.use_denoising = False
scena.render.resolution_x = scena.render.resolution_y = 640
scena.world = bpy.data.worlds.new("Mondo")
scena.render.filepath = os.path.join(USCITA, "anteprima.png")
bpy.ops.render.render(write_still=True)
print("Creato in", USCITA)
