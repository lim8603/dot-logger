import json,sys
d=json.load(open(sys.argv[1]))
if 'error' in d: print(sys.argv[2],d['error']); sys.exit()
c={t['thread']:t['cpu_ms'] for t in d['threads_cpu']}; n=d['rt']['accepted']; a=d['rt']['by_class'][0]
f=d['file'] or {}; q=d['profiling']['counters']; B=q['FileBatches']
print(f"{sys.argv[2]:14} rate {(f.get('complete_rate_per_s_slope') or 0)/1e4:6.1f}만/s | per record ns: io {c.get('dot-logger-io',0)*1e6/n:6.0f} host {c.get('dot-logger-host',0)*1e6/n:5.0f} | refused {d['rt']['refused']:8} batch {q['FileBatchRecords']/B if B else 0:4.0f} | call mean {a['admission_call']['mean_ns']} p50< {a['admission_call']['p50_ns_upper']}")
