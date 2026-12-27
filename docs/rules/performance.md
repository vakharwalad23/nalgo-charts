# Performance

Speed is the product. These rules are why it is fast.

## Work per frame
- A tick on a plain chart allocates nothing. A crosshair move makes 2 small allocations, and a drawn
  frame about 20 to 50, more with indicators. Most are the texts of labels. Their number does not grow
  with the bars, and `make bench-check` fails when it grows at all.
- A tick, a hover or a pan touches only visible bars.
- A frame is drawn in layers. A tick redraws only the live and top layers. The base is rebuilt only
  when its key changes, so scales move in steps while a bar forms.
- Nothing is drawn while nothing moves.
- Smooth motion only glides what is drawn. Values, alerts and legends are always the real ones.

## Size of the web module
- Value labels avoid the standard float code. Float `format!`, float `parse` and `f64::clamp` with
  bounds known only at run time each add about 10 KB. Use the number module.
- Modules that draw every frame build at `opt-level = 3`. A module that runs once per load and once per
  tick is built for size.

## Changing a hot path
- Measure before and after, on the same machine, and put both in the commit body.
- More than 5 percent slower or 2 KB (gzip) larger needs a reason the maintainer accepts.
- Check the feel in a real browser and on a device. Tests have passed while smoothing was silently
  off.
- No speed claim in docs, a commit or a package page without a number and the way to repeat it.
