"""Scan of reed_bar.solve over stiffness, taper and facing curve; run from synth/cone.
Areas here are 0.69 x (front + sides); the measured tenor reeds (rest about 23 mm2) wanted a factor near 0.35."""
import numpy as np
import reed_bar as beam
ps=np.arange(0,14.01,0.5)
def curve(F,**kw):
    return np.array([sum(beam.solve(p*1e3,F,**kw)[1:])*0.69e6 for p in ps])
for kw in (dict(E=0.6e9),dict(E=0.3e9),dict(E=0.2e9),dict(E=1.0e9,pw=1.4),dict(E=1.6e9,pw=1.8),dict(E=0.6e9,fexp=1.6),dict(E=0.6e9,fexp=2.5)):
    print(kw)
    for F in (0,1.0,2.0):
        c=curve(F,**kw); closed=ps[np.argmax(c<0.3)] if (c<0.3).any() else None
        sl=(c[0]-c[4])/20
        print('  lip %.1f N: rest %.1f mm2, slope at rest %.2f mm2/hPa, closes at %s kPa; '%(F,c[0],sl,closed),' '.join('%.0f'%v for v in c[::2]))
