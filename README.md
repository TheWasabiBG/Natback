# Hairpin

Join your own game server from inside your own home.

You host a game server at home. Your friends can join it, but you can't: the game only takes your internet address, and
your router won't let you use that address from inside your home. Joining over your phone's hotspot works, but nobody
wants to do that every time. Hairpin fixes it on the PC you play on.

**Only use Hairpin if you can't join your own server from home.** If you already can, you don't need it.

## How to use it

1. Download the installer from the [releases page](../../releases) and run it on the PC you play on, not on the server.
   Windows asks for permission once. It may also warn that it doesn't know the app, because Hairpin isn't signed with a
   paid certificate.
2. Add your server: a name, its home address (such as `192.168.1.20`) and its port.
3. Press the big switch and wait until it says "On".
4. In the game, join with the same address and port your friends use.

Closing the window leaves Hairpin running by the clock. To quit, right-click its icon there and choose Quit. Quitting
puts everything back to normal.

In Settings you can start Hairpin with Windows, start it without a window, and turn on Advanced, which gives each server
its own switch.

## How it works

While Hairpin is on, your PC treats your home's internet address as its own. The game connects as usual, Hairpin catches
the traffic for your servers' ports, and passes it to the server's home address and back. It works on UDP and TCP.

Only your PC sees this change. Nothing is opened to the internet, and your friends notice nothing.

## Good to know

- While it's on, anything else on this PC that uses your home's internet address reaches this PC instead of your router.
  Use home addresses for those, or switch Hairpin off.
- It's made for Windows 10 and 11, and has been tried on 11. Phones and consoles can't use it.
- The port must be the same inside and outside your home.
- Hairpin only works with IPv4 addresses.
- With a VPN on, Hairpin may pause itself, so that it doesn't break the VPN.
- Microsoft Store versions of games may not work, because Windows restricts them.
- To find your internet address, Hairpin asks [api.ipify.org](https://www.ipify.org) when you switch it on, every five
  minutes while it's on, and when your network changes. While the internet is away it tries every ten seconds. It sends
  nothing else anywhere.

## Tried with

- Astroneer (Steam)

## Build it yourself

You need [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
npm install
npm run release
```

The installer lands in `release`. The tests run with `cargo test` in `src-tauri`. To see
the window in a browser with pretend servers, use `npm run dev`.

The program has two parts in one file: the window, which runs as you, and a small Windows service, which changes the
address and passes the traffic on. The service only does so while the window's program is running. If either part
crashes, the address is given back. A restart of the PC clears it in any case.

## Licence

[MIT](LICENSE). The parts made by other people are listed in [THIRD-PARTY-LICENCES.txt](THIRD-PARTY-LICENCES.txt).
