// What a plugin made in the Studio sees as `pyr`, and how Pyr's questions reach it. Given two things only the runner can do
// (`now(ms, zones)` sets the clock, `run(code, name)` runs the plugin's file), gives back the function that answers a question.
(now, run) => {
  'use strict';
  const own = { name: '', commands: new Map(), buttons: new Map(), menus: new Map(), panels: new Map(), on: new Map(), timers: new Map() };
  let here = {}, saved = {}, seed = 1, out = null, dirty = false, uses = new Set(), was = '';
  // (What's changed deep in what's saved is kept too, as an app's is: `pyr.saved.list.push(x)` worked all evening, and was gone the next day.)
  const kept = () => { try { return JSON.stringify(saved) || ''; } catch { return was; } };
  // (Half a letter, as `name.slice(0, 30)` leaves of an emoji, goes as the mark for one nobody can read: Pyr couldn't read an answer with one in it, nor any of the rest.)
  const whole = s => /\\ud[89a-f]/i.test(s) ? s.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/gi, m => m === '\\\\' ? m : '\ufffd') : s;

  // The random numbers are Pyr's: new with every call (splitmix, 53 bits of it).
  Math.random = () => {
    seed = (seed + 0x9e3779b9) >>> 0; let a = seed;
    a = Math.imul(a ^ (a >>> 16), 0x21f0aaad); a = Math.imul(a ^ (a >>> 15), 0x735a2d97);
    const hi = (a ^ (a >>> 15)) >>> 0;
    seed = (seed + 0x9e3779b9) >>> 0; a = seed;
    a = Math.imul(a ^ (a >>> 16), 0x21f0aaad); a = Math.imul(a ^ (a >>> 15), 0x735a2d97);
    const lo = (a ^ (a >>> 15)) >>> 0;
    return ((hi >>> 5) * 67108864 + (lo >>> 6)) / 9007199254740992;
  };

  const text = v => (v === undefined || v === null) ? '' : String(v);
  const need = (ok, why) => { if (!ok) throw new TypeError(why); };
  // (Pyr leaves out what it doesn't say it uses all the same: this is for whoever makes it.)
  const may = (use, what) => { if (!uses.has(use)) throw new Error(`${what} needs "${use}" in plugin.json's uses`); };
  const id = v => { need(typeof v === 'string' && /^[a-z0-9][a-z0-9-]{0,31}$/i.test(v), `"${text(v)}" isn't a name Pyr can use here: letters, digits and dashes`); return v; };

  const its = new Proxy({}, {
    get: (_, k) => { may('saves', 'pyr.saved'); return saved[k]; }, has: (_, k) => k in saved, ownKeys: () => Reflect.ownKeys(saved),
    getOwnPropertyDescriptor: (_, k) => k in saved ? { value: saved[k], enumerable: true, configurable: true, writable: true } : undefined,
    set: (_, k, v) => { may('saves', 'pyr.saved'); saved[k] = v; dirty = true; return true; },
    deleteProperty: (_, k) => { delete saved[k]; dirty = true; return true; },
  });

  const pyr = {
    // Who's using it, and where they are.
    get me() { return { name: here.me || '' }; },
    get server() { return here.server || ''; },
    get channel() { return here.channel || ''; },
    get now() { return Date.now(); },

    command(name, help, does) { may('commands', 'pyr.command'); need(typeof does === 'function', 'pyr.command(name, help, what it does)'); own.commands.set(id(name.toLowerCase()), { help: text(help), does }); },
    button(name, opts, does) { may('button', 'pyr.button'); need(typeof does === 'function', 'pyr.button(name, { icon, tip }, what it does)'); own.buttons.set(id(name), { ...opts, does }); },
    menu(name, words, does, opts) { may('menu', 'pyr.menu'); need(typeof does === 'function', 'pyr.menu(name, words, what it does)'); own.menus.set(id(name), { words: text(words), starts: text(opts && opts.starts), does }); },
    // (`every`: drawn again after so many seconds, for one that says how long there is to go.)
    panel(where, draws, opts) { may('panel', 'pyr.panel'); need(['side', 'channels', 'window'].includes(where), 'pyr.panel is on the "side", over the "channels", or a "window"'); own.panels.set(where, { draws, every: Math.round(Math.min(86400, Math.max(0, Number(opts && opts.every) || 0))) }); },
    on(what, does) { need(typeof does === 'function', 'pyr.on(what, what it does)'); if (what === 'ping') may('pings', 'pyr.on("ping")'); if (what === 'message') may('messages', 'pyr.on("message")'); own.on.set(text(what), does); },

    // Its own things, kept on this PC. (All of it at once too, as an app's: `pyr.saved = { items: [] }` stopped a plugin before it had begun.)
    get saved() { return its; },
    set saved(v) {
      may('saves', 'pyr.saved');
      need(v === null || v === undefined || typeof v === 'object' && !Array.isArray(v), 'pyr.saved is an object of what to keep, like { best: 12 }: a list goes in it under a name');
      if (v !== its) { saved = v || {}; dirty = true; }
    },
    save() { dirty = true; },

    // What it asks Pyr to do, once it has answered.
    say(words, opts) { may('chat', 'pyr.say'); out.say = text(words); if (opts && opts.react) out.react = [].concat(opts.react).map(text); },
    toast(words) { (out.toasts ||= []).push(text(words)); },
    open(where) { out.open = text(where || 'window'); },
    close() { out.close = true; },
    ping(words, opts) { may('pings', 'pyr.ping'); (out.pings ||= []).push({ text: text(words), ...opts }); },
    at(when, name, carry) { const t = when instanceof Date ? when.getTime() : Number(when); need(Number.isFinite(t), 'pyr.at(a time, a name)'); (out.timers ||= []).push({ at: Math.round(t), id: id(name), carry }); },
    after(seconds, name, carry) { pyr.at(Date.now() + Number(seconds) * 1000, name, carry); },
    cancel(name) { (out.cancel ||= []).push(id(name)); },
    hold() { may('pings', 'pyr.hold'); out.hold = true; },

    // Things to draw.
    heading: t => ({ type: 'heading', text: text(t) }),
    text: t => ({ type: 'text', text: text(t) }),
    dim: t => ({ type: 'text', text: text(t), dim: true }),
    divider: () => ({ type: 'divider' }),
    row: (...w) => ({ type: 'row', widgets: w.flat(Infinity).filter(Boolean) }),
    action: (name, label, opts) => ({ type: 'button', id: id(name), label: text(label), ...opts }),
    input: (name, hint, opts) => ({ type: 'input', id: id(name), hint: text(hint), ...opts }),
    choice: (name, among, value) => ({ type: 'choice', id: id(name), among: among.map(text), value: text(value) }),
    toggle: (name, label, on) => ({ type: 'toggle', id: id(name), label: text(label), on: !!on }),
    bar: (label, value, most, opts) => ({ type: 'bar', label: text(label), value: Number(value) || 0, most: Number(most) || 0, ...opts }),
  };
  Object.freeze(pyr);
  Object.defineProperty(globalThis, 'pyr', { value: pyr, enumerable: true });
  const said = [];
  const words = a => typeof a === 'string' ? a : (() => { try { return JSON.stringify(a) ?? String(a); } catch { return String(a); } })();
  const log = kind => (...a) => { if (said.length < 200) said.push({ kind, text: a.map(words).join(' ').slice(0, 2000) }); };
  globalThis.console = Object.freeze({ log: log('log'), info: log('log'), debug: log('log'), warn: log('warn'), error: log('error') });

  const info = () => ({
    name: own.name,
    commands: [...own.commands].map(([name, c]) => ({ name, help: c.help })),
    buttons: [...own.buttons].map(([name, b]) => ({ id: name, icon: text(b.icon), tip: text(b.tip) })),
    menus: [...own.menus].map(([name, m]) => ({ id: name, words: m.words, starts: m.starts })),
    panels: [...own.panels.keys()], every: Object.fromEntries([...own.panels].filter(([, p]) => p.every > 0).map(([where, p]) => [where, p.every])), on: [...own.on.keys()],
  });
  const drawn = async v => { v = await v; return v === undefined || v === null ? undefined : { widgets: [Array.isArray(v) ? v : v.widgets || v].flat(Infinity).filter(Boolean) }; };

  const answers = {
    start: async q => { own.name = text(q.name); uses = new Set(q.uses || []); await run(q.source, q.file || 'main.js'); out.info = info(); },
    info: async () => { out.info = info(); },
    command: async q => { const c = own.commands.get(q.name); need(c, `there's no /${q.name}`); const r = await c.does(text(q.args)); if (typeof r === 'string') out.say = r; },
    button: async q => { const b = own.buttons.get(q.id); need(b, 'that button is gone'); out.panel = await drawn(b.does()); },
    menu: async q => { const m = own.menus.get(q.id); need(m, 'that is gone'); out.panel = await drawn(m.does(q.message)); },
    panel: async q => { const p = own.panels.get(q.where || 'window'); if (p) out.panel = await drawn(typeof p.draws === 'function' ? p.draws() : p.draws); },
    event: async q => { const e = own.on.get(q.id) || own.on.get('*'); if (e) { const r = await e(q.value, q.values || {}, q.id); if (r !== undefined) out.panel = await drawn(r); } },
    timer: async q => { const t = own.on.get(q.id); if (t) return void await t(q.carry); const any = own.on.get('*'); if (any) await any(q.carry, {}, q.id); },
    ping: async q => { const p = own.on.get('ping'); if (p) await p(q.ping); },
    message: async q => { const m = own.on.get('message'); if (m) await m(q.message); },
  };

  return asked => {
    const q = JSON.parse(asked), c = q.ctx || {};
    now(c.now_ms || 0, c.zones || []); seed = (Number(c.seed) || 1) >>> 0; here = c; out = {}; dirty = false; said.length = 0;
    if (c.store && typeof c.store === 'object') saved = c.store;
    was = uses.has('saves') || q.op === 'start' ? kept() : '';
    let over = false, wrong;
    const does = answers[q.op];
    (does ? does(q) : Promise.reject(new Error(`Pyr asked for "${q.op}", which this doesn't know`))).then(() => { over = true; }, e => { over = true; wrong = e; });
    // (Asked for once everything it waited for is done.)
    return () => {
      if (!over) wrong = new Error('it waits for something that never comes');
      if (wrong) { out = { error: text(wrong && wrong.message || wrong), where: text(wrong && wrong.stack || '') }; }
      if (dirty || uses.has('saves') && kept() !== was) out.store = saved;
      if (said.length) out.log = said.slice();
      return whole(JSON.stringify(out));
    };
  };
}
