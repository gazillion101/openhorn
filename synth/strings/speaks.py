"""Does every note speak as a clean bowed note? usage: qa.py FILE.json [KEYS lo hi]"""
import sys, json, subprocess, numpy as np, os
from concurrent.futures import ThreadPoolExecutor
B=os.path.dirname(os.path.abspath(__file__))+'/../../rt/target-single/release/bowed'; W=os.environ.get('TMPDIR','/tmp')+'/strings_qa'; os.makedirs(W,exist_ok=True)
m=json.load(open(sys.argv[1]))['bowed']; opens=[s['open'] for s in m['strings']]
lo,hi=(int(sys.argv[2]),int(sys.argv[3])) if len(sys.argv)>3 and sys.argv[2].isdigit() else (opens[0],opens[-1]+24)
def one(a):
    key,b,lip=a; out='%s/%d_%s_%s_%d.f64'%(W,key,b,lip,os.getpid())
    subprocess.run([B,'voice',sys.argv[1],str(key),str(b),str(lip),'2',out],capture_output=True)
    x=np.fromfile(out); fs=48000; y=x[int(0.9*fs):int(1.7*fs)]; n=len(y); w=np.hanning(n); X=np.abs(np.fft.rfft(y*w))/w.sum()*2; q=np.fft.rfftfreq(n,1/fs)
    f0=440*2**((key-69)/12)
    def pk(c):
        i=int(round(c/q[1])); r=max(2,int(0.04*c/q[1])); j=i-r+np.argmax(X[i-r:i+r+1]); return X[j], q[j]
    a1,f1=pk(f0); a2,_=pk(2*f1); a3,_=pk(3*f1); half,_=pk(0.5*f1)
    si=max(i for i,o in enumerate(opens) if o<=key); s=m['strings'][si]; L=s['length']*2**(-(key-s['open'])/12); Z=s['mass']*2*s['length']*440*2**((s['open']-69)/12)
    xb=min(m['bow_from_bridge']*m['bow_reach']**(-lip)*(L/s['length'])**m.get('bow_follow',0.7),0.5*L); full=min(m['bow_speed'],m.get('force_max',3.0)/(m.get('bite_part',0.5)*2*Z/((xb/L)*0.85))); ideal=(2/np.pi)*Z*full*b/(xb/L)
    os.remove(out)
    tail=x[-int(0.05*fs):].std()/ (y.std()+1e-12)
    return key,b,lip,a1/ideal,20*np.log10(a2/a1+1e-9),1200*np.log2(f1/f0),tail
step=3 if 'step3' in sys.argv else 1
jobs=[(k,b,l) for k in range(lo,hi+1,step) for b in (0.1,0.3,0.6,1.0) for l in (-1.0,0.0,1.0)]
with ThreadPoolExecutor(12) as ex: res=list(ex.map(one,jobs))
bad=[r for r in res if not (0.7<r[3]<1.3 and abs(r[5])<25)]
print("%d of %d not a clean note"%(len(bad),len(res)))
import collections; byk=collections.defaultdict(list)
for r in bad: byk[r[0]].append("b%.1f l%+.0f: %.2f %+.0fdB %+.0fc"%(r[1],r[2],r[3],r[4],r[5]))
for k in sorted(byk): print(k, " | ".join(byk[k]))
c=np.array([r[5] for r in res if 0.7<r[3]<1.3]); print("cents of the clean ones: mean %+.1f, 5..95%% %+.0f..%+.0f; tail (bow stopped) median %.3f"%(c.mean(),np.percentile(c,5),np.percentile(c,95),np.median([r[6] for r in res])))
