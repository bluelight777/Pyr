# Spellcheck dictionaries

Hunspell dictionaries for the message box's spellcheck. They are unmodified copies of
[wooorm/dictionaries](https://github.com/wooorm/dictionaries) npm packages and are built into
Pyr (`crates/app/src/spell.rs`).

| File | Package | Source | License |
|---|---|---|---|
| `en-US.*` | dictionary-en 4.0.0 | SCOWL, wordlist.sourceforge.net | MIT AND BSD (`en-US.LICENSE.txt`) |
| `en-GB.*` | dictionary-en-gb 3.0.0 | SCOWL, wordlist.sourceforge.net | MIT AND BSD (`en-GB.LICENSE.txt`) |
| `es.*` | dictionary-es 4.0.0 | RLA-ES, Santiago Bosio | Used under MPL 1.1 (offered as GPL-3.0, LGPL-3.0 or MPL-1.1; `es.LICENSE.txt`) |
| `fr.*` | dictionary-fr 3.0.0 | Grammalecte, Olivier R. | MPL-2.0 (`fr.LICENSE.txt`) |

German, Italian and Swedish are left out: their dictionaries are offered only under the GPL
or LGPL.

## Everyday words

`common-en.txt`, `common-es.txt` and `common-fr.txt` (0.16.26): each language's 20,000 most used words, one a
line, the most used first, for telling which word a misspelled one was likely meant to be
(`crates/app/src/fixes.rs`). They're words of the dictionaries above, put in order by how often each one is
used in the sentences of [Tatoeba](https://tatoeba.org) (CC BY 2.0 FR), counted for this in December 2026;
none of its sentences are here. In English, some 180 words people use on Pyr (server, channel, stream,
headset...) are moved up to where they're as common as they are there.
