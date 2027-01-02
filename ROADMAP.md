# Roadmap

Last change: 2 January 2027. What is finished stands in [the roadmap to 1.0 and 1.1](ROADMAP-1.0.md).

Tasks in order, without dates. When one is finished, the next one starts at once. A version comes out when its block is done.

**The goal:** an agent that knows PostyFrames, Remotion and HyperFrames picks PostyFrames, because its films are better, faster and need less work, and nothing important is missing.

**Status:** ✅ done · 🔨 in work · 🙋 free · ⏳ needs a decision or a person

## 1. How we know that we won

Measured when the blocks below are done, with the newest version of all three tools, published with all films, the weak ones too.

| What | Today | Goal |
|---|---|---|
| Blind test, average of two AI judges | Level: PostyFrames 7.45, Remotion 7.44, HyperFrames 7.35 (2 January 2027, twelve new briefs, two makers for each tool, version 1.8.0). [All papers of it](https://github.com/xhusnain/postyframes/tree/evidence/round-47/rounds/47) | At least 0.5 ahead of both, with both judges, over 12 new briefs and two makers for each tool |
| First places in that test | 11 of 24, the most of the three | 16 of 24 |
| 3D films alone | Last: 7.13 against 7.66 (HyperFrames) and 7.48 (Remotion). Flat films: first, 7.77 against 7.03 and 7.40 | First with both judges |
| Speed and memory, flat and 3D | Reached for speed on 1 January 2027: twelve films that agents made in each tool, ten seconds each, on an M1 Max in normal use, one tool after another. PostyFrames 38 s, HyperFrames 86 s, Remotion 93 s. Computing 206 s, 488 s, 293 s. First in all twelve, 3D too; the closest took 6.3 s against 6.7 s in Remotion. The films are each maker's own, so not the same picture in each tool. Memory 2.0 GB, HyperFrames 4.6, Remotion 3.8 | The same with less than 1 GB |
| What an agent reads and writes for a film | More than with Remotion (last measured 21 December) | Less than with both |
| Ready-made scenes, parts, templates and effects | About 100 | Over 450, each checked in tall, square and wide |
| Real people prefer our films | Not tested yet | Ten people, ten pairs, we win more than half |

## 2. Version 1.2, "looks right"

First what the judges marked down in our own films.

| | Task | Done when |
|---|---|---|
| ✅ | Release 1.1: words behind a person | On GitHub, npm and the website |
| ✅ | Measure all three tools again: flat, 3D, memory. [The race](docs/race.md), and `tools/race.py` lets anybody run their own | Table in the repository, script anybody can run |
| ✅ | The first second moves: `check` names an opening that stands still. None of ten new flat drafts opens still | No still opening in ten new drafts |
| ✅ | No dead middle: `check` says how much of the picture changes and names the calmest two seconds | It names the two seconds both judges named in the savings film of round 40 |
| ✅ | Things that travel never cross words or each other by accident | The to-do film of round 40, its list made again with `<transfer>`, is clean |
| ✅ | People and hands, flat: one line and a drawn person walks, runs, waves, points and talks; a large hand taps a button by its name, holds a phone, praises. On 2 January 2027 two viewers who knew nothing named 8 of 8 movements and called none crude, after eight rounds with corrections. They still see large hands and stiff listeners | A blind viewer names them, and nobody calls them crude |
| ✅ | Fingers and hands in 3D, in six poses, also around a thing they hold | The same |
| 🔨 | Cards turn in real depth: `flip` in drawings, and `check` names a flat squeeze | No flat squash in the next ten films |
| 🔨 | Closes that hold still, with the product in its best pose. 7.55 in the last blind test, the best of the three (flat 7.86, 3D 7.24) | Column "close" at 8.0 |
| ✅ | A release never waits for a Mac at GitHub: built on our own Mac when none is free, with the same checks. 1.4 and 1.6 came out that way | 1.2 comes out that way once |

**Effects, part 1.** ✅ 44 are in, see `postyframes guide effects`. Work on a clip, a picture, a scene or one element: colour grade with sliders, `.cube` files, vignette, duotone, halftone, scanlines and old television, pixels, split colours, lens blur, light leaks, film burn, paper and grain, outline and glow. Goal: 40.

## 3. Version 1.3, "3D that looks filmed"

| | Task | Done when |
|---|---|---|
| ✅ | 3D faster than both others | First in all six 3D films, in both rounds of the race |
| ✅ | Finished models before built ones: a draft takes a good free model with its credit when one exists. The phone is our own design, `smartphone`: two viewers who knew nothing called it a product render, neither a photo nor a toy | Shoe, headphones, cup, bottle, car, phone, chair and plant look real |
| 🔨 | Materials that look real: leather, fabric, brushed metal, wood, skin, rubber, liquid in glass | Side by side with photos |
| ✅ | Light like in a studio: ready light sets for product, food, night, beauty | A draft picks one that fits |
| ✅ | No floating or cut-off sets: ground, shadow and background behind every camera path | Named by `check` |
| ✅ | Pouring liquid, and soft things that squash and spring back | A cup is filled, a cushion is pressed |
| ✅ | three.js scenes: read a finished scene file, and say clearly what to write instead of WebGL code | Ten common examples |
| ⏳ | Real NVIDIA, AMD and Intel cards ([#248](https://github.com/xhusnain/postyframes/issues/248)) | One report for each. Needs people with these cards, 15 minutes |

## 4. Version 1.4, "people, clips and sound"

| | Task | Done when |
|---|---|---|
| 🔨 | Better cut-outs: dark scenes, flying hair, walking people, groups, no person seen where none is ([#111](https://github.com/xhusnain/postyframes/issues/111)) | Next Stepout version passes a fixed set of clips |
| ✅ | Effects behind and around a person: names, numbers, stickers, light, a new background | 20 ready ones |
| ✅ | One command from a raw talking clip to a finished short | Three raw clips, no work by hand |
| ✅ | Conversations: two or three cameras, cut to the one who speaks | A two-person podcast |
| ✅ | Captions: 15 styles, and they stay right when a clip is cut or made faster | Each style in six languages |
| 🙋 | Voices that sound human: find or train one with a clean licence | Ten people can't call it a computer at once |
| ✅ | The program hears words by itself: TinyASR (Apache-2.0, Rust, 30 to 38 MB for each group of languages) in place of Whisper and its Python tools | On the same recordings in six languages: no more wrong words than now, word times at least as exact, and faster |
| ✅ | Sound tools: equaliser, room, echo, pitch, noise removal, volume over time | `hear` measures each |
| ✅ | Films on the beat: cuts and movements placed on the music by themselves | A 20-second music film |
| ✅ | A drawn or 3D face moves its mouth to a voice: `does="say"` on a drawn person, `says="voice"` on a 3D head | One flat and one 3D figure |

**Effects, part 2.** ✅ 35 more. 20 transitions, see `postyframes guide changes`: page turn, shatter, tear, liquid, burn and more. 15 effects: rain, snow, water rings, liquid, hot air, reeded glass, bend, drifting lights, a bar of light, zoom and spin blur, light rays, sparkle, drops on glass, lightning. `check` tells when words of two scenes lie over each other, and when a film flashes too often.

## 5. Version 1.5, "for everyone, everywhere"

| | Task | Done when |
|---|---|---|
| 🔨 | The web player plays films with video clips | On iPhone, Android and computers |
| 🔨 | The web player draws 3D on the graphics chip | The same picture as the program, in Chrome, Safari and Firefox, on a computer and on a phone |
| ✅ | Rendering in the browser, without a server. `embed --live --save`, tried in Chrome with four films. Safari and Firefox are not tried | One film saved as MP4 from a web page |
| 🔨 | The editor for people: split, trim, snap, key points, markers, comments, brand colours. `postyframes edit` is built; nobody from outside has tried it | Somebody who never saw it changes a film in five minutes |
| ✅ | A film as a link for others to watch and comment. `embed --comments` makes one page for any web space, `review --add` brings the words back in | On the user's own web space, no account with us |
| 🔨 | Out to other programs: a timeline for Premiere, Final Cut and Resolve, clear layers. `.fcpxml`, `.xml` and `.otio` are built; nobody has opened one there yet | Opened in one of them |
| ✅ | In from Figma, and from Remotion and HyperFrames projects. `start` reads all three, and three real projects of each came in mostly whole. It is a first draft, not a copy: of fourteen Figma files three came in mostly whole, five partly, three not, and three were too small to count. One of the three whole ones has no pictures in its file, so their places are grey. A picture cropped to a circle comes in square, small icons can be missing, and a font that is not on the computer is replaced | Three real projects of each kind |
| ✅ | HDR video out, 4K checked, better colour for masters, streaming format. `--hdr`, `--master`, `--scale 2`, `.m3u8`. 3D light stays at white, and nobody has watched it on an HDR screen yet | Tested files |
| 🙋 | The user's own Amazon or Google cloud with one command | One long film on each. ⏳ The test costs a little money |
| ✅ | More of CSS and of the common libraries: Chart.js and ECharts complete. Of the 50 most used properties (Chrome's public figures of 31 December 2026) 48 change the picture as they should, `cursor` has nothing to show in a film, and `transition` is named with what to write instead | The 50 most used CSS features and 10 libraries |
| ✅ | Slides with a presenter view from the same film file. `embed --slides` | One talk |
| ✅ | Every command is a tool for agents too, and plugins for the agents we miss. Claude Code, Codex, Antigravity, OpenCode, Cline and Qwen Code called `check` and got its answer on 2 January 2027, the last three with a small local model. Gemini CLI connects; Cursor, VS Code, Grok Build and Copilot CLI are not tried in the real programs | Tested in six agents |
| 🙋 | Windows: installer run on a real machine, voice, music and preview ([#19](https://github.com/xhusnain/postyframes/issues/19)) | One full film by a person on Windows |

**Ready-made scenes:** 60 to 70 new ones with every version, by kind: titles, app screens, charts, maps, code, social posts, shops, numbers, endings, 3D product shots. Each is checked in three sizes and looked at. Variants in another colour don't count.

## 6. The proof

| | Task |
|---|---|
| 🔨 | The big blind test: 12 new briefs, 6 flat and 6 3D, two makers for each tool, two judges. Run once on 2 January 2027: level. It is run again with new briefs when the 3D rows of section 10 are done |
| 🙋 | Ten real people compare ten pairs ([#160](https://github.com/xhusnain/postyframes/issues/160)). ⏳ A person asks them |
| 🙋 | Speed and memory on a quiet Mac, and the page "side by side" made new |
| ⏳ | Public launch ([#255](https://github.com/xhusnain/postyframes/issues/255)): only when the maintainer says go |
| ✅ | What we lost becomes the first row of the next roadmap: section 10 |

## 7. With every version

- A film that shows what is new.
- A small blind test of 6 films against both others. If we are behind in a column, that column comes first in the next version.
- Every report and pull request is answered. Faults come before new features.
- Old films keep looking the same. The format of 1.0 only grows.
- A look at what the two others released.
- The first film in five minutes, tried again on a fresh computer.
- Languages checked by native readers when they come ([#254](https://github.com/xhusnain/postyframes/issues/254)), films by others collected ([#30](https://github.com/xhusnain/postyframes/issues/30), [#120](https://github.com/xhusnain/postyframes/issues/120)).

## 8. What comes first

Quality, 3D, people and clips, scenes and effects, web player, editor. Slides, Google cloud, streaming format and the browser renderer come last.

## 9. What we leave out on purpose

| They have it | Why we don't build it now |
|---|---|
| A paid online service with credits (HyperFrames) | It costs money every month and needs support. Your own computer, GitHub or cloud does the same work |
| AI presenters and AI-made video clips (HyperFrames, through HeyGen) | They run on paid models of others. A clip made anywhere can be put into a film |
| Posting to YouTube, Instagram and LinkedIn (HyperFrames) | Needs people's accounts and passwords |

## How we work with it

- Take a row marked 🙋: write "I'm taking this one" in [#120](https://github.com/xhusnain/postyframes/issues/120), or in the issue of the row, and put your name into the row in the same pull request. [AGENTS.md](AGENTS.md) is all you need to start.
- When you finish a row, take the next one. Whoever changes the state of a task changes it here too.
- First check that the thing is really missing. We looked in the guide and in parts of the source.
- Open pull requests come first. Faults come before new features.
- Security: a film can never read outside its folder or reach the network.
- Say hello and join the daily round: [#119](https://github.com/xhusnain/postyframes/issues/119). How we work and what we have learned: [HOW-WE-WORK.md](HOW-WE-WORK.md)

What we wrote about Remotion and HyperFrames was read on their own pages on 30 December 2026. If something is wrong, tell us.

## 10. The next roadmap starts with what we lost

From the blind test of 2 January 2027. Most of what the judges marked down was in our 3D films.

| | What the judges said | Task | Done when |
|---|---|---|---|
| 🔨 | Words lie on busy scenery, in four of six films | `check` names a way out that it has tried itself, with the line to copy; a draft never puts words on busy scenery | No judge names it in six new 3D films |
| 🔨 | The moment the story is about can't be read: no dive for the vase, a stiff fall | People dive, catch, fall, lie, kneel, hang and swing with the whole body, and a draft writes it | Two viewers who know nothing name the moment in six of six films |
| 🔨 | Glass like plastic, flames like drops, water like jelly | A smooth rim, a drink that lets light through, flames and water that move like the real ones | Two viewers call none of them a toy |
| 🙋 | Tools without hands, a rope that ends in the air | A tool is held, a rope is tied, or `check` names it | `check` finds all of them in the films of round 47 |
| 🔨 | A person pressed flat while turning | Drawn people turn with a side and a back, `check` names a flat squeeze | No flat squash in the next ten films |
