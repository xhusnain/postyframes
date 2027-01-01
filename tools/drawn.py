import json,re,sys
root=sys.argv[1]; out=sys.argv[2]; own=set(sys.argv[3].split())
d=json.load(open(root+'/package/icons.json')); icons={k:v['body'] for k,v in d['icons'].items()}
cats=json.load(open(root+'/package/metadata.json'))['categories']
chars=json.load(open(root+'/package/chars.json'))
tags={}
for e in json.load(open(root+'/eb/package/en/data.json')):
    for key in (e['hexcode'].lower(), e['hexcode'].lower().replace('-fe0f','')):
        tags[key]=e.get('tags',[])+e['label'].lower().split()
words={}
for c,n in chars.items(): words.setdefault(n,set()).update(tags.get(c.lower(),tags.get(c.lower().replace('-fe0f',''),[])))
HAND=re.compile(r'hand|finger|fist|thumb|horns|nail-polish|flexed|^leg$|^foot$|^ear$|writing')
keep={}
for cat in ('Activities','Animals & Nature','Food & Drink','Objects','Travel & Places','People & Body','Smileys & Emotion'):
    for n in cats.get(cat,[]):
        if n not in icons or re.search(r'(^|-)(light|dark|medium)$',n) and n not in('light',): continue
        if cat=='People & Body' and not(HAND.search(n) or n in('brain','tooth','bone','eye','eyes','tongue','mouth','lungs','anatomical-heart','footprints','mechanical-arm','mechanical-leg','nose')): continue
        if cat=='Smileys & Emotion' and re.search(r'monkey|speech|thought|anger|hole|dizzy$|zzz|dashing|sweat-drop|collision|hundred',n) is None and not n.endswith('face') and 'heart' not in n: continue
        if re.search(r'^(cigarette|coffin|funeral|bomb|pistol|water-pistol|dagger|middle|moai|placard|nazar|o-clock|no-|cinema)|o-clock|oclock|-thirty|kaaba|mosque|synagogue|church|temple|shrine|japanese-|map-of-japan|rosary',n): continue
        body=icons.get(n+'-medium-light',icons[n]) if HAND.search(n) and cat=='People & Body' else icons[n]
        if re.search(r'<(filter|defs|use|linearGradient|radialGradient|clipPath|stop)|url\(',body): continue
        keep[n]=body
def fine(m):
    f=f'{float(m.group(0)):.2f}'.rstrip('0').rstrip('.')
    return '0' if f in('-0','') else f
def small(d):
    o=[];
    for cmd,args in re.findall(r'([MmLlHhVvCcSsQqTtAaZz])([^MmLlHhVvCcSsQqTtAaZz]*)',d):
        nums=re.findall(r'-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?',args)
        if cmd in 'Aa':
            args=re.sub(r'([\s,]|^)([01])([01])(?=-?[\d.])',r'\1\2 \3 ',args) if len(nums)%7 else args
            nums=re.findall(r'-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?',args)
            if len(nums)%7: return None
        o.append(cmd+' '.join(fine(re.match('.*',x)) for x in nums))
    return ''.join(o)
lines=[]; lost=[]
for n in sorted(keep):
    if n in own: continue
    b=keep[n]; bad=False
    def dd(m):
        global bad
        s=small(m.group(1)); 
        if s is None: bad=True; return m.group(0)
        return f' d="{s}"'
    b=re.sub(r' d="([^"]*)"',dd,b); b=b.replace(' fill="none"','',1) if b.startswith('<g fill="none">') else b
    if bad: lost.append(n)
    also=sorted(w for w in {re.sub(r'[^a-z]','',t.lower()) for t in words.get(n,())} if len(w)>2 and w not in n.split('-') and w not in('and','the','with'))
    lines.append(f'= {n} | ~ {" ".join(also)}\n<g transform="scale(3.125)">{b}</g>')
open(out,'w').write('\n'.join(lines)+'\n'); print(len(lines),'drawings; arcs kept as they were:',lost)
