#!/usr/bin/env python3
"""Limpia las tiras de animación de Crock hechas con Meshy (docs/MESHY.md).

Lee assets/src/crock/<animación>.png (o .webp), una fila de frames por imagen,
y escribe en target/tiras/ una tira por animación con celdas de CELL x CELL a
la resolución del juego, más vista.png para revisarlas. No toca assets/gfx.

    python3 tools/import_tiras.py [animación ...] [--escala=N] [--out=DIR]

Pasos: quita el fondo (todo lo que se alcanza desde fuera sin cruzar el
contorno oscuro), separa los frames, estima la escala, reduce, rehace el contorno de 1 px, alinea los frames y
ajusta todas las animaciones a una paleta común.

Necesita Pillow y numpy.
"""

import os
import sys

import numpy as np
from PIL import Image

CELL = 64  # con 56 (la celda de crock.png) no cabe la porra extendida
COLORS = 24
OUTLINE = (0x0B, 0x09, 0x14)
AREA = 870  # área de la silueta de Crock (porra incluida), en px de arte

# animación: (frames admitidos, ancla horizontal, ¿pies en un suelo común?)
# Ancla "pies": centro de los pies. "cuerpo": mediana de la silueta.
ANIMS = {
    "idle": ((8, 12), "pies", True),
    "run": ((8, 12), "cuerpo", True),
    "jump": ((4, 8), "cuerpo", False),
    "fall": ((4, 8), "cuerpo", False),
    "land": ((4, 8), "pies", True),
    "hang": ((4, 8), "cuerpo", False),
    "death": ((8, 12), "cuerpo", True),
    "strike_side": ((8, 10), "pies", True),
    "strike_up": ((8, 10), "pies", True),
    "strike_down": ((8, 10), "cuerpo", False),
    "strike_diag_up": ((8, 10), "pies", True),
    "strike_diag_down": ((8, 10), "cuerpo", False),
}


def flood(open_, seeds):
    """Máscara de lo alcanzable (4 vecinos) desde `seeds` por `open_`."""
    h, w = open_.shape
    W = w + 2  # marco cerrado, para no comprobar límites
    free = np.zeros((h + 2, W), np.uint8)
    free[1:-1, 1:-1] = open_
    free = bytearray(free.tobytes())
    seen = bytearray(len(free))
    stack = []
    for y, x in seeds:
        i = (y + 1) * W + x + 1
        if free[i]:
            free[i], seen[i] = 0, 1
            stack.append(i)
    while stack:
        i = stack.pop()
        for j in (i - 1, i + 1, i - W, i + W):
            if free[j]:
                free[j], seen[j] = 0, 1
                stack.append(j)
    return np.frombuffer(bytes(seen), np.uint8).reshape(h + 2, W)[1:-1, 1:-1] > 0


def grow(m):
    """Dilata la máscara 1 px (4 vecinos)."""
    p = np.pad(m, 1)
    return m | p[:-2, 1:-1] | p[2:, 1:-1] | p[1:-1, :-2] | p[1:-1, 2:]


def figures(im):
    """Devuelve [(caja, rgb, máscara)] de cada figura, de izquierda a derecha."""
    a = np.array(im.convert("RGBA"))
    rgb, alpha = a[..., :3], a[..., 3]
    # Un borde transparente alrededor garantiza que el fondo sea alcanzable.
    rgb = np.pad(rgb, ((1, 1), (1, 1), (0, 0)))
    alpha = np.pad(alpha, 1)
    # Se engrosa el contorno 1 px mientras se inunda (la compresión le abre
    # poros) y luego se le devuelve ese píxel al fondo.
    wall = (rgb.max(2) < 80) & (alpha >= 128)
    solid = wall | ~grow(flood(~grow(wall), [(0, 0)]))
    figs = []
    rest = solid.copy()
    while rest.any():
        y, x = np.unravel_index(rest.argmax(), rest.shape)
        comp = flood(rest, [(y, x)])
        rest &= ~comp
        if comp.sum() < 50:
            continue
        ys, xs = np.where(comp)
        y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
        figs.append(((x0, y0, x1, y1), rgb[y0:y1, x0:x1], comp[y0:y1, x0:x1]))
    if not figs:
        return []
    big = max(f[2].sum() for f in figs)
    return sorted((f for f in figs if f[2].sum() > big * 0.3), key=lambda f: f[0][0])


def find_scale(figs):
    """Píxeles de imagen por píxel de arte. Las imágenes de Meshy no tienen una
    rejilla exacta que medir; se usa el área de la silueta, que apenas cambia
    con la pose (un 6 % entre los frames de strike_side)."""
    return float(np.sqrt(np.median([f[2].sum() for f in figs]) / AREA))


def reduce(fig, pitch):
    """Reduce la figura a px de arte, con los pies al ras de la última fila."""
    _, rgb, mask = fig
    h, w = mask.shape
    ycut = h - np.arange(np.ceil(h / pitch), -1, -1) * pitch
    xcut = np.arange(np.ceil(w / pitch) + 1) * pitch
    out = np.zeros((len(ycut) - 1, len(xcut) - 1, 4), np.uint8)
    for j in range(out.shape[0]):
        ya, yb = (max(0, round(v)) for v in ycut[j : j + 2])
        for i in range(out.shape[1]):
            xa, xb = (max(0, round(v)) for v in xcut[i : i + 2])
            m = mask[ya:yb, xa:xb]
            if m.sum() * 2 < pitch * pitch:
                continue
            px = rgb[ya:yb, xa:xb][m]
            out[j, i] = (*np.median(px, axis=0).astype(np.uint8), 255)
    # Contorno: todo píxel que toca el exterior.
    op = np.pad(out[..., 3] > 0, 1)
    inner = op[:-2, 1:-1] & op[2:, 1:-1] & op[1:-1, :-2] & op[1:-1, 2:]
    out[(out[..., 3] > 0) & ~inner] = (*OUTLINE, 255)
    ys, xs = np.where(out[..., 3] > 0)
    return out[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]


def anchor(art, kind):
    op = art[..., 3] > 0
    if kind == "pies":
        xs = np.where(op[-3:].any(0))[0]
        return int(xs.min() + xs.max() + 1) // 2
    return int(np.median(np.where(op)[1]))


def load(name, path, scale):
    """Frames de una animación como celdas RGBA, y los avisos."""
    (lo, hi), kind, ground = ANIMS[name]
    figs = figures(Image.open(path))
    if not figs:
        sys.exit(f"{name}: no se encuentra ninguna figura con contorno oscuro")
    warn = []
    pitch = scale or find_scale(figs)
    if not lo <= len(figs) <= hi:
        warn.append(f"{len(figs)} frames, se esperaban {lo}-{hi} (¿se tocan o falta contorno?)")
    base = max(f[0][3] for f in figs)
    cells, heights = [], []
    for n, f in enumerate(figs, 1):
        art = reduce(f, pitch)
        h, w = art.shape[:2]
        lift = round((base - f[0][3]) / pitch) if ground else 0
        x, y = CELL // 2 - anchor(art, kind), CELL - h - lift
        if x < 0 or y < 0 or x + w > CELL:
            warn.append(f"el frame {n} ({w}x{h}) se sale de la celda y se recorta")
        cell = Image.new("RGBA", (CELL, CELL))
        cell.paste(Image.fromarray(art), (x, y))
        cells.append(cell)
        heights.append(h)
    print(f"{name}: {len(cells)} frames, escala {pitch:.2f}, alto {min(heights)}-{max(heights)} px")
    for w in warn:
        print(f"  aviso: {w}")
    return cells


def common_palette(strips):
    """Ajusta todas las tiras a COLORS colores, contorno incluido."""
    arrs = {n: np.array(s) for n, s in strips.items()}
    fill = {n: (a[..., 3] > 0) & (a[..., :3] != OUTLINE).any(2) for n, a in arrs.items()}
    px = np.concatenate([arrs[n][fill[n]][:, :3] for n in arrs])
    q = Image.fromarray(px[None]).quantize(COLORS - 1, Image.Quantize.MEDIANCUT, kmeans=8)
    px = np.array(q.convert("RGB"))[0]
    k = 0
    for n, a in arrs.items():
        c = int(fill[n].sum())
        a[fill[n], :3] = px[k : k + c]
        k += c
    return {n: Image.fromarray(a) for n, a in arrs.items()}


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    opts = dict(a[2:].partition("=")[::2] for a in sys.argv[1:] if a.startswith("--"))
    wanted = [a for a in sys.argv[1:] if not a.startswith("--")]
    if set(opts) - {"escala", "out"} or set(wanted) - set(ANIMS):
        sys.exit(__doc__ + "\nAnimaciones: " + ", ".join(ANIMS))
    out = opts.get("out") or os.path.join(root, "target/tiras")
    scale = float(opts.get("escala") or 0)
    src = os.path.join(root, "assets/src/crock")
    strips, missing = {}, []
    for name in wanted or ANIMS:
        paths = [os.path.join(src, name + e) for e in (".png", ".webp")]
        path = next((p for p in paths if os.path.exists(p)), None)
        if not path:
            missing.append(name)
            continue
        cells = load(name, path, scale)
        strip = Image.new("RGBA", (CELL * len(cells), CELL))
        for i, c in enumerate(cells):
            strip.paste(c, (i * CELL, 0))
        strips[name] = strip
    if missing:
        print("faltan: " + ", ".join(missing))
    if not strips:
        sys.exit(f"no hay tiras en {src}")
    strips = common_palette(strips)
    os.makedirs(out, exist_ok=True)
    view = Image.new("RGBA", (max(s.width for s in strips.values()), CELL * len(strips)), (60, 52, 70, 255))
    for i, (name, s) in enumerate(strips.items()):
        s.save(os.path.join(out, name + ".png"))
        view.alpha_composite(s, (0, i * CELL))
    view.resize((view.width * 3, view.height * 3), Image.Resampling.NEAREST).save(os.path.join(out, "vista.png"))
    print(f"escrito en {out}")


if __name__ == "__main__":
    main()
