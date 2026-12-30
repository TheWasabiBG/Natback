# Natback: the plan

Status: approved on 30 December 2026.

## What it is for

Some routers don't let you reach your own internet address from inside your home. Friends can join your game
server, but you can't. Natback runs on the PC you play on, and lets you join with the same address your friends use.

Tested on 30 December 2026 with Astroneer (Steam): joining from home worked, and stopped working when the test was
switched off. The finished app was then tried with the same game, and worked. Switching off by quitting, a crash of the
window and a crash of the service all gave the address back.

## Decided

- **Window:** one big switch. An Advanced setting keeps it and adds a list where each server has its own switch.
- **Adding a server:** type a name, the server's home address and its port or ports.
- **Permission:** Windows asks once, when installing.
- **Pop-up:** a small window of one size, with only a close button.
- **Start with Windows** and **Start minimized** are settings.
- **Closing the window** opens a page with Minimize, which keeps Natback running in the tray, and Quit. The X on that
  page goes back. Quit is in the tray too.
- **Language:** Rust.
- **Licence:** MIT. **Name:** Natback.

- The window is made with Tauri and Svelte. Natback is its own project and shares nothing with other apps.
- UDP and TCP are both passed on for every port, so nobody has to know which one their game uses.
- Several servers can be on at once. Two that are on can't share a port, and Natback says so.
- The internet address comes from api.ipify.org, is checked again regularly, and is followed when it changes.
- On another network, such as a phone hotspot, Natback lets go of the home's address, so the normal way works there.
- Start with Windows is off until the user turns it on.
- Natback's own code. Retroflect does a different job and has a GPL licence, so nothing is taken from it.

## How it works inside

- **Background service:** installed once with administrator rights. It finds the public address itself, adds it to the
  loopback interface as a /32 that doesn't survive a restart, and relays the ports. It only does so while the window's
  program is connected, so quitting or a crash undoes it.
- **Window:** runs without administrator rights. It sends the service the server list and the on or off choice, and
  shows the state.
- **Safety:** the service only listens on the public address, never on all addresses. It only passes traffic to home
  addresses, checks everything the window sends, and only takes commands from this PC. Its file is always kept in
  Program Files, where only administrators can change it, wherever the app is installed.
- **Clean-up:** the service removes the address when switched off or stopped, and any it noted before a crash when it
  starts. Uninstalling removes the service and the address.
- **VPNs:** after taking the address, the service checks that the internet still works, and backs off if not.
- **UDP:** one server-side socket per client, closed after two quiet minutes.

## Motion

Times and curves are named in `src/calm.css`; the movements are in `src/app.css`. Use those names, never a new number.

| What | Time | Curve |
|---|---|---|
| Buttons shrink to 0.97 while pressed, icons to 0.9 because they are so small | 150 ms | out |
| Switches and colours | 150 to 200 ms | out |
| A page further in slides in from the right | 250 ms | out |
| A page further back slides in from the left | 200 ms | out |
| A box with a mistake shakes once, when Save is pressed and never while typing | 360 ms | in and out |
| The name of an icon shows after 500 ms, or at once if another was just showing | 100 ms | out |
| The power sign breathes while turning on | 1.6 s | in and out |

- The old page leaves at once, so nobody waits for a movement and quick clicks can't pile up.
- Only position, size and opacity move. Nothing uses `transition: all`.
- The theme button fades the whole window from one theme to the other in 350 ms, as one picture; fading every colour was
  jerky. A click meanwhile ends the fade and still counts. When Windows itself changes between light and dark, every
  colour changes at once. All of this is in `src/theme.js`. The button's moon grows into a sun meanwhile, and its
  rays come one by one, clockwise.
- With Reduce Motion on in Windows, nothing moves; `calm.css` does this for the whole window.
- Natback has no dialogs, menus, drawers, carousels, drag gestures, foldable parts, long pages or passwords, so it has no
  motion for them.

## Ways considered

1. **Address plus relay (chosen).** Proven in the test, and needs no driver.
2. **A network driver such as WinDivert.** No relay needed, but it adds a third-party driver that some anti-cheat and
   antivirus programs may object to.
3. **A prompt at each start instead of a service.** Simpler, but not wanted.

## Not in the first version

Game presets, automatic updates, a different port outside and inside, phones and consoles.

## Limits and things not tested yet

- While it is on, anything else on this PC that uses the home's internet address reaches this PC instead of the router.
- Microsoft Store versions of games may not work, because Windows restricts them.
- A server on the same PC as the game, long play, sleep and wake, TCP games and games with anti-cheat are untested.
- Without a paid certificate, Windows may warn people when they first run the download.

## Tests

The relay: two players at once, answers to the right player, large packets, quiet players dropped, TCP both ways, and
never listening on all addresses. The service: clean-up after a crash. Then a real join in Astroneer.
