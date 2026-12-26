// Event board: what's coming up, over your channels, and a window to put things on it. Told in the chat, it's a message with the day and the time in it, and whoever has
// this too puts it on their own board from the message's menu: there's nothing in between that knows of it.
const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR
const MOST = 9 // (Two rings each, and Pyr wakes one plugin for twenty things.)
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December']

// (By letters, and not in the middle of an emoji.)
const short = name => [...name.trim()].slice(0, 60).join('')
const clock = d => `${d.getHours() % 12 || 12}:${String(d.getMinutes()).padStart(2, '0')} ${d.getHours() < 12 ? 'AM' : 'PM'}`
const midnight = t => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d }
const daysTo = t => Math.round((midnight(t) - midnight(pyr.now)) / DAY)
const day = t => {
  const n = daysTo(t), d = new Date(t)
  return n === 0 ? 'Today' : n === 1 ? 'Tomorrow' : n < 7 && n > 0 ? DAYS[d.getDay()] : `${DAYS[d.getDay()].slice(0, 3)}, ${MONTHS[d.getMonth()].slice(0, 3)} ${d.getDate()}`
}
const left = t => {
  const m = Math.round((t - pyr.now) / MINUTE)
  if (m <= 0) return 'on now'
  if (m < 60) return `in ${m} min`
  if (m < 24 * 60) return `in ${Math.round(m / 60)} h`
  return ''
}
const when = t => [day(t), clock(new Date(t)), left(t)].filter(Boolean).join(', ')

// (One that has begun stays up for three hours.)
const all = () => (pyr.saved.events || []).filter(e => e.at > pyr.now - 3 * HOUR).sort((a, b) => a.at - b.at)
const put = (name, at) => {
  const on = all()
  if (on.some(e => e.name === name && e.at === at)) return 'It’s on your board already.'
  if (on.length >= MOST) return `There’s room for ${MOST}: take one down first.`
  if (!(at > pyr.now)) return 'That’s been already.'
  const id = Math.random().toString(36).slice(2, 10)
  pyr.saved.events = [...on, { id, name, at }]
  if (at - 15 * MINUTE > pyr.now) pyr.at(at - 15 * MINUTE, `soon-${id}`, id)
  pyr.at(at, `starts-${id}`, id)
  return ''
}

// The days there are to choose from, and the hours, half by half. (Each day with its date, and it's the date that counts: on a board that had been open since Friday,
// Saturday's "Sunday" was in nobody's list, and what was put up for it went on today.)
const ahead = n => { const d = midnight(pyr.now); d.setDate(d.getDate() + n); return d }
const date = d => `${MONTHS[d.getMonth()].slice(0, 3)} ${d.getDate()}`
const days = () => Array.from({ length: 28 }, (_, n) => { const d = ahead(n); return `${['Today', 'Tomorrow'][n] || DAYS[d.getDay()].slice(0, 3)}, ${date(d)}` })
const HOURS = Array.from({ length: 48 }, (_, n) => `${(n >> 1) % 12 || 12}:${n % 2 ? '30' : '00'} ${n < 24 ? 'AM' : 'PM'}`)
const at = (which, hour) => {
  const back = Array.from({ length: 35 }, (_, n) => n - 7).find(n => which.endsWith(`, ${date(ahead(n))}`)), h = Math.max(0, HOURS.indexOf(hour))
  if (back === undefined) return NaN
  const d = ahead(back)
  d.setHours(h >> 1, h % 2 * 30)
  return d.getTime()
}
const box = () => `what-${pyr.saved.n || 0}`

const card = () => {
  const on = all()
  return [
    pyr.heading('Coming up'),
    ...on.slice(0, 3).flatMap(e => [pyr.text(e.name), pyr.dim(when(e.at))]),
    !on.length && pyr.dim('Nothing yet.'),
    on.length > 3 && pyr.dim(`And ${on.length - 3} more`),
    pyr.action('board', on.length ? 'Open the board' : 'Put something up'),
  ]
}
const board = said => [
  pyr.input(box(), 'What’s happening?'),
  pyr.row(pyr.choice('day', days(), days()[0]), pyr.choice('hour', HOURS, '8:00 PM')),
  pyr.action('put', 'Put it up'),
  said && pyr.dim(said),
  ...all().flatMap(e => [pyr.divider(), pyr.text(e.name), pyr.dim(when(e.at)), pyr.row(pyr.action(`tell-${e.id}`, 'Tell the channel'), pyr.action(`down-${e.id}`, 'Take it down'))]),
]

// (Drawn again as the minutes go by: it says how long there is to go.)
pyr.panel('channels', card, { every: 60 })
pyr.panel('window', () => board(), { every: 60 })
pyr.on('board', () => { pyr.open('window'); return card() })
const up = values => {
  const name = short(values[box()] || '')
  if (!name) return board('What is it? Give it a name.')
  const wrong = put(name, at(values.day || days()[0], values.hour || '8:00 PM'))
  // (Put up, the box is a new one: empty, for the next.)
  if (!wrong) pyr.saved.n = (pyr.saved.n || 0) + 1
  return board(wrong)
}
pyr.on('put', (_, values) => up(values))

// As it's told: the day whole, and how far from Greenwich the clock is it's told by, so it's the same moment on everybody's board.
const zone = d => { const m = -d.getTimezoneOffset(); return `UTC${m < 0 ? '-' : '+'}${Math.abs(m) / 60 | 0}${m % 60 ? `:${String(Math.abs(m) % 60).padStart(2, '0')}` : ''}` }
const told = e => { const d = new Date(e.at); return `📅 **${e.name}**\n${DAYS[d.getDay()]}, ${MONTHS[d.getMonth()]} ${d.getDate()}, ${d.getFullYear()}, ${clock(d)} (${zone(d)})` }
const heard = text => {
  const m = /^📅 \*\*(.+)\*\*\n\w+, (\w+) (\d+), (\d+), (\d+):(\d\d) (AM|PM) \(UTC([+-])(\d+)(?::(\d\d))?\)\s*$/.exec(text)
  if (!m || !MONTHS.includes(m[2])) return null
  const off = (m[8] === '-' ? -1 : 1) * (Number(m[9]) * 60 + Number(m[10] || 0))
  return { name: short(m[1]), at: Date.UTC(Number(m[4]), MONTHS.indexOf(m[2]), Number(m[3]), Number(m[5]) % 12 + (m[7] === 'PM' ? 12 : 0), Number(m[6])) - off * MINUTE }
}
pyr.menu('board', 'Put it on my board', m => {
  const e = heard(m.text)
  pyr.toast(!e ? 'There’s no day and time in that one that a board can read.' : put(e.name, e.at) || `${e.name} is on your board: ${when(e.at)}`)
}, { starts: '📅' })

pyr.on('*', (value, values, what) => {
  const [does, id] = what.split('-'), e = all().find(e => e.id === (does === 'soon' || does === 'starts' ? value : id))
  if (does === 'what') return up(values)
  if (!e) return does === 'soon' || does === 'starts' ? undefined : board()
  // (Late, with a Pyr that was closed meanwhile, it says what's true by now.)
  const minutes = Math.round((e.at - pyr.now) / MINUTE)
  if (does === 'soon') return minutes > 0 ? pyr.ping(`${e.name} starts in ${minutes} minutes`) : undefined
  if (does === 'starts') return pyr.ping(minutes > -5 ? `${e.name} starts now` : `${e.name} started at ${clock(new Date(e.at))}`)
  if (does === 'tell') { pyr.say(told(e)); return board() }
  if (does === 'down') {
    pyr.saved.events = all().filter(o => o.id !== e.id)
    pyr.cancel(`soon-${e.id}`)
    pyr.cancel(`starts-${e.id}`)
    return board()
  }
})
