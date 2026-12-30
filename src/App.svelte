<script>
  import { tick } from 'svelte';
  import backend from './backend.js';
  import { flip, isDark, onSystemChange } from './theme.js';

  let view = $state(null);
  let page = $state('main'); // main, servers, edit, settings, close
  let back = 'main';
  let closing = 'main'; // the page the close page was opened on
  const from = {}; // what was pressed on each page, so the keyboard returns to it
  let draft = $state({ index: -1, name: '', address: '', ports: '' });
  let wrong = $state(null);
  let sure = $state(false);
  let way = $state(''); // forward or backward: where the page comes in from
  let dark = $state(isDark());
  const other = $derived(dark ? 'Light theme' : 'Dark theme');
  onSystemChange(() => (dark = isDark()));
  let tip = $state(null);
  let tipTimer;
  let tipWarm = 0; // until then, the next tip shows at once

  const set = $derived(view?.settings);
  const title = $derived({ main: 'Natback', servers: 'Servers', settings: 'Settings', close: 'Close Natback?', edit: draft.index < 0 ? 'Add server' : 'Edit server' }[page]);
  const count = $derived(set?.servers.filter((s) => s.on).length ?? 0);
  const said = $derived.by(() => {
    if (!set) return {};
    if (!set.on) return { head: 'Off', text: 'Turn it on to join your servers from home.' };
    if (!count) return { head: 'No server is on', text: 'Turn on at least one server.' };
    return {
      on: { head: 'On', text: `You can join ${count} ${count === 1 ? 'server' : 'servers'} from home.` },
      noInternet: { bad: true, head: 'No internet', text: 'Natback needs it to find your home’s internet address. It keeps trying.' },
      vpn: { bad: true, head: 'Paused', text: 'The internet stopped while Natback was on. If you use a VPN, turn it off, then switch Natback off and on.' },
      direct: { bad: true, head: 'Not needed here', text: 'This PC has your internet address itself, with no router in between.' },
      failed: { bad: true, head: 'Something went wrong', text: 'Windows didn’t accept the address. Switch Natback off and on.' },
      noService: { bad: true, head: 'Not working', text: 'The background part isn’t running. Restart the PC, or install Natback again.' },
      inUse: { bad: true, head: 'In use', text: 'Someone else signed in to this PC is using Natback.' },
    }[view.phase] ?? { busy: true, head: 'Turning on…', text: 'This takes a few seconds.' };
  });

  backend.onClose(askClose);
  backend.listen((v) => (view = v)).then(() => backend.view()).then((v) => (view = v));

  async function save(change) {
    const next = $state.snapshot(set);
    change(next);
    try {
      view = await backend.save(next);
      wrong = null;
      return true;
    } catch (e) {
      wrong = e?.message ? e : { field: '', message: String(e) };
      return false;
    }
  }
  const many = (ports) => /[-,]/.test(ports);
  async function go(to) {
    const deeper = page !== 'close' && (page === 'main' || to === 'edit' || to === 'close');
    if (deeper) from[page] = document.activeElement?.dataset.key;
    [page, wrong, sure, way] = [to, null, false, deeper ? 'forward' : 'backward'];
    await tick();
    const find = (key) => document.querySelector(`[data-key="${key}"]`);
    if (!deeper) (find(from[to]) ?? find('add'))?.focus();
    else if (to === 'edit' && draft.index < 0) document.getElementById('name').focus();
    else find(to === 'close' ? 'minimize' : 'back').focus();
    tipOff();
  }
  function shake(box) {
    box.classList.remove('shake');
    void box.offsetWidth; // so that it starts again
    box.classList.add('shake');
  }
  function tipOn(e) {
    const button = e.target.closest?.('[data-tip]');
    if (!button || e.pointerType === 'touch' || (e.type === 'focusin' && !button.matches(':focus-visible'))) return;
    clearTimeout(tipTimer);
    const show = () => {
      const { left, right, bottom } = button.getBoundingClientRect();
      const side = left < innerWidth / 2 ? `left: ${left}px; transform-origin: top left` : `right: ${innerWidth - right}px; transform-origin: top right`;
      tip = { text: button.dataset.tip, style: `top: ${bottom}px; ${side}` };
    };
    if (tip || Date.now() < tipWarm) show();
    else tipTimer = setTimeout(show, 500);
  }
  function tipOff() {
    clearTimeout(tipTimer);
    if (tip) tipWarm = Date.now() + 300;
    tip = null;
  }
  function edit(index) {
    back = page;
    const s = set.servers[index];
    draft = { index, name: s?.name ?? '', address: s?.address ?? '', ports: s?.ports ?? '' };
    go('edit');
  }
  async function submit(e) {
    e.preventDefault();
    const { index, name, address, ports } = draft;
    const server = { name: name.trim(), address: address.trim(), ports: ports.trim(), on: set.servers[index]?.on ?? true };
    if (await save((s) => { if (index < 0) s.servers.push(server); else s.servers[index] = server; })) go(back);
    else {
      const box = document.getElementById(wrong.field);
      if (box) (box.focus(), shake(box));
    }
  }
  async function remove() {
    if (!sure) return (sure = true);
    const { index } = draft;
    if (await save((s) => s.servers.splice(index, 1))) go(back);
  }
  function askClose() {
    if (page === 'close') return;
    closing = page;
    go('close');
  }
  const before = () => ({ edit: back, close: closing })[page] ?? 'main';
  function key(e) {
    if (e.key !== 'Escape') return;
    if (page === 'main') backend.minimize();
    else go(before());
  }
  function stateOf(i) {
    const r = view.running[i];
    if (!set.on || !set.servers[i].on) return { text: 'Off' };
    if (r?.blocked.length) return { bad: true, text: `Port taken: ${r.blocked.join(', ')}` };
    return { playing: r?.playing, text: r?.playing ? 'Playing now' : r ? 'Ready' : '' };
  }
</script>

<svelte:window onkeydown={key} onpointerover={tipOn} onpointerout={tipOff} onfocusin={tipOn} onfocusout={tipOff} onpointerdown={tipOff}
  oncontextmenu={(e) => { if (e.target.tagName !== 'INPUT') e.preventDefault(); }} />

{#snippet toggle(label, on, change)}
  <button class="switch" role="switch" aria-checked={on} aria-label={label} onclick={() => save(change)}></button>
{/snippet}

{#snippet warning()}
  <svg class="warning" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.2 14.5 13.5h-13zM8 6.5v3M8 11.6v.01" /></svg>
{/snippet}

{#snippet words()}
  <div class="words" aria-live="polite">
    <h2>{#if said.bad}{@render warning()}{/if}{said.head}</h2>
    <p class={['hint', { problem: said.bad }]}>{said.text}</p>
  </div>
{/snippet}

{#snippet problem()}
  <p class="field-error" role="alert">{wrong?.message ?? ''}</p>
{/snippet}

{#snippet field(id, label, hint, example)}
  <div class="field">
    <label for={id}>{label}</label>
    <input {id} class={{ mono: id !== 'name' }} bind:value={draft[id]} placeholder={example} maxlength={id === 'ports' ? 200 : 60}
      autocomplete="off" spellcheck="false"
      aria-invalid={wrong?.field === id} aria-describedby="{id}-help" oninput={() => (wrong = null)} />
    {#if wrong?.field === id}<p id="{id}-help" class="field-error" role="alert">{wrong.message}</p>
    {:else if hint}<p id="{id}-help" class="hint">{hint}</p>{/if}
  </div>
{/snippet}

{#snippet list()}
  {#if set.servers.length}
    <div class="list">
      {#each set.servers as s, i}
        {@const now = stateOf(i)}
        <div class="line">
          <button class="open" data-key={i} onclick={() => edit(i)} aria-label="Edit {s.name}">
            <span class="name cut">{s.name}</span>
            <span class="hint cut num">{s.address}, {many(s.ports) ? 'ports' : 'port'} {s.ports}</span>
            {#if now.bad || (set.advanced && now.playing)}<span class={['state', { problem: now.bad }]}>{#if now.bad}{@render warning()}{/if}{now.text}</span>{/if}
          </button>
          {#if !now.bad && !set.advanced}<span class="state">{now.text}</span>{/if}
          {#if set.advanced}{@render toggle(s.name, s.on, (n) => (n.servers[i].on = !s.on))}{/if}
        </div>
      {/each}
    </div>
  {:else}
    <p class="hint empty">No servers yet.</p>
  {/if}
  {#if wrong}{@render problem()}{/if}
  <div><button class="btn" data-key="add" onclick={() => edit(-1)}>
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg>Add server
  </button></div>
{/snippet}

<header class="bar" data-tauri-drag-region>
  {#if page !== 'main' && page !== 'close'}
    <button class="icon-btn" data-key="back" aria-label="Back" data-tip="Back" onclick={() => go(before())}>
      <svg viewBox="0 0 16 16"><path d="m10 3-5 5 5 5" /></svg>
    </button>
  {/if}
  <h1 class={{ nudge: page === 'main' || page === 'close' }}>{title}</h1>
  {#if page === 'main'}
    <button class="icon-btn" aria-label={other} data-tip={other} onclick={() => flip(() => { dark = isDark(); return tick(); })}>
      <svg class={['theme-icon', { sun: dark }]} viewBox="0 0 16 16"><path class="body" />
        {#each { length: 8 }, i}<path class="ray" style="--i: {i}" d="M8 1.5v1" />{/each}</svg>
    </button>
    <button class="icon-btn" data-key="settings" aria-label="Settings" data-tip="Settings" onclick={() => go('settings')}>
      <svg viewBox="0 0 16 16"><path d="M2 5h6M12 5h2M2 11h2M8 11h6" /><circle cx="10" cy="5" r="2" /><circle cx="6" cy="11" r="2" /></svg>
    </button>
  {/if}
  <button class="icon-btn" data-key="close" aria-label={page === 'close' ? 'Go back' : 'Close'} data-tip={page === 'close' ? 'Go back' : 'Close'} onclick={() => (page === 'close' ? go(closing) : askClose())}>
    <svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8" /></svg>
  </button>
</header>

{#if tip}<div class="tip" style={tip.style} aria-hidden="true">{tip.text}</div>{/if}

{#if set || page === 'close'}
  {#key page}<main class={way}>
    {#if page === 'close'}
      <div class="power leave">
        <button class="btn quit" onclick={() => backend.quit()}>Quit</button>
        <button class="btn btn-ghost words-only" data-key="minimize" onclick={() => backend.minimize()}>Minimize</button>
        <p class="hint">{set?.on ? 'Quit switches Natback off. Minimize keeps it running by the clock.' : 'Minimize keeps Natback by the clock.'}</p>
      </div>
    {:else if page === 'edit'}
      <form onsubmit={submit} novalidate>
        {@render field('name', 'Name', '', 'Astroneer')}
        {@render field('address', 'Home address', 'The address of the PC the server runs on.', '192.168.1.20')}
        {@render field('ports', 'Port', 'For more than one: 2456-2457, 27015', '8777')}
        {#if wrong && !['name', 'address', 'ports'].includes(wrong.field)}{@render problem()}{/if}
        <div class="end">
          {#if draft.index >= 0}<button type="button" class="btn btn-danger" onclick={remove}>{sure ? 'Really remove?' : 'Remove'}</button>{/if}
          <button class="btn btn-primary push">{draft.index < 0 ? 'Add server' : 'Save'}</button>
        </div>
      </form>
    {:else if page === 'settings'}
      <div class="list">
        <div><span class="grow"><span class="name">Start with Windows</span></span>
          {@render toggle('Start with Windows', set.startWithWindows, (n) => (n.startWithWindows = !n.startWithWindows))}</div>
        <div><span class="grow"><span class="name">Start minimized</span><span class="hint">When Windows starts it, it opens by the clock, without a window.</span></span>
          {@render toggle('Start minimized', set.startMinimized, (n) => (n.startMinimized = !n.startMinimized))}</div>
        <div><span class="grow"><span class="name">Advanced</span><span class="hint">Gives each server its own switch.</span></span>
          {@render toggle('Advanced', set.advanced, (n) => (n.advanced = !n.advanced))}</div>
      </div>
      {#if wrong}{@render problem()}{/if}
    {:else if page === 'servers'}
      {@render list()}
    {:else if !set.servers.length}
      <div class="power">
        <div class="words"><h2>Add your first server</h2>
          <p class="hint">Then you can join it from home with the same address your friends use.</p></div>
        <button class="btn btn-primary first" data-key="add" onclick={() => edit(-1)}>Add server</button>
      </div>
    {:else}
      <div class={['power', { compact: set.advanced }]}>
        <button class={['big', { busy: said.busy, lit: set.on && !said.bad && count > 0 }]} role="switch" aria-checked={set.on} aria-label="Natback" onclick={() => save((n) => (n.on = !n.on))}>
          <svg viewBox="0 0 16 16"><path d="M8 2v6M4.5 4.2a5.2 5.2 0 1 0 7 0" /></svg>
        </button>
        {@render words()}
      </div>
      {#if set.advanced}
        {@render list()}
      {:else}
        {#if wrong}{@render problem()}{/if}
        <div class="list"><button class="line" data-key="servers" onclick={() => go('servers')}>
          <span class="grow name">Servers</span><span class="state num">{set.servers.length}</span>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3 5 5-5 5" /></svg>
        </button></div>
      {/if}
    {/if}
  </main>{/key}
{/if}
