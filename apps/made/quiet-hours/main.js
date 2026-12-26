// Quiet hours: between two times of day, messages make no sound. They're there all the same, and calls ring as ever.
const HOURS = Array.from({ length: 24 }, (_, h) => `${h % 12 || 12}:00 ${h < 12 ? 'AM' : 'PM'}`)
const now = () => ({ from: 22, to: 8, mentions: true, on: true, ...pyr.saved.hours })
const inside = ({ from, to }, h) => from === to ? true : from < to ? h >= from && h < to : h >= from || h < to

const show = () => {
  const q = now(), quiet = q.on && inside(q, new Date(pyr.now).getHours())
  return [
    pyr.toggle('on', 'Quiet hours', q.on),
    q.on && pyr.row(pyr.dim('From'), pyr.choice('from', HOURS, HOURS[q.from]), pyr.dim('to'), pyr.choice('to', HOURS, HOURS[q.to])),
    q.on && pyr.toggle('mentions', 'Let mentions and direct messages through', q.mentions),
    pyr.dim(!q.on ? 'Off: every message makes its sound.' : quiet ? `Quiet right now, until ${HOURS[q.to]}.` : `Quiet from ${HOURS[q.from]} to ${HOURS[q.to]}, by this PC's clock.`),
  ]
}
const change = what => {
  pyr.saved.hours = { ...now(), ...what }
  return show()
}

pyr.panel('window', show)
pyr.on('on', on => change({ on }))
pyr.on('mentions', mentions => change({ mentions }))
pyr.on('from', v => change({ from: HOURS.indexOf(v) }))
pyr.on('to', v => change({ to: HOURS.indexOf(v) }))
pyr.on('ping', p => {
  const q = now()
  if (q.on && inside(q, new Date(pyr.now).getHours()) && !(q.mentions && p.mention)) pyr.hold()
})
pyr.command('quiet', 'Opens your quiet hours', () => { pyr.open('window') })
