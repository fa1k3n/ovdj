# The label

**Draft. The CE mark is not to be put on any box, carton, picture or page before the [declaration](declaration-of-conformity.md) is signed.**

## On the box

Underneath, so that it stays readable: printed or engraved, not on something that falls off.

```
OV DJ box                          [CE]  [bin]  [indoors]
Model:   [OVDJ-BOX-1]
S/N:     [OVDJ1-YYWW-NNNN]
Input:   5 V ⎓ 3 A      Use only the supplied power supply
[Manufacturer's name]
[Postal address, one place]
```

| | Why | State |
|---|---|---|
| CE mark | RED Articles 19 and 20: visible, readable, lasting. At least 5 mm high; radio equipment may have it smaller if it can still be read | **Not before the declaration** |
| Crossed-out bin | WEEE, Article 14 | Ready to draw |
| Model and serial number | RED Article 10(6) | **Person** chooses the form. The proposal: year and week, then a number |
| Name and postal address of the manufacturer | RED Article 10(7) | **Person** |
| 5 V ⎓ 3 A, only the supplied power supply | Safety | The most that the power supply gives. **Test:** what the box takes |
| Warning for the coin cell | See M5 in the [risk assessment](risk-assessment.md) | **Person** and the lab: the wording and the sign |

The notified body's number stands after the CE mark only if RED Annex IV (full quality assurance) is used.

**Free software (GPL-3.0, section 6).** On the card that comes with the box, or on the label if there is room:

```
This box runs free software, under the GNU GPL version 3 and other licences.
The source of your version, and how to run your own: Setup › OV DJ Engine at http://ovdj.local,
github.com/fa1k3n/ovdj, or write to johan@falkenproduktion.se. We send the source for what
the sending costs, for three years after the sale and for as long as we support the box.
```

The card cannot say the version, as the box is updated: the box's own page does. **Person:** the three years are a promise to everybody who asks; [release.md](../docs/release.md#the-source-of-a-release) says what
has to be kept for it.

**Do not** put the Wi-Fi password on this label. Each box makes its own at the first start and shows it on the display.

## Beside the sockets

As in the design: SCORE, LAN, L, R, 5V, POWER, ANT. Add to SCORE its voltage, and that it is not for a telephone: `[__] V DC, no phone line`.

## On the carton

- CE mark (RED Article 20(1)), the same model and serial number, the manufacturer's name and address
- "Indoor use only" and the countries, if the sign for restrictions is needed (RED Article 10(10)). **Person**
- The signs for sorting the packaging. **Person**
- The text on free software above, if it is not on the card inside

## A list of the boxes

For each serial number: the date, the software's version, the parts that differ, the scoreboard voltage it is set for, and who has it. It is needed to call boxes back. It has names in it, so it is kept outside
this repository.
