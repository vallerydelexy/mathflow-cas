# study-calc-giac

Giac (the engine inside Xcas) as `study-calc`'s algebra backend.

- One `giac.exe` call per command, ~0.25 s measured; no persistent child, because
  Giac's readline console blocks after one line from a pipe.
- The transcript's banner and timing lines are stripped; the last line is the
  answer.
- The answer is parsed into our own values (`1/2` → an exact rational, `sqrt(2)` →
  our `√2`, `pi` → `π`). Giac's text never reaches the screen: an answer we cannot
  represent yet is reported as `Unparsed`, not printed.

```sh
STUDY_CALC_GIAC=/path/to/giac cargo test -p study-calc-giac
```

On Windows the default install path (`C:\xcas\giac.exe`) is found automatically.
Part of the `study-calc` workspace; not affiliated with Texas Instruments.
