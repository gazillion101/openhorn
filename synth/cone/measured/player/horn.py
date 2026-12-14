"""Shared helpers for the player-fitting scripts: run the engine's tools on a horn file and measure what comes out.

Needs the release build of rt (cargo build --release) for `speaks` (the start check) and `replay` (offline render).
Temporary files go to a fresh temporary directory, never the working directory.
"""
import copy, json, os, re, subprocess, tempfile
import numpy as np
import soundfile as sf

HERE = os.path.dirname(os.path.abspath(__file__))
RT = os.path.normpath(os.path.join(HERE, '..', '..', '..', '..', 'rt'))
BIN = os.path.join(RT, 'target', 'release')
TMP = tempfile.mkdtemp(prefix='openhorn_')
THREADS = str(os.cpu_count() or 4)


def load(path):
    return json.load(open(path))


def save(model, path):
    json.dump(model, open(path, 'w'), indent=1)


def clone(model):
    return copy.deepcopy(model)


def _tmp_model(model, tag='m'):
    path = os.path.join(TMP, f'{tag}.json')
    json.dump(model, open(path, 'w'))
    return path


def speaks(model, note=None, tag='m'):
    """The start check. Returns (wrong starts, weighted, in ordinary playing, full text). `note`: one note only."""
    path = model if isinstance(model, str) else _tmp_model(model, tag)
    cmd = [os.path.join(BIN, 'speaks'), path, '--threads', THREADS]
    if note is not None:
        cmd += ['--notes', f'{note}-{note}']
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    wrong = int(re.search(r'wrong starts: (\d+)', out).group(1))
    weighted = float(re.search(r'weighted: -?([\d.]+)', out).group(1))
    ordinary = int(re.search(r'ordinary playing: (\d+)', out).group(1))
    return wrong, weighted, ordinary, out


def notes_checked(model):
    """The notes the start check covers (as the player fingers them)."""
    return [int(l.split()[0]) for l in speaks(model)[3].splitlines() if re.match(r'\s*\d+\s', l)]


def set_voicing(model, note, g=1.0, h=1.0, qr=1.0, lip=1.0):
    """A copy of the model with this note's embouchure replaced (all ones: the entry removed)."""
    m = clone(model)
    rest = [v for v in m['note_voicing'] if v['note'] != note]
    if (g, h, qr, lip) != (1.0, 1.0, 1.0, 1.0):
        entry = {'note': note, 'g': g, 'h': h, 'qr': qr}
        if lip != 1.0:
            entry['lip'] = lip
        rest.append(entry)
    m['note_voicing'] = sorted(rest, key=lambda v: v['note'])
    return m


def hold(model, notes_and_breaths, length=0.9, gap=0.3, tag='m'):
    """Render held notes one after another, no effects. notes_and_breaths: [(MIDI note as sounded, breath 0..127)].
    Returns (samples, sample rate, [start time of each note])."""
    path = model if isinstance(model, str) else _tmp_model(model, tag)
    chain = os.path.join(TMP, 'dry.json')
    json.dump({'enabled': False, 'gain': 1.0}, open(chain, 'w'))
    events, starts, t = [], [], 0.2
    for note, breath in notes_and_breaths:
        events += [[t, 0xB0, 2, breath], [t, 0x90, note, 100], [t + length, 0xB0, 2, 0], [t + length + 0.02, 0x80, note, 0]]
        starts.append(t)
        t += length + gap
    ev, wav = os.path.join(TMP, f'{tag}_ev.json'), os.path.join(TMP, f'{tag}.wav')
    json.dump(events, open(ev, 'w'))
    subprocess.run([os.path.join(BIN, 'replay'), path, ev, wav, '--chain', chain, '--volume', '0.5'], check=True, capture_output=True)
    x, fs = sf.read(wav)
    return (x if x.ndim == 1 else x[:, 0]), fs, starts


def spectrum(x, fs, t0, t1, bits=18):
    s = x[int(t0 * fs):int(t1 * fs)]
    mag = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << bits))
    return mag, np.fft.rfftfreq(1 << bits, 1 / fs), float(np.sqrt(np.mean(s ** 2)))


def note_hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def peak(mag, freq, lo, hi):
    band = (freq > lo) & (freq < hi)
    i = int(np.argmax(mag[band]))
    return float(freq[band][i]), float(mag[band][i])


def sounded_range(model):
    """MIDI notes as sounded, lowest to highest (palm keys included)."""
    lo = 49 + model['pitch']
    return lo, lo + 31 + max(0, len(model['holes']) - 15)
