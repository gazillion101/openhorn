# As vents4.py, the grids given: MODEL RADIUS SPLITS NECK_NODES RADIUS_FACTORS BODY_NODES (comma lists).
import json,subprocess,re,itertools,sys,numpy as np,soundfile as sf
RT='/Users/igor/work/openhorn/rt'; SP=RT+'/target/release/speaks'; base=json.load(open(sys.argv[1])); R=float(sys.argv[2]); P=base['pitch']; B0,N0=base['vents'][0]['node'],base['vents'][1]['node']; base['note_voicing']=[v for v in base['note_voicing'] if v['note']<65]
json.dump({"enabled": False, "gain": 1.0}, open("b.json","w"))
def score(m,tag):
    f=f'tmp_{tag}.json'; json.dump(m,open(f,'w')); o=subprocess.run(['nice',SP,f,'--threads','10'],capture_output=True,text=True).stdout
    w=float(re.search(r'weighted: -?([\d.]+)',o).group(1)); ev=[]; t=0.2; want=[]
    for n in range(65+P,81+P): ev+=[[t,0xB0,2,70],[t,0x90,n,100],[t+0.8,0xB0,2,0],[t+0.82,0x80,n,0]]; want.append((t,n)); t+=1.0
    json.dump(ev,open(f'ev_{tag}.json','w')); subprocess.run([RT+'/target/release/replay',f,f'ev_{tag}.json',f'{tag}.wav','--chain','b.json','--volume','0.5'],check=True,capture_output=True)
    x,fs=sf.read(f'{tag}.wav'); x=x if x.ndim==1 else x[:,0]; c=[]
    for t,n in want:
        s=x[int((t+0.4)*fs):int((t+0.75)*fs)]; f0=440*2**((n-69)/12); S=np.abs(np.fft.rfft(s*np.hanning(len(s)),1<<17)); fr=np.fft.rfftfreq(1<<17,1/fs); b=(fr>f0*0.86)&(fr<f0*1.16)
        c.append(1200*np.log2(fr[b][np.argmax(S[b])]/f0) if S[b].max()>0.05*S.max() else 200.0)
    return w,float(np.sqrt(np.mean(np.square(c)))),c
res=[]
for split,neck,r,body in itertools.product(*[[float(v) if '.' in v else int(v) for v in g.split(',')] for g in sys.argv[3:7]]):
    m=json.loads(json.dumps(base)); r=r*R; m['vents'][0].update(node=body,radius=r); m['vents'][1].update(node=neck,radius=r,note=split); w,rms,c=score(m,'vsplit'); res.append((w+rms/4,w,rms,split,neck,r,body)); print(split,neck,r,body,'starts %.1f tuning rms %.0f |'%(w,rms),' '.join('%+.0f'%v for v in c),flush=True)
res.sort(); print('best',[tuple(round(v,4) for v in r) for r in res[:6]])
