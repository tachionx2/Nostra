"""Formule di fisica verificate per i progetti Scienza di Nostra. Unita' SI, angoli in radianti."""
import numpy as np

# Costanti (CODATA 2018)
C = 299792458.0            # m/s
H = 6.62607015e-34         # J s
HBAR = H / (2 * np.pi)
KB = 1.380649e-23          # J/K
E = 1.602176634e-19        # C
ME = 9.1093837015e-31      # kg
MP = 1.67262192369e-27     # kg
EPS0 = 8.8541878128e-12    # F/m
MU0 = 1.25663706212e-6     # N/A^2
G = 6.67430e-11            # m^3/(kg s^2)
NA = 6.02214076e23         # 1/mol
R = NA * KB                # J/(mol K)
F = NA * E                 # C/mol
SIGMA = 2 * np.pi**5 * KB**4 / (15 * H**3 * C**2)  # W/(m^2 K^4)
M_SOLE = 1.98841e30        # kg
UA = 1.495978707e11        # m
PC = 3.0856775814913673e16 # m


# ---------- ottica ----------
def _cos_t(n1, n2, theta):
    s = n1 * np.sin(theta) / n2
    c = np.sqrt(1 - s**2 + 0j)
    # ramo fisico: l'onda trasmessa decade o avanza
    k = n2 * c
    return np.where((np.imag(k) < -1e-14) | ((np.abs(np.imag(k)) <= 1e-14) & (np.real(k) < 0)), -c, c)


def fresnel(n1, n2, theta=0.0):
    """Coefficienti di Fresnel (convenzione exp(-i w t), Im(n) >= 0 per i mezzi assorbenti)."""
    n1, n2 = np.asarray(n1, complex), np.asarray(n2, complex)
    c1, c2 = np.cos(theta) + 0j, _cos_t(n1, n2, theta)
    rs = (n1 * c1 - n2 * c2) / (n1 * c1 + n2 * c2)
    ts = 2 * n1 * c1 / (n1 * c1 + n2 * c2)
    rp = (n2 * c1 - n1 * c2) / (n2 * c1 + n1 * c2)
    tp = 2 * n1 * c1 / (n2 * c1 + n1 * c2)
    fs = np.real(n2 * c2) / np.real(n1 * c1)
    fp = np.real(n2 * np.conj(c2)) / np.real(n1 * np.conj(c1))
    return dict(rs=rs, rp=rp, ts=ts, tp=tp, Rs=np.abs(rs)**2, Rp=np.abs(rp)**2, Ts=fs * np.abs(ts)**2, Tp=fp * np.abs(tp)**2)


def multistrato(n_lista, d_lista, lam, theta=0.0, pol="s"):
    """R, T, A di una pila di strati piani (matrice di trasferimento).
    n_lista comprende i due mezzi esterni semi-infiniti; d_lista solo gli spessori interni (m)."""
    n = [complex(x) for x in n_lista]
    if len(n) != len(d_lista) + 2:
        raise ValueError("n_lista deve avere due elementi in piu' di d_lista (i mezzi esterni)")
    c = [complex(_cos_t(n[0], x, theta)) for x in n]
    q = [x * y if pol == "s" else y / x for x, y in zip(n, c)]  # ammettenze
    M = np.eye(2, dtype=complex)
    for i, d in enumerate(d_lista, 1):
        b = 2 * np.pi * n[i] * c[i] * d / lam
        M = M @ np.array([[np.cos(b), -1j * np.sin(b) / q[i]], [-1j * q[i] * np.sin(b), np.cos(b)]])
    a = M[0, 0] + M[0, 1] * q[-1]
    e = M[1, 0] + M[1, 1] * q[-1]
    den = q[0] * a + e
    r = (q[0] * a - e) / den
    t = 2 * q[0] / den
    Rr = abs(r)**2
    # per p si usa H: il flusso e' Re(cos/n)|H|^2, che coincide con Re(q)
    Tt = np.real(q[-1]) / np.real(q[0]) * abs(t)**2
    return float(Rr), float(Tt), float(1 - Rr - Tt)


def reticolo(lam, passo, m=1, theta_i=0.0, n_i=1.0, n_t=1.0):
    """Angolo dell'ordine m: n_t sin(theta_m) = n_i sin(theta_i) + m lam/passo. nan se evanescente."""
    s = (n_i * np.sin(theta_i) + m * lam / passo) / n_t
    return np.arcsin(np.where(np.abs(s) <= 1, s, np.nan))


def fase_metalente(r, f, lam, n=1.0):
    """Profilo di fase iperbolico (rad, tra 0 e 2 pi) di una metalente con focale f."""
    return np.mod(-2 * np.pi * n / lam * (np.sqrt(np.asarray(r)**2 + f**2) - f), 2 * np.pi)


def apertura_numerica(raggio, f, n=1.0):
    return n * np.sin(np.arctan(raggio / f))


def mie(raggio, n_part, n_mezzo, lam):
    """Efficienze di una sfera omogenea: Qext, Qsca, Qabs (lam nel vuoto)."""
    n_mezzo = float(np.real(n_mezzo))
    x = 2 * np.pi * n_mezzo * raggio / lam
    m = complex(n_part) / n_mezzo
    nmax = int(np.ceil(x + 4.05 * x**(1 / 3) + 2))
    mx = m * x
    nd = int(max(nmax, abs(mx)) + 16)
    D = np.zeros(nd + 1, complex)
    for i in range(nd, 0, -1):  # ricorrenza all'indietro: stabile
        D[i - 1] = i / mx - 1 / (D[i] + i / mx)
    p0, p1, c0, c1 = np.cos(x), np.sin(x), -np.sin(x), np.cos(x)
    qe = qs = 0.0
    for i in range(1, nmax + 1):
        p, c = (2 * i - 1) / x * p1 - p0, (2 * i - 1) / x * c1 - c0
        xi, xi1 = p - 1j * c, p1 - 1j * c1
        a = ((D[i] / m + i / x) * p - p1) / ((D[i] / m + i / x) * xi - xi1)
        b = ((D[i] * m + i / x) * p - p1) / ((D[i] * m + i / x) * xi - xi1)
        qe += (2 * i + 1) * np.real(a + b)
        qs += (2 * i + 1) * (abs(a)**2 + abs(b)**2)
        p0, p1, c0, c1 = p1, p, c1, c
    qe, qs = 2 * qe / x**2, 2 * qs / x**2
    return float(qe), float(qs), float(qe - qs)


def fascio_gaussiano(w0, lam, z=0.0, n=1.0):
    """Raggio w(z), raggio di curvatura, distanza di Rayleigh, divergenza (semiangolo)."""
    zr = np.pi * w0**2 * n / lam
    z = np.asarray(z, float)
    with np.errstate(divide="ignore", invalid="ignore"):
        curv = np.where(z == 0, np.inf, z * (1 + (zr / np.where(z == 0, 1, z))**2))
    return dict(w=w0 * np.sqrt(1 + (z / zr)**2), R=curv, z_rayleigh=zr, divergenza=lam / (np.pi * w0 * n))


def guida_slab(n_core, n_sub, n_clad, spessore, lam, pol="TE"):
    """Indici efficaci dei modi guidati di una guida planare a tre strati (dal fondamentale)."""
    k = 2 * np.pi / lam
    lo, hi = max(n_sub, n_clad), n_core
    if hi <= lo:
        return []
    def f(ne, m):
        kc = k * np.sqrt(np.maximum(n_core**2 - ne**2, 0))
        gs, gc = k * np.sqrt(np.maximum(ne**2 - n_sub**2, 0)), k * np.sqrt(np.maximum(ne**2 - n_clad**2, 0))
        ps, pc = (1, 1) if pol.upper() == "TE" else ((n_core / n_sub)**2, (n_core / n_clad)**2)
        return kc * spessore - np.arctan2(ps * gs, kc) - np.arctan2(pc * gc, kc) - m * np.pi
    modi, m = [], 0
    while True:
        a, b = lo, hi
        if f(a, m) <= 0:
            return modi
        for _ in range(200):  # f decresce con ne: bisezione
            c = (a + b) / 2
            if f(c, m) > 0: a = c
            else: b = c
        modi.append((a + b) / 2)
        m += 1


# ---------- plasmonica e plasmi ----------
def drude(omega, omega_p, gamma, eps_inf=1.0):
    """Permittivita' relativa di Drude (exp(-i w t): parte immaginaria positiva = perdite)."""
    return eps_inf - omega_p**2 / (omega**2 + 1j * gamma * omega)


def spp(lam, eps_m, eps_d=1.0):
    """Plasmone di superficie su interfaccia metallo/dielettrico semi-infiniti."""
    k0 = 2 * np.pi / lam
    eps_m, eps_d = np.asarray(eps_m, complex), np.asarray(eps_d, complex)
    kspp = k0 * np.sqrt(eps_m * eps_d / (eps_m + eps_d))
    kspp = np.where(np.imag(kspp) < 0, -kspp, kspp)
    kd, km = np.sqrt(kspp**2 - eps_d * k0**2 + 0j), np.sqrt(kspp**2 - eps_m * k0**2 + 0j)
    with np.errstate(divide="ignore"):
        return dict(kspp=kspp, n_eff=kspp / k0, lam_spp=2 * np.pi / np.real(kspp), lunghezza_prop=1 / (2 * np.imag(kspp)),
                    penetrazione_d=1 / np.real(kd), penetrazione_m=1 / np.real(km))


def freq_plasma(ne):
    """Pulsazione di plasma degli elettroni (rad/s), ne in m^-3."""
    return np.sqrt(ne * E**2 / (EPS0 * ME))


def debye(ne, te_eV):
    return np.sqrt(EPS0 * te_eV * E / (ne * E**2))


def ciclotrone(b, m=ME, q=E):
    return q * b / m


# ---------- termica e astrofisica ----------
def planck(lam, T):
    """Radianza spettrale B_lambda, W/(m^2 sr m)."""
    x = H * C / (np.asarray(lam) * KB * T)
    return 2 * H * C**2 / np.asarray(lam)**5 / np.expm1(x)


def wien(T):
    return 2.897771955e-3 / T


def keplero(a, massa):
    """Periodo orbitale (s)."""
    return 2 * np.pi * np.sqrt(a**3 / (G * massa))


def schwarzschild(massa):
    return 2 * G * massa / C**2


def vel_fuga(massa, raggio):
    return np.sqrt(2 * G * massa / raggio)


# ---------- chimica ----------
def arrhenius(A, Ea, T):
    """Costante di velocita'; Ea in J/mol."""
    return A * np.exp(-Ea / (R * T))


def nernst(E0, n, Q, T=298.15):
    return E0 - R * T / (n * F) * np.log(Q)


# ---------- meccanica ----------
def inerzia_rettangolo(b, h):
    return b * h**3 / 12


def trave_mensola(forza, L, modulo, I, h=None):
    """Mensola con carico in punta: freccia (m) e, dato lo spessore h, tensione massima (Pa)."""
    out = dict(freccia=forza * L**3 / (3 * modulo * I), momento=forza * L)
    if h is not None:
        out["tensione_max"] = forza * L * (h / 2) / I
    return out
