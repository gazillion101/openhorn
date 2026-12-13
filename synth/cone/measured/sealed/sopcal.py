# Soprano calibrated in the measured state (reed removed, rigid seal): neck cone continued upward, mouthpiece length and
# slimness, closed-hole height. Against the measured octaves, with the air near a laboratory's temperature.
import sys, json, numpy as np, cma
from multiprocessing import Pool
import duct, alto as A
LO=np.array([0.0, 0.0, 0.6, 1e-3]); HI=np.array([0.030, 0.014, 1.1, 8e-3])   # neck extension m, cylinder m, wedge area scale, closed-hole height
ROOM=22.0
def setup(z):
    ext,cyl,s,tc=LO+np.clip(z,0,1)*(HI-LO); hn=duct.Horn('soprano'); h=dict(hn.h); hn.h=h
    h['wedge']=[(x,a*s) for x,a in h['wedge']]
    if ext>1e-4: hn.prof=[[0.0,hn.prof[0][1]-0.0304*ext]]+[[x+ext,r] for x,r in hn.prof]; hn.holes0=[(n+int(round(ext/A.DX)),r) for n,r in hn.holes0]
    return hn,dict(cyl=cyl,neck=1.0,tclosed=tc),(ext,cyl,s,tc)
def cost(z):
    hn,kw,p=setup(z); h=hn.h; ks=sorted(h['meas'])
    off=np.interp(range(16), ks, [1200*np.log2(h['meas'][k][0]/A.midi_f(A.FIRST[k])) for k in ks])
    try:
        b=hn.build(shut=True,**kw); N,order=hn.tune(b,hn.holes0,quick=True,voicing=list(off)); pk=hn.peaks(b,N,order)
        st=np.array([1200*np.log2(pk[k][1]/pk[k][0]/2)-1200*np.log2(h['meas'][k][1]/h['meas'][k][0]/2) for k in ks])
        rr=np.array([r for n,r in order]); real=np.array(hn.real)
        c=float(np.mean(st[:-1]**2)+0.25*st[-1]**2/len(st))+4*(b['air_c']-ROOM)**2+float(np.mean((100*np.log(rr/real))**2))*0.05
        if not np.isfinite(c): return 1e5,None
    except Exception as e: return 1e5,None
    vol=sum(np.pi*((r0+r1)/2)**2*(x1-x0) for (x0,r0),(x1,r1) in zip(b['profile'],b['profile'][1:]) if x1<=b['mp_cells']*A.DX+1e-9)
    return c,(b['air_c'],list(map(float,st)),b['mp_cells']*A.DX,vol,list(map(float,rr)))
if __name__=='__main__':
    es=cma.CMAEvolutionStrategy([0.5,0.5,0.5,0.4],0.3,dict(bounds=[0,1],popsize=12,verbose=-9,seed=5)); best=(1e9,)
    with Pool(8) as pool:
        for it in range(14):
            zs=es.ask(); R=pool.map(cost,zs); es.tell(zs,[r[0] for r in R])
            for z,r in zip(zs,R):
                if r[0]<best[0]: best=(r[0],list(map(float,z)),r[1])
            p=LO+np.clip(best[1],0,1)*(HI-LO); a,st,lm,vol,rr=best[2]
            print(f"gen {it}: cost {best[0]:.0f} | neck +{p[0]*1e3:.1f} mm, cylinder {p[1]*1e3:.1f} mm, wedge x{p[2]:.2f}, closed hole {p[3]*1e3:.1f} mm | mouthpiece {lm*1e3:.1f} mm {vol*1e6:.2f} cc, air {a:.1f} C | octave err: "+" ".join(f"{v:+.0f}" for v in st),flush=True)
    json.dump(dict(z=best[1],p=list(map(float,p)),air=a,stretch=st,mp_len=lm,mp_vol=vol,radii=rr),open(sys.argv[1],'w'))
