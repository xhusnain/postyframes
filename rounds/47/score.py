import json, os, sys
K = ['first', 'read', 'frame', 'design', 'motion', 'close', 'brief']
US, RIVALS = 'postyframes', ('hyperframes', 'remotion')
TOOLS = (US, *RIVALS)
avg = lambda v: sum(v) / len(v)
B = sys.argv[1] if len(sys.argv) > 1 else 'rounds/r47'
pair, cols, judges, firsts, halves = {}, {}, {}, dict.fromkeys(TOOLS, 0), {'f': [], 'd': []}
for half in 'fd':
    key = json.load(open(f'{B}/key-{half}.json'))
    for j in 'AB':
        got = json.load(open(f'{B}/judge-{half}{j}/marks.json'))
        assert set(got) == {f'film{n}' for n in key}, (half, j)
        for n, teams in key.items():
            e = got[f'film{n}']
            assert sorted(e['rank']) == sorted(teams), (half, j, n)
            firsts[teams[e['rank'][0]]] += 1
            for L, tool in teams.items():
                gone = os.path.exists(f'{B}/judge-{half}{j}/film{n}/{L}/MISSING.txt')
                marks = [1.0 if gone else float(e[L][k]) for k in K]
                assert all(1 <= m <= 10 for m in marks), (half, j, n, L)
                pair.setdefault((half + n, tool), []).append(avg(marks))
                judges.setdefault((tool, half + j), []).append(avg(marks))
                [cols.setdefault((tool, k), []).append(m) for k, m in zip(K, marks)]
    halves[half] = [half + n for n in key]
score = {k: avg(v) for k, v in pair.items()}
def part(name, films):
    mean = {t: avg([score[f, t] for f in films]) for t in TOOLS}
    print(f'\n== {name}: ' + '  '.join(f'{t} {mean[t]:.2f}' for t in TOOLS))
    out = []
    for rival in RIVALS:
        won = sum(score[f, US] - score[f, rival] > 1e-9 for f in films)
        lost = sum(score[f, rival] - score[f, US] > 1e-9 for f in films)
        out.append((mean[US] - mean[rival], won))
        print(f'against {rival}: {mean[US] - mean[rival]:+.2f}, better in {won}, worse in {lost}, tie in {len(films) - won - lost} of {len(films)}')
    return out
part('flat', halves['f'])
part('3D', halves['d'])
both = part('ALL TWELVE', halves['f'] + halves['d'])
print('\n' + '\n'.join(f'{f}  ' + '  '.join(f'{t} {score[f, t]:.2f}' for t in TOOLS) for f in halves['f'] + halves['d']))
for t in TOOLS:
    print(t.ljust(12), 'first places', firsts[t], ' '.join(f'{k} {avg(cols[t, k]):.2f}' for k in K), ' '.join(f'{j} {avg(judges[t, j]):.2f}' for j in ('fA', 'fB', 'dA', 'dB')))
print('\nRESULT:', 'WIN' if all(g >= 0.2 - 1e-9 and w >= 7 for g, w in both) else 'BEHIND' if any(g <= -0.2 + 1e-9 for g, _ in both) else 'LEVEL')
