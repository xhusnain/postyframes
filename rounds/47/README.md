# Blind test, round 47, 2 January 2027

PostyFrames 1.8.0, HyperFrames 0.10.87 and Remotion 4.0.553 each made the same twelve short films, six flat and six in 3D. The result is level: 7.45, 7.35 and 7.44 of 10. PostyFrames is first in flat films (7.77 against 7.03 and 7.40) and last in 3D films (7.13 against 7.66 and 7.48).

Makers and judges were AI agents, not people. The same model made the films of all three tools, with the same instructions. The judges did not know which film came from which tool.

| File | What it is |
|---|---|
| `RULES.md` | what counts as a win, written before the first film was made |
| `sealed-briefs.md`, `SEALED.txt` | the twelve briefs and the checksum that was noted before they were opened |
| `maker-*.txt`, `brief-*.md` | what the makers were given |
| `prompt.txt`, `judge-*/brief.md` | what the judges were given |
| `judge-*/marks.json` | every mark and every remark, as the judges wrote them |
| `key-f.json`, `key-d.json` | which letter was which tool |
| `films-*.sha256` | the checksums of the 36 films |
| `RESULT.md`, `WHY-3D-LOST.md` | the result and what PostyFrames did worst |

Count it yourself: `python3 score.py .`

`<folder>` stands where the name of a folder on the computer of the test was.
