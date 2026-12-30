# The CE file for the OV DJ box v1

**Draft. The box is not CE-marked, not tested and not for sale.** These documents support a later assessment. They do not certify anything, and
they are not legal advice: a qualified person goes through them before anything is sold.

The product is the box: hardware, software and power supply together. OV DJ on somebody's own computer is not covered here.

## What is here

| File | What it holds | State |
|---|---|---|
| [technical-file.md](technical-file.md) | What the box is, its parts, drawings, versions and support | Draft. Drawings and several suppliers' papers are missing |
| [risk-assessment.md](risk-assessment.md) | What can go wrong, and what is done about it | Draft. Needs tests, and a person to accept what is left |
| [cybersecurity.md](cybersecurity.md) | The software against EN 18031-1 and -2, clause by clause | Draft. Six issues for the software came out of it |
| [user-guide.md](user-guide.md) | What goes with the box: safety, installation, technical data | Draft, in English |
| [declaration-of-conformity.md](declaration-of-conformity.md) | The EU declaration, with its blanks | Draft. **Unsigned, not valid** |
| [label.md](label.md) | What stands on the box and its carton | Draft |

The same marks are used in all of them:

| Mark | Meaning |
|---|---|
| **Supports** | What is built speaks for the requirement. Nobody independent has checked it |
| **Gap** | Something has to change first; there is an issue |
| **Test** | Only a measurement or a test can tell |
| **Person** | A decision, a judgement, or a paper that somebody must get |

## The rules

Read in the law's own text on 2026-12-29. **Person:** a qualified person confirms the list.

| Rule | Why it applies | From |
|---|---|---|
| [Radio Equipment Directive 2014/53/EU](http://data.europa.eu/eli/dir/2014/53/oj) (RED) | The box has Wi-Fi. RED then also covers electrical safety and EMC, in place of the directives for those | Now |
| [Delegated Regulation (EU) 2022/30](http://data.europa.eu/eli/reg_del/2022/30/oj): RED's cybersecurity, Article 3(3)(d), (e) and (f) | The box can communicate over the internet: (d). It handles personal data: (e). It moves no money, so not (f) | 1 August 2025 until 10 December 2027, when the Cyber Resilience Act takes over ([(EU) 2026/339](http://data.europa.eu/eli/reg_del/2026/339/oj)) |
| [RoHS 2011/65/EU](http://data.europa.eu/eli/dir/2011/65/oj) | Electronics | Now |
| [Cyber Resilience Act (EU) 2024/2847](http://data.europa.eu/eli/reg/2024/2847/oj) | A product with software | Reporting (Article 14) since 11 September 2026; all of it from 11 December 2027 |
| [General Product Safety (EU) 2023/988](http://data.europa.eu/eli/reg/2023/988/oj) | Only if consumers are likely to use it, and only for risks that the rules above do not cover | Now, if so. **Person** |
| [Ecodesign, off and standby (EU) 2023/826](http://data.europa.eu/eli/reg/2023/826/oj) | **Not in the plan before.** Its list has "other equipment for the purpose of recording or reproducing sound" under consumer equipment. Limit in off mode 0.50 W, and 0.30 W from 9 May 2027 | Now, if it applies. **Person** |
| [Batteries (EU) 2023/1542](http://data.europa.eu/eli/reg/2023/1542/oj) | The CR1220 cell of the HAT's clock. From 18 February 2027 the user must be able to take it out and replace it (Article 11) | Now, in steps |
| [WEEE 2012/19/EU](http://data.europa.eu/eli/dir/2012/19/oj), in Sweden förordning (2022:1276) | Producer responsibility for electronics: register with [Naturvårdsverket](https://www.naturvardsverket.se/vagledning-och-stod/producentansvar/producentansvar-for-elutrustning/), report each year. [Batteries](https://www.naturvardsverket.se/vagledning-och-stod/producentansvar/producentansvar-for-batterier) have a registration of their own | Before the first sale |
| Packaging: [(EU) 2025/40](http://data.europa.eu/eli/reg/2025/40/oj) | The carton. Not looked into yet | **Person** |

In Sweden PTS looks after radio equipment. Its rules ([PTSFS 2023:2](https://pts.se/contentassets/01256db98b1e4fcca26faabe4a375917/ptsfs-2023-2-om-radioutrustning-konsoliderad.pdf)) take instructions
and safety information in Swedish or English.

### How the box may be assessed

- **Safety, health and EMC** (RED Article 3(1)): the manufacturer may do it (Annex II), with or without harmonised standards.
- **Radio and cybersecurity** (Article 3(2) and 3(3)): the manufacturer may do it alone **only where harmonised standards listed in the Official Journal are
  followed in full**. Otherwise a notified body has to take part (Article 17(4)).
- EN 18031-1 and -2 are [listed with limits](http://data.europa.eu/eli/dec_impl/2025/138/oj). The one that matters here: they give no presumption of conformity
  if the user is allowed not to set and use any password. The box must keep to that; see [cybersecurity.md](cybersecurity.md).

### Before or after 11 December 2027

Each box counts by the day that it is placed on the market. Before that day: RED with 2022/30, and the reporting of the Cyber Resilience Act.
From that day: the whole Act, with a support period of at least five years unless the box is expected to be used for less. Boxes sold earlier come under
the whole Act only if they are changed substantially.

## Decisions that are waiting

All of these are for the owner, some with a qualified person.

1. **Which design is v1?** The issue (#648) and the build sheet of 2026-12-29 have the OV DJ HAT. [Acceptance test G14](../docs/acceptance-test.md) has the design
   as frozen on 2026-12-28, with a USB sound card and no HAT. This file describes the HAT. The card image does not support it yet (#670).
2. **USB Wi-Fi or the Pi's own?** The issue proposes the Pi's own, for its "modular radio approval". The Pi 4 has an [EU declaration](technical-file.md#parts) and
   that helps, but **the EU has no modular approval that carries over to the finished product**: whoever builds the radio into a product answers for the whole. The
   Pi's own assessment can be used again as far as the radio, its antenna and its surroundings are as Raspberry Pi assessed them. A case with carbon fibre and a steel plate may
   change that. For the USB adapter no declaration has been found, and its antenna is a separate choice.
3. **Lending out pilot boxes.** The issue says that a written pilot agreement keeps them from being placed on the market. **Do not rely on that before a
   qualified person has agreed.** RED defines "making available" as any supply for use in the course of a commercial activity, "whether in return for payment or free of
   charge", and the first time is "placing on the market" (Article 2). A free loan to a club may count.
4. **Who is the manufacturer?** The legal name and postal address stand on the box, in the guide and in the declaration.
5. **How long is the box supported?** See [technical-file.md](technical-file.md#updates-and-support).

## What is left

| | What | Who |
|---|---|---|
| 1 | The decisions above | The owner |
| 2 | `ovdj-hat-spec.md`, the HAT's schematic and layout, the DXF files and the CAD model into the repository | The owner |
| 3 | The papers of the suppliers that are marked missing in the [parts list](technical-file.md#parts) | The owner |
| 4 | The software issues: #664 and #666 to #669 for security, #670 for the HAT | Software |
| 5 | The heat test and the rest of [G14](../docs/acceptance-test.md) on a box as built, and the power in off mode | The owner, with a box |
| 6 | Freeze the parts list | The owner |
| 7 | EMC, radio and safety tests at a lab, first a short pre-scan | A lab |
| 8 | Go through all of this, complete the declaration, sign it, put on the label | A qualified person and the manufacturer |

## Keeping it

- A change of a part, a drawing or the radio, or of what the software does with security, changes this file **in the same pull request**.
- For each version that is sold, the file as it was is kept with its git tag. The file and the declaration are kept for 10 years after the last box was placed on
  the market (RED Article 10(4)).
- **The repository is public.** Test reports, suppliers' papers under a licence, addresses and signatures are kept outside it, and named here.
