// This is your plugin. Pyr asks it things, and it answers.
// Type /hello in a channel to try this one: what it returns is sent as your message.
pyr.command('hello', 'Says hello: /hello Mara', who => `👋 Hello, ${who.trim() || 'everyone'}!`)
