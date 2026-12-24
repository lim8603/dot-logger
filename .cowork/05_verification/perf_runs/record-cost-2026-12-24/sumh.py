import json,sys
d=json.load(open(sys.argv[1])); s=d['conditions']['seconds']; print(sys.argv[2],'offered/s',d['rt']['generated']//s,'accepted/s',d['rt']['accepted']//s,'refused',[ (c['name'],c['refused']['total'], c['writer_cpu_ms']) for c in d['rt']['by_class']], {t['thread'][-4:]:t['cpu_ms']/1000/s for t in d['threads_cpu']})
