"""Fit a tenor vent to the UNSW measurement. usage: ventfit.py MODEL WHICH(0|1) [phys|free]"""
import numpy as np, subprocess, sys, json, os, tempfile, itertools, math
from concurrent.futures import ThreadPoolExecutor
model=sys.argv[1]; which=int(sys.argv[2]); mode=sys.argv[3] if len(sys.argv)>3 else 'phys'
d=np.load('data/unsw_tenor/impedance.npz',allow_pickle=True); F=d['f']; Z=d['Z']; names=list(d['names'])
LOW=['D4','Dx4','E4','F4','Fx4norm','G4','Gx4','A4','Ax4bis','B4','C5norm','Cx5']; UP=['D5','Dx5','E5','F5','Fx5','G5','Gx5','A5','Ax5bis','B5','C6','Cx6']
idx=range(0,7) if which==0 else range(7,12)
def pk(f,a,lo,hi):
    c=[(f[i],a[i]) for i in range(2,len(a)-2) if a[i]==max(a[i-2:i+3]) and lo<f[i]<hi]
    if not c: return (float('nan'),float('nan'))
    i=max(c,key=lambda p:p[1]); return i
def feats(f,a0,a1,f0):
    u1=pk(f,a0,f0*.85,f0*1.2); u2=pk(f,a0,f0*1.8,f0*2.3); v1=pk(f,a1,f0*.9,f0*1.6); v2=pk(f,a1,f0*1.8,f0*2.3)
    return 1200*np.log2(v1[0]/u1[0]), v1[1]/u1[1], 1200*np.log2(v2[0]/u2[0]), v2[1]/u2[1]
def interp(f,a):   # parabolic refinement is skipped; the measured grid is 1.35 Hz
    return f,a
M={k:feats(F,np.abs(Z[:,names.index(LOW[k])]),np.abs(Z[:,names.index(UP[k])]),440*2**((48+k-69)/12)) for k in idx}
base=json.load(open(model)); base['vents'][1]['note']=base['vents'][0]['note']+7
tmp=tempfile.mkdtemp()
def zin(mp,n):
    out=subprocess.run(['rt/target/release/zin_engine',mp,f'note={n}'],capture_output=True,text=True).stdout
    r=np.array([[float(x) for x in l.split(',')] for l in out.splitlines() if l[:1].isdigit()]); return r[:,0],np.hypot(r[:,1],r[:,2])
with ThreadPoolExecutor(6) as ex: U=dict(zip(idx,ex.map(lambda k: zin(model,48+k),idx)))
NU=1.5e-5
def cost(node,r,ln,loss=None,show=False):
    m=json.loads(json.dumps(base)); fm=np.mean([440*2**((48+k-69)/12) for k in idx])
    v=m['vents'][which]; v.update(node=node,radius=r,len=ln,loss=(math.sqrt(4*math.pi*fm*NU)/r if loss is None else loss))
    mp=os.path.join(tmp,f"m{node}_{r:.5f}_{ln:.5f}_{v['loss']:.1f}.json"); json.dump(m,open(mp,'w'))
    with ThreadPoolExecutor(6) as ex: V=dict(zip(idx,ex.map(lambda k: zin(mp,60+k),idx)))
    c=0
    for k in idx:
        f0=440*2**((48+k-69)/12); o=feats(U[k][0],U[k][1],V[k][1],f0); t=M[k]
        c+=((o[0]-t[0])/20)**2+(math.log(o[1]/t[1])/0.15)**2+((o[2]-t[2])/10)**2
        if show: print(f"  {UP[k]:7s} df1 {t[0]:+5.0f} / {o[0]:+5.0f} c   Z1 ratio {t[1]:.2f} / {o[1]:.2f}   df2 {t[2]:+4.0f} / {o[2]:+4.0f} c   Z2 ratio {t[3]:.2f} / {o[3]:.2f}   (measured / ours)")
    return c if c==c else 1e9, v['loss']
v0=base['vents'][which]; best=(v0['node'],v0['radius'],v0.get('len') or (base['bore']['t_hole']+1.4*v0['radius']),None)
print("start",best); c0=cost(*best[:3],loss=v0.get('loss',5.0),show=True); print("as is: cost %.1f"%c0[0])
bc=cost(*best)[0]
for rnd in range(4):
    for dim,steps in ((0,(-8,-4,-2,-1,1,2,4,8)),(1,(0.7,0.85,1.18,1.4)),(2,(0.6,0.8,1.25,1.6))) + (((3,(0.5,0.7,1.4,2.0)),) if mode=='free' else ()):
        for s in steps:
            t=list(best)
            if dim==0: t[0]+=s
            elif dim==3: t[3]=(cost(*best)[1] if t[3] is None else t[3])*s
            else: t[dim]*=s
            if t[1]<0.0006 or t[2]<0.002: continue
            c=cost(*t)[0]
            if c<bc-1e-6: bc,best=c,tuple(t); print("round",rnd,"cost %.1f"%bc,"node",best[0],"r %.2f mm"%(best[1]*1e3),"len %.1f mm"%(best[2]*1e3),"loss",best[3],flush=True)
c,loss=cost(*best,show=True); print("best cost %.1f node %d r %.3f mm len %.2f mm loss %.0f /s"%(c,best[0],best[1]*1e3,best[2]*1e3,loss))
