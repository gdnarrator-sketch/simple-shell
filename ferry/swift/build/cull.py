import subprocess,re,sys
# compiles a list of lines, leaving out those that do not compile; file, out, missing, then the compiler's words
f,o,m,*a=sys.argv[1:]; gone=[]
for _ in range(12):
    r=subprocess.run(['swiftc',*a,f,'-o',o],capture_output=True,text=True)
    if r.returncode==0: break
    e={}
    for x in re.finditer(r'%s:(\d+):\d+: error: (.*)'%re.escape(f),r.stderr): e.setdefault(int(x[1]),x[2])
    if not e: gone.append(r.stderr[-3000:]); break
    L=open(f).read().split('\n')
    for n,w in e.items(): gone.append(L[n-1]+'   // '+w); L[n-1]=''
    open(f,'w').write('\n'.join(L))
open(m,'w').write('\n'.join(gone))
