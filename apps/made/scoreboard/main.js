// Scoreboard: who has how many points, in a panel beside the chat. It's kept till a new game's begun, and goes in the chat when you say so.
const MOST = 10
const MEDALS = ['🥇', '🥈', '🥉']
const people = () => pyr.saved.people || []
const place = p => people().filter(q => q.points > p.points).length
const points = n => `${n} ${n === 1 ? 'point' : 'points'}`
// (Each time someone's added the box is a new one: empty, to type the next name in.)
const box = () => `name-${pyr.saved.added || 0}`

// (Everyone stays where they are while it's played: the button that's about to be pressed again isn't somebody else's then. Who's ahead has a medal.)
const show = said => {
  const all = people(), top = Math.max(0, ...all.map(p => p.points))
  return [
    !all.length && pyr.dim('Who’s playing? Type a name, and press Enter.'),
    ...all.flatMap(p => [
      pyr.bar(`${p.points > 0 && MEDALS[place(p)] ? `${MEDALS[place(p)]} ` : ''}${p.name}`, p.points, Math.max(1, top)),
      pyr.row(pyr.action(`more-${p.id}`, '+1'), pyr.action(`less-${p.id}`, '−1'), pyr.action(`gone-${p.id}`, 'Remove')),
    ]),
    all.length < MOST && pyr.input(box(), all.length ? 'Someone else' : 'A name'),
    said && pyr.dim(said),
    all.length > 1 && pyr.divider(),
    all.length > 1 && pyr.row(pyr.action('post', 'Post it'), pyr.action('again', 'New game')),
  ]
}

const add = typed => {
  const name = [...typed.trim()].slice(0, 30).join('')
  if (!name) return show()
  if (people().some(p => p.name.toLowerCase() === name.toLowerCase())) return show(`${name} is playing already.`)
  pyr.saved.added = (pyr.saved.added || 0) + 1
  pyr.saved.people = [...people(), { id: String(pyr.saved.added), name, points: 0 }]
  return show()
}
const change = (id, by) => {
  pyr.saved.people = people().map(p => p.id === id ? { ...p, points: p.points + by } : p)
  return show()
}

pyr.panel('side', () => show())
pyr.on('post', () => {
  const all = [...people()].sort((a, b) => b.points - a.points)
  pyr.say(`🏆 **Scoreboard**\n${all.map(p => `${MEDALS[place(p)] || '▫️'} ${p.name}: ${points(p.points)}`).join('\n')}`)
  return show()
})
pyr.on('again', () => {
  pyr.saved.people = people().map(p => ({ ...p, points: 0 }))
  return show('Everyone’s back to nothing.')
})
pyr.on('*', (value, _, what) => {
  const [does, id] = what.split('-')
  if (does === 'name') return add(value || '')
  if (does === 'more') return change(id, 1)
  if (does === 'less') return change(id, -1)
  if (does === 'gone') {
    pyr.saved.people = people().filter(p => p.id !== id)
    return show()
  }
})
