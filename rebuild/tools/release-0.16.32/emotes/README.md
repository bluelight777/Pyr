# The emotes (0.16.32)

Thirty-two of them, each a loop of 3.2 seconds, 192 pictures: the flame and what he holds, wears and gets hit by, made afresh for every picture from numbers
(`kit.py` the shapes and the stage, `flame.py` him and his hands, `props.py` everything else) and moved by a function of the time each (`acts.py` to `acts8.py`).
Nothing's keyed by hand and nothing's downloaded, so any of them can be changed by changing its lines.

1. `run.py` has Blender render one's pictures into `out/<name>` (not kept in the repository: half a gigabyte).
2. `bad.py` finds pictures that came out black, `jumps.py` where a loop jumps (a hit's meant to; its seam isn't).
3. `pack.py ../../../../crates/app/assets/casino/emotes` makes the reels Pyr plays (`pyr_engine::clip::Reel`): one each, the menu's and the bar's.

`reel-test.py` makes the little reel the engine's test plays.
