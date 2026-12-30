# Melodic notation (piano, guitar, synth)

Tokens separated by spaces: `note:length`. Length is in sixteenths. `-:4` is a rest of four, `+` joins
notes that sound together, `|` separates bars.

    A3:4 -:2 C4+E4:10 | G3+B3+D4:16

In 4/4 a bar is 16 sixteenths; in 3/4 it is 12. Always write the `|`, and count every bar: its
lengths must add up exactly. Lengths such as 2, 4, 6, 8, 12 and 16 are easier to add.
C4 is middle C. A note cannot overlap the next token, so an arpeggio that must ring uses short
lengths and relies on the release of the instrument. A pattern has exactly 1, 2, 4 or 8 bars.

# Drum notation

One character per sixteenth, 16 per bar in 4/4: `X` strong, `x` normal, `o` soft, `g` ghost,
`.` silence, `2`, `3` or `4` a roll of that many hits. Group them in fours
to count them.

    kick   X... .... ..x. ....
    snare  .... X... .... X..g

A shorter row repeats until the longest one ends, so a hi-hat can be one bar and the kick four.
The only sounds are kick, snare, closedHat, openHat, clap, rim, lowTom, midTom, highTom, crash and
ride.

`swing` delays the offbeat sixteenths, from 0 to 60.
