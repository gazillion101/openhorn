"""Static reed as a clamped tapered bar bending onto the mouthpiece facing curve; x from the tip (0) to the
ligature (L). Not in the engine. usage: reed_bar.py [name=value ...] (any argument of solve); reed_bar_scan.py
compares stiffness, taper and facing curve against the measured tenor reeds (rest area, slope, closing pressure).
The thickness profile and facing curve are guesses, not measurements."""
import numpy as np, sys
def solve(dp, F_lip=0.0, E=5.5e9, w=0.017, L=0.035, Lf=0.024, Ht=2.05e-3, h0=0.12e-3, h1=2.8e-3, pw=1.0, xl=0.013, lw=0.008, N=70, fexp=2.0):
    x=np.linspace(0,L,N+1); le=x[1]-x[0]
    h=h0+(h1-h0)*(x/L)**pw; EI=E*w*h**3/12
    gap=Ht*np.clip(1-x/Lf,0,None)**fexp              # room between the reed at rest and the facing
    nd=2*(N+1); K=np.zeros((nd,nd)); f=np.zeros(nd)
    q=np.full(N+1, dp*w)                         # air load toward the facing, N/m
    lip=(np.abs(x-xl)<lw/2); q[lip]+=F_lip/lw
    for e in range(N):
        ei=0.5*(EI[e]+EI[e+1]); k=ei/le**3*np.array([[12,6*le,-12,6*le],[6*le,4*le*le,-6*le,2*le*le],[-12,-6*le,12,-6*le],[6*le,2*le*le,-6*le,4*le*le]])
        i=2*e; K[i:i+4,i:i+4]+=k; qe=0.5*(q[e]+q[e+1]); f[i:i+4]+=qe*le*np.array([.5,le/12,.5,-le/12])
    free=np.arange(nd-2)                         # clamped at x=L
    act=np.zeros(N+1,bool); kp=1e9
    for it in range(200):
        Kc=K.copy(); fc=f.copy(); idx=2*np.where(act)[0]; Kc[idx,idx]+=kp; fc[idx]+=kp*gap[act]
        u=np.zeros(nd); u[free]=np.linalg.solve(Kc[np.ix_(free,free)],fc[free]); y=u[0::2]
        new=(y>gap)
        if (new==act).all(): break
        act=new
    o=np.clip(gap-y,0,None); tip=o[0]; side=2*np.trapezoid(o,x); return tip, w*tip, side
if __name__=='__main__':
    kw={}
    for a in sys.argv[1:]: k,v=a.split('='); kw[k]=float(v)
    for F in (0.0, 1.0, 1.5, 2.0):
        print('lip force N',F)
        for p in (0,1,2,3,4,5,6,8,10,12):
            t,fr,sd=solve(p*1e3,F,**kw); print('  %4.0f kPa  tip %.2f mm  front %5.1f mm2  side %5.1f  0.69*(f+s) %5.1f'%(p,t*1e3,fr*1e6,sd*1e6,0.69*(fr+sd)*1e6))
