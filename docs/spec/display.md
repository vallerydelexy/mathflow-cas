# Display and modes, measured on the device

Measured on **TI-Nspire CX CAS Student Software 5.4.0.259** (trial), CX II CAS
handheld, 2026-12-03, by typing into the real calculator window and reading the
result column. Screenshots: `fixtures/oracle/screens/`. Anything not listed here
is still an assumption, not a fact.

## The settings that decide everything

`File > Settings > Document Settings…`, as the trial's own new document ships them:

| Setting | Trial default | Values seen |
| --- | --- | --- |
| Display Digits | **Float6** | `Float`, `Float1`…`Float12`, `Fix0`…`Fix12` |
| Angle | **Radian** | Radian, Degree, Gradian |
| Exponential Format | **Normal** | Normal, Scientific, Engineering |
| Real or Complex Format | **Real** | Real, Rectangular, Polar |
| Calculation Mode | **Auto** | Auto, **Exact**, **Approximate** |
| CAS Mode | On | On, Off |
| Vector Format | Rectangular | |
| Base | Decimal | |
| Unit System | SI | |

Every golden must carry these, because the same input prints differently in each
combination.

## Calculation Mode

Same expressions, three modes, typed exactly as shown:

| Input | Exact | Auto (default) | Approximate |
| --- | --- | --- | --- |
| `1.5` | `3/2` | `1.5` | `1.5` |
| `0.1+0.2` | `3/10` | `0.3` | `0.3` |
| `1.5-3/2` | `0` | `0.` | `0.` |
| `2^0.5` | `√2` | `1.41421356237` | `1.41421356237` |
| `pi` | `π` | `π` | `3.14159265359` |
| `1/3` | `1/3` | `1/3` | `0.333333333333` |
| `2*3` | `6` | `6` | `6.` |

What that means for us:

- A **decimal literal is exact only in Exact mode**. In Auto it is an approximate
  value (`1.5-3/2` → `0.`), which is why the same keystrokes print `3/2` in one
  mode and `1.5` in another.
- **Symbolic results are normal**, not an edge case: `π` and `√2` are what Auto and
  Exact print. A model that can only hold rationals and floats cannot be faithful
  here — this is the P1 value-type decision, now measured rather than assumed.
- Approximate mode approximates *everything*, including integer arithmetic
  (`2*3` → `6.`).

## Display Digits

`Float` shows **12 significant digits**, not 14:

| Expression | Float | Float6 |
| --- | --- | --- |
| `2^0.5` | `1.41421356237` | `1.41421` |
| `pi` (Approximate) | `3.14159265359` | `3.14159` |
| `1/3` (Approximate) | `0.333333333333` | `0.333333` |

So `Float` = 12 significant digits; `FloatN` = N significant digits. The trial's
own document ships `Float6`, which is why an unwary capture session records
6-digit results as if they were the device's.

## Display Digits does not reach exact values

Measured with **Display Digits = Fix 2**, **Calculation Mode = Auto**:

| Input | Result | What it shows |
| --- | --- | --- |
| `1/3` | `1/3` | an exact fraction keeps its form |
| `1/8` | `1/8` | same |
| `22/7` | `22/7` | same |
| `pi` | `π` | a symbol keeps its form |
| `2^0.5` | `1.41` | an approximate result obeys the digits setting |
| `1.0/3` | `0.33` | a decimal literal is approximate, so it obeys |
| `0.1+0.2` | `0.30` | `Fix` **pads** to the digit count, it does not trim |
| `1/3*3` | `1` | exact stays exact: the display never rounds the stored value |

So Display Digits is a presentation rule for **approximate** values only. The
value keeps its kind, and an exact answer is not silently decimalised by a
formatting setting. This is the opposite of what we assumed when the item was
opened as a defect; the engine was already right.

## When the exponent form appears

Neither threshold was what we assumed (`< 1e-5`, `>= 1e14`):

| Input | Result | Note |
| --- | --- | --- |
| `0.01` | `0.01` | decimal |
| `0.001` | `0.001` | decimal |
| `0.0001` | `1.E-4` | exponent: `\|x\| < 1e-3` |
| `0.00001` | `1.E-5` | |
| `1.5*10^9` | `1500000000.` | 10 digits before the point |
| `1.5*10^10` | `15000000000.` | |
| `1.5*10^11` | `150000000000.` | 12 digits, still decimal |
| `1.5*10^12` | `1.5E12` | exponent: `\|x\| >= 1e12` |

Format details: `E` is uppercase with no `+` sign (`1.5E12`, `1.E-4`); a whole
mantissa keeps its **trailing dot** (`1.E-4`) because it is approximate; an
approximate whole number keeps its dot too (`1500000000.`, `6.`).

## Undefined results

Three different shapes, not one:

| Input | Result column | Shape |
| --- | --- | --- |
| `1/0` | `undef` | bare word, no quotes |
| `0^-1` | `undef` | bare word |
| `sqrt(-1)` (Real format) | `"Error: Non-real result"` | quoted text as the value |

Nothing pops a dialog; the answer is a value in the result column. Our CLI
already prints errors to stderr — the device prints `undef` on the screen, so the
UI layer must render these as values.

## Precedence, confirmed

| Input | Result | Meaning |
| --- | --- | --- |
| `6/2(1+2)` | `9.` | implied multiplication has the **same** precedence as `/`, left to right |
| `1/2*4` | `2.` | same |
| `-2^2` | `-4` | `^` binds tighter than a leading minus |
| `2^3^2` | `512` | `^` is right-associative |

(The entry line prints implied multiplication as `·`, and the space bar on the PC
keyboard types that same `·`, which is why `2 3` arrives as `2·3`.)

## Still unmeasured

- `Float1`…`Float12`, `Fix0`…`Fix12` exact rounding (half away from zero?).
- Exponential Format = Scientific / Engineering.
- Degree and Gradian templates beyond the ones already in the golden corpus.
- Complex format, units, lists, matrices, and the `.tns` page XML.
