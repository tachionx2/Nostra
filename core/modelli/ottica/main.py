"""@NOME@: doppietto acromatico tracciato con Optiland (libero, MIT). Lunghezze in millimetri, onde in micrometri."""
import os

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from optiland.analysis import SpotDiagram
from optiland.fileio import save_oslo_file, save_zemax_file
from optiland.optic import Optic

USCITA = os.environ.get("NOSTRA_USCITA", os.path.join(os.getcwd(), "uscita"))
os.makedirs(USCITA, exist_ok=True)

lente = Optic(name="Doppietto")
lente.surfaces.add(index=0, thickness=np.inf)
lente.surfaces.add(index=1, radius=61.47, thickness=6.0, material="N-BK7", is_stop=True)
lente.surfaces.add(index=2, radius=-44.64, thickness=2.5, material="N-SF5")
lente.surfaces.add(index=3, radius=-129.94, thickness=95.0)
lente.surfaces.add(index=4)
lente.set_aperture("EPD", 20.0)
lente.fields.set_type("angle")
for a in (0.0, 1.0):
    lente.fields.add(y=a)
lente.wavelengths.add(0.5876, is_primary=True)
lente.wavelengths.add(0.4861)
lente.wavelengths.add(0.6563)
lente.updater.image_solve()

f2 = float(np.ravel(lente.paraxial.f2())[0])
print(f"Focale parassiale {f2:.3f} mm, F/{f2 / 20:.2f}")

macchie = SpotDiagram(lente)
r = np.array(macchie.rms_spot_radius(), dtype=float) * 1000
print("Raggio RMS della macchia (um), righe = campi, colonne = onde:\n", np.round(r, 2))

lente.draw()
plt.savefig(os.path.join(USCITA, "schema.png"), dpi=150, bbox_inches="tight")
macchie.view()
plt.savefig(os.path.join(USCITA, "macchie.png"), dpi=150, bbox_inches="tight")

save_oslo_file(lente, os.path.join(USCITA, "lente.len"))
save_zemax_file(lente, os.path.join(USCITA, "lente.zmx"))
print("Salvati lente.len (OSLO) e lente.zmx (Zemax)")
