import os
import subprocess,re,itertools,sys
from concurrent.futures import ThreadPoolExecutor
P=os.path.abspath(sys.argv[1])
D=os.path.abspath(sys.argv[2])+'/'
os.makedirs(D,exist_ok=True)
fill='<div style="position: absolute; left: 10px; top: 1000px; width: 200px; height: 50px; background: #d8cbb0"></div>'
def cssclip(h): return f'<div style="position: absolute; left: 0px; top: 0px; width: 1080px; height: 1080px; clip-path: polygon(0px 0px, 1080px 0px, 1080px {h}px, 0px {h}px)">{fill}</div>'
def wrap(h,x): return f'<div style="position: absolute; left: 0px; top: 0px; width: 1080px; height: 1080px; clip-path: polygon(0px 0px, 1080px 0px, 1080px {h}px, 0px {h}px)">{x}</div>'
W='<h1 id="w" style="position: absolute; left: 120px; top: 300px; font-size: 80px">Every day a new post<br>for all your pages</h1>'
lid=lambda extra,w=900:f'<div id="lid" style="position: absolute; left: 100px; top: 290px; width: {w}px; height: 230px; background: #2244cc; {extra}"></div>'
svgl=lambda inner:f'<svg id="lid" viewBox="0 0 100 25" style="position: absolute; left: 100px; top: 290px; width: 920px; height: 230px">{inner}</svg>'
lids={'stay': '<svg id="lid" viewBox="0 0 100 25" style="position: absolute; left: 100px; top: 290px; width: 950px; height: 230px; animation: in 0.6s 0.3s linear both"><path d="M0 0 L95 2 L100 25 L3 22 Z" fill="#2244cc"/></svg>', 'staytwo': '<svg id="lid" viewBox="0 0 100 25" style="position: absolute; left: 100px; top: 290px; width: 950px; height: 230px; animation: in 0.6s 0.3s linear both"><path d="M0 0 L50 2 L50 25 L3 22 Z" fill="#2244cc"/><path d="M50 0 L95 2 L100 25 L50 22 Z" fill="#2244cc"/></svg>', 'cross': '<svg id="lid" viewBox="0 0 100 25" style="position: absolute; left: 100px; top: 290px; width: 900px; height: 230px; animation: over 3.6s 0.1s linear both"><path d="M0 0 L95 2 L100 25 L3 22 Z" fill="#2244cc"/></svg>', 'crosstwo': '<svg id="lid" viewBox="0 0 100 25" style="position: absolute; left: 100px; top: 290px; width: 900px; height: 230px; animation: over 3.6s 0.1s linear both"><path d="M0 0 L50 2 L50 25 L3 22 Z" fill="#2244cc"/><path d="M50 0 L95 2 L100 25 L50 22 Z" fill="#2244cc"/></svg>'}
box=lambda i:f'<div style="position: absolute; left: {40+i*110}px; top: 760px; width: 90px; height: 90px; background: #d86a2a"></div>'
line=lambda i:f'<p style="position: absolute; left: 120px; top: {640+i*120}px; font-size: 90px">Second {["one","two","six"][i]}</p>'
ends={'none':'','box1':box(0),'box3':box(0)+box(1)+box(2),'line1':line(0),'line3':line(0)+line(1)+line(2),'mix':box(0)+line(1)+box(2)}
def films():
  for (l,L),(e,E),n,pl in itertools.product(lids.items(),ends.items(),(1,2,3),('before','around')):
    mk=(lambda h,L=L,E=E,n=n: cssclip(h)*n+W+L+E) if pl=='before' else (lambda h,L=L,E=E,n=n:(lambda x:[x:=wrap(h,x) for _ in range(n)][-1])(W+L+E))
    yield f'{l}-{e}-{n}-{pl}',mk
def check(name,body):
  f=D+name+'.html'; open(f,'w').write('<film width="1080" height="1080" fps="10"><style>film { background: #f4efe6; color: #111111 } @keyframes in { from { transform: translateX(-900px) } to { transform: translateX(0px) } } @keyframes over { from { transform: translateX(-900px) } to { transform: translateX(1100px) } } @keyframes go { from { transform: translateX(0px) rotate(4deg) } to { transform: translateX(60px) rotate(4deg) } }</style><scene id="a" duration="4s" style="padding: 0px">'+body+'</scene></film>')
  r=subprocess.run([P,'check',f],capture_output=True,text=True); t=r.stdout+r.stderr
  if 'panicked' in t: return 'CRASH',r.returncode
  return {(l.split()[0],l.split()[1],(re.search(r'#w|#lid',l) or [''])[0]) for l in t.splitlines() if l.startswith(('error','warning'))},r.returncode
def one(x):
  n,mk=x; return n,check('a-'+n,mk(1080)),check('b-'+n,mk(1079))
from collections import Counter
c=Counter()
with ThreadPoolExecutor(4) as ex:
  for n,(a,ca),(b,cb) in ex.map(one,films()):
    k='crash' if a=='CRASH' else 'same' if a==b else 'different'
    c[k]+=1
    c['full with a covered error']+= a!='CRASH' and any(x[:2]==('error','covered') for x in a)
    c['control with a covered error']+= any(x[:2]==('error','covered') for x in b)
    if k=='different': print('exit-hidden' if ca==0 and cb!=0 else '',n,'| only control:',sorted(b-a),'| only full:',sorted(a-b),'| exit',ca,cb)
print(c)
