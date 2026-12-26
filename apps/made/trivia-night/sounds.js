// Every sound is made here, from a few notes.
const Sounds = (() => {
  let ctx = null
  const on = () => !pyr.saved.quiet
  const out = () => {
    ctx ||= new AudioContext()
    if (ctx.state === 'suspended') ctx.resume()
    return ctx
  }
  // One note: how high, when, how long, how loud, and its shape.
  const note = (hz, at = 0, long = 0.18, loud = 0.12, shape = 'triangle', to = hz) => {
    if (!on()) return
    const c = out(), t = c.currentTime + at, o = c.createOscillator(), g = c.createGain()
    o.type = shape
    o.frequency.setValueAtTime(hz, t)
    if (to !== hz) o.frequency.exponentialRampToValueAtTime(to, t + long)
    g.gain.setValueAtTime(0, t)
    g.gain.linearRampToValueAtTime(loud, t + 0.012)
    g.gain.exponentialRampToValueAtTime(0.0001, t + long)
    o.connect(g).connect(c.destination)
    o.start(t)
    o.stop(t + long + 0.02)
  }
  const tune = (notes, each, ...how) => notes.forEach((n, i) => note(n, i * each, ...how))
  return {
    press: () => note(420, 0, 0.09, 0.08, 'sine', 620),
    ask: () => tune([392, 523], 0.09, 0.22, 0.09),
    tick: last => note(last ? 980 : 760, 0, 0.06, 0.07, 'square'),
    right: () => tune([523, 659, 784, 1047], 0.075, 0.3, 0.11),
    wrong: () => tune([233, 175], 0.13, 0.28, 0.1, 'sawtooth'),
    show: () => tune([330, 440], 0.1, 0.25, 0.08),
    end: () => tune([392, 523, 659, 784, 659, 784, 1047], 0.13, 0.42, 0.12),
  }
})()
