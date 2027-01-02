import sys, collections, re
both, main, total, chief = collections.Counter(), collections.Counter(), 0, collections.Counter()
paths = collections.Counter()
def short(s):
    s = re.sub(r'\+0x[0-9a-f]+$', '', s)
    return s[:110]
def end(head, st):
    global total
    if not st: return
    total += 1
    own = [s for s in st if 'postyframes' in s]
    drafting = any('drafted' in s or 'draft_as' in s for s in st)
    for s in set(own): both[s] += 1
    if drafting:
        chief['x'] += 1
        for s in set(own): main[s] += 1
        names = [re.sub(r'.*postyframes::', '', s) for s in reversed(own) if 'closure' not in s]
        paths[' > '.join(n[:28] for n in names[2:9])] += 1
head, st = '', []
for l in sys.stdin:
    if not l.strip():
        end(head, st); st = []; continue
    if not l.startswith((' ', '\t')): head = l; continue
    p = l.split(None, 1)
    if re.match(r'^[0-9a-f]+$', p[0]) and len(p) > 1: st.append(short(p[1].strip()))
    else: head = l
end(head, st)
print('samples', total, 'on the drafting thread', chief['x'])
print('-- drafting thread, inclusive')
for s, n in main.most_common(95): print('%5.1f%% %s' % (100 * n / max(chief['x'], 1), s))
print('-- drafting thread, paths')
for s, n in paths.most_common(45): print('%5.1f%% %s' % (100 * n / max(chief['x'], 1), s))
print('-- all threads, inclusive')
for s, n in both.most_common(60): print('%5.1f%% %s' % (100 * n / max(total, 1), s))
