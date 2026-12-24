# Fonts

State of 2026-12-23, all under the SIL Open Font License 1.1, checked: real
TrueType, all Russian letters, embedding allowed (`fsType` 0), not variable. One file for each weight.

| Family | Weights here | From |
|---|---|---|
| Ysabeau Office | 400, 500, 600 | github.com/CatharsisFonts/Ysabeau |
| Spectral | 300, 400, 500, 400 italic | github.com/google/fonts |
| Sofia Sans | 500, 600, 700, 800 (no 400) | github.com/lettersoup/Sofia-Sans |
| Sofia Sans Extra Condensed | 900 | github.com/lettersoup/Sofia-Sans |
| Unbounded | 700 | github.com/w3f/unbounded |
| Literata | 400, 600, 400 italic | github.com/googlefonts/literata |
| Yeseva One | 400 | github.com/google/fonts; instead of Playfair Display 900, which exists only as a variable font |

The old family name (name record 1) of the weights other than 400 and 700 is another one ("Sofia Sans ExtraBold"), the
typographic one (record 16) is as in the table. Ysabeau Office and Spectral have old-style figures by default: ask
for `lnum`; Ysabeau Office has no `tnum`.
