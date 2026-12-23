"""Controlli contro casi limite e valori pubblicati."""
import numpy as np, nostra_fisica as nf
def circa(a, b, rel=1e-3): assert abs(a - b) <= rel * abs(b) + 1e-12, (a, b)
r = nf.fresnel(1, 1.5, 0); circa(r["Rs"], 0.04); circa(r["Ts"], 0.96)
b = np.arctan(1.5); assert nf.fresnel(1, 1.5, b)["Rp"] < 1e-20                       # Brewster
r = nf.fresnel(1.5, 1, np.radians(60)); circa(r["Rs"], 1); circa(r["Rp"], 1); assert abs(r["Ts"]) < 1e-12   # riflessione totale
for p in "sp":                                                                      # senza strati = Fresnel; conservazione
    for th in (0, .4, 1.1):
        circa(nf.multistrato([1, 1.5], [], 5e-7, th, p)[0], nf.fresnel(1, 1.5, th)["R" + p], 1e-9)
        circa(nf.multistrato([1, .2 + 3.4j], [], 6e-7, th, p)[0], nf.fresnel(1, .2 + 3.4j, th)["R" + p], 1e-9)
        R, T, A = nf.multistrato([1, 2.3, 1.38, 1.5], [6e-8, 1e-7], 5.5e-7, th, p); assert abs(A) < 1e-12
        R, T, A = nf.multistrato([1, .13 + 3.99j, 1.5], [3e-8], 6.33e-7, th, p); assert 0 < A < 1
lam = 5.5e-7; assert nf.multistrato([1, np.sqrt(1.5), 1.5], [lam / 4 / np.sqrt(1.5)], lam)[0] < 1e-20          # antiriflesso
nh, nl, N = 2.3, 1.38, 8                                                             # specchio di Bragg: formula chiusa
R = nf.multistrato([1] + [nh, nl] * N + [1.5], [lam / 4 / nh, lam / 4 / nl] * N, lam)[0]
y = (nh / nl)**(2 * N) * 1.5; circa(R, ((1 - y) / (1 + y))**2, 1e-9)
# Kretschmann: minimo di riflessione p all'angolo del plasmone
eps = (.1346 + 3.9882j)**2; th = np.radians(np.linspace(42, 48, 1201)); Rk = [nf.multistrato([1.515, .1346 + 3.9882j, 1], [5e-8], 6.33e-7, t, "p")[0] for t in th]
s = nf.spp(6.33e-7, eps); att = np.degrees(np.arcsin(np.real(s["n_eff"]) / 1.515)); assert min(Rk) < .15 and abs(np.degrees(th[np.argmin(Rk)]) - att) < .5, (min(Rk), np.degrees(th[np.argmin(Rk)]), att)
s = nf.spp(1e-6, -50 + 1e-9j); circa(np.real(s["n_eff"]), np.sqrt(50 / 49)); assert s["lunghezza_prop"] > 1
# Mie: valori di Bohren & Huffman (x=3, m=1.33+1e-8i; e m=1.55, x=5.213) e limite di Rayleigh
qe, qs, qa = nf.mie(.525e-6, 1.55, 1.0, .6328e-6); circa(qe, 3.10543, 1e-4)
a = 1e-8; m = 1.5; x = 2 * np.pi * a / 6e-7; circa(nf.mie(a, m, 1, 6e-7)[1], 8 / 3 * x**4 * ((m**2 - 1) / (m**2 + 2))**2, 2e-2)
assert abs(nf.mie(3e-7, 1.6, 1.33, 5e-7)[2]) < 1e-12; circa(nf.mie(2e-5, 1.5 + .1j, 1, 5e-7)[0], 2, .05)
circa(np.degrees(nf.reticolo(5e-7, 1e-6)), 30); assert np.isnan(nf.reticolo(2e-6, 1e-6))
assert nf.fase_metalente(0, 1e-3, 5e-7) == 0
g = nf.fascio_gaussiano(1e-3, 1e-6, np.pi); circa(g["w"], 1e-3 * np.sqrt(2)); circa(g["R"], 2 * np.pi)
# guida simmetrica: numero di modi = 1 + parte intera di 2 d NA / lam; equazione caratteristica
g = nf.guida_slab(1.5, 1.45, 1.45, 5e-6, 1e-6); assert len(g) == 1 + int(2 * 5e-6 * np.sqrt(1.5**2 - 1.45**2) / 1e-6) and g == sorted(g, reverse=True)
k = 2 * np.pi / 1e-6; kc, ga = k * np.sqrt(1.5**2 - g[0]**2), k * np.sqrt(g[0]**2 - 1.45**2); circa(np.tan(kc * 2.5e-6), ga / kc, 1e-6)
circa(nf.guida_slab(3.476, 1.444, 1.444, 2.2e-7, 1.55e-6)[0], 2.845, 5e-3)            # silicio su ossido, 220 nm, 1550 nm
circa(nf.freq_plasma(1e18) / 2 / np.pi, 8.98e9); circa(nf.debye(1e18, 1), 7.43e-6); circa(nf.ciclotrone(1) / 2 / np.pi, 27.99e9)
l = np.linspace(1e-7, 3e-6, 400001); circa(l[np.argmax(nf.planck(l, 5772))], nf.wien(5772)); l = np.geomspace(5e-8, 1e-3, 200001)
circa(np.pi * np.trapezoid(nf.planck(l, 5772), l), nf.SIGMA * 5772**4)
circa(nf.keplero(nf.UA, nf.M_SOLE) / 86400, 365.25); circa(nf.schwarzschild(nf.M_SOLE), 2953.25); circa(nf.vel_fuga(5.9722e24, 6.371e6), 11186)
circa(nf.nernst(0, 1, .1), .05916); circa(nf.arrhenius(1, 5e4, 308.15) / nf.arrhenius(1, 5e4, 298.15), 1.925, 5e-3)
circa(nf.trave_mensola(10, .1, 2e11, nf.inerzia_rettangolo(.01, .002), .002)["freccia"], 10 * .001 / (3 * 2e11 * .01 * 8e-9 / 12))
print("fisica: tutti i controlli superati")
