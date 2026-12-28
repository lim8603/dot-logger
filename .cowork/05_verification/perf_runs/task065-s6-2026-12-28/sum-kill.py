import json,sys,collections
R=[json.loads(l) for l in open(sys.argv[1])]
T=collections.Counter(); withc=0
for r in R:
    T['runs']+=1; T['bad_exit']+=any(r['code']); 
    for f in r['found']:
        g=f['found']
        for k in ('corrupt_payloads','duplicates','foreign','torn_files','unreadable_files','loss_errors','nonzero_loss_rows'): T[k]+=g[k]
        T['torn_active']+=f['torn_active']; T['loss_errors_active']+=g['loss_errors_active']; T['files']+=g['files']
        for n in ('control','frames'): T[n+'_holes']+=f[n]['holes']
        withc+=f['control']['seen']>0
    T['no_dir']+=r['dirs']==0
print(dict(T), 'runs with control records', withc, 'fewest frames', min(f['frames']['seen'] for r in R for f in r['found']), 'closed files', T['files'])
for r in R:
    if any(r['code']): print(r['err']); break
