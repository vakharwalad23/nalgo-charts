# Architecture

- The core knows no plugin. It defines the interface plugins implement and calls it.
- Plugins do not know each other. What two of them share is a crate below both.
- Dependencies point one way: hosts -> facade -> plugins -> core. Nothing points back.
- The engine does no I/O, reads no clock, spawns no thread and uses no global state. Time, bars, input
  and locale come from the host as plain values.
- Drawing goes through `Painter`. The engine knows no canvas, no GPU and no widget.
- Hosts are thin. They pass input in, draw what comes out and hand events on. New behavior goes into
  Rust first, with its tests, so every platform gets it.
- What a user can turn off costs nothing while it is off: no code in a build without it, no work in a
  frame without it.
- Settings are values with defaults defined once. No magic numbers in the middle of code.
