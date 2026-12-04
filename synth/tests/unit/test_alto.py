"""Unit tests of the Python reference engine (synth/cone): bore description, impedance, tuning, time domain, fit helpers."""
import json, os, subprocess, sys
from pathlib import Path
import numpy as np, pytest

CONE = Path(__file__).resolve().parents[2] / "cone"
sys.path.insert(0, str(CONE))
import alto as A

V14 = json.load(open(CONE / "alto_geom_v14.json"))
HOLES = [tuple(h) for h in V14["order"]]
BORE = tuple(V14["bore"])


def as_table(bore, length=1.2):
    return dict(profile=[[0.0, bore[0]], [length, bore[0] + bore[1] * length]], t_hole=bore[2])


def test_cone_as_tuple_and_as_table_agree():
    rp, rh = A.bore_arrays(BORE, 233); tp, th = A.bore_arrays(as_table(BORE), 233)
    assert len(rp) == 234 and len(rh) == 233
    assert np.allclose(rp, tp, rtol=0, atol=1e-12) and np.allclose(rh, th, rtol=0, atol=1e-12)
    assert np.allclose(A.mouthpiece(BORE), A.mouthpiece(as_table(BORE)), rtol=1e-9)


def test_profile_is_piecewise_linear_and_continues_with_its_last_slope():
    b = dict(profile=[[0.0, 6e-3], [0.2, 12e-3], [0.5, 15e-3]], t_hole=5e-3)
    assert A.radius(0.1, b) == pytest.approx(9e-3)
    assert A.radius(0.35, b) == pytest.approx(13.5e-3)
    assert A.radius(0.6, b) == pytest.approx(16e-3)
    x0, vmp, th = A.mouthpiece(b)
    assert x0 == pytest.approx(0.2) and vmp == pytest.approx(np.pi * 6e-3 ** 2 * 0.2 / 3) and th == 5e-3


def test_mouthpiece_can_be_given_explicitly():
    b = dict(profile=[[0.0, 6e-3], [0.2, 12e-3]], t_hole=5e-3, x0=0.15, vmp=9e-6)
    assert A.mouthpiece(b) == (0.15, 9e-6, 5e-3)


def test_a_tube_that_does_not_widen_needs_its_mouthpiece_given():
    with pytest.raises(ValueError):
        A.mouthpiece(dict(profile=[[0.0, 6e-3], [0.03, 6e-3], [0.2, 12e-3]], t_hole=5e-3))


def test_cylinder_resonates_as_a_quarter_wave_tube():
    r, N = 8e-3, 150; L = N * A.DX
    b = dict(profile=[[0.0, r], [1.0, r]], t_hole=5e-3, x0=1e-3, vmp=1e-9)     # no mouthpiece volume to speak of
    f = np.linspace(60, 400, 3000); z = np.abs(A.zin(f, N, [], 0, bore=b))
    f1 = f[np.argmax(z)]
    assert f1 == pytest.approx(A.C / (4 * (L + 0.61 * r)), rel=0.02)


def test_cone_with_its_tip_resonates_as_a_complete_cone():
    N = V14["N"]; x0 = BORE[0] / BORE[1]; a = BORE[0] + BORE[1] * N * A.DX
    f1 = A.peak(N, [], 0, 140.0, apex=3, bore=BORE)
    assert f1 == pytest.approx(A.C / (2 * (N * A.DX + x0 + 0.61 * a)), rel=0.03)
    f2s, _ = A.peaks2(N, [], 0, f1, apex=3, bore=BORE)
    assert abs(1200 * np.log2(f2s[1] / f2s[0] / 2)) < 40         # the octave is where a cone puts it


def test_v14_holes_put_every_first_register_note_in_tune():
    for k, m in enumerate(A.FIRST):
        f = A.peak(V14["N"], HOLES[::-1], k, A.midi_f(m), apex=3, bore=BORE)
        assert abs(1200 * np.log2(f / A.midi_f(m))) < 12, m


def test_opening_a_hole_raises_the_pitch():
    fs = [A.peak(V14["N"], HOLES[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=BORE) for k in range(16)]
    assert all(b > a for a, b in zip(fs, fs[1:]))


def test_hole_outside_the_bore_is_refused():
    with pytest.raises(ValueError):
        A.zin(np.array([200.0]), 50, [(60, 5e-3)], 1, bore=BORE)


def horn():
    return A.Alto((V14["N"], HOLES), V14["apex"], V14["hole_nl"], 0.0, BORE)


P = json.load(open(CONE / "fit_result_v14.json"))["params"]


def blow(midi, g=None, n=int(0.3 * A.FS), noise=0.0):
    h = horn(); h.layc = P["lay_c"]; h.rnoise = noise; pM = P["K"] * P["H_mf"]
    env = np.clip(np.arange(n) / (0.02 * A.FS), 0, 1) * (P["g_mf"] if g is None else g) * pM
    return h.note(midi, env, H=P["H_mf"], fr=P["fr"], qr=P["qr_mf"], pM=pM, a_lo=P["a_lo"], a_hi=0.0, wid=P["wid"], a_phys=P["a_phys"])


def test_no_breath_no_sound():
    out, pm = blow(55, g=0.0)
    assert not out.any() and not pm.any()


def test_a_blown_note_sounds_at_its_pitch():
    out, _ = blow(58); x = out[len(out) // 2:]
    X = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / A.FS)
    m = (f > 150) & (f < 400); f1 = f[m][np.argmax(X[m])]
    assert np.isfinite(out).all()
    assert abs(1200 * np.log2(f1 / A.midi_f(58))) < 50


def test_same_input_same_output_also_with_breath_noise():
    a, _ = blow(52, noise=0.036); b, _ = blow(52, noise=0.036); c, _ = blow(52)
    assert np.array_equal(a, b) and not np.array_equal(a, c)


def test_cone_as_table_plays_the_same_samples():
    a, _ = blow(55, n=4000)
    h = A.Alto((V14["N"], HOLES), V14["apex"], V14["hole_nl"], 0.0, as_table(BORE)); h.layc = P["lay_c"]; pM = P["K"] * P["H_mf"]
    env = np.clip(np.arange(4000) / (0.02 * A.FS), 0, 1) * P["g_mf"] * pM
    b, _ = h.note(55, env, H=P["H_mf"], fr=P["fr"], qr=P["qr_mf"], pM=pM, a_lo=P["a_lo"], a_hi=0.0, wid=P["wid"], a_phys=P["a_phys"])
    assert np.abs(a - b).max() <= 1e-9 * np.abs(a).max()


def test_quick_tuning_of_a_two_taper_tube_lands_on_the_notes():
    b = dict(profile=[[0.0, 6.2e-3], [0.19, 12.25e-3], [0.95, 33.5e-3]], t_hole=10e-3)
    N, order = A.tune(ratio=0.5, apex=3, bmin=0.4, bmax=0.65, bore=b, quick=True, passes=2, align=False)
    nodes = [n for n, _ in order]
    assert len(order) == 15 and all(x > y for x, y in zip(nodes, nodes[1:])) and 0 < nodes[-1] and nodes[0] < N
    for k in (0, 5, 10, 15):
        f = A.peak(N, order[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=b)
        assert abs(1200 * np.log2(f / A.midi_f(A.FIRST[k]))) < 25, k


def test_model_builder_writes_the_radius_tables(tmp_path):
    g = dict(N=40, order=[[38 - 2 * i, 4e-3] for i in range(15)], apex=3, hole_nl=0.5, bore=as_table(BORE))
    (tmp_path / "g.json").write_text(json.dumps(g)); (tmp_path / "f.json").write_text(json.dumps(dict(params=P, loss=0.0)))
    subprocess.run([sys.executable, str(CONE / "build_model.py"), str(tmp_path / "g.json"), str(tmp_path / "f.json"), str(tmp_path / "m.json")], check=True, capture_output=True, cwd=CONE)
    m = json.loads((tmp_path / "m.json").read_text())
    assert len(m["bore"]["rp"]) == 41 and len(m["bore"]["rh"]) == 40 and m["bore"]["t_hole"] == BORE[2]
    assert m["params"]["k_reed"] == P["K"] and m["out_lp_hz"] == P["out_lp_hz"] and len(m["holes"]) == 15


def test_twenty_degrees_is_the_old_air_exactly_and_warm_air_is_faster():
    assert A.air(BORE) == (A.C, A.RHO) and A.air(as_table(BORE)) == (A.C, A.RHO)
    c, rho = A.air(dict(as_table(BORE), air_c=27.0))
    assert c == pytest.approx(347.07, abs=0.02) and rho == pytest.approx(1.172, abs=0.001)


def test_warm_air_raises_every_resonance_by_the_speed_of_sound():
    cold = as_table(BORE); warm = dict(cold, air_c=27.0)
    for k in (0, 8, 15):
        fc = A.peak(V14["N"], HOLES[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=cold)
        fw = A.peak(V14["N"], HOLES[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=warm)
        assert 1200 * np.log2(fw / fc) == pytest.approx(1200 * np.log2(347.07 / 343.0), abs=3.0), k


def test_a_shorter_bell_end_correction_raises_the_lowest_note():
    plain = as_table(BORE); assert A.end_corr(plain) == 0.61 and A.end_corr(BORE) == 0.61
    f1 = A.peak(V14["N"], HOLES[::-1], 0, A.midi_f(49), apex=3, bore=plain)
    f2 = A.peak(V14["N"], HOLES[::-1], 0, A.midi_f(49), apex=3, bore=dict(plain, end_corr=0.2))
    a = BORE[0] + BORE[1] * V14["N"] * A.DX                       # the tube is shorter by 0.41 end radii
    assert 1200 * np.log2(f2 / f1) == pytest.approx(1200 * np.log2(1 + 0.41 * a / (V14["N"] * A.DX + BORE[0] / BORE[1] + 0.61 * a)), abs=4.0)


def test_a_bend_widens_the_cells_but_not_the_nodes_and_raises_the_low_notes_only():
    straight = as_table(BORE); bent = dict(straight, bends=[[0.64, 0.81, 0.054]])
    rp0, rh0 = A.bore_arrays(straight, 233); rp1, rh1 = A.bore_arrays(bent, 233)
    xh = (np.arange(233) + 0.5) * A.DX; inside = (xh >= 0.64) & (xh <= 0.81)
    assert np.array_equal(rp0, rp1) and np.array_equal(rh0[~inside], rh1[~inside]) and (rh1[inside] > rh0[inside]).all()
    B = 0.5; assert B ** 2 / (2 * (1 - np.sqrt(1 - B ** 2))) == pytest.approx(0.933, abs=0.001)      # Nederveen's factor at r / R = 0.5
    up = lambda k: 1200 * np.log2(A.peak(V14["N"], HOLES[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=bent) / A.peak(V14["N"], HOLES[::-1], k, A.midi_f(A.FIRST[k]), apex=3, bore=straight))
    assert 3 < up(0) < 25 and abs(up(12)) < 2


def test_listening_square_on_has_no_delays_and_from_the_bell_end_the_bell_arrives_first():
    cone = {"profile": [[0.0, A.R0], [1.0, A.R0 + A.TAN]]}
    assert A.listen_delays(cone, [100, 200], 250) is None
    assert A.listen_delays(dict(cone, listen=90.0), [100, 200], 250) is None
    d = A.listen_delays(dict(cone, listen=0.0), [100, 200], 250)          # listener beyond the bell
    assert d[-1] == 0.0 and d[1] > 0 and d[0] > d[1]
    assert abs(d[0] - 150 * A.DX / A.C / A.DT) < 1e-9                       # 150 cells further away
    b = A.listen_delays(dict(cone, listen=180.0), [100, 200], 250)        # listener behind the mouthpiece
    assert b[0] < b[1] < b[2] and abs(b[2] - 250 * A.DX / A.C / A.DT) < 1e-9
