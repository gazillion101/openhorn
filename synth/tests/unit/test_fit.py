"""Unit tests of the fit's helpers (synth/cone/fit.py, targets2.py)."""
import os, sys
from pathlib import Path
import numpy as np, pytest

CONE = Path(__file__).resolve().parents[2] / "cone"
sys.path.insert(0, str(CONE))
for k, v in dict(OPENHORN_MONO="1", OPENHORN_KREED="1", OPENHORN_WIDE="1", OPENHORN_LAYC="1", OPENHORN_PHYS="1", OPENHORN_KMIN="5e6", OPENHORN_KMAX="1.3e7").items(): os.environ[k] = v
import fit as F, alto as A, targets2 as T2


def test_decode_keeps_every_parameter_inside_its_bounds():
    rng = np.random.default_rng(0)
    for z in list(rng.uniform(-0.5, 1.5, (50, len(F.P)))) + [np.zeros(len(F.P)), np.ones(len(F.P))]:
        p = F.decode(z)
        for n, lo, hi, _ in F.P:
            if n in p: assert lo * (1 - 1e-9) <= p[n] <= hi * (1 + 1e-9), n


def test_breath_is_monotonic_and_physical_bounds_hold():
    rng = np.random.default_rng(1)
    for z in rng.uniform(0, 1, (50, len(F.P))):
        p = F.decode(z)
        assert p["g_pp"] <= p["g_mf"] <= p["g_ff"]
        assert 1500 <= p["fr"] <= 3000 and p["a_phys"] >= 1.0 and p["out_lp_hz"] >= 1500 and 5e6 <= p["K"] <= 1.3e7


def test_rise_time_of_a_known_ramp():
    fs = A.FS; t = np.arange(int(0.6 * fs)) / fs
    x = np.clip((t - 0.05) / 0.05, 0, 1) * np.sin(2 * np.pi * 220 * t)       # linear rise over 50 ms: 10 -> 90 % takes 40 ms
    assert F.rise_ms(x, fs) == pytest.approx(40, abs=5)
    assert F.rise_ms(np.sin(2 * np.pi * 220 * t), fs) <= 5


def test_clean_tone_measure_tells_a_tone_from_noise():
    fs = A.FS; t = np.arange(int(0.28 * fs)) / fs; rng = np.random.default_rng(2)
    tone = sum(np.sin(2 * np.pi * 220 * k * t) / k for k in range(1, 8))
    assert F.clean_db(tone, fs, 220.0) > 30       # the measure's own ceiling on 0.28 s is about 34 dB
    assert F.clean_db(tone + 0.3 * rng.standard_normal(len(t)), fs, 220.0) < 25


def test_wide_spectrum_of_a_synthetic_tone():
    fs = 48000; t = np.arange(int(0.4 * fs)) / fs
    x = sum(10 ** (-6 * (k - 1) / 20) * np.sin(2 * np.pi * 220 * k * t) for k in range(1, 11))   # -6 dB per harmonic
    f0, H, bands, hnr = T2.wide(x, fs, 220.0)
    assert f0 == pytest.approx(220.0, rel=0.003)
    assert np.allclose(np.array(H[:10]), -6.0 * np.arange(10), atol=1.0)
    assert hnr > 30


def test_output_filter_is_a_one_pole_low_pass():
    fs = A.FS; t = np.arange(fs // 2) / fs; a = 1.0 - np.exp(-2 * np.pi * 1500 / fs)
    g = lambda f: np.std(F._lp(np.sin(2 * np.pi * f * t), a)[fs // 4:]) / np.std(np.sin(2 * np.pi * f * t)[fs // 4:])
    assert g(100) == pytest.approx(1.0, abs=0.02) and g(1500) == pytest.approx(2 ** -0.5, abs=0.03) and g(6000) < 0.3
