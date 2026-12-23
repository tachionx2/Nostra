"""@NOME@: pezzo parametrico in FreeCAD, salvato in STEP, STL e FCStd. Misure in millimetri."""
import os

import FreeCAD as App
import Mesh
import MeshPart
import Part

USCITA = os.environ.get("NOSTRA_USCITA", os.path.join(os.getcwd(), "uscita"))
os.makedirs(USCITA, exist_ok=True)

LARGHEZZA, PROFONDITA, SPESSORE, FORO, BORDO = 60.0, 40.0, 6.0, 5.0, 8.0

pezzo = Part.makeBox(LARGHEZZA, PROFONDITA, SPESSORE)
for x in (BORDO, LARGHEZZA - BORDO):
    for y in (BORDO, PROFONDITA - BORDO):
        pezzo = pezzo.cut(Part.makeCylinder(FORO / 2, SPESSORE, App.Vector(x, y, 0)))

doc = App.newDocument("Pezzo")
o = doc.addObject("Part::Feature", "Pezzo")
o.Shape = pezzo
doc.recompute()
doc.saveAs(os.path.join(USCITA, "pezzo.FCStd"))
pezzo.exportStep(os.path.join(USCITA, "pezzo.step"))
rete = MeshPart.meshFromShape(Shape=pezzo, LinearDeflection=0.1, AngularDeflection=0.3)
rete.write(os.path.join(USCITA, "pezzo.stl"))
print("Volume %.1f mm3, valido: %s" % (pezzo.Volume, pezzo.isValid()))
