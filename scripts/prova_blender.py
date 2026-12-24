"""Prova delle ricette di Blender. Uso: blender --background --factory-startup --python-exit-code 1 --python scripts/prova_blender.py"""
import json, os, struct, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "core", "modelli", "blender"))
import bpy
import nostra_blender as nb

def glb(p):
    d = open(p, "rb").read(); n = struct.unpack("<I", d[12:16])[0]
    return json.loads(d[20:20 + n])

D = tempfile.mkdtemp()
# 1. una coda con scheletro a catena che ondeggia
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cylinder_add(radius=0.2, depth=4, vertices=16)
coda = bpy.context.object
bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.subdivide(number_cuts=12); bpy.ops.object.mode_set(mode="OBJECT")
arm = nb.scheletro(coda, ossa=5); nb.ondeggia(arm, fotogrammi=24)
g = glb(nb.salva("coda", D))
assert len(g["skins"][0]["joints"]) == 5 and g["animations"] and len(coda.vertex_groups) == 5, (g.get("skins"), len(coda.vertex_groups))
print("coda: 5 ossa, pesi su", len(coda.vertex_groups), "gruppi,", len(g["animations"][0]["channels"]), "canali di animazione")

# 2. una figura in piedi con scheletro umanoide che cammina
bpy.ops.wm.read_factory_settings(use_empty=True)
pezzi = []
for pos, dim in [((0, 0, 1.2), (0.5, 0.3, 0.8)), ((0, 0, 1.85), (0.3, 0.3, 0.3)), ((0.55, 0, 1.45), (0.6, 0.15, 0.15)), ((-0.55, 0, 1.45), (0.6, 0.15, 0.15)), ((0.15, 0, 0.4), (0.18, 0.2, 0.8)), ((-0.15, 0, 0.4), (0.18, 0.2, 0.8))]:
    bpy.ops.mesh.primitive_cube_add(location=pos); o = bpy.context.object; o.scale = [x / 2 for x in dim]; bpy.ops.object.transform_apply(scale=True); pezzi.append(o)
bpy.ops.object.select_all(action="DESELECT")
for o in pezzi: o.select_set(True)
bpy.context.view_layer.objects.active = pezzi[0]; bpy.ops.object.join(); corpo = bpy.context.object
bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.subdivide(number_cuts=3); bpy.ops.object.mode_set(mode="OBJECT")
arm = nb.scheletro_umanoide(corpo); nb.cammina(arm)
g = glb(nb.salva("figura", D))
assert len(g["skins"][0]["joints"]) == 12 and g["animations"], g.get("skins")
pesati = sum(1 for v in corpo.data.vertices if any(x.weight > 0 for x in v.groups))
assert pesati > len(corpo.data.vertices) * 0.9, (pesati, len(corpo.data.vertices))
print("figura: 12 ossa,", pesati, "vertici pesati su", len(corpo.data.vertices))

# 3. un mondo procedurale con alberi e camera che gira
bpy.ops.wm.read_factory_settings(use_empty=True)
t = nb.terreno(lato=30, celle=40, altezza=3, seme=4)
alte = [v.co.z for v in t.data.vertices]
assert max(alte) - min(alte) > 0.5, "terreno piatto"
copie = nb.sparpaglia(t, nb.albero(), quanti=25, seme=1); nb.sole(); cam = nb.giro_camera(raggio=25, altezza=10, fotogrammi=48)
g = glb(nb.salva("mondo", D))
assert len(copie) == 25 and len(g["nodes"]) >= 27 and bpy.context.scene.camera == cam and bpy.context.scene.frame_end == 49, (len(g["nodes"]), bpy.context.scene.frame_end)
print("mondo:", len(g["nodes"]), "oggetti, dislivello", round(max(alte) - min(alte), 2), "m; file:", sorted(os.listdir(D)))
print("RICETTE BLENDER: TUTTO BENE")
