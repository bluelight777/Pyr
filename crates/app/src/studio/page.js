// `pyr`, as an app sees it (apps/STUDIO.md): run before anything of the app's own. What it says goes to Pyr by `tell`, a line of
// JSON each; what Pyr says comes through the one function it knows by name. `first` is how things are as the app opens.
(() => {
  'use strict'
  // (An app that asks whether it's to be left is left all the same: there's nobody the browser could put that to, and it'd never begin again.)
  addEventListener('beforeunload', e => e.stopImmediatePropagation(), true)
  // (What's copied is the person's own: Pyr copies what's picked out when they ask it to, and nothing here does by itself. In its frames too.)
  const does = Document.prototype.execCommand
  Document.prototype.execCommand = function (what, ...a) { return /^(copy|cut|paste)$/i.test(what) ? false : does.call(this, what, ...a) }
  if (window !== window.top) return
  const tell = {tell}, first = {first}, uses = new Set(first.uses)
  // (Half a letter can't be written: `name.slice(0, 12)` in the middle of an emoji leaves one, and all that was saved or said along with it was lost. It goes as the
  // mark for a letter nobody can read.)
  const whole = s => s && /\\ud[89a-f]/i.test(s) ? s.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/gi, m => m === '\\\\' ? m : '\ufffd') : s
  const send = (m, o) => tell(whole(JSON.stringify({ m, ...o })))
  const hears = new Map()
  const say = (what, ...a) => { for (const f of hears.get(what) || []) { try { f(...a) } catch (e) { wrong(e) } } }
  const words = v => { try { return typeof v === 'string' ? v : v instanceof Error ? `${v.name}: ${v.message}` : JSON.stringify(v) ?? String(v) } catch { return String(v) } }
  const wrong = (e, where) => send('error', { text: words(e).slice(0, 2000), where: String(where || (e && e.stack) || '').slice(0, 2000) })
  const need = (use, what) => { if (!uses.has(use)) throw new Error(`${what} needs "${use}" in app.json's uses`) }
  const kept = v => Object.freeze(v)

  let call = kept(first.call.map(kept)), people = kept(first.people.map(kept)), theme = kept(first.theme), saved = first.saved || {}

  // What's changed in `pyr.saved` is kept, however deep in it: it's looked at twice a second (a big one less often), and as
  // the app closes.
  let was = whole(JSON.stringify(saved))
  // (A page that loads itself again, or goes to another of the app's, gets this script as it was when Pyr began the app, with what was saved then: a best score was
  // back to what it had been, and what was saved next put all of that over the new one. What it had by the end is in the tab, and what of it differs is told again.)
  const IN_TAB = 'pyr: what is saved', since = first.start + ' '
  try { const k = sessionStorage.getItem(IN_TAB); if (k?.startsWith(since)) saved = JSON.parse(k.slice(since.length)) } catch {}
  const look = () => {
    let now
    try { now = whole(JSON.stringify(saved)) } catch (e) { return wrong(e) }
    if (now === was) return
    was = now
    // (1 MB as it's written, and most letters that aren't of the Latin alphabet are two or three of those.)
    if (now.length > 1_000_000 || now.length > 300_000 && new Blob([now]).size > 1_000_000) return wrong(new Error('pyr.saved holds 1 MB at most, so this wasn\'t kept'))
    try { sessionStorage.setItem(IN_TAB, since + now) } catch {}
    send('save', { data: now })
  }
  const again = () => { look(); setTimeout(again, was.length > 100_000 ? 3000 : 500) }
  if (uses.has('saves')) setTimeout(again, 500)
  // (Which of the app's pages this is, one after another: what's told to it is told once it's there.)
  const here = Math.random().toString(36).slice(2)
  // (And what it has by now is in the tab, changed or not: an app that had emptied that began again with what it had an hour before.)
  addEventListener('pagehide', () => { look(); if (uses.has('saves')) try { sessionStorage.setItem(IN_TAB, since + was) } catch {} send('gone', { page: here }) })
  // (Gone back to, as it was left: it would know nothing of what's been since, and Pyr nothing of it.)
  addEventListener('pageshow', e => { if (e.persisted) location.reload() })

  const paint = () => { for (const [k, v] of Object.entries(theme)) document.documentElement?.style.setProperty(`--${k.replace('_', '-')}`, v) }
  if (document.documentElement) paint()
  document.addEventListener('DOMContentLoaded', paint)

  const together = {
    get people() { need('together', 'pyr.together'); return people },
    get host() { need('together', 'pyr.together'); return people.find(p => p.host) || people[0] },
    send(data, to) {
      need('together', 'pyr.together')
      const text = whole(JSON.stringify(data))
      if (text === undefined) throw new Error('pyr.together.send(what to send)')
      if (new Blob([text]).size > 4096) throw new Error('that\'s more than 4 KB: send less at once')
      send('together', { data: text, to: to === undefined ? null : String(to) })
    },
  }
  const pyr = {
    me: kept(first.me),
    get theme() { return theme },
    get call() { need('call', 'pyr.call'); return call },
    get saved() { need('saves', 'pyr.saved'); return saved },
    set saved(v) {
      need('saves', 'pyr.saved')
      if (v !== null && v !== undefined && (typeof v !== 'object' || Array.isArray(v))) throw new TypeError('pyr.saved is an object of what to keep, like { best: 12 }: a list goes in it under a name')
      saved = v || {}
    },
    together: Object.freeze(together),
    on(what, does) {
      if (typeof does !== 'function') throw new Error('pyr.on(what, what to do)')
      if (what === 'call') need('call', 'pyr.on("call")')
      if (what === 'heard' || what === 'people') need('together', `pyr.on("${what}")`)
      if (!hears.has(what)) hears.set(what, new Set())
      hears.get(what).add(does)
      return () => hears.get(what).delete(does)
    },
    say(text) { need('chat', 'pyr.say'); send('say', { text: String(text) }) },
    toast(text) { send('toast', { text: String(text) }) },
  }
  Object.defineProperty(window, 'pyr', { value: Object.freeze(pyr), enumerable: true })

  // What an AI that's making it is told beside a picture, or in place of one: what's under a press, what it reads now, and whether it's sounded. (It can't hear, and two
  // pictures in three were looked at for a word. None of this is there before it's asked for: that's in the Studio alone.)
  const short = (t, n) => String(t ?? '').replace(/\s+/g, ' ').trim().slice(0, n)
  const PRESSED = 'button, a, input, select, textarea, label, summary, [role], [onclick]'
  const named = e => short(e.getAttribute('aria-label') || e.labels?.[0]?.innerText || (e.localName === 'canvas' ? '' : e.innerText) || (/^(button|submit|reset)$/.test(e.type) ? e.value : '') || e.placeholder || e.title || e.alt || '', 60)
  const called = at => {
    const e = at?.closest?.(PRESSED) || at
    if (!e || e === document.documentElement || e === document.body) return 'the page itself, where there\'s nothing'
    const kind = e.getAttribute('role') || (e.localName === 'a' ? 'link' : e.localName === 'input' ? (/^(button|submit|reset|checkbox|radio|range)$/.test(e.type) ? e.type : 'box') : e.localName === 'textarea' ? 'box' : e.localName)
    const name = named(e)
    const by = e.id ? `#${e.id}` : typeof e.className === 'string' && e.className ? `.${e.className.trim().split(/\s+/)[0]}` : ''
    return `${kind}${name ? ` "${name}"` : by && ` ${by}`}${e.disabled ? ' (it\'s disabled)' : ''}`
  }
  // (Where it's to be pressed: its middle, if that's its own and on the screen.)
  const middle = e => {
    const r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2
    const at = r.width > 0 && r.height > 0 && document.elementFromPoint(x, y)
    return at && (e.contains(at) || at.contains(e)) ? [x, y] : null
  }
  // What's called so: just so before what begins so before what has that in it, and what's there to be pressed before what only says it.
  const find = words => {
    const want = short(words, 80).toLowerCase()
    let best = null, how = 9
    for (const e of [...document.body.querySelectorAll('*')].slice(0, 4000)) {
      const press = e.matches(PRESSED)
      const name = (press ? named(e) : short([...e.childNodes].filter(n => n.nodeType === 3).map(n => n.data).join(' '), 200)).toLowerCase()
      const like = !name || !want ? 9 : name === want ? 0 : name.startsWith(want) ? 1 : name.includes(want) ? 2 : 9
      const at = like + (press ? 0 : 0.5) < how && middle(e)
      if (at) [best, how] = [{ x: at[0], y: at[1], text: called(e) }, like + (press ? 0 : 0.5)]
    }
    return best || { text: [...document.querySelectorAll('button, a, input, select, textarea, summary, [role=button], [onclick]')].filter(middle).slice(0, 20).map(called).join(', ') }
  }
  let sounds = -1
  const hears_sounds = () => {
    if (sounds >= 0) return
    sounds = 0
    for (const [of, what] of [[window.AudioScheduledSourceNode, 'start'], [window.HTMLMediaElement, 'play'], [window.SpeechSynthesis, 'speak']]) {
      const own = of?.prototype[what]
      if (own) of.prototype[what] = function (...a) { sounds++; return own.apply(this, a) }
    }
  }
  const reads = () => (document.body?.innerText || '').split('\n').map(l => short(l, 200)).filter(Boolean).join('\n').slice(0, 1500)

  // What Pyr tells it.
  Object.defineProperty(window, '__pyr', { value: (what, v) => {
    if (what === 'call') { call = kept(v.map(kept)); say('call', call) }
    if (what === 'people') { people = kept(v.map(kept)); say('people', people) }
    if (what === 'heard') say('heard', JSON.parse(v.data), kept(v.from))
    if (what === 'theme') { theme = kept(v); paint(); say('theme', theme) }
    if (what === 'copy') send('copy', { text: String(getSelection() || '') || (() => { const e = document.activeElement; try { return e.value.slice(e.selectionStart, e.selectionEnd) } catch { return '' } })(), cut: !!v })
    if (what === 'cut') document.execCommand('delete')
    if (what === 'at') send('at', { n: v.n, text: called(document.elementFromPoint(v.x, v.y)) })
    if (what === 'find') send('at', { n: v.n, ...find(v.words) })
    if (what === 'reads') { hears_sounds(); send('reads', { n: v.n, text: reads(), sounds }); sounds = 0 }
    if (what === 'keep') { look(); send('kept') }
  } })

  // What goes wrong in it, and what it writes in its console, for whoever's making it.
  // (And who asked for it, where it went wrong in here.)
  addEventListener('error', e => { if (e.message) wrong(e.message, `${e.filename || ''}:${e.lineno || 0}:${e.colno || 0}\n${e.error?.stack || ''}`); else if (e.target !== window) wrong(`${e.target.src || e.target.href || e.target} didn't load`) }, true)
  addEventListener('unhandledrejection', e => wrong(e.reason))
  document.addEventListener('securitypolicyviolation', e => wrong(`${e.blockedURI} was kept out: an app reaches only its own files and the sites it says it uses`))
  for (const kind of ['log', 'info', 'warn', 'error', 'debug']) {
    const own = console[kind].bind(console)
    console[kind] = (...a) => { own(...a); if (kind === 'error') wrong(a.map(words).join(' ')); else send('log', { text: a.map(words).join(' ').slice(0, 2000) }) }
  }
  // (Nothing here opens a box of the browser's own: it'd be nowhere to be seen, and hold the app up.)
  window.alert = t => pyr.toast(t)
  window.confirm = () => false
  window.prompt = () => null
  // (A link that leads elsewhere is Pyr's to open, once the person has said so. On Linux the browser doesn't say where one leads, and one that wasn't for a window of
  // its own took the app's place.)
  const leads = to => { try { const u = new URL(to, location.href); return /^https?:$/.test(u.protocol) && u.origin !== location.origin ? u.href : null } catch { return null } }
  const go = to => {
    if (to.startsWith('https:')) send('link', { to: to.slice(0, 4000) })
    else wrong(`${to.slice(0, 200)} isn't opened: a link has to begin with https://`)
  }
  addEventListener('click', e => {
    const a = !e.defaultPrevented && e.composedPath().find(n => n instanceof Element && (n.localName === 'a' || n.localName === 'area') && (n.hasAttribute('href') || n.hasAttribute('xlink:href')))
    const to = a && leads(typeof a.href === 'string' ? a.href : a.href?.baseVal)
    if (to) { e.preventDefault(); go(to) }
  })
  window.open = to => { const u = to && leads(String(to)); if (u) go(u); return null }
  for (const gone of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'WebTransport']) try { delete window[gone] } catch {}
  addEventListener('DOMContentLoaded', () => send('ready', { title: document.title, page: here }))
})()
