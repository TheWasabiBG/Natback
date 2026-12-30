// Try it: ?servers=8&phase=vpn&advanced&blocked
const ask = new URLSearchParams(location.search);
const names = ['Astroneer', 'Valheim', 'A server with a very long name that goes on and on', 'Palworld', 'Terraria', 'Enshrouded', 'Unturned', 'Minecraft'];
let settings = {
  on: ask.get('phase') !== 'off', advanced: ask.has('advanced'), startWithWindows: false, startMinimized: false,
  servers: names.slice(0, Number(ask.get('servers') ?? 2)).map((name, i) => ({ name, address: `192.168.1.${20 + i}`, ports: i === 1 ? '2456-2457' : `${8777 + i}`, on: i !== 3 })),
};
const view = () => {
  const phase = !settings.on || !settings.servers.some((s) => s.on) ? 'off' : (ask.get('phase') ?? 'on');
  return structuredClone({
    settings, phase,
    running: settings.servers.map((s, i) => (s.on && phase === 'on' ? { playing: i === 0, blocked: ask.has('blocked') && i === 1 ? ['UDP 2456', 'TCP 2456'] : [] } : null)),
  });
};
export default {
  view: async () => view(),
  save: async (s) => {
    const bad = s.servers.find((x) => !/^\d+\.\d+\.\d+\.\d+$/.test(x.address));
    if (bad) throw { field: 'address', message: "Type the server's home address, such as 192.168.1.20." };
    settings = structuredClone(s);
    return view();
  },
  listen: async () => {},
  onClose: () => {},
  minimize: () => console.log('minimize'),
  quit: () => console.log('quit'),
};
