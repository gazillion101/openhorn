"""Bass measured on the harmonics only: share of harmonic power in the fundamental, and in harmonics below 600 Hz, model minus real (dB)."""
import sys, json, subprocess, numpy as np, soundfile as sf
sys.path.insert(0,'../synth/takes'); sys.path.insert(0,'../synth/cone'); import tune_reed as TR, targets2 as T2
TG=json.load(open('../synth/cone/targets2.json')); TR.init(); S=TR.S
ev=[]; marks=[]; t=0.3
for d,cc in (('pp',25),('mf',76),('ff',127)):
    for n in range(49,77):
        ev.append([t,0x90,n,100]); ev+=[[t+0.002*i,0xB0,2,int(cc*i/10)] for i in range(11)]; ev+=[[t+0.9,0xB0,2,0],[t+0.92,0x80,n,0]]; marks.append((t,n,d)); t+=1.2
json.dump(sorted(ev,key=lambda e:e[0]),open(S+'/tm.json','w'))
def share(H,f1,lim):
    P=10**(np.array(H)/10); f=f1*np.arange(1,len(P)+1); return 10*np.log10(P[0]/P.sum()), 10*np.log10(P[f<lim].sum()/P.sum()+1e-12)
for path in sys.argv[1:]:
    subprocess.run(['./target/release/replay',path,S+'/tm.json',S+'/t.wav','--chain',S+'/nochain.json','--size','0'],check=True,capture_output=True)
    x,fs=sf.read(S+'/t.wav'); print(path.split('/')[-1])
    for d in ('pp','mf','ff'):
        for lo,hi,nm in ((49,56,'low 49-56'),(57,64,'mid 57-64'),(65,76,'second register')):
            A=[];B=[]
            for t0,n,dd in marks:
                if dd!=d or not lo<=n<=hi: continue
                tg=TG.get(f'{n}_{d}'); r=T2.wide(x[int((t0+.45)*fs):int((t0+.85)*fs)],fs,T2.mf(n))
                if tg is None or r is None or abs(1200*np.log2(r[0]/T2.mf(n)))>80: continue
                k=min(len(r[1]),len(tg['H'])); a=share(r[1][:k],T2.mf(n),600); b=share(tg['H'][:k],T2.mf(n),600); A.append(a[0]-b[0]); B.append(a[1]-b[1])
            print(f'  {d} {nm:16s}: fundamental {np.mean(A):+5.1f} dB, harmonics below 600 Hz {np.mean(B):+5.1f} dB  ({len(A)} notes)')
