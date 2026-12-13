import sys, json, numpy as np
from multiprocessing import Pool
import duct, alto as A
EXT=0.021
def ev(arg):
    name,wedge,cyl,tc,ext=arg
    hn=duct.Horn('soprano'); h=dict(hn.h); hn.h=h; ks=sorted(h['meas']); h['wedge']=wedge
    E=int(round(ext/A.DX)); hn.prof=[[0.0,hn.prof[0][1]-0.0304*ext]]+[[x+ext,r] for x,r in hn.prof]; hn.holes0=[(n+E,r) for n,r in hn.holes0]
    off=np.interp(range(16), ks, [1200*np.log2(h['meas'][k][0]/A.midi_f(A.FIRST[k])) for k in ks])
    try:
        b=hn.build(shut=True,cyl=cyl,neck=1.0,tclosed=tc); N,order=hn.tune(b,hn.holes0,quick=True,voicing=list(off)); pk=hn.peaks(b,N,order)
    except Exception as e: return name+' fails '+str(e)
    vol=sum(np.pi*((r0+r1)/2)**2*(x1-x0) for (x0,r0),(x1,r1) in zip(b['profile'],b['profile'][1:]) if x1<=b['mp_cells']*A.DX+1e-9)
    st=[1200*np.log2(pk[k][1]/pk[k][0]/2)-1200*np.log2(h['meas'][k][1]/h['meas'][k][0]/2) for k in ks]
    return '%-34s %.1f mm %.2f cc air %.1f C | octave err %s'%(name,b['mp_cells']*A.DX*1e3,vol*1e6,b['air_c'],' '.join('%+.0f'%v for v in st))
W0=duct.H['soprano']['wedge']
cases=[('design wedge x0.6',[(x,a*0.6) for x,a in W0],0.0103,0.005,EXT),
 ('uniform 51 mm2',[(0,51.0),(30.0,51.0)],0.014,0.005,EXT),
 ('uniform 66 mm2 (neck size)',[(0,66.0),(30.0,66.0)],0.014,0.005,EXT),
 ('cone 20 to 80 mm2',[(0,20.0),(40.0,80.0)],0.004,0.005,EXT),
 ('cone 35 to 66 mm2',[(0,35.0),(40.0,66.0)],0.004,0.005,EXT),
 ('cone 10 to 100 mm2',[(0,10.0),(40.0,100.0)],0.004,0.005,EXT),
 ('fat tip 70 to 40 mm2',[(0,70.0),(40.0,40.0)],0.004,0.005,EXT),
 ('uniform 51, neck +30',[(0,51.0),(30.0,51.0)],0.014,0.005,0.030),
 ('uniform 51, 36 mm long',[(0,51.0),(30.0,51.0)],0.006,0.005,EXT),
 ('uniform 51, 52 mm long',[(0,51.0),(30.0,51.0)],0.022,0.005,EXT),
 ('uniform 40, 52 mm long',[(0,40.0),(30.0,40.0)],0.022,0.005,EXT),
 ('design x0.6, closed hole 2.5',[(x,a*0.6) for x,a in W0],0.0103,0.0025,EXT)]
if __name__=='__main__':
    with Pool(6) as p:
        for r in p.imap(ev,cases): print(r,flush=True)
