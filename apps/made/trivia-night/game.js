'use strict'
// Trivia Night. Everyone in the call who has it open is in it. One of them, the host, picks the questions, keeps the time and
// counts the points, and tells the rest; when the host leaves, whoever's next goes on from there. On your own, you're the host.
const SECONDS = 15, SHOWN = 4200, LENGTHS = [5, 10, 20]
const $ = id => document.getElementById(id)
const make = (tag, cls = '', text = '') => Object.assign(document.createElement(tag), { className: cls, textContent: text })
const ALL = Object.entries(TOPICS).flatMap(([topic, list]) => list.map(([ask, ...answers]) => ({ topic, ask, answers })))
const SHAPES = ['M4 20 12 4l8 16z', 'M12 3l9 9-9 9-9-9z', 'M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18z', 'M4.500 4.500h15v15h-15z']
const me = pyr.me

// The game as the host has it, and as the rest are told it. `until`: when this part of it is over, by this PC's clock.
let game = { phase: 'lobby', topic: pyr.saved.topic || 'Everything', total: pyr.saved.total || 10, n: 0, deck: [], order: [], done: [], picks: {}, points: {}, streak: {}, names: {} }
let until = 0, mine = null, left = 0, asked = -1, ticked = 99, drawn = ''

const people = () => pyr.together.people
const hosting = () => pyr.together.host.id === me.id
const question = () => ALL[game.deck[game.n - 1]]
const mix = list => { for (let i = list.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [list[i], list[j]] = [list[j], list[i]] } return list }

// ----- the host's part ------------------------------------------------------------------------------------------------------

const tell = to => {
  const all = game.phase === 'ask' ? { ...game, picks: {} } : game
  // (With a whole crowd in it, it may be more than can be sent at once: how many each had in a row is the host's to know.)
  try { pyr.together.send({ game: all, left: until - Date.now() }, to) } catch { try { pyr.together.send({ game: { ...all, streak: {} }, left: until - Date.now() }, to) } catch (e) { console.error(e) } }
}
const now = change => { Object.assign(game, change); tell(); draw() }

function start() {
  const those = ALL.map((q, i) => i).filter(i => game.topic === 'Everything' || ALL[i].topic === game.topic)
  // (Those that haven't come up lately first.)
  const seen = pyr.saved.seen || []
  const deck = mix(those).sort((a, b) => seen.indexOf(a) - seen.indexOf(b)).slice(0, game.total)
  pyr.saved.seen = [...seen.filter(i => !deck.includes(i)), ...deck].slice(-70)
  Object.assign(pyr.saved, { topic: game.topic, total: game.total })
  Object.assign(game, { deck: mix(deck), n: 0, points: {}, streak: {}, names: {} })
  next()
}
function next() {
  if (game.n >= game.deck.length) return over()
  until = Date.now() + SECONDS * 1000
  now({ phase: 'ask', n: game.n + 1, order: mix([0, 1, 2, 3]), picks: {}, done: [] })
}
function pick(who, a, had) {
  if (game.phase !== 'ask' || game.picks[who.id] || !(a >= 0 && a < 4)) return
  game.names[who.id] = who.name
  // (`had`: how much time was left as they answered, told again to a new host.)
  game.picks[who.id] = { a, left: Math.min(SECONDS * 1000, Math.max(0, until - Date.now(), +had || 0)) }
  now({ done: Object.keys(game.picks) })
  allIn()
}
const allIn = () => { if (game.phase === 'ask' && people().every(p => game.picks[p.id])) until = Math.min(until, Date.now() + 450) }
function show() {
  for (const p of people()) {
    game.names[p.id] = p.name
    game.points[p.id] ||= 0
    const got = game.picks[p.id]
    if (got && game.order[got.a] === 0) {
      game.streak[p.id] = (game.streak[p.id] || 0) + 1
      got.won = 100 + Math.round(50 * got.left / (SECONDS * 1000)) + 10 * Math.min(5, game.streak[p.id] - 1)
      game.points[p.id] += got.won
    } else game.streak[p.id] = 0
  }
  until = Date.now() + SHOWN
  now({ phase: 'show' })
}
function over() { until = 0; now({ phase: 'end' }) }

setInterval(() => {
  if (hosting() && until && Date.now() >= until) game.phase === 'ask' ? show() : game.phase === 'show' && next()
  clock()
}, 100)
// (Said again now and then: whoever has just come, or missed a word of it, is up to date in a moment.)
setInterval(() => { if (hosting() && people().length > 1) tell() }, 4000)

// ----- everyone's -----------------------------------------------------------------------------------------------------------

pyr.on('heard', (m, from) => {
  if (m.game && from.id === pyr.together.host.id && !hosting()) {
    const same = m.game.n === game.n && m.game.phase === game.phase
    game = m.game
    if (!same || Math.abs(until - Date.now() - m.left) > 700) until = m.left > 0 ? Date.now() + m.left : 0
    draw()
    // (Whoever's the host now may not have been when I answered: they've what I said again, till they say they have it.)
    if (same && game.phase === 'ask' && mine !== null && !game.done.includes(me.id)) pyr.together.send({ pick: mine, n: game.n, left }, from.id)
  }
  if ('pick' in m && hosting() && m.n === game.n) pick(from, m.pick, m.left)
})
let hosted = hosting()
pyr.on('people', () => {
  // (The host has left, and that's me now: what I was told last goes on from here.)
  if (hosting() && !hosted && game.phase === 'ask') Object.assign(game, { picks: mine === null ? {} : { [me.id]: { a: mine, left } }, done: mine === null ? [] : [me.id] })
  hosted = hosting()
  // (Whoever's gone isn't waited for.)
  if (hosted) { allIn(); tell() }
  draw()
})
pyr.on('call', draw)

function answer(a) {
  if (game.phase !== 'ask' || mine !== null) return
  mine = a
  left = Math.max(0, until - Date.now())
  Sounds.press()
  hosting() ? pick(me, a) : pyr.together.send({ pick: a, n: game.n }, pyr.together.host.id)
  draw()
}
addEventListener('keydown', e => {
  if (e.repeat || e.ctrlKey || e.altKey) return
  if (game.phase === 'ask' && '1234'.includes(e.key)) answer(+e.key - 1)
  else if (e.key === 'Enter' && document.activeElement === document.body) (game.phase === 'lobby' ? $('start') : game.phase === 'end' ? $('again') : null)?.click()
})

// ----- how it looks ---------------------------------------------------------------------------------------------------------

const hue = id => [...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7)
function face(id, name) {
  const f = make('span', 'face', [...(name || '?')][0].toUpperCase())
  f.style.background = `hsl(${hue(id)} 78% 74%)`
  f.title = name
  return f
}
const icon = d => `<svg viewBox="0 0 24 24" fill="currentColor"><path d="${d}"/></svg>`
const table = () => Object.keys(game.points).concat(people().map(p => p.id)).filter((id, i, l) => l.indexOf(id) === i)
  .map(id => ({ id, name: game.names[id] || people().find(p => p.id === id)?.name || '?', points: game.points[id] || 0 }))
  .sort((a, b) => b.points - a.points || a.name.localeCompare(b.name))

function rows(into, list, most) {
  // (On your own, it's your best that's to be beaten.)
  const top = Math.max(1, ...table().map(p => p.points), people().length > 1 ? 0 : (pyr.saved.best || {})[game.total] || 0)
  const was = new Map([...into.children].map(r => [r.dataset.id, r]))
  for (const r of was.values()) if (!list.slice(0, most).some(p => p.id === r.dataset.id)) r.remove()
  list.slice(0, most).forEach((p, i) => {
    let r = was.get(p.id)
    if (!r) {
      r = make('div', p.id === me.id ? 'me' : '')
      r.dataset.id = p.id
      r.append(face(p.id, p.name), make('span', '', p.name), make('i'), make('b'))
    }
    r.firstChild.classList.toggle('in', game.phase === 'ask' && game.done.includes(p.id))
    r.children[2].style.setProperty('--k', `${100 * p.points / top}%`)
    r.lastChild.textContent = p.points
    if (into.children[i] !== r) into.insertBefore(r, into.children[i] || null)
  })
}

function clock() {
  const left = Math.max(0, until - Date.now()), s = Math.ceil(left / 1000)
  $('clock').style.visibility = game.phase === 'ask' ? '' : 'hidden'
  if (game.phase !== 'ask') return
  $('left').textContent = s
  $('hand').style.strokeDashoffset = -(100 - 100 * left / (SECONDS * 1000))
  $('clock').classList.toggle('near', s <= 5)
  if (s <= 5 && s > 0 && s < ticked && mine === null) Sounds.tick(s <= 2)
  ticked = s
}

const draws = {
  lobby() {
    const all = people(), inCall = pyr.call.length
    $('with').textContent = all.length > 1 ? 'Same questions, same clock. The quicker you’re right, the more it counts.'
      : inCall > 1 ? 'You’re the first here. Whoever else in the call opens it plays along.' : 'On your own tonight? Beat your best. In a call, everyone who opens it plays along.'
    const crowd = $('crowd'), key = all.map(p => p.id).join()
    if (crowd.dataset.key !== key) {
      crowd.dataset.key = key
      crowd.replaceChildren(...all.map(p => { const d = make('div'); d.append(face(p.id, p.name), p.id === me.id ? 'You' : p.name); return d }))
    }
    // (Only made anew when they'd be others: this is drawn whenever somebody in the call begins to talk, and a button that's made anew under a finger isn't pressed.)
    const choose = (into, all, on, what, called = v => v) => {
      const key = JSON.stringify([all.map(called), on, hosting()])
      if (into.dataset.key === key) return
      into.dataset.key = key
      into.replaceChildren(...all.map(v => {
        const b = make('button', v === on ? 'on' : '', called(v))
        b.disabled = !hosting()
        b.onclick = () => { Sounds.press(); now(what(v)) }
        return b
      }))
    }
    choose($('topics'), ['Everything', ...Object.keys(TOPICS)], game.topic, topic => ({ topic }))
    // (As many as there are of a topic: twenty of one that has fourteen are fourteen.)
    const most = game.topic === 'Everything' ? ALL.length : TOPICS[game.topic].length
    choose($('lengths'), LENGTHS, game.total, total => ({ total }), n => Math.min(n, most))
    $('start').textContent = hosting() ? 'Start' : `${pyr.together.host.name} starts it`
    $('start').disabled = !hosting()
    const best = (pyr.saved.best || {})[game.total]
    $('best').textContent = best ? `Your best with ${game.total} questions: ${best}` : ''
  },
  ask() {
    const q = question()
    if (asked !== game.n) {
      asked = game.n; mine = null; ticked = 99
      $('which').textContent = `Question ${game.n} of ${game.deck.length}`
      $('topic').textContent = q.topic
      $('question').replaceWith(Object.assign(make('h1', '', q.ask), { id: 'question' }))
      $('answers').className = 'answers'
      $('answers').replaceChildren(...game.order.map((k, i) => {
        const b = make('button')
        b.innerHTML = icon(SHAPES[i])
        b.append(q.answers[k])
        b.onclick = () => answer(i)
        return b
      }))
      Sounds.ask()
    }
    const buttons = [...$('answers').children]
    $('answers').classList.toggle('picked', mine !== null)
    buttons.forEach((b, i) => { b.disabled = mine !== null; b.classList.toggle('mine', mine === i) })
    const waits = people().filter(p => !game.done.includes(p.id))
    $('word').textContent = mine === null ? '' : waits.length && people().length > 1 ? `Locked in. Waiting for ${waits.length > 2 ? `${waits.length} more` : waits.map(p => p.name).join(' and ')}.` : 'Locked in.'
    rows($('board'), table(), 6)
  },
  show() {
    if (asked !== game.n) this.ask()
    const right = game.order.indexOf(0), got = game.picks[me.id]
    $('answers').classList.add('shown')
    ;[...$('answers').children].forEach((b, i) => {
      b.disabled = true
      b.classList.toggle('right', i === right)
      b.classList.toggle('mine', got?.a === i)
      b.querySelector('.faces')?.remove()
      const who = Object.entries(game.picks).filter(([, p]) => p.a === i)
      if (who.length && people().length > 1) {
        const f = make('span', 'faces')
        f.append(...who.slice(0, 6).map(([id]) => face(id, game.names[id])))
        b.append(f)
      }
    })
    $('word').innerHTML = !got ? 'Time’s up.' : got.won ? `<b>+${got.won}</b> ${game.streak[me.id] > 2 ? `${game.streak[me.id]} in a row!` : got.left > SECONDS * 700 ? 'That was quick.' : 'Right.'}` : 'Not this time.'
    rows($('board'), table(), 6)
    if (drawn !== `show ${game.n}`) got?.won ? Sounds.right() : got ? Sounds.wrong() : Sounds.show()
  },
  end() {
    const all = table(), top = all[0], tie = all.filter(p => p.points === top.points)
    const alone = all.length === 1
    $('won').textContent = alone ? `${top.points} points` : tie.length > 1 ? `It’s a tie: ${tie.map(p => p.id === me.id ? 'you' : p.name).join(' and ')}!` : top.id === me.id ? 'You won!' : `${top.name} wins!`
    // (Who starts the next one may be another by now: the last one's gone.)
    $('again').textContent = hosting() ? 'Play again' : `${pyr.together.host.name} starts the next one`
    $('again').disabled = !hosting()
    if (!$('end').hidden && drawn === 'end') return
    $('podium').hidden = alone
    const steps = [[1, 72, .35], [0, 100, .7], [2, 52, 0]].filter(([i]) => all[i])
    $('podium').replaceChildren(...steps.map(([i, h, d]) => {
      const s = make('div', i === 0 ? 'one' : '')
      s.style.setProperty('--h', `${h}%`); s.style.setProperty('--d', `${d}s`)
      s.append(face(all[i].id, all[i].name), make('em', '', all[i].id === me.id ? 'You' : all[i].name), make('b', '', all[i].points))
      return s
    }))
    rows($('rest'), all.slice(3), 5)
    const points = game.points[me.id] || 0, best = pyr.saved.best || {}, was = best[game.total] || 0
    if (points > was) pyr.saved.best = { ...best, [game.total]: points }
    $('mine').textContent = points > was && was ? `A new best of yours. It was ${was}.` : points > was ? 'Your first best. Now beat it.' : `Your best is ${was}.`
    Sounds.end()
    if (alone ? points > was : top.points === (game.points[me.id] ?? -1)) party()
  },
}

function draw() {
  for (const id of ['lobby', 'game', 'end']) $(id).hidden = id !== { lobby: 'lobby', ask: 'game', show: 'game', end: 'end' }[game.phase]
  if (game.phase === 'lobby') asked = -1
  draws[game.phase]()
  drawn = game.phase === 'show' ? `show ${game.n}` : game.phase
  clock()
}

function party() {
  const c = $('confetti'), g = c.getContext('2d'), k = devicePixelRatio
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
  c.width = innerWidth * k; c.height = innerHeight * k
  const bits = Array.from({ length: 150 }, (_, i) => ({ x: (i % 2 ? .1 : .9) * c.width, y: c.height * .75, vx: (i % 2 ? 1 : -1) * (3 + Math.random() * 11) * k, vy: -(9 + Math.random() * 15) * k, a: Math.random() * 6, s: (5 + Math.random() * 7) * k, h: [42, 12, 265, 205, 330][i % 5] }))
  let last = performance.now(), t0 = last
  requestAnimationFrame(function fall(t) {
    const d = Math.min(3, (t - last) / 16.7); last = t
    g.clearRect(0, 0, c.width, c.height)
    for (const b of bits) {
      b.vy += .42 * k * d; b.vx *= .985 ** d; b.x += b.vx * d; b.y += b.vy * d; b.a += .14 * d
      g.save(); g.translate(b.x, b.y); g.rotate(b.a); g.fillStyle = `hsl(${b.h} 90% 66%)`
      g.fillRect(-b.s / 2, -b.s / 4 * Math.abs(Math.cos(b.a * 1.7)), b.s, b.s / 2 * Math.abs(Math.cos(b.a * 1.7)) + 1); g.restore()
    }
    if (t - t0 < 4200 && game.phase === 'end') requestAnimationFrame(fall); else g.clearRect(0, 0, c.width, c.height)
  })
}

const quiet = () => { $('quiet').innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.500v5h3.500L12 18.500v-13L7.500 9.500z" fill="currentColor"/>${pyr.saved.quiet ? '<path d="m16 9.500 5 5m0-5-5 5"/>' : '<path d="M15.500 9a4.500 4.500 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11"/>'}</svg>`; $('quiet').title = pyr.saved.quiet ? 'Sound on' : 'Sound off' }
$('quiet').onclick = () => { pyr.saved.quiet = !pyr.saved.quiet; quiet(); Sounds.press(); document.activeElement.blur() }
$('start').onclick = () => { if (hosting()) { Sounds.press(); document.activeElement.blur(); start() } }
$('again').onclick = () => { if (hosting()) { Sounds.press(); document.activeElement.blur(); now({ phase: 'lobby', done: [], picks: {} }) } }
quiet()
draw()
if (hosting()) tell()
