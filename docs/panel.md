# The panel

| Section | Rows | On the rail |
|---|---|---|
| Screen | energy saving (read from and written to the TV), turn the screen off (any key wakes it) | yes |
| Eco | the four energy saving levels as one press each, turn the screen off | off |
| Sound | sound output; Bluetooth devices (a level: refresh, the paired devices, connect or disconnect, the adapter) | yes |
| Bluetooth | the same rows as Sound -> Bluetooth devices | off |
| Power | turn the TV off, restart it; each behind a confirmation (Cancel focused) | yes |
| System | operating system, device, network, storage | yes |
| Tweaks | Switch app ID | off |
| Settings widget | language (TV settings by default, or English, Russian, German, Spanish, French, Polish, Serbian, Ukrainian); clock and date; theme (dark, contrast, 28 accents); background pictures and transparency; close when idle; panel (width, edge, window height, offset from the top, entrance); widgets (which sections the rail carries, their order, icon captions); notifications (top or bottom, alignment); reset; About | always, at the foot |

A section off the rail is switched on in Settings widget -> Widgets. The rows of the panel are
declared in `src/model.rs` (the web panel's `settings.js`); the options in `src/prefs.rs`.

- **The panel on the screen.** Against the right edge or the left one:
  - **width**, one of five sizes: XS 20%, S 25%, M 30% (the web panel's 576px, the default), L 40%,
    XL 50%. XS and S use the web panel's narrow metrics;
  - **window height**, up to 1080px (830px by default: about the web panel's 826px, the screen less
    its default bottom inset of 254px), and never lower than the rail needs to hold every section whole
    with its icon and caption (650px for the default rail, 890px for all eight sections; 510 and 670
    without captions). The sections shrink to fit; turning on more of them, the captions, the clock or
    the date raises the window;
  - **offset from the top**, 0-740px; it gives way to the height, so the panel stays on the screen.
    The panel stands on its edge, its outer corners square, as the web panel's are;
  - **entrance**: from its side, the other side, the top, the bottom, fade, pop, none.
- **The clock and the date** stand at the top and the foot of the rail, in the web panel's formats,
  at the TV's UTC offset (`com.palm.systemservice/time/getSystemTime`).
- **Keys.** Arrows, OK, Back (scancode 482) and the yellow button (488, leaves). The Magic Remote
  pointer: hovering moves the focus (a section of the rail opens), a click is OK, a click beside the
  panel hides the app, the wheel scrolls. A pointer that was already on the screen moves nothing until
  it is moved by 4px.
