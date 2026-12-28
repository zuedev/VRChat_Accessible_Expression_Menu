# Milestone 1 test (Windows)

## Set up

1. Upload a plain SDK avatar with one synced Bool named `TestToggle`, default
   off, that shows or hides an object. Add it to the expression menu as a Toggle.
2. Start VRChat in Desktop mode, windowed, with no `--osc` launch option. Wear
   the avatar and turn on OSC in the Action Menu.
3. Start the app. Windows Firewall may ask about network access. Try **Cancel**
   first, and note whether the app still connects.
4. The app should say "Connected" and show an ID starting with `avtr_`.

## Connection

| # | Do this | Expect |
| --- | --- | --- |
| C1 | Click **Use this** with `TestToggle` in the box | State is "unknown" or matches the game |
| C2 | Click **Turn on**, then **Turn off** | The object follows, and the state changes from "sent" to "on" or "off" |
| C3 | Flip the toggle in VRChat's own menu | The app shows the new state |
| C4 | Change to another avatar and back | The avatar ID follows, and the toggle works again |
| C5 | Repeat C2 while another OSC app holds port 9001 | Same as C2 |
| C6 | Restart VRChat with the app still open | "Looking for VRChat", then "Connected" |

If C2 stays on "sent" while the object does change, VRChat does not report our
own changes back. Please note it.

## Focus

Run F1 to F5 in the normal window. Then click **Keep focus in VRChat**, click the
VRChat window once, and run F1 to F4 again. Do both with VRChat windowed and
borderless.

| # | Do this | Question |
| --- | --- | --- |
| F1 | Walk forward with a gamepad and click **Turn on** | Does walking continue? |
| F2 | Hold W and click **Turn off** | Does walking continue? |
| F3 | With VRChat focused, move the mouse to the app | Can you reach it without Alt+Tab or opening a menu? |
| F4 | Minimise and restore the app | Does VRChat lose focus? |
| F5 | With VRChat in the background, click **Turn on** while using the gamepad | Does the toggle arrive, and does the gamepad still work? |

In "keep focus" mode, a pass is a log with "Clicked Turn on. Focus is on: VRChat"
and no "Focus moved" line near it.

## Send back

- The result of each numbered step.
- `focus.log`, from the path shown in the app. It names only VRChat, this app and
  "another program". It starts fresh each time the app starts, so copy it first.
