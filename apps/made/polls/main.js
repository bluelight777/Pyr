// Polls: a button by the message box, and /poll. What's asked goes in the chat as a message, with a number to press for each
// answer: the votes are its reactions, so everyone can vote, whether they have this or not.
const NUMBERS = ['1️⃣', '2️⃣', '3️⃣', '4️⃣', '5️⃣', '6️⃣', '7️⃣', '8️⃣', '9️⃣']
const MOST = NUMBERS.length
let answers = 2

const form = wrong => [
  pyr.heading('New poll'),
  pyr.input('question', 'What do you want to ask?'),
  ...Array.from({ length: answers }, (_, i) => pyr.input(`answer-${i}`, `Answer ${i + 1}`)),
  wrong && pyr.dim(wrong),
  pyr.row(pyr.action('post', 'Post it'), answers < MOST && pyr.action('more', 'Another answer')),
]

const post = (question, all) => {
  const text = all.map((a, i) => `${NUMBERS[i]} ${a}`).join('\n')
  pyr.say(`📊 **${question}**\n${text}`, { react: NUMBERS.slice(0, all.length) })
}

pyr.button('poll', { icon: 'poll', tip: 'Start a poll' }, () => {
  answers = 2
  return form()
})
pyr.on('more', () => {
  answers = Math.min(MOST, answers + 1)
  return form()
})
const send = (_, all) => {
  const question = (all.question || '').trim()
  const given = Array.from({ length: answers }, (_, i) => (all[`answer-${i}`] || '').trim()).filter(Boolean)
  if (!question) return form('It needs a question.')
  if (given.length < 2) return form('It needs two answers to choose from.')
  post(question, given)
  pyr.close()
}
pyr.on('post', send)
// Enter at the last answer is as good as the button.
NUMBERS.forEach((_, i) => pyr.on(`answer-${i}`, (typed, all) => { if (i === answers - 1) return send(typed, all) }))

pyr.command('poll', 'Ask everyone: /poll Game night? | Friday | Saturday', typed => {
  const [question, ...given] = typed.split('|').map(s => s.trim()).filter(Boolean)
  if (!question || given.length < 2) return pyr.toast('Like this: /poll Game night? | Friday | Saturday')
  post(question, given.slice(0, MOST))
})
