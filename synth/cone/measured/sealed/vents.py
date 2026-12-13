import json,subprocess,re,itertools,sys
SP='/Users/igor/work/openhorn/rt/target/release/speaks'; base=json.load(open(sys.argv[1])); base['note_voicing']=[v for v in base['note_voicing'] if v['note']+7<72]
def score(m):
    json.dump(m,open('tmp_v.json','w')); o=subprocess.run(['nice',SP,'tmp_v.json','--threads','10'],capture_output=True,text=True).stdout
    return float(re.search(r'weighted: -?([\d.]+)',o).group(1)), int(re.search(r'ordinary playing: (\d+)',o).group(1))
res=[]
for body,neck in itertools.product(range(39,60,2),range(16,33,2)):
    m=json.loads(json.dumps(base)); m['vents'][0]['node']=body; m['vents'][1]['node']=neck; s=score(m); res.append((s,body,neck)); print(body,neck,s,flush=True)
res.sort(); print('best',res[:8])
