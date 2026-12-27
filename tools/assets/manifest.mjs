// Every picture in the app, as prompts. `node generate.mjs [name ...]` makes them.

const STYLE = `Late-Roman and early-Byzantine mosaic in the manner of Ravenna: hand-cut glass smalti and marble tesserae,
every tessera clearly visible, slightly irregular squares, laid in flowing rows that follow the contours of the forms,
thin pale grey mortar between them. Strict palette: deep lapis blue, blue-black, malachite green, warm gold,
coral rose, pale sky blue, limestone white. Flat, frontal, evenly lit like a museum photograph.
No perspective, no cast shadows, no lettering, no signature, no modern objects.`

const beast = (subject) => ({
  size: '1024x1024',
  quality: 'high',
  width: 720,
  prompt: `${STYLE}
Subject: ${subject}. One animal only, large, centred, filling about 70% of the picture, lively and characterful, with
a strong silhouette. The ground behind it is plain deep lapis blue tesserae laid in concentric circles around the
animal, running unbroken off all four edges, with a few scattered single gold and limestone tesserae like stars.
Keep the four corners empty: the picture will be cropped to a circle.`,
})

const instrument = (subject) => ({
  size: '1024x1536',
  quality: 'high',
  width: 760,
  prompt: `${STYLE}
Subject: ${subject}, shown upright, whole, exactly frontal, centred, headstock at the top and body at the bottom, with
a narrow margin all round. Correct construction and the correct number of strings. The ground is plain limestone white
tesserae laid in rows that ripple outward from the instrument, with a few scattered sky blue and gold tesserae.`,
})

const sheet = (names, subjects) => ({
  size: '2048x1536',
  quality: 'high',
  background: 'transparent',
  grid: { columns: 4, rows: 3, names },
  prompt: `A sheet of 12 separate small mosaic emblems on a fully transparent background, in an exact grid of 4 columns and
3 rows. Each emblem is centred in its own cell with generous empty space around it, and never touches a neighbour.
Every emblem is a bold, simple, instantly readable silhouette built from FEW, LARGE hand-cut tesserae (about 60 to 90
each) with thin dark blue-black joints and a solid blue-black outline row, so that it still reads when shown very small.
All are drawn by the same hand at the same scale and visual weight. Strict palette: lapis blue, malachite green, warm gold,
coral rose, sky blue, limestone white. No frames, no circles behind them, no lettering, no numbers, no shadows.
In reading order, left to right, top to bottom:
${subjects.map((s, i) => `${i + 1}. ${s}`).join('\n')}`,
})

export const MODEL = 'gpt-image-2.5-sunburst-2026-09-08'

export const assets = {
  'icons-play': sheet(
    ['play', 'pause', 'loop', 'slower', 'faster', 'click', 'melody', 'backing', 'harmony', 'listen', 'clean', 'again'],
    [
      'a human hand in profile with finger and thumb plucking one vertical gold string',
      'an open flat human hand, palm forward, laid across three horizontal gold strings to silence them',
      'a serpent curled in a ring biting its own tail',
      'a tortoise walking, side view',
      'a hare at full stretch run, side view',
      'a woodpecker clinging to a short piece of upright tree trunk, beak touching the wood',
      'a small songbird with its beak wide open, singing',
      'a squat frog, front view, throat puffed out',
      'two swans facing each other with necks curved',
      "a hound's head in profile with one ear raised, listening",
      'a laurel wreath, open at the top',
      'an ox walking, side view, head lowered',
    ],
  ),
  'icons-work': sheet(
    ['compose', 'library', 'recording', 'print', 'download', 'up', 'down', 'simplify', 'ornament', 'lilt', 'remove', 'home'],
    [
      'a spider at the centre of a round web',
      'a domed woven beehive with two bees',
      'a large spiral triton sea shell',
      'an octopus with curling arms',
      'a two-handled amphora',
      'a bird flying steeply upward, wings raised',
      'a kingfisher diving steeply downward, beak first',
      'one single feather, upright and slightly curved',
      'a peacock with its tail fanned open',
      'a goat leaping, side view',
      'a crow in flight carrying one square gold tile in its beak',
      'a snail with a round shell, side view',
    ],
  ),
  orpheus: {
    size: '2688x1152',
    quality: 'high',
    width: 2400,
    prompt: `${STYLE}
A wide panoramic frieze. Right of centre, Orpheus, a young man in a Phrygian cap and a tunic with a gold hem, sits on a rock and
plays a seven-stringed lyre with a tortoiseshell body. Animals have gathered to listen and all turn towards him: a fox, a
heron, a hare, a stag, an owl on a small tree, a tortoise, a wolf lying down, a lynx, a hedgehog, two small songbirds. They are
spaced out rhythmically across the full width like notes on a staff, each a clear silhouette. The left third is
almost empty: only plain deep lapis blue tesserae, a few gold stars and one small bird. The whole ground is deep lapis blue tesserae
with scattered gold stars. The lowest strip is a simple band of malachite green ground with a few flowers.`,
  },
  'beast-hare': beast('a long-eared hare sitting up on its hind legs, ears raised'),
  'beast-fox': beast('a red-coral fox curled round, looking back over its shoulder'),
  'beast-heron': beast('a grey-blue heron standing on one leg among three reeds'),
  'beast-stag': beast('a stag with branching gold antlers, head turned'),
  'beast-owl': beast('a small owl facing forward with huge gold eyes'),
  'beast-tortoise': beast('a tortoise seen from above, its shell a pattern of green and gold plates'),
  'beast-wolf': beast('a wolf with its head thrown back, howling'),
  'beast-dolphin': beast('a leaping dolphin, curved like a bow, with two small waves'),
  'beast-lynx': beast('a spotted gold lynx, crouching, with tufted ears'),
  'beast-hedgehog': beast('a hedgehog, side view, its spines a fan of gold and white tesserae'),
  'instrument-classical-guitar': instrument('a classical guitar with six strings and a round inlaid rosette'),
  'instrument-octave-mandolin': instrument(
    'an octave mandolin: a long neck, a teardrop flat-topped body, an oval sound hole, eight strings in four close pairs, eight tuning pegs',
  ),
  'instrument-mandolin': instrument(
    'a Neapolitan bowl-back mandolin: a short neck, an almond-shaped body, eight strings in four close pairs, a dark pickguard beside the oval sound hole',
  ),
  'instrument-ukulele': instrument('a soprano ukulele: a small figure-of-eight body, a round sound hole, four strings, four tuning pegs'),
}
