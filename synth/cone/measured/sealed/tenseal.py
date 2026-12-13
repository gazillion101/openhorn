# The tenor in the measured state (reed removed, sealed): holes on the measured first resonances; what air does it need, how are the octaves?
import sys, json, numpy as np
from multiprocessing import Pool
import duct, alto as A
def ev(arg):
    name,cyl,neck,tc,ws=arg
    hn=duct.Horn('tenor'); h=dict(hn.h); hn.h=h; ks=sorted(h['meas']); h['wedge']=[(x,a*ws) for x,a in h['wedge'][:-1]]+[h['wedge'][-1]]
    off=np.interp(range(16), ks, [1200*np.log2(h['meas'][k][0]/A.midi_f(A.FIRST[k])) for k in ks])
    try:
        b=hn.build(shut=True,cyl=cyl,neck=neck,tclosed=tc); N,order=hn.tune(b,hn.holes0,quick=True,voicing=list(off)); pk=hn.peaks(b,N,order)
    except Exception as e: return name+' fails '+str(e)
    vol=sum(np.pi*((r0+r1)/2)**2*(x1-x0) for (x0,r0),(x1,r1) in zip(b['profile'],b['profile'][1:]) if x1<=b['mp_cells']*A.DX+1e-9)
    st=[1200*np.log2(pk[k][1]/pk[k][0]/2)-1200*np.log2(h['meas'][k][1]/h['meas'][k][0]/2) for k in ks]
    rr=' '.join('%.1f'%(r*1e3) for n,r in order)
    return '%-30s mouthpiece %.1f mm %.2f cc air %.1f C | octave err %s | hole r %s'%(name,b['mp_cells']*A.DX*1e3,vol*1e6,b['air_c'],' '.join('%+.0f'%v for v in st),rr)
cases=[('as calibrated',0.0133,0.9956,0.0045,1.0),('as designed (cyl 22)',0.022,1.0,0.0045,1.0),('cyl 30',0.030,1.0,0.0045,1.0),('cyl 38',0.038,1.0,0.0045,1.0),('cyl 22, closed hole 7',0.022,1.0,0.007,1.0),('cyl 22, closed hole 9.5',0.022,1.0,0.0095,1.0),('cyl 30, closed 7',0.030,1.0,0.007,1.0),('cyl 30, slim x0.8',0.030,1.0,0.0045,0.8)]
if __name__=='__main__':
    hn=duct.Horn('tenor'); print('real hole r', ' '.join('%.1f'%(r*1e3) for r in hn.real)); print('wedge',hn.h['wedge'])
    with Pool(8) as p:
        for r in p.imap(ev,cases): print(r,flush=True)
