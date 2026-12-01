import struct,capstone
p=r"C:\Users\jerem\AppData\Local\victory\cache\images\victory-image-b99f876b74d4a77f.dll"
b=open(p,'rb').read()
pe=struct.unpack_from('<I',b,0x3c)[0]; nsec=struct.unpack_from('<H',b,pe+6)[0]; optsz=struct.unpack_from('<H',b,pe+20)[0]; sec=pe+24+optsz
image_base=struct.unpack_from('<Q',b,pe+24+24)[0]
secs=[]
for i in range(nsec):
    off=sec+i*40
    name=b[off:off+8].split(b'\0')[0].decode()
    vs,va,rs,ra,_,_,_,_,_,fl=struct.unpack_from('<IIIIIIHHI',b,off+8)
    secs.append((name,va,vs,ra,rs))
def rva_to_off(rva):
    for name,va,vs,ra,rs in secs:
        if va <= rva < va+max(vs,rs):
            return ra + (rva-va)
    return None

def disasm(rva, count=60, name=''):
    off=rva_to_off(rva)
    if off is None:
        print(name,'bad rva',hex(rva)); return
    data=b[off:off+0x400]
    md=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64)
    md.detail=False
    print(f'\n== {name} rva={hex(rva)} va={hex(image_base+rva)} ==')
    for i,ins in enumerate(md.disasm(data,image_base+rva)):
        print(f"{hex(ins.address)} {ins.mnemonic} {ins.op_str}")
        if i+1>=count: break

disasm(0x588c430,80,'fn20/v+0x20')
disasm(0x493a20,120,'fn180/v+0x180')