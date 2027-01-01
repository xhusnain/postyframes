# The race: PostyFrames, Remotion and HyperFrames

Twelve films that agents made, rendered by each tool on one machine, 1 January 2027.

| All 12 films | PostyFrames 1.6 | Remotion 4.0.553 | HyperFrames 0.10.84 |
|---|---|---|---|
| Time, round 2 / 3 | **37.8 / 38.0 s** | 93.5 / 93.0 s | 86.1 / 86.5 s |
| Computing, round 2 / 3 | **205.8 / 205.2 s** | 292.9 / 293.0 s | 486.7 / 488.5 s |
| Highest memory of one render, round 2 / 3 | **1987 / 2030 MB** | 3842 / 3775 MB | 4594 / 4621 MB |

| Six flat films | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | **9.0 / 9.0 s** | 52.4 / 52.1 s | 37.8 / 38.0 s |
| Computing, round 2 / 3 | **44.8 / 44.6 s** | 126.2 / 125.9 s | 208.7 / 210.6 s |
| Highest memory, round 2 / 3 | **723 / 694 MB** | 3842 / 3775 MB | 3982 / 3907 MB |

| Six 3D films | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | **28.8 / 29.0 s** | 41.1 / 40.9 s | 48.3 / 48.5 s |
| Computing, round 2 / 3 | **161.0 / 160.6 s** | 166.7 / 167.1 s | 278.0 / 277.9 s |
| Highest memory, round 2 / 3 | **1987 / 2030 MB** | 3573 / 3576 MB | 4594 / 4621 MB |

## Where we lose, and where it is close

- **Computing, 3D: Remotion needed less than PostyFrames for three of the twelve films.** Film 10: 33.8 / 33.5 s against 29.9 / 30.4 s. Film 6: 26.8 / 26.8 s against 24.2 / 24.2 s. Film 5: 25.8 / 25.7 s against 24.2 / 24.0 s.
- **Time: PostyFrames was first for all twelve films in both rounds, some only just.** Film 11: 6.4 / 6.2 s against 6.7 / 6.7 s in Remotion. Film 10: 6.3 / 6.3 s against 7.0 / 6.8 s. In the round that was thrown away, Remotion was first for film 11 (6.7 s against 7.2 s).
- **Memory:** PostyFrames used the least for every film. Its highest, about 2 GB for film 10, is far from the less than 1 GB the [roadmap](../ROADMAP.md) asks for.

## The films are not the same picture

There were six briefs: three flat, three in 3D. For each brief, two makers wrote a film in each tool. Every maker made their own choices, so the same subject is a different picture in each tool, with more or less in it. The table says what it costs to render what an agent made for the same brief. It does not compare the tools on identical pictures, and it says nothing about which film looks better.

All films are silent, 30 frames a second, 10 s long, except Night Bus, which is 12 s.

## Each film


### 1. Second Shelf, maker A

flat, 1080x1920, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 1.4 / 1.4 s | 12.4 / 12.2 s | 6.5 / 6.9 s |
| Computing, round 2 / 3 | 6.6 / 6.5 s | 25.7 / 25.6 s | 36.4 / 37.9 s |
| Peak memory, round 2 / 3 | 627 / 607 MB | 3370 / 3378 MB | 3982 / 3907 MB |

### 2. Slotly, maker A

flat, 1080x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 1.1 / 1.2 s | 6.0 / 5.9 s | 5.6 / 5.6 s |
| Computing, round 2 / 3 | 4.4 / 4.4 s | 13.1 / 13.1 s | 30.0 / 30.3 s |
| Peak memory, round 2 / 3 | 448 / 433 MB | 2524 / 2509 MB | 3834 / 3786 MB |

### 3. Night Bus, maker A

flat, 1920x1080, 12 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 2.1 / 2.1 s | 6.5 / 6.5 s | 6.6 / 6.9 s |
| Computing, round 2 / 3 | 10.0 / 9.9 s | 20.7 / 20.9 s | 40.6 / 40.6 s |
| Peak memory, round 2 / 3 | 611 / 597 MB | 2894 / 2901 MB | 3121 / 3064 MB |

### 4. Ember, maker A

3D, 1080x1920, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 4.2 / 4.2 s | 7.2 / 7.3 s | 8.6 / 10.0 s |
| Computing, round 2 / 3 | 31.0 / 31.0 s | 35.3 / 35.5 s | 53.2 / 53.8 s |
| Peak memory, round 2 / 3 | 738 / 766 MB | 3573 / 3576 MB | 4594 / 4162 MB |

### 5. Breeze, maker A

3D, 1080x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 3.7 / 4.0 s | 6.5 / 6.4 s | 7.4 / 7.8 s |
| Computing, round 2 / 3 | 25.8 / 25.7 s | 24.2 / 24.0 s | 44.7 / 44.6 s |
| Peak memory, round 2 / 3 | 643 / 624 MB | 2703 / 2711 MB | 4355 / 4197 MB |

### 6. Closer, maker A

3D, 1920x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 3.8 / 3.9 s | 6.7 / 6.7 s | 9.3 / 8.1 s |
| Computing, round 2 / 3 | 26.8 / 26.8 s | 24.2 / 24.2 s | 47.4 / 47.3 s |
| Peak memory, round 2 / 3 | 833 / 786 MB | 3086 / 3094 MB | 4482 / 4621 MB |

### 7. Second Shelf, maker B

flat, 1080x1920, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 1.6 / 1.6 s | 15.0 / 15.0 s | 6.9 / 6.5 s |
| Computing, round 2 / 3 | 9.1 / 9.1 s | 31.1 / 30.9 s | 36.0 / 35.7 s |
| Peak memory, round 2 / 3 | 723 / 657 MB | 3842 / 3775 MB | 3850 / 3877 MB |

### 8. Slotly, maker B

flat, 1080x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 0.9 / 0.9 s | 5.9 / 6.0 s | 5.8 / 5.7 s |
| Computing, round 2 / 3 | 4.2 / 4.2 s | 15.3 / 15.2 s | 28.4 / 29.4 s |
| Peak memory, round 2 / 3 | 401 / 391 MB | 2553 / 2556 MB | 3701 / 3710 MB |

### 9. Night Bus, maker B

flat, 1920x1080, 12 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 1.9 / 1.8 s | 6.6 / 6.5 s | 6.4 / 6.4 s |
| Computing, round 2 / 3 | 10.5 / 10.5 s | 20.3 / 20.2 s | 37.3 / 36.7 s |
| Peak memory, round 2 / 3 | 702 / 694 MB | 2912 / 2914 MB | 2988 / 2996 MB |

### 10. Ember, maker B

3D, 1080x1920, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 6.3 / 6.3 s | 7.0 / 6.8 s | 8.2 / 7.8 s |
| Computing, round 2 / 3 | 33.8 / 33.5 s | 29.9 / 30.4 s | 47.1 / 46.8 s |
| Peak memory, round 2 / 3 | 1987 / 2030 MB | 3151 / 3159 MB | 4303 / 4345 MB |

### 11. Breeze, maker B

3D, 1080x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 6.4 / 6.2 s | 6.7 / 6.7 s | 7.5 / 7.5 s |
| Computing, round 2 / 3 | 22.4 / 22.3 s | 26.2 / 26.3 s | 43.0 / 42.6 s |
| Peak memory, round 2 / 3 | 711 / 705 MB | 2783 / 2786 MB | 4286 / 4297 MB |

### 12. Closer, maker B

3D, 1920x1080, 10 s.

| | PostyFrames 1.6 | Remotion | HyperFrames |
|---|---|---|---|
| Time, round 2 / 3 | 4.4 / 4.4 s | 7.0 / 7.0 s | 7.3 / 7.3 s |
| Computing, round 2 / 3 | 21.2 / 21.3 s | 26.9 / 26.7 s | 42.6 / 42.8 s |
| Peak memory, round 2 / 3 | 718 / 712 MB | 3103 / 3084 MB | 4536 / 4437 MB |

## The machine and the versions

- Apple M1 Max, 10 cores, 64 GB, macOS 27.2.1, ffmpeg 9.0.2, Node 24.20.0. These versions were read on the machine the same day, not written down by the race. Versions of the browsers that Remotion and HyperFrames drive: not kept.
- PostyFrames: release build of commit 4516643. Version 1.6.0 was tagged later. The code under `src/` is the same; the program measured is not the published download.
- Remotion 4.0.553, HyperFrames 0.10.84.
- The machine was in normal use. The load average before a render was between 10 and 30 in round 2 (median 17) and between 8 and 17 in round 3 (median 12).

## The commands

For film number `n`, from the folder of that film's project:

```
postyframes render film<n>.html -o out.mp4
npx remotion render film<n> out.mp4 --gl=angle --crf=17 --log=error
hyperframes render -f 30 -q delivery -o out.mp4
```

`HYPERFRAMES_NO_TELEMETRY=1` was set. Each PostyFrames render started in a fresh copy of the project without `.postyframes` and without earlier videos, so nothing was kept from an earlier render. The time of Remotion and HyperFrames is the whole command, with everything it does before the first frame.

## Rounds, and how it was counted

Three rounds were run, one render at a time, the tools taking turns for each film. **The first round is not in the tables:** another build was running on the machine while it ran. Its sums were 44.2 s for PostyFrames, 103.8 s for Remotion and 98.9 s for HyperFrames. Rounds 2 and 3 are both shown; nothing is averaged.

- **Time** is from the start of the command to its end.
- **Computing** is the processor time of the command and of everything it started and waited for.
- **Memory** is the resident memory of the command and its processes added up, looked at every 0.2 s. Shared memory counts once for each process, so tools of many processes look somewhat larger than they are.

## Run a race yourself

The twelve films are not in this repository, and the tables were measured with an earlier script that counted the same way. [`tools/race.py`](../tools/race.py) runs the same kind of race on your own films, on macOS or Linux. It has not been run on these twelve.

Give each tool a folder, and name `race.json` beside them:

```
race.json
pf/one/film.html
remotion/              a Remotion project with a composition called "one"
hf/one/                a HyperFrames project
```

```json
{"rounds": 2,
 "films": ["one"],
 "tools": {
   "postyframes": {"folder": "pf/{film}", "command": "postyframes render film.html -o {out}", "clean": [".postyframes"]},
   "remotion": {"folder": "remotion", "command": "npx remotion render {film} {out} --gl=angle --crf=17 --log=error"},
   "hyperframes": {"folder": "hf/{film}", "command": "npx hyperframes render -f 30 -q delivery -o {out}"}}}
```

```
HYPERFRAMES_NO_TELEMETRY=1 python3 tools/race.py race.json --json every-render.json
```

It prints each render with the load of the computer before it, warns when the computer was busy, and ends with a table. It adds up the middle value of the rounds for each film and looks at the memory every 0.1 s. To leave a round out, read the single renders in `every-render.json`.
