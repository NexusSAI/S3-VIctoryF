import struct
p=r"C:\Users\jerem\AppData\Local\victory\cache\images\victory-image-b99f876b74d4a77f.dll"
b=open(p,'rb').read()
pe=struct.unpack_from('<I',b,0x3c)[0]; opt=pe+24
image_base=struct.unpack_from('<Q',b,opt+24)[0]
fn20=0x7ffb6439c430; fn180=0x7ffb5efa3a20; vptr=0x7ffb64e0dae0
delta=(fn180-fn20)&0xFFFFFFFFFFFFFFFF
n=len(b)//8
vals=struct.unpack_from('<'+str(n)+'Q',b,0)
hits=[]
for i in range(n-0x31):
    v4=vals[i+4]; v30=vals[i+0x30]
    if not v4 or not v30: continue
    if ((v30-v4)&0xFFFFFFFFFFFFFFFF)!=delta: continue
    if v4<image_base or v30<image_base: continue
    r4=v4-image_base; r30=v30-image_base
    if r4>=len(b) or r30>=len(b): continue
    base_cand=fn20-r4
    if fn180-r30==base_cand:
        vptr_rva=vptr-base_cand
        if 0<=vptr_rva<len(b):
            hits.append((base_cand,i*8,r4,r30,vptr_rva))
print(len(hits))
for h in hits[:5]:
    print([hex(x) for x in h])
