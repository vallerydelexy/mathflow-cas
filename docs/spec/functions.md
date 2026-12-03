# Function coverage

The P2 gate is a matrix of what the device documents against what we implement.
This is the honest state: it lists what exists, what is measured, and what is not
there yet. Nothing here is silently missing — an unimplemented name answers
`unknown function: <name>`.

Measured conventions are marked **M** (checked on the device, see
`display.md`); **A** means "assumed, needs an oracle pass".

## Implemented (66 + entry commands)

| Family | Names | Exactness |
| --- | --- | --- |
| Trigonometry | `sin` `cos` `tan` | exact rationals at the measured degree/gradian values, decimal otherwise |
| Inverse trigonometry | `asin` `acos` `atan` | decimal, in the document's angle unit **A** (degrees for `asin(1)` → `90.` is unverified) |
| Hyperbolic | `sinh` `cosh` `tanh` | decimal |
| Powers and roots | `sqrt` | exact when it comes out even, `√n` symbolically otherwise **M** |
| Logarithms | `ln` `log(x)` (base 10) `log(x,b)` `exp` | decimal; `ln(e)` stays symbolic until the CAS simplifies it |
| Bases | Base = `dec`/`bin`/`oct`/`hex`; literals `0b1010`, `0o17`, `0hFF` | measured: with Base = Hex, `255` → `0hFF`, `10+6` → `0h10`, `0b1010` → `0hA`, `1010` → `0h3F2`, and a fraction keeps its form |
| Rounding | `floor` `ceil` `round` `sign` | exact on exact input; `round` is half away from zero **A** |
| Number theory | `mod` `gcd` `lcm` `factorial` `nCr` `nPr` | exact integers; `mod` is the non-negative remainder **A** |
| Aggregates | `min` `max` (variadic) | keeps the winning argument's exactness |
| Complex | `i` `conj` `real` `imag` `arg` `abs` | exact parts (`i^2` is `-1`, `abs(3+4i)` is `5`); only where Complex Format allows it **M** |
| Lists | `dim` `sum` `product` `mean` `median` `stdev`, and `{…}` literals | elementwise `+ - * /` on equal lengths; `mean`/`median` of exact input stay exact |
| CAS signs | `∫(f, x, low, high)`, `Σ(f, k, low, high)`, `∏(f, k, low, high)`, `lim(f, x, a)`, `seq(f, k, low, high)`, `eigenvals(matrix)` typed with the device's own signs; `Σ` with four arguments is the sum sign, a bare `sum(...)` stays the list function |
| CAS entry | `simplify(...)` `expand(...)` `factor(...)` `solve(eq[, x])` `diff(expr[, x])` `integrate(expr[, x])` `approx(...)` as typed | routed to the algebra system with the argument **as written**, so `solve(x^2-4=0, x)` keeps its `=` |
| Regression | `LinReg` `QuadReg` `ExpReg` | least squares on the normal equations; `LinReg` also reports `r²` |
| List operators | `sortA` `augment` | — |
| Distributions | `normPdf` `normCdf` `invNorm` `binomPdf` `chi2Cdf` `tcdf` `poissonPdf` `geometricPdf` | decimals; `erf` (A&S 7.1.26, normalised so `erf(0)` is 0), regularized gamma and beta by series/continued fraction; `binomPdf` is exact in its combinatorics |
| Matrices | `[1, 2; 3, 4]` literals, `det` `transpose` `identity` `inv` `rref` | `det` is exact when every entry is exact; `inv`/`rref` eliminate over floats and say `undef` for a singular matrix |
| Units | `_m _s _kg _A _K _mol _cd _g _Hz _N _J _W _C _V _Pa _min _h _ft _in _yd _mi _lb` | seven SI dimensions plus a scale; `+`/`-` convert into the left operand's unit and refuse unlike dimensions, `*`/`/` combine dimensions |

Every entry carries its arity (`Fixed`, `Range`, `AtLeast`), so `max(1,2,3)` and
`log(8,2)` report a real arity error rather than a wrong answer.

## Not implemented yet

Grouped by the device's own menus, in the order P2 will take them:

| Group | Examples | Blocked on |
| --- | --- | --- |
| Complex, remaining | `solve` over complex roots, polar format, complex `exp`/`ln` | polar printing; the arithmetics are in |
| Lists, remaining | `sortA`, `seq`, `augment`, `Σ` over a list | `seq` needs a lambda form in the parser |
| Matrices, remaining | `eigenvecs`, `rowAdd`/`rowSwap`, `norm` | eigenvalue vectors and row operations |
| Distributions, remaining | two-tailed `tcdf`, `invT`, `invChi2` | inverse forms of t and χ² need their own root finders |
| Regression, remaining | `SinReg`, `LogReg`, `PowerReg`, residual plots | more fits, and the device's statistics-page table shape |
| Constants | `c`, `g`, `h`, `G` | constants with units; the unit type is in |
| Finance | `tvmPv`, `npv`, `irr` | the numeric library's shape |
| Programming | `If`, `For`, `While`, local functions | the Program Editor (P7) |
| CAS entry, remaining | `seq` with a step, `Σ`/`∏` with a step, `lim` one-sided | each needs one more argument form |

## How to grow this

1. Add the entry to `FUNCTIONS` in `study-calc-eval` with its real arity.
2. Add golden cases to `fixtures/functions.toml` — exact ones for exact outputs.
3. If the device's convention is guessed, mark it **A** here and capture it in the
   next oracle batch.

The equivalence suite (`crates/study-calc-giac/tests/equivalence.rs`) covers the
symbolic side; this file covers the numeric one.
