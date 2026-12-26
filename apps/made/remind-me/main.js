// Remind me: a line in every message's menu, and /remind. What's set is kept, and rings when it's due, or as Pyr's next opened.
const MINUTE = 60_000
let about = null

// (What's bold or crossed out in a message is written with marks: they're nothing to be reminded of.)
const short = (t, most = 90) => {
  const all = [...t.replace(/\*\*|__|~~|\|\||`+/g, '').replace(/\s+/g, ' ').trim()]
  return all.length > most ? all.slice(0, most - 1).join('').trimEnd() + '…' : all.join('')
}
// What's set (those that are late too, till they've rung: Pyr was closed, or the PC asleep), and what of it is still to come.
const kept = () => (pyr.saved.set || []).filter(r => r.at > pyr.now - 60 * 24 * 60 * MINUTE)
const set = () => kept().filter(r => r.at > pyr.now - MINUTE).sort((a, b) => a.at - b.at)
const clock = at => {
  const d = new Date(at), today = new Date(pyr.now)
  const time = `${d.getHours() % 12 || 12}:${String(d.getMinutes()).padStart(2, '0')} ${d.getHours() < 12 ? 'AM' : 'PM'}`
  const days = Math.round((new Date(d).setHours(0, 0, 0, 0) - today.setHours(0, 0, 0, 0)) / 86_400_000)
  return days === 0 ? time : days === 1 ? `tomorrow, ${time}` : `${d.toDateString().slice(0, 10)}, ${time}`
}

const add = (at, text) => {
  // (As many as Pyr wakes one plugin for.)
  if (set().length >= 20) return pyr.toast('It keeps 20 at the most: forget one first')
  const id = Math.random().toString(36).slice(2, 10)
  pyr.saved.set = [...kept(), { id, at, text }]
  pyr.at(at, `due-${id}`, { id, text })
  pyr.toast(`I'll remind you ${clock(at).startsWith('tomorrow') ? '' : 'at '}${clock(at)}`)
}

const list = () => {
  const all = set()
  return all.length ? [pyr.divider(), pyr.dim(all.length === 1 ? 'One is set' : `${all.length} are set`), ...all.slice(0, 5).map(r => pyr.row(pyr.action(`forget-${r.id}`, 'Forget it'), pyr.dim(`${clock(r.at)}: ${short(r.text, 40)}`)))] : []
}

const ask = wrong => [
  pyr.heading('Remind me'),
  pyr.dim(`“${short(about.text) || 'this message'}”`),
  pyr.row(pyr.action('in-20', 'In 20 minutes'), pyr.action('in-60', 'In an hour')),
  pyr.row(pyr.action('in-180', 'In 3 hours'), pyr.action('morning', 'Tomorrow at 9')),
  pyr.row(pyr.input('minutes', 'Or in so many minutes'), pyr.action('own', 'Set it')),
  wrong && pyr.dim(wrong),
  ...list(),
]

pyr.menu('remind', 'Remind me…', m => {
  about = { text: `${m.from}${pyr.channel ? ` in ${pyr.channel}` : ''}: ${m.text || 'a picture'}` }
  return ask()
})
for (const minutes of [20, 60, 180]) pyr.on(`in-${minutes}`, () => { add(pyr.now + minutes * MINUTE, about.text); pyr.close() })
pyr.on('morning', () => {
  const d = new Date(pyr.now)
  d.setDate(d.getDate() + 1)
  add(d.setHours(9, 0, 0, 0), about.text)
  pyr.close()
})
pyr.on('own', (_, all) => {
  const minutes = parseFloat(all.minutes)
  if (!(minutes > 0 && minutes <= 527_040)) return ask('How many minutes? A number, like 45.')
  add(pyr.now + minutes * MINUTE, about.text)
  pyr.close()
})
const due = r => {
  const it = kept().find(s => s.id === r.id)
  if (!it) return
  pyr.saved.set = kept().filter(s => s.id !== r.id)
  // (One that's late says when it was for.)
  pyr.ping(pyr.now - it.at > 5 * MINUTE ? `${it.text} (${clock(it.at)})` : it.text)
}
pyr.on('due', due) // (One set before they had names of their own.)
pyr.on('*', (value, __, name) => {
  if (name.startsWith('due-')) return due(value)
  if (!name.startsWith('forget-')) return
  const id = name.slice('forget-'.length)
  pyr.saved.set = kept().filter(r => r.id !== id)
  pyr.cancel(`due-${id}`)
  return ask()
})
pyr.command('remind', 'So many minutes from now: /remind 20 take the pizza out', typed => {
  const [, minutes, text] = typed.match(/^(\d+(?:\.\d+)?)\s*(?:m|min|minutes?)?\s+(.+)$/s) || []
  if (!minutes || !(minutes > 0)) return pyr.toast('Like this: /remind 20 take the pizza out')
  add(pyr.now + minutes * MINUTE, text)
})
