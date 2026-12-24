"""Ricette pronte per Blender: scheletri con pesi automatici, animazioni, mondi procedurali, camera e salvataggio.

Uso in main.py:  import nostra_blender as nb
"""
import math
import os
import random

import bpy
from mathutils import Vector, noise


def _attiva(o):
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o


def _scatola(obj):
    p = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    mn = Vector([min(v[i] for v in p) for i in range(3)])
    mx = Vector([max(v[i] for v in p) for i in range(3)])
    return mn, mx


def _lega(obj, arm):
    """Lega la mesh all'armatura con pesi automatici; se Blender non ci riesce usa gli involucri delle ossa."""
    for modo in ("ARMATURE_AUTO", "ARMATURE_ENVELOPE"):
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        arm.select_set(True)
        bpy.context.view_layer.objects.active = arm
        bpy.ops.object.parent_set(type=modo)
        if any(g.weight > 0 for v in obj.data.vertices for g in v.groups):
            return


def materiale(obj, colore=(0.8, 0.8, 0.8), metallo=0.0, ruvido=0.5, nome="Materiale"):
    m = bpy.data.materials.new(nome)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*colore[:3], 1)
    b.inputs["Metallic"].default_value = metallo
    b.inputs["Roughness"].default_value = ruvido
    obj.data.materials.append(m)
    return m


def scheletro(obj, ossa=5, nome="Scheletro"):
    """Catena di ossa lungo il lato più lungo dell'oggetto (code, tentacoli, piante, serpenti, bracci). Restituisce l'armatura."""
    mn, mx = _scatola(obj)
    dim = mx - mn
    asse = max(range(3), key=lambda i: dim[i])
    centro = (mn + mx) / 2
    dati = bpy.data.armatures.new(nome)
    arm = bpy.data.objects.new(nome, dati)
    bpy.context.collection.objects.link(arm)
    _attiva(arm)
    bpy.ops.object.mode_set(mode="EDIT")
    prima = None
    for i in range(ossa):
        b = dati.edit_bones.new(f"osso{i + 1}")
        a, z = centro.copy(), centro.copy()
        a[asse] = mn[asse] + dim[asse] * i / ossa
        z[asse] = mn[asse] + dim[asse] * (i + 1) / ossa
        b.head, b.tail = a, z
        if prima:
            b.parent, b.use_connect = prima, True
        prima = b
    bpy.ops.object.mode_set(mode="OBJECT")
    _lega(obj, arm)
    return arm


def scheletro_umanoide(obj, nome="Umanoide"):
    """Scheletro per una figura in piedi (asse Z in alto, braccia aperte lungo X): bacino, schiena, testa, braccia e gambe."""
    mn, mx = _scatola(obj)
    h, cx, cy = mx.z - mn.z, (mn.x + mx.x) / 2, (mn.y + mx.y) / 2
    lx = (mx.x - mn.x) / 2
    z = lambda f: mn.z + h * f
    ossa = [("bacino", (0, 0.50), (0, 0.58), None), ("schiena", (0, 0.58), (0, 0.72), "bacino"), ("petto", (0, 0.72), (0, 0.84), "schiena"), ("testa", (0, 0.86), (0, 1.0), "petto")]
    for lato, s in (("S", 1), ("D", -1)):
        ossa += [(f"braccio.{lato}", (0.18 * s, 0.82), (0.55 * s, 0.82), "petto"), (f"avambraccio.{lato}", (0.55 * s, 0.82), (0.95 * s, 0.82), f"braccio.{lato}"),
                 (f"coscia.{lato}", (0.12 * s, 0.50), (0.12 * s, 0.27), "bacino"), (f"gamba.{lato}", (0.12 * s, 0.27), (0.12 * s, 0.03), f"coscia.{lato}")]
    dati = bpy.data.armatures.new(nome)
    arm = bpy.data.objects.new(nome, dati)
    bpy.context.collection.objects.link(arm)
    _attiva(arm)
    bpy.ops.object.mode_set(mode="EDIT")
    for n, a, b, padre in ossa:
        o = dati.edit_bones.new(n)
        o.head = (cx + a[0] * lx, cy, z(a[1]))
        o.tail = (cx + b[0] * lx, cy, z(b[1]))
        if padre:
            o.parent = dati.edit_bones[padre]
    bpy.ops.object.mode_set(mode="OBJECT")
    _lega(obj, arm)
    return arm


def _chiave(arm, osso, fotogramma, x=0.0, y=0.0, z=0.0):
    p = arm.pose.bones[osso]
    p.rotation_mode = "XYZ"
    p.rotation_euler = (math.radians(x), math.radians(y), math.radians(z))
    p.keyframe_insert("rotation_euler", frame=fotogramma)


def _durata(fine):
    s = bpy.context.scene
    s.frame_start, s.frame_end = 1, max(s.frame_end if s.frame_end != 250 else 1, fine)


def ondeggia(arm, fotogrammi=48, ampiezza=20, asse="x"):
    """Animazione ciclica: ogni osso oscilla un po' dopo il precedente (onda lungo la catena)."""
    n = {"x": 0, "y": 1, "z": 2}[asse.lower()]
    for k, osso in enumerate(arm.pose.bones):
        for f in range(0, fotogrammi + 1, max(1, fotogrammi // 8)):
            ang = [0.0, 0.0, 0.0]
            ang[n] = ampiezza * math.sin(2 * math.pi * f / fotogrammi - k * 0.6)
            _chiave(arm, osso.name, f + 1, *ang)
    _durata(fotogrammi + 1)


def cammina(arm, fotogrammi=24, passo=30):
    """Camminata ciclica sul posto per uno scheletro creato con scheletro_umanoide."""
    for f in range(0, fotogrammi + 1, max(1, fotogrammi // 8)):
        s = math.sin(2 * math.pi * f / fotogrammi)
        for lato, v in (("S", 1), ("D", -1)):
            _chiave(arm, f"coscia.{lato}", f + 1, x=passo * s * v)
            _chiave(arm, f"gamba.{lato}", f + 1, x=-passo * 0.8 * max(0.0, -s * v))
            _chiave(arm, f"braccio.{lato}", f + 1, z=-passo * 0.7 * s * v)
        _chiave(arm, "schiena", f + 1, z=4 * s)
    _durata(fotogrammi + 1)


def terreno(lato=40.0, celle=80, altezza=4.0, seme=0, colore=(0.25, 0.42, 0.18)):
    """Terreno procedurale: una griglia sollevata con rumore a più scale. Restituisce l'oggetto."""
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=celle, y_subdivisions=celle, size=lato)
    t = bpy.context.object
    t.name = "Terreno"
    for v in t.data.vertices:
        q, amp, freq = 0.0, 1.0, 1.0 / (lato * 0.35)
        for _ in range(4):
            q += amp * noise.noise(Vector((v.co.x * freq, v.co.y * freq, seme * 7.31)))
            amp, freq = amp * 0.5, freq * 2.1
        v.co.z = q * altezza
    t.data.update()
    bpy.ops.object.shade_smooth()
    materiale(t, colore, ruvido=0.9, nome="Terreno")
    return t


def albero(altezza=2.0):
    """Un albero semplice (tronco e chioma) come un solo oggetto."""
    bpy.ops.mesh.primitive_cylinder_add(radius=altezza * 0.06, depth=altezza * 0.4, location=(0, 0, altezza * 0.2), vertices=10)
    tronco = bpy.context.object
    materiale(tronco, (0.25, 0.15, 0.08), ruvido=0.9, nome="Tronco")
    bpy.ops.mesh.primitive_cone_add(radius1=altezza * 0.32, depth=altezza * 0.7, location=(0, 0, altezza * 0.7), vertices=12)
    chioma = bpy.context.object
    materiale(chioma, (0.08, 0.3, 0.12), ruvido=0.8, nome="Chioma")
    bpy.ops.object.select_all(action="DESELECT")
    tronco.select_set(True)
    chioma.select_set(True)
    bpy.context.view_layer.objects.active = tronco
    bpy.ops.object.join()
    tronco.name = "Albero"
    return tronco


def sparpaglia(su, modello, quanti=60, seme=0, scala=(0.7, 1.4)):
    """Mette copie collegate di `modello` in punti casuali della superficie `su` (alberi, rocce, case). Restituisce le copie."""
    r = random.Random(seme)
    punti = [su.matrix_world @ v.co for v in su.data.vertices]
    copie = []
    for _ in range(quanti):
        c = bpy.data.objects.new(modello.name, modello.data)
        c.location = r.choice(punti)
        c.rotation_euler.z = r.uniform(0, 2 * math.pi)
        c.scale = (r.uniform(*scala),) * 3
        bpy.context.collection.objects.link(c)
        copie.append(c)
    return copie


def sole(forza=3.0, angolo=(50, 0, 35)):
    bpy.ops.object.light_add(type="SUN", rotation=tuple(math.radians(a) for a in angolo))
    bpy.context.object.data.energy = forza
    return bpy.context.object


def giro_camera(centro=(0, 0, 0), raggio=10.0, altezza=4.0, fotogrammi=96):
    """Camera che gira intorno a `centro` guardandolo sempre. Diventa la camera della scena."""
    bpy.ops.object.empty_add(location=centro)
    perno = bpy.context.object
    perno.name = "Perno"
    bpy.ops.object.camera_add(location=(centro[0] + raggio, centro[1], centro[2] + altezza))
    cam = bpy.context.object
    v = cam.constraints.new("TRACK_TO")
    v.target, v.track_axis, v.up_axis = perno, "TRACK_NEGATIVE_Z", "UP_Y"
    cam.parent = perno
    for f, a in ((1, 0.0), (fotogrammi + 1, 2 * math.pi)):
        perno.rotation_euler.z = a
        perno.keyframe_insert("rotation_euler", frame=f)
    if perno.animation_data and perno.animation_data.action:
        for c in getattr(perno.animation_data.action, "fcurves", []):
            for k in c.keyframe_points:
                k.interpolation = "LINEAR"
    bpy.context.scene.camera = cam
    _durata(fotogrammi + 1)
    return cam


def salva(nome="modello", cartella=None):
    """Salva la scena in .blend e in .glb (con scheletri e animazioni) nella cartella di uscita."""
    cartella = cartella or os.environ.get("NOSTRA_USCITA", os.path.join(os.getcwd(), "uscita"))
    os.makedirs(cartella, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(cartella, nome + ".blend"))
    bpy.ops.export_scene.gltf(filepath=os.path.join(cartella, nome + ".glb"), export_format="GLB")
    return os.path.join(cartella, nome + ".glb")
