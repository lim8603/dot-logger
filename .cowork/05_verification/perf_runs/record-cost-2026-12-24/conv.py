import struct,sys
Z=216
for f in sys.argv[1:]:
    d=open(f+'.bin','rb'); o=open(f,'a')
    while True:
        r=d.read(Z)
        if len(r)<Z or r[0]==0: break
        n=struct.unpack_from('<H',r,16)[0]; o.write('S '+r[:16].split(b'\0')[0].decode().replace(' ','_')+' '+' '.join('%x'%x for x in struct.unpack_from('<%dQ'%n,r,24))+'\n')
