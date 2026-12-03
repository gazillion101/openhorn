"""Instrumented alto mouthpiece: parametric model for visualisation (CadQuery). Not a manufacturing model:
the dimensions are typical values, not measured from a real mouthpiece.
Axes (mm): x along the axis from the tip (0) to the shank end; z up (beak on top, reed below); y across.
Run: python mouthpiece.py [out_dir]   -> one STL per part, mouthpiece.step, anchors.json (label points)."""
import json, math, os, sys
import cadquery as cq
from cadquery import Vector as V

L = 95.0                      # overall length
R_BODY, R_SHANK = 12.2, 13.0  # outer radius at the beak end and at the shank end
R_BORE, BORE_FROM = 7.9, 46.0 # neck bore
TABLE_Z = -8.5                # the flat the reed lies on
TIP_OPEN, FACING = 1.8, 20.0  # tip opening and facing length
TIP_RAIL = 1.0
BEAK_END = 44.0
WINDOW_END = 32.0
CH_W = 12.5                   # chamber / window width
TIP_W = 15.6
LIG = (40.0, 60.0)            # ligature from..to
LIG_C, LIG_RI, LIG_RO = -1.0, 14.2, 15.0
CUT_Y = 3.0                   # cutaway plane (through the first fibre)

FIB_X, FIB_Y = 15.0, (3.0, 4.6)   # fibre holes
FILM_X, FILM_Y = 11.0, -2.5       # bite film pad centre
PORT_X = 70.0                     # small hole under the piezo film patch (fast pressure)
TAP_X = PORT_X                    # slow-sensor tap into the bore, same cross-section as the piezo hole
RF_X = 37.5                       # range finder board


def facing_z(x):
    return TABLE_Z + (TIP_OPEN * ((FACING - x) / FACING) ** 2 if x < FACING else 0.0)


def top_z(x):
    z0 = facing_z(0) + TIP_RAIL
    t = max(0.0, min(x / BEAK_END, 1.0))
    return z0 + (R_BODY - z0) * t ** 0.9


def roof_z(x):
    wall = TIP_RAIL + (2.4 - TIP_RAIL) * min(x / 20.0, 1.0)
    return min(top_z(x) - wall, 7.0)


def half_w(x):
    return TIP_W / 2 + (14.0 - TIP_W / 2) * min(x / 40.0, 1.0)


def xs(a, b, n=40):
    return [a + (b - a) * i / n for i in range(n + 1)]


def xz(points, half):
    return cq.Workplane("XZ").polyline(points).close().extrude(half, both=True)


def plan():
    hw = TIP_W / 2
    arc = [(2.5 * (1 - math.cos(a)), hw * math.sin(a)) for a in [math.pi / 2 * i / 12 for i in range(13)]]
    pts = arc + [(40, 14), (L + 1, 14), (L + 1, -14), (40, -14)] + [(x, -y) for x, y in reversed(arc[1:])]
    return cq.Workplane("XY").polyline(pts).close().extrude(30, both=True)


def body():
    b = cq.Workplane("XY").polyline([(0, 0), (0, R_BODY), (30, R_BODY), (L, R_SHANK), (L, 0)]).close() \
        .revolve(360, (0, 0, 0), (1, 0, 0))
    under = [(x, facing_z(x)) for x in xs(0, 70)] + [(70, -30), (-1, -30), (-1, facing_z(0))]
    over = [(x, top_z(x)) for x in xs(0, BEAK_END)] + [(BEAK_END, 30), (-1, 30), (-1, top_z(0))]
    b = b.cut(xz(under, 20)).cut(xz(over, 20)).intersect(plan())
    floor = TABLE_Z + 2.2
    cav = [(x, roof_z(x)) for x in xs(1.2, BORE_FROM + 2)] + [(BORE_FROM + 2, floor), (WINDOW_END, floor),
                                                              (WINDOW_END, -30), (1.2, -30)]
    b = b.cut(xz(cav, CH_W / 2))
    b = b.cut(cq.Workplane("YZ").workplane(offset=BORE_FROM).circle(R_BORE).extrude(L + 1 - BORE_FROM))
    for y in FIB_Y:                                                     # fibre holes
        b = b.cut(rod((FIB_X, y, roof_z(FIB_X) - 1), (FIB_X, y, top_z(FIB_X) + 1), 0.55))
    b = b.cut(rod((PORT_X, CUT_Y, 0), (PORT_X, CUT_Y, 20), 1.2))        # hole under the piezo patch (on the cutaway plane)
    b = b.cut(rod((TAP_X, 0, 0), (TAP_X, -20, 20), 1.1))                # slow-sensor tap
    return b


def reed():
    def th(x):
        return 0.12 + (2.8 - 0.12) * min(x / 33.0, 1.0) ** 1.2
    top = TABLE_Z - 0.02
    pts = [(x, top) for x in (0.4, 66.0)] + [(x, top - th(x)) for x in reversed(xs(0.4, 66.0))]
    return xz(pts, 7.6).intersect(plan())


def ligature():
    ring = cq.Workplane("YZ").workplane(offset=LIG[0]).center(0, LIG_C).circle(LIG_RO).circle(LIG_RI) \
        .extrude(LIG[1] - LIG[0])
    for x in (45.0, 55.0):
        ring = ring.union(rod((x, -9, -17.5), (x, 9, -17.5), 1.6)).union(rod((x, 9, -17.5), (x, 13, -17.5), 3.0))
    return ring


def rod(p1, p2, r):
    a, b = V(*p1), V(*p2)
    return cq.Workplane("XY").add(cq.Solid.makeCylinder(r, (b - a).Length, a, b - a))


def path(points, r):
    w = None
    for i in range(len(points) - 1):
        s = rod(points[i], points[i + 1], r)
        w = s if w is None else w.union(s)
        w = w.union(cq.Workplane("XY").add(cq.Solid.makeSphere(r, V(*points[i + 1]))))
    return w


def fibre_paths():
    out = []
    for i, y in enumerate(FIB_Y):
        d = 2.4 * i                                                     # the two fibres run side by side
        bare = [(FIB_X, y, roof_z(FIB_X)), (FIB_X, y, top_z(FIB_X) + 0.5), (22.0, 6.0 + 0.6 * d, top_z(22) + 0.6)]
        jacket = [bare[-1], (32.0, 10.2 + 0.5 * d, 7.9 - 0.5 * d), (41.0, 11.0 + 0.7 * d, 10.0 - 0.7 * d),
                  (60.0, 11.0 + 0.7 * d, 10.0 - 0.7 * d), (118.0, 20.0 + d, 16.0)]
        out.append((bare, jacket))
    return out


def parts():
    p = {"body": body(), "reed": reed(), "ligature": ligature()}
    fb = fj = None
    for bare, jacket in fibre_paths():
        b, j = path(bare, 0.5), path(jacket, 1.1)
        fb = b if fb is None else fb.union(b)
        fj = j if fj is None else fj.union(j)
    p["fibre_bare"], p["fibre_jacket"] = fb, fj
    # mouth pressure: a thin stiff tube fixed to the side of the beak (as research rigs do), soft tube from the ligature on
    p["tube_steel"] = path([(3, -9.4, -6.0), (20, -12.0, -3.5), (34, -13.1, -2.5)], 1.05)
    p["tube"] = path([(30, -12.6, -2.7), (36, -14.4, -2.0), (41, -17.0, -2.0), (60, -17.0, -2.0),
                      (118, -26.0, 4.0)], 2.0)
    z0 = top_z(RF_X) - 0.5
    p["rf_board"] = cq.Workplane("XY").box(1.6, 17.0, 16.0).translate((RF_X + 0.8, 0, z0 + 8.0))
    p["rf_chip"] = cq.Workplane("XY").box(1.0, 4.8, 2.8).translate((RF_X - 0.5, 0, z0 + 10.5))
    p["rf_beam"] = rod((RF_X - 1.0, 0, z0 + 10.5), (19.0, 0, 15.0), 0.35)
    s = (top_z(FILM_X + 0.5) - top_z(FILM_X - 0.5))
    n = V(-s, 0, 1).normalized()
    c = V(FILM_X, FILM_Y, top_z(FILM_X))
    pad = cq.Workplane("XY").add(cq.Solid.makeCylinder(3.8, 0.35, c, n))
    tail = cq.Workplane("XZ").polyline([(x, top_z(x) + 0.02) for x in xs(FILM_X + 2, 35, 20)] +
                                       [(x, top_z(x) + 0.3) for x in reversed(xs(FILM_X + 2, 35, 20))]).close() \
        .extrude(5.0)
    p["film"] = pad.union(tail)
    rb = R_BODY + (R_SHANK - R_BODY) * (PORT_X - 30) / (L - 30)

    def patch(x0, x1):                                                  # piezo film strip wrapped on the body
        ring = cq.Workplane("YZ").workplane(offset=x0).circle(rb + 0.5).circle(rb + 0.1).extrude(x1 - x0)
        return ring.intersect(cq.Workplane("XY").box(x1 - x0 + 2, 13.0, 30.0).translate(((x0 + x1) / 2, 0, 15.0)))
    p["port"] = patch(PORT_X - 6, PORT_X + 6).union(patch(PORT_X + 8, PORT_X + 20))   # over the hole + reference
    # slow pressure tap into the bore: rigid stub through the wall, soft tube joining the bundle
    k = 0.7071
    p["tap"] = rod((TAP_X, -k * (R_BORE - 0.3), k * (R_BORE - 0.3)), (TAP_X, -k * (rb + 4.0), k * (rb + 4.0)), 1.05)
    p["tap_tube"] = path([(TAP_X, -k * (rb + 3.0), k * (rb + 3.0)), (TAP_X + 8, -k * (rb + 6.5), k * (rb + 5.0)),
                          (118.0, -27.0, 9.0)], 2.0)
    half = cq.Workplane("XY").box(300, 100, 100).translate((40, CUT_Y - 50, 0))   # keeps y < CUT_Y
    for k in ("body", "ligature", "reed"):
        p[k + "_cut"] = p[k].intersect(half)
    xhalf = cq.Workplane("XY").box(300, 100, 100).translate((PORT_X + 150, 0, 0))  # keeps x > PORT_X
    for k in ("body", "port"):
        p[k + "_xcut"] = p[k].intersect(xhalf)
    return p


def anchors():
    z0 = top_z(RF_X) - 0.5
    return {
        "tube": (14.0, -12.2, -4.0), "tube_end": (3.0, -10.3, -6.0),
        "port": (PORT_X, 0.0, 13.5), "tap": (TAP_X + 6, -13.5, 12.5),
        "sec_hole": (PORT_X, CUT_Y, 10.3), "sec_film": (PORT_X, -3.5, 12.6), "sec_tap": (PORT_X, -8.0, 8.0),
        "sec_bore": (PORT_X, 0.0, 0.0), "sec_wall": (PORT_X, 9.0, -5.0), "sec_tube": (PORT_X + 8, -13.6, 12.6),
        "hole": (PORT_X, CUT_Y, 10.3),
        "rangefinder": (RF_X, 0.0, z0 + 15.0),
        "fibres": (26.0, 8.0, 8.0), "fibre_ends": (FIB_X, FIB_Y[0], roof_z(FIB_X)),
        "film": (FILM_X, FILM_Y, top_z(FILM_X) + 0.4),
        "reed": (50.0, 0.0, TABLE_Z - 2.8), "reed_tip": (4.0, 2.0, TABLE_Z - 0.2),
        "ligature": (50.0, -6.0, 13.0),
        "chamber": (30.0, CUT_Y, 0.0), "bore": (70.0, CUT_Y, 0.0), "tip": (0.0, 0.0, facing_z(0) + 0.5),
    }


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "out")
    os.makedirs(out, exist_ok=True)
    ps = parts()
    asm = cq.Assembly()
    for name, w in ps.items():
        cq.exporters.export(w, os.path.join(out, name + ".stl"), tolerance=0.02, angularTolerance=0.15)
        if not name.endswith("cut"):
            asm.add(w, name=name)
    asm.save(os.path.join(out, "mouthpiece.step"))
    json.dump(anchors(), open(os.path.join(out, "anchors.json"), "w"), indent=1)
    print("wrote", len(ps), "parts to", out)
