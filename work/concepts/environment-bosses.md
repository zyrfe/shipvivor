# Environment bosses

Boss fights where the arena is half the fight. They come after the 17 rigs in
`crates/encounter/src/boss.rs` and avoid repeating them. Art is in `work/images/bosses/env/`.

## The constraint

She can't dodge or dash. Her verbs are:

- **Heading**: which way the bow points, and which beam faces the enemy.
- **Throttle**: speed, and so how tight and how long each turn is.
- **Orbit**: where she circles, and how wide.
- **Target**: what she shoots, the boss or the world around it.

Every attack below asks for one of those four. None asks for a reflex. As a rule, a
telegraph runs longer than half a turning circle at full speed. Then "I saw it and turned"
is always possible, and "I saw it and didn't turn" is on the player.

---

## 1. The Sleeping Isle

*Nods to: Darius's giant fish battleships, the aspidochelone (the island-whale sailors
moor to), Gradius's moai.*

**Setup.** A normal base round. You fight docks, factories and a lighthouse on a big island.
When the last dock goes, the island moves. It was the boss all along.

**Environment.** The base turns into her body. The shore batteries are her eyes, the
harbour mouth is her jaw, and the destructible features (pines, stacks, the lighthouse)
slide off as she lists. Everything you already flattened stays flattened, so a
thorough first half makes the boss easier.

**Attacks.**
- *Rolls over.* Birds flee and froth rings her for 4 s, then she lists 30° to one side. That
  beam's shore guns drown, and the other beam's guns rise high and fire plunging shots. Read
  which side is rising and circle to the low side.
- *Dives.* She sinks to her eyes and the suction pulls inward. Steam outward at speed, or
  drift into the bite ring. Uses the existing `Battle::current` whirlpool from the Maelstrom.
- *Breaches.* She surfaces somewhere else in the arena and throws a wave ring outward
  (see the Calver). The new spot is marked by bubbles first.

**Weak points.** The open jaw, only while it gapes in the dive-then-bite cycle, and the eyes.

**Phases.** 1: a base that fights back. 2: the island walks and lists. 3: stripped bare,
she breaches over and over.

---

## 2. The Calver

*Nods to: Shadow of the Colossus (the arena is the weapon), Gradius's volcano stages.*

**Setup.** A fjord head under a huge glacier face. At its foot sits a squat mortar
ship that keeps pounding the ice.

**Environment.** The glacier. Her mortars crack it, and each crack is drawn as a glowing
fissure. When a slab calves it sends **a wave front across the whole bay**.

**Attacks.**
- *Calving wave.* Fissures glow, the ice groans (a long low sound, which suits the user's
  ear for real sound), and a slab falls 3 s later. A steep wave crosses the bay at a speed
  you can read. Meet it **bow-on** and you pitch but keep firing. Take it **broadside** and
  you roll hard: guns lose their lay for several seconds, she takes flooding on the
  windward side, and a damaged ship risks capsizing (the founder rules already capsize
  toward the holed side). Here the turning circle is the dodge: turn in time.
- *Brash field.* Every calving leaves a spreading field of brash ice that slows ships.
  The arena fills up as the fight goes on.
- *Mortar arcs.* Ordinary telegraphed `Strike` rings, timed to land as the wave passes, so
  you choose between taking the wave well and dodging the shells.

**Exploit.** When she drifts under a cracked part of the face, **you shoot the glacier**.
The slab falls on her and does far more than your shells would.

**Phases.** Each gate pulls her back toward the face, so the waves come sooner and the
glacier gets more dangerous to both of you.

---

## 3. The Whaler (The Flensing Yard)

*Nods to: Moby-Dick turned inside out, MGS3's Shagohod tow, historic Arctic factory
whaling.*

**Setup.** A factory ship-fortress with a stern slipway, harpoon cannons and steam winches.

**Environment.** Cables. She harpoons things, you included, and drags them.

**Attacks.**
- *The leash.* A harpoon gun swings toward you for 2 s, with a glint and a clank, then
  fires. If it hits, she is hooked by a taut cable. **Circling becomes literal**: she can
  only orbit at cable length. Now the winch reels her in toward the slipway, where the
  flensing saws wait and do heavy damage.
  - Pull away at full throttle. The engine hurt/stall model gives a real strain sound, and
    the cable can snap.
  - Shoot the cable, a small target that bucks.
  - Or turn **into** her and pass close enough to put a broadside into the winch house.
  All three counters use a verb she already has.
- *The flail.* She harpoons an iceberg and swings it on a cable in a slow arc across
  the sea. The arc is painted in the sea shader (`paint_marks`) a full swing ahead. Stay
  inside the cable length or outside the berg's path.
- *Slipway launch.* Whale catchers, fast small boats, slide out of the stern to harpoon
  you as well. Two cables on you at once is the crisis moment.

**Weak points.** The winches. Each winch you destroy takes away one harpoon gun.

**Phases.** 1: one harpoon. 2: two harpoons and the flail. 3: the slipway opens, and catchers
come out with the saws spinning.

---

## 4. Fata Morgana

*Nods to: Psycho Mantis (reads your memory card, swaps your controls), the real Arctic
superior mirage that hangs ships upside-down in the sky.*

**Setup.** A flat calm, a low sun and a haze band. On the horizon, five copies of one
flagship with a prism mast, some stretched, some upside-down in the sky.

**Environment.** Light. The mirage hides her and lies to you.

**Attacks / gimmicks.**
- *Which one is real.* Only one copy throws a **real wake** and a **real shadow** (the sea
  shader already draws wakes at range, and shadows are in the water shader). The copies
  fire too, but their splashes never come. The real one's do. Learning to read wakes is
  the skill this fight teaches.
- *She reads you.* While her prism has line of sight, the teletype prints her taunts,
  **taken from your real run logs** in `work/runs/`: "YOU TURN TO STARBOARD 71 PER CENT OF
  THE TIME." "YOU FAVOUR THE NUMBER TWO TURRET." Then her shots are aimed for that habit.
  The counter is to break the habit, circle the other way. Ship smoke or burning oil
  (`pall.rs` already blinds enemy guns) breaks her line of sight and the reading stops.
- *Swaps your helm.* At gate 2 she "jams" your rudder repeater, and left is right
  for 8 s, telegraphed by a prism flash and the helm icon flipping. The fair counter, after
  Mantis's controller-port swap: **switch to emergency steering** with one key. It is
  slower but true. Prompt it at the moment of need, as the house rule says.

**Exploit.** Shoot the prism mast and the mirages collapse to the real ship for 10 s.

**Phases.** 1: copies on the horizon. 2: copies come in close and the helm swap starts.
3: the mirage turns her fleet into copies of *your* ship, and the sea flips upside-down
in the sky.

---

## 5. The Old Man of the Fog

*Nods to: MGS3's The End (the sniper duel in the forest, his scope glint, and his dying of
old age if you leave the game for a week), plus every sub-hunt movie.*

**Setup.** A fog bank over a field of tall icebergs. Somewhere among them a long, low,
white-painted monitor with one enormous long-barrelled gun.

**Environment.** Fog, bergs and sound.

**Attacks.**
- *One shot, from somewhere new.* A huge slow shell. The tell is a **lens glint** for 1.5 s,
  then the report, panned in stereo so you can hear the direction. After that he moves to
  another berg under the fog.
- *Gulls.* Wherever he moves, gulls lift off that berg. A small visual tell, easy to miss,
  worth looking for.
- *Bergs are cover for both of you.* His shells blow bergs apart, and so do yours. The
  arena thins out as the duel goes on, and hiding gets harder for him too.

**How you hunt.** Slow down. At low throttle your engine noise drops and the fog
thins around you, so you see further. At full speed you are deaf and blind but harder
to hit. Throttle **becomes the stealth dial**. Star shells or a searchlight fitting show
him at the cost of showing you.

**Easter egg.** If a save sits in this battle and the real clock moves on 7 days,
he dies of old age. The teletype reports it: "OLD MAN OF THE FOG DECEASED. NATURAL CAUSES."

**Phases.** 1: he alone. 2: decoy glints (mirrors on bergs). 3: he goes to rapid
fire and the fog starts to lift. He is out of time too.

---

## 6. The Grand Circuit

*Nods to: MGS3's Shagohod on the bridge, Bowser's axe, Metal Slug's train bosses.*

**Setup.** A wide lagoon ringed by a **causeway railway on stone trestles**. A
multi-truck railway battle-fortress runs round the ring. She circles, and **so do you**,
inside it.

**Environment.** The track. Her armour is too thick to hurt, but the bridge is not.

**Attacks.**
- *Broadside run.* She matches your orbit and runs beside you, every gun firing. You can
  change speed to get out of step, since she is fast on the straights and slow on the bends.
- *Rail mortar.* Plunging shots from a rail mortar truck land in rings. Same `Strike` as
  the others.
- *She reverses.* A whistle and a shower of sparks, then she runs the other way. Your
  lead goes wrong, which matters for the exploit.

**Exploit.** Shoot the **span ahead of her**: a lead-the-target puzzle on a huge
scale, using the lead triangle we already have. When a span drops she brakes. If she can't
stop, a truck goes into the lagoon. Each lost truck takes its guns with it. When the engine
herself goes in, phase 3 is a half-drowned locomotive firing from the shallows.

**Phases.** 1: a full train. 2: down to engine, tender and two trucks, and she starts
repairing spans with a crane truck (shoot it first). 3: in the water, steaming and
swinging her last turret.

---

## 7. The Thunderhead

*Nods to: Volgin (electric, and the rain makes him deadlier), Raiden's storm stages.*

**Setup.** A dreadnought under her own storm cell. Lattice masts carry spinning
anemometers and copper collector spheres.

**Environment.** Weather: wind, swell, rain and lightning.

**Attacks.**
- *Lightning.* The tell is **St. Elmo's fire** crawling on *your* mast tops for 3 s, a
  blue glow with a crackle. Then the strike hits the tallest thing nearby. You can't
  dodge it, but you can make sure you are not the tallest thing: steer close to a
  **lighthouse, stack or her own escort** in time. The destructible features from the
  island plan do this job, and once one is shot down you have lost a lightning rod.
- *Swell.* Her storm builds the sea up. Heavy swell spoils your gunnery on the beam
  (the same rolling model as the Calver), so bow or stern to the swell keeps your guns
  steady.
- *Wind shift.* The storm turns, and smoke cover and burning oil blow away. Fittings
  that rely on cover get a timer.

**Exploit.** Shoot her collector spheres. Each one lost means strikes look for her
own masts more often. Put out all of them and the storm turns on her.

**Phases.** 1: rain and rare strikes. 2: a gale and strikes twice as often. 3: the eye
passes over, dead calm for 15 s with her exposed (a big damage window), and then the far
wall of the storm hits.

---

## 8. The Tethered Overseer

*Nods to: Shadow of the Colossus's tall colossi (climb, cut, fall), the unbuilt
spotter-zeppelin idea from the boss list.*

**Setup.** A colossal armoured airship moored low over an archipelago by **four steel
cables** to winch houses on four small islands.

**Environment.** The islands and the cables. She can't be hurt by shells while she
holds steady, because she sits too high. Cut her cables.

**Attacks.**
- *Spotting.* Her searchlights and observers call fall of shot for the **shore
  batteries** on the winch islands. These are the existing staged shore guns, now led by a
  spotter, so every miss walks closer. Smoke breaks the spotting.
- *Bomb runs.* Bombs drop from her belly along a line marked on the sea. Turning off
  the line in time is the dodge.
- *Lurch.* When a cable is cut she swings toward the far side, and her shadow sweeps
  the sea with a bomb carpet under it. Read the swing and stay out of it.

**Exploit.** Each winch house is a small base: kill its guns, then its winch. When
the last cable parts she drifts downwind, loses height, and comes into gun range.
The last phase is a falling airship coming down on the sea.

**Phases.** One gate per cable. The order you pick changes how she swings.

---

## 9. The Tidewarden

*Nods to: Zelda's water temple (raise and lower the water), Metal Slug's Big Shiee
fought in dry dock.*

**Setup.** A tide dam across the mouth of a fjord, with a fortress on its crest.

**Environment.** Water level. She opens and closes sluices on a cycle.

**Attacks / cycle.**
- *Low tide.* The bay drains. Shoals, reefs, an old wreck and **rows of mines on bare
  sandbars** show up, and there is one winding deep channel. Grounding takes plating, so
  your orbit is limited to the channel. **But** her own lower belt is exposed above the
  waterline, so this is the time to do damage.
- *High tide.* She floods the bay. The shoals are covered (and invisible), the mines
  float up and drift, and her belt sinks back out of reach. Your orbit is free but she is
  hard to hurt.
- *The surge.* Opening the sluices sends a surge front out (the same reading as the
  Calver wave). The gates swing open for 3 s before the water comes.

**Exploit.** Shoot the sluice gates while they cycle. Jam one open and the bay
drains for good, which strands her own escort boats and leaves her belt exposed.

**Phases.** Each gate speeds up the cycle. 3: she blows her own dam to flood the
whole bay at once, and the last phase is a ruined fortress in a churning flood race.

---

## 10. The Weir

*Nods to: R-Type's moving stages (the stage carries you), 1943's battleship passes.*

**Setup.** A narrow strait with a fierce tidal race. A squat fortress sits on a
ledge midstream, with turrets facing both ways, log booms and mines.

**Environment.** The current, which carries you whether you like it or not.

**How it plays.** Each pass is a **strafing run**: the race carries you past
her fast, a few seconds of broadside each way. Between runs you claw back upstream
in the slack eddies along the cliffs, where her rear guns can reach you and
the booms push you toward the rocks. The current already exists (`Battle::current`).

**Attacks.**
- *Boom drop.* She lets a log boom go upstream of you. It drifts down at the
  speed of the current, so you see it coming for a long time, but it spans most of the
  channel. Pick your gap.
- *Mine release.* Mines ride the current down onto you. You can shoot them, and they can
  be swept into her too if you blow a boom in the right place.
- *Flood the eddy.* At gates she floods an eddy with fire (burning oil), so the
  way back is narrower.

**Phases.** 1: the race at medium speed. 2: faster, with booms. 3: the tide turns. The race
reverses, everything flows back the other way, and so does your plan.

---

## Wilder ones, for later

- **The Sorrow's River.** After the boss, the wrecks you sank this run rise as ghost ships
  in a slow current. Firing makes them solid. Drift through without shooting and you
  win. It needs nothing but the run's own kill list, and it would be a good quiet moment.
- **The Figurehead Cliffs.** Gradius moai, done straight: the giant figureheads of sunk
  dreadnoughts set into a cliff face, mouths opening to spit ring volleys. Silly in the
  best way. Could be a phase inside another boss.
- **The Boss in the Flowers.** A mirror match against a rival captain in **your own
  build**, at dawn in a field of pancake ice. The environment is a sea of ice "petals"
  that both wakes stir up, so you can read where she has been.

## What already exists to build on

| Need | Already in the game |
|---|---|
| Painted telegraphs | `seascape.wesl` `paint_marks`, the `Marks` uniform |
| Pull and race | `Battle::current` (Maelstrom whirlpool) |
| Bergs as walls, thrown | Crawler, Hurler |
| Mines that surface | Mine Mother |
| Staged shore guns | Fortress batteries, `boss/works.rs` |
| Blinding smoke | `pall.rs` |
| Destructible lightning rods | island Site plan (pines, stacks, lighthouse) |
| Taunts and reports | Teletype::send |
| Run habits (Fata Morgana) | `work/runs/<CODE>.log` |

New systems these would need: a **wave front** (Calver, Tidewarden, Sleeping Isle; one
system, three bosses), **tide level and shoals**, **cables** (Whaler, Overseer), **weather
and swell**, and **mirage copies**. The wave front is the best value: three bosses share it,
and it is the one that turns heading into the dodge.
