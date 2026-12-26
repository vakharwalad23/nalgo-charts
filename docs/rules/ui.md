# Ready-made UI

- The UI packages sit on top of the hosts. The engine packages never depend on them.
- A control shows only when the plugin behind it is present.
- No network calls. Saving goes through a small storage interface. An order is an event the app acts
  on.
- Colors, sizes and motion are tokens, with a dark and a light set. No raw values in a component.
- Every text can be translated. None is built by joining words.
- Contrast meets WCAG 2.2 AA. Color is never the only sign of up, down or a state.
- Everything works by keyboard, with visible focus. Dialogs hold the focus and give it back.
- Widths from 320 to 2560 px work. Touch targets are at least 40 px on touch devices.
- Loading shows a skeleton shaped like the content. Empty, error and loading states are designed.
- Motion explains a change, takes 120 to 240 ms and follows the reduced motion setting.
