# Compared with 0.3 (web)

The look and the rows follow the 0.3 web panel; only the app moved: there is no helper service.

**Left out**
- **Debug** (its app lists need `listApps`, which the jail refuses).
- **Autostart and the keep-alive** (an init script, root only).
- **Request privileges and Application type**: there is no helper service to elevate, nor a web app's
  window to change.
- **The panel's insets** (two sliders): the dock's offsets and a fixed height instead.
- **Bulgarian, Croatian, Portuguese and Chinese.**

**Different**
- **Language:** the TV's language by default instead of English.
- **Width:** five sizes instead of a slider.
- **Transparency:** applied element by element, not to the layer as a whole.
- **The Bluetooth section** reads its devices when it is entered (in the web panel it does not).
