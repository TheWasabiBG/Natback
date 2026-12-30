<img src="src-tauri/icon.svg" width="96" alt="">

# Natback

Join your own game server from inside your own home. Free and open source, for Windows.

<p>
  <img src="docs/window-dark.png" width="270" alt="Natback's window with one big green switch that is on. It says: You can join 2 servers from home.">
  <img src="docs/window-light.png" width="270" alt="The same window in the light theme with Advanced on, where each server has its own switch.">
</p>

## Do you need it?

You host a game server at home. Your friends can join it, but you can't: the game only takes your internet address, and
your router won't let you use that address from inside your home. Joining over your phone's hotspot works, but nobody
wants to do that every time. Natback fixes it on the PC you play on.

What your router is missing is called NAT loopback, NAT hairpinning or NAT reflection. Natback does that job instead.

**You don't need Natback if** you can already join your own server from home, or if the game lets you type the server's
home address (such as `192.168.1.20`) and that works.

**Natback doesn't open your server to your friends.** They must be able to join already, which usually means that port
forwarding is set up on your router.

## Install it

1. Download the installer from the [releases page](../../releases/latest).
2. Run it on the PC you play on, not on the server.
3. Windows asks for permission once, because Natback has a background part that changes a network setting.

Windows may also say that it doesn't know the app. That's because Natback isn't signed with a paid certificate. If you'd
rather not trust a ready-made file, you can [build it yourself](#build-it-yourself).

## Use it

1. Press **Add server** and fill in:
   - **Name:** anything you like.
   - **Home address:** the address of the PC the server runs on, such as `192.168.1.20`. To find it, open Command Prompt
     on that PC, type `ipconfig` and look for "IPv4 Address".
   - **Port:** the port the server uses. For more than one, write `2456-2457, 27015`.
2. Press the big switch and wait until it says **On**.
3. In the game, join with the same address and port your friends use.

The X asks what you want: **Minimize** hides the window and leaves Natback running by the clock, and **Quit** closes it and
puts everything back to normal. You can also quit by right-clicking its icon by the clock.

| Setting | What it does |
|---|---|
| Start with Windows | Opens Natback when you sign in |
| Start minimized | When Windows starts it, it opens by the clock, without a window |
| Advanced | Gives each server its own switch |

## If something is wrong

| It says | What to do |
|---|---|
| No internet | Check your connection. Natback keeps trying by itself |
| Paused | Your internet stopped while Natback was on. If you use a VPN, turn it off, then switch Natback off and on |
| Not needed here | This PC has your internet address itself, with no router in between, so Natback has nothing to do |
| Something went wrong | Switch Natback off and on |
| Not working | Restart the PC, or install Natback again |
| In use | Someone else signed in to this PC is using Natback |

If it says **On** but you still can't join, check that the server is running, that its home address hasn't changed, and
that your friends can join.

## Please read before you use it

- **No warranty.** Natback is free and comes as it is, without any promise that it works for you. You use it at your own
  risk. The full terms are in the [licence](LICENSE).
- **It changes how your PC uses the network.** While it's on, anything else on this PC that uses your home's internet
  address reaches this PC instead of your router. Use home addresses for those, or switch Natback off.
- **Games with anti-cheat haven't been tested.** Natback doesn't touch the game or its files, but it does pass on the
  game's network traffic, and nobody can promise how an anti-cheat program sees that. If you're unsure, check the
  game's rules first.
- **Only use it for servers that are yours,** or that you're allowed to use.
- **Not connected to any game or company.** Natback isn't made, approved or supported by the makers of any game named
  here. Game names belong to their owners.

### Privacy

Natback has no accounts, adverts or tracking. To find your internet address it asks
[api.ipify.org](https://www.ipify.org), an outside service, which sees that address as every website you visit does.
It asks when you switch Natback on, every five minutes while it's on, and when your network changes. While the internet
is away it tries every ten seconds. Your servers and settings stay on your PC.

### What it can't do

- It's made for Windows 10 and 11, and has only been tried on Windows 11. Phones and consoles can't use it.
- The port must be the same inside and outside your home.
- It only works with IPv4 addresses.
- With a VPN on, Natback may pause itself, so that it doesn't break the VPN.
- Microsoft Store versions of games may not work, because Windows restricts them.

### What has been tried

Astroneer (Steam), with the server on another PC in the same home. Other games should work, because Natback passes on
both UDP and TCP, but they haven't been tried. Neither have a server on the same PC as the game, very long play, and
putting the PC to sleep while Natback is on.

## Remove it

Quit Natback by the clock, then uninstall it in Windows' settings, under Apps. That also removes the background part and
gives the address back.

## How it works

While Natback is on, your PC treats your home's internet address as its own. The game connects as usual, Natback catches
the traffic for your servers' ports, and passes it to the server's home address and back.

Only your PC sees this change. Nothing is opened to the internet, and your friends notice nothing.

The program has two parts in one file: the window, which runs as you, and a small Windows service, which changes the
address and passes the traffic on. The service only does so while the window's program is running. If either part
crashes, the address is given back. A restart of the PC clears it in any case.

## Build it yourself

You need [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
npm install
npm run release
```

The installer lands in `release`. The tests run with `cargo test` in `src-tauri`. To see the window in a browser with
pretend servers, use `npm run dev`.

## Licence

[MIT](LICENSE). The parts made by other people are listed in [THIRD-PARTY-LICENCES.txt](THIRD-PARTY-LICENCES.txt).
