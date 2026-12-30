//! Who plays at Pyr Poker: 65 people (and a dragon, a whale, a slot machine...) anyone can sit down as, and the five who deal. Blue,
//! Dec 24, 2026: "Create 64 avatars that people can play as at a Pyr Poker table. Make them beautiful, make them make sense with the
//! table"; "add some fantastical characters, but don't make them all fantastical, however make them all exceptional or funny in some
//! way"; "Create 5 Dealers, and I want those dealers to change randomly"; "Create a fantasy world that ties all these characters
//! together, give them each a story."
//!
//! What each is called, says of themselves, brings and plays like is here, for the server and every app; their pictures are the app's
//! (`crates/app/assets/avatars`, painted head to toe with Higgsfield). A story's half of something, more often than not: the other half's
//! somebody else's. What somebody plays as is kept in their record by its key and goes round with their seat ([`crate::net::SeatView`]);
//! who a bot is and who deals at a table follow from the bot's name and the table's number, so everyone sees the same without being told.
//!
//! **Who's here to be played as is [`crate::roster::Roster`]'s to say** (0.18.1): whoever runs the casino can take somebody out of it. So those who can be aren't handed out
//! from here; the five who deal are.

use crate::net::TableId;

/// Where somebody's from, and who they came with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Set {
    pub key: &'static str,
    pub name: &'static str,
    pub place: &'static str,
    pub line: &'static str,
}

/// Somebody at the table.
#[derive(Debug, PartialEq, Eq)]
pub struct Avatar {
    /// What they're kept by: it never changes, whatever they come to be called.
    pub key: &'static str,
    /// Whose company they're in ([`SETS`]); the dealers are in nobody's.
    pub set: Option<u8>,
    pub name: &'static str,
    /// In a line, under their name.
    pub line: &'static str,
    pub story: &'static str,
    pub from: &'static str,
    pub brought: &'static str,
    pub plays: &'static str,
}

/// The casino's own face: in the front seat of its lobby till somebody's picked who else is. (Blue, Dec 25, 2026, of Golden Fatso, who had it: "Choose a better
/// Mascot than Gold Fatty"; and then, "Salamander is cool". He's what lives in the fire, and he keeps the house's books.)
pub const FACE: &str = "salamander";

/// How a look's id starts when it's one of these (`ToServer::Equip`: "avatar_grandma"; "avatar_" alone, their own picture again). A
/// server from before them says there's no such look.
pub const EQUIP: &str = "avatar_";

/// The place they all came to.
pub const WORLD: [&str; 2] = [
    "The sun went down over Emberwick one evening, a long time ago, and didn't come back up. One ember of it fell in the middle of town. People came to get warm, and since waiting is dull, somebody took out a deck of cards. The fire burned brighter. So they dealt another hand, and they've never quite dared to stop.",
    "The house they built around the fire is called Pyr. Every road gets there in the end, and there's one rule on the door: come in, sit down, and bring something to the table.",
];

pub const SETS: [Set; 8] = [
    Set { key: "regulars", name: "The Regulars", place: "Tallow Lane", line: "The streets nearest the fire. Most of them can see Pyr from the kitchen window." },
    Set { key: "rollers", name: "High Rollers", place: "The Gilt Coast", line: "Where the money lives. It's colder than you'd think." },
    Set { key: "outlaws", name: "Outlaws", place: "The Dust Road", line: "It runs west, the way the sun went." },
    Set { key: "menagerie", name: "The Menagerie", place: "The Tallwood", line: "Where the animals learned to dress for dinner." },
    Set { key: "night", name: "Night Court", place: "The Candle Quarter", line: "Home to those who didn't mind when the sun went." },
    Set { key: "ash", name: "Fire and Ash", place: "The Hearth", line: "The fire at Pyr, and those who came out of it." },
    Set { key: "tomorrow", name: "Tomorrow Street", place: "The top of the hill", line: "It's always a hundred years later up there. Nobody knows why." },
    Set { key: "legends", name: "Legends", place: "The old stories", line: "They got tired of being told, and came to see for themselves." },
];

/// Everyone, eight to a company (nine High Rollers: the last of them came a day later), in the order they're shown.
static ALL: [Avatar; 65] = [
    Avatar {
        key: "granite",
        set: Some(0),
        name: "Granite",
        line: "Hasn't blinked since he was twelve.",
        story: "He works the door at Pyr. When the snow is bad he goes out with a lantern and carries people in, two at a time. If you've ever woken up by the fire under a big brown coat, it's his. Just hang it up. If you thank him, he goes red.",
        from: "Emberwick",
        brought: "his coat",
        plays: "one hand in twenty",
    },
    Avatar {
        key: "grinder",
        set: Some(0),
        name: "The Grinder",
        line: "Thirty hours in. Just getting warm.",
        story: "His mom thinks he works in an office. She's so proud that she tells the bus driver. So he plays small, plays all night, and sends money home every Friday like a paycheck. Last spring he bought a tie. He's practicing the knot.",
        from: "Emberwick, third floor",
        brought: "a thermos",
        plays: "small, careful, forever",
    },
    Avatar {
        key: "luck",
        set: Some(0),
        name: "Lady Luck",
        line: "She's on somebody's side. Guess whose.",
        story: "The first night she came to Pyr, fourteen people won. She hadn't done a thing. She's been back every night since, just in case it was her. The clover in her hair is gold now; the real one was the last to grow before the dark, and her grandmother found it.",
        from: "Emberwick",
        brought: "a four-leaf clover",
        plays: "on a feeling",
    },
    Avatar {
        key: "professor",
        set: Some(0),
        name: "The Professor",
        line: "Knows your odds. Won't tell you.",
        story: "Every morning he works out the odds of the sun coming back, and chalks them up outside the bakery where everyone can see. He's done it for thirty-one years. It's a very small number. It has never once been zero.",
        from: "the attic over the bakery",
        brought: "chalk",
        plays: "by the book. He wrote it.",
    },
    Avatar {
        key: "tourist",
        set: Some(0),
        name: "The Tourist",
        line: "Thinks a flush is something else entirely.",
        story: "He came for a weekend, and was so busy taking a picture of the boat that he missed it. That was six years ago. He's photographed everyone who ever sat down at Pyr. One of them came out blank, so he learned to draw.",
        from: "somewhere with a beach",
        brought: "a camera",
        plays: "cheerfully, at random",
    },
    Avatar {
        key: "grandma",
        set: Some(0),
        name: "Grandma Aces",
        line: "Bakes on Sunday. Took your car on Monday.",
        story: "Every Tuesday a tall gentleman in black plays her for something she won't discuss. Eleven years, and he hasn't won yet. His feet looked cold that first night, so she gave him slippers. Lovely manners, she says. No idea when to fold.",
        from: "Tallow Lane, Emberwick",
        brought: "shortbread",
        plays: "like she knows your mother",
    },
    Avatar {
        key: "fish",
        set: Some(0),
        name: "The Fish",
        line: "Everyone's favorite player. He has no idea why.",
        story: "He fished a teapot out of the canal and got three wishes. He wished for a goldfish, then for a second so the first wouldn't be lonely. Then he asked the genie what he would like. He sits beside Gary the Shark, because that seat is always free.",
        from: "a houseboat in Emberwick",
        brought: "sandwiches",
        plays: "every hand, hopefully",
    },
    Avatar {
        key: "rookie",
        set: Some(0),
        name: "The Rookie",
        line: "Has just been dealt something wonderful. Obviously.",
        story: "He came to town with bus fare, a jacket and a system. The system lasted four minutes. Then one night he was dealt four aces, just as a girl with a heavy bag asked if anybody was walking her way. He folded. He's never told her, and he'd do it again.",
        from: "the last stop on the bus",
        brought: "a system",
        plays: "with his whole face",
    },
    Avatar {
        key: "duchess",
        set: Some(1),
        name: "The Duchess",
        line: "The pug picks the bets.",
        story: "The diamonds are glass. She sold the real ones, a stone at a time, and the village school has had a new roof, a library and a very good cook. Only her jeweler knows. Reginald, the pug, has never been wrong about a bet or a person.",
        from: "a drafty house on the Gilt Coast",
        brought: "Reginald",
        plays: "whatever the pug says",
    },
    Avatar {
        key: "tycoon",
        set: Some(1),
        name: "The Tycoon",
        line: "Bought the casino once. Lost it by lunch.",
        story: "He bought Pyr at breakfast. By eleven he'd read the books, and found that the house feeds half of Emberwick every night and writes it down as firewood. At noon he bet the whole place on a pair of threes. He played them face up.",
        from: "the Gilt Coast",
        brought: "his checkbook",
        plays: "too big, laughing",
    },
    Avatar {
        key: "heiress",
        set: Some(1),
        name: "The Heiress",
        line: "Daddy's money. Her own bluff.",
        story: "Everyone asks if the bag is real gold. One boy asked if it was heavy. It is. Now he carries it home for her, right across town, explaining poker the whole way. She hasn't told him that she has a driver. The driver follows with the lights off.",
        from: "the Gilt Coast",
        brought: "a gold bar with a strap",
        plays: "like she's bored. She isn't.",
    },
    Avatar {
        key: "baron",
        set: Some(1),
        name: "The Baron",
        line: "The mustache is insured.",
        story: "Thirty years ago a singer at Pyr told him it was a very fine mustache. He has kept it exactly so ever since, in case she comes back and doesn't know him. It takes an hour every morning. He has never thought of it as a long time.",
        from: "a castle with one warm room",
        brought: "a tin of wax",
        plays: "by the old rules",
    },
    Avatar {
        key: "diva",
        set: Some(1),
        name: "The Diva",
        line: "Goes all in on the high note.",
        story: "She can crack a glass at forty feet, and has paid for every one. Somebody keeps the old piano at Pyr in perfect tune. She's never asked who. On Sundays she leaves a rose on the lid, and sings the last song to the floorboards.",
        from: "the opera house, Gilt Coast",
        brought: "a high C",
        plays: "all in or not at all",
    },
    Avatar {
        key: "admiral",
        set: Some(1),
        name: "The Admiral",
        line: "Has never seen the sea.",
        story: "He commands one rowboat, and takes the children of Emberwick across the lake to school. They made him every medal: bottle caps, poker chips, a chocolate one for bravery at the dentist. He can tell you what each is for, and will.",
        from: "the boathouse",
        brought: "an oar",
        plays: "as if there were a parade",
    },
    Avatar {
        key: "jeweler",
        set: Some(1),
        name: "The Jeweler",
        line: "Sees the flaw in everything.",
        story: "She has told one lie in her life, and it was about a duchess's diamonds. What she's holding is a drop of the old sun, gone hard in the cold. People here call it Lux. She checks each one by hand, and always holds it a little longer than she needs to.",
        from: "the Gilt Coast",
        brought: "a good eye",
        plays: "one mistake a year",
    },
    Avatar {
        key: "couturier",
        set: Some(1),
        name: "The Couturier",
        line: "Would rather lose than match.",
        story: "Every card in the coat is from a hand somebody lost at Pyr and wanted to forget. He asks them for it. \"It looks better on me,\" he says, and they go home lighter. He has offered to make one of the dealers a new jacket a dozen times.",
        from: "the Gilt Coast",
        brought: "scissors",
        plays: "for the look of it",
    },
    // (Blue, Dec 24, with a picture of a big lad in a striped shirt: "Make this a character in Pyr Poker, but make him gold plated, name him
    // Golden Fatso".)
    Avatar {
        key: "fatso",
        set: Some(1),
        name: "Golden Fatso",
        line: "Fell in the gold. Saved the donut.",
        story: "He only leaned over the blacksmith's pot to get his donut back. She offered to scrape the gold off. But gold keeps the heat, he'd noticed: an hour by the fire, and he's warm till morning. So at closing time he walks the small ones home through the snow, and they argue about who gets to hold his hand.",
        from: "Tallow Lane, then a Gilt Coast plinth",
        brought: "most of a donut",
        plays: "big, with crumbs",
    },
    Avatar {
        key: "gunslinger",
        set: Some(2),
        name: "The Gunslinger",
        line: "Fastest fold in the West.",
        story: "She rode west for a year to see where the sun went. There was only a beach, and a smooth stone that was still warm. She carried it home inside her coat, took it for a coal, and put it on the fire. It hatched. She visits on birthdays.",
        from: "the end of the Dust Road",
        brought: "a warm stone",
        plays: "fast, then gone",
    },
    Avatar {
        key: "don",
        set: Some(2),
        name: "The Don",
        line: "Made you an offer. It was a small one.",
        story: "He runs the docks, and frightens people because it saves time. The kitten was handed down to him off a roof by a very large machine, and nobody came for her. He told his men that she's a guard cat. She has her own chair at meetings. She has a vote.",
        from: "the docks",
        brought: "an offer",
        plays: "slowly, looking at you",
    },
    Avatar {
        key: "pirate",
        set: Some(2),
        name: "The Pirate Queen",
        line: "X marks your chips.",
        story: "There's nothing wrong with her eye. The parrot lost his in a storm, and wouldn't come out of the cabin for a month. So she put on a patch and said it was the fashion. By spring the whole crew was wearing one. He's very proud of them.",
        from: "wherever the ship is",
        brought: "a map",
        plays: "loud, and for keeps",
    },
    Avatar {
        key: "bandit",
        set: Some(2),
        name: "The Bandit",
        line: "That raccoon is with him.",
        story: "He came to rob Pyr on the worst night of the winter, and an old lady handed him soup before he got to the part about the robbery. He's been meaning to bring it up for six years. Every chip in that sack, he won. It's very embarrassing.",
        from: "the Dust Road",
        brought: "an empty sack",
        plays: "with one eye on the door",
    },
    Avatar {
        key: "cardsharp",
        set: Some(2),
        name: "The Cardsharp",
        line: "Pick a card. It was his anyway.",
        story: "The best cheat on the river was caught only once, by the dealer in the green visor. He's played straight ever since. The cards you can see are for show. The one you can't is the queen of hearts, and he's been working up to giving it to her for nine years.",
        from: "the river",
        brought: "his own deck (declined)",
        plays: "straight, these days",
    },
    Avatar {
        key: "safecracker",
        set: Some(2),
        name: "The Safecracker",
        line: "Listens to your chips breathing.",
        story: "She's never stolen a thing. She opens what other people can't: grandfathers' strongboxes, a jammed music box, once a wedding cake. A lock only wants someone to listen to it, she says. She has promised never to tell what the Don keeps in his. It's tuna.",
        from: "the Candle Quarter",
        brought: "a stethoscope",
        plays: "by ear",
    },
    Avatar {
        key: "bounty",
        set: Some(2),
        name: "The Bounty Hunter",
        line: "You're on the list.",
        story: "He's been after the bandit for six years, and has had him cornered twice. Both times the duckling spoiled it. She followed him out of a marsh, she can't be left alone, and she's best friends with the raccoon. His report says that inquiries continue.",
        from: "the islands, by way of the Dust Road",
        brought: "a list",
        plays: "patiently",
    },
    Avatar {
        key: "smuggler",
        set: Some(2),
        name: "The Smuggler",
        line: "Nothing to declare. Clinks when he walks.",
        story: "He flies with his lights off, and finds his way home by the lamps along the road. Once he was paid to bring a lobster to a birthday dinner. Somewhere over the mountains he gave her a name. Officially, he is still looking for the address.",
        from: "over the mountains",
        brought: "oranges. Don't ask.",
        plays: "with something up his jacket",
    },
    Avatar {
        key: "shark",
        set: Some(3),
        name: "Gary the Shark",
        line: "Smelled your bluff from three tables away.",
        story: "Down Under, everybody gets out of the water when Gary gets in. He only ever wanted to say g'day. His first night at Pyr the whole table left, except for a man in waders, who gave him half a sandwich. He's had the same seat ever since, and he has never taken that man's last chip.",
        from: "the land Down Under",
        brought: "a good suit",
        plays: "beautifully. Sorry, mate.",
    },
    Avatar {
        key: "fox",
        set: Some(3),
        name: "The Fox",
        line: "Sold you that story himself.",
        story: "He once told a family who were lost in the snow that there was a house over the next hill, with a fire that never went out. He made it up, to keep them walking. It was over the next hill. He's been a little afraid of his own stories ever since.",
        from: "the Tallwood",
        brought: "a story",
        plays: "as if he's got it",
    },
    Avatar {
        key: "owl",
        set: Some(3),
        name: "The Owl",
        line: "Never sleeps. Judges constantly.",
        story: "He stays up until everyone's home. He has a list, and he ticks them off: the last lamp, the rowboat, the boy with the gold bag. He tells people that he doesn't care for sleep. If you're late he won't say a word, but he'll look at his watch.",
        from: "the Tallwood",
        brought: "a pocket watch",
        plays: "tight, and tuts",
    },
    Avatar {
        key: "bulldog",
        set: Some(3),
        name: "The Bulldog",
        line: "All bark. Also all bite.",
        story: "The suit's too small because it was his father's. His father was a little, polite dog whom everybody liked. The bulldog keeps the book at Pyr and shouts a good deal, and every winter he lets the seams out one more inch instead of buying another.",
        from: "the yard behind the docks",
        brought: "a pencil",
        plays: "loudly",
    },
    Avatar {
        key: "panther",
        set: Some(3),
        name: "The Panther",
        line: "You'll see her bet. You won't see her.",
        story: "She's so quiet that people used to sit on her. She bought the diamonds so that somebody might look up. The first person who ever said good evening to her was wearing a blindfold. They've had dinner together every Thursday since.",
        from: "the Tallwood",
        brought: "hardly a sound",
        plays: "when you've forgotten she's there",
    },
    Avatar {
        key: "raven",
        set: Some(3),
        name: "The Raven",
        line: "Collects shiny things. Yours, mostly.",
        story: "He doesn't steal. He finds. Everything around his neck was lost by somebody, and he keeps it polished until they come and ask. Hardly anyone does. He's had one small brass key for ninety years, and he's sure that somebody must be missing it.",
        from: "the tallest tree in the Tallwood",
        brought: "your other cufflink",
        plays: "whatever glitters",
    },
    Avatar {
        key: "toad",
        set: Some(3),
        name: "The Toad King",
        line: "Kiss the ring. Nothing else.",
        story: "A princess kissed him once, to find out if he was a prince. He was a toad. They laughed until they had to sit down, and they've been best friends ever since. She had the crown made for his birthday. It's much too small. He will never, ever say so.",
        from: "a very nice pond",
        brought: "a cushion",
        plays: "with ceremony",
    },
    Avatar {
        key: "whale",
        set: Some(3),
        name: "The Whale",
        line: "Tips in thousands.",
        story: "He heard a woman singing, all the way down in the deep, and came up to find out how the song ended. He's broken seven chairs at Pyr, and cried about each one. The blacksmith built him the eighth. He tips as though he's still apologizing.",
        from: "the deep water",
        brought: "himself, carefully",
        plays: "generously",
    },
    Avatar {
        key: "count",
        set: Some(4),
        name: "The Count",
        line: "Drinks tomato juice. Watches your neck.",
        story: "He hadn't seen his own face in four hundred years. Mirrors won't, and a photograph came out blank. Then a sunburned man in sandals sat down and drew him. It isn't a good drawing. It hangs over his mantel in a gold frame, with a candle of its own.",
        from: "the castle over the Candle Quarter",
        brought: "an invitation, to be safe",
        plays: "all night. Only all night.",
    },
    Avatar {
        key: "werewolf",
        set: Some(4),
        name: "The Werewolf",
        line: "Fine until the lights go down.",
        story: "The tuxedo was rented for a first date. The moon came up during the soup. He finished it very carefully, with claws, while she told him about her day as if nothing had happened. On Friday he's meeting her mother. He's much more worried about Friday.",
        from: "the Candle Quarter",
        brought: "a deposit he won't get back",
        plays: "on edge",
    },
    Avatar {
        key: "widow",
        set: Some(4),
        name: "The Widow",
        line: "Seven husbands. All poor losers.",
        story: "People count the rings and lower their voices. All seven were old soldiers who had nobody, and she married them so that somebody would be there. The only other one who always came was a tall man in slippers. He holds the door for her now.",
        from: "the Candle Quarter",
        brought: "seven rings",
        plays: "patiently, to the end",
    },
    Avatar {
        key: "bones",
        set: Some(4),
        name: "Bones",
        line: "Nothing up his sleeve. Nothing in it, either.",
        story: "He was the best dancer in Emberwick, and they buried him in his favorite suit. He'd been dead about a week when the band upstairs played something good, and he just couldn't lie there. That was sixty years ago. His knees have never felt better.",
        from: "the nice end of the cemetery",
        brought: "dancing shoes",
        plays: "loose",
    },
    Avatar {
        key: "witch",
        set: Some(4),
        name: "The Witch",
        line: "Read your cards. And your cards' cards.",
        story: "She tells people the good half of their fortune. The bad half she writes on a slip of paper, and drops in the fire at Pyr on her way home. It seems to work. She's never looked into why, in case it stops.",
        from: "a crooked house in the Candle Quarter",
        brought: "mushrooms",
        plays: "with a wink",
    },
    Avatar {
        key: "gargoyle",
        set: Some(4),
        name: "The Gargoyle",
        line: "Best poker face in the building. Part of the building.",
        story: "He's held up the north corner of Pyr for six hundred years. Every morning a woman takes off her dark glasses, looks him straight in the eye and says hello. He'd wave, but there's a pigeon asleep. He thinks she knows.",
        from: "the roof",
        brought: "a pigeon",
        plays: "on his day off",
    },
    Avatar {
        key: "phantom",
        set: Some(4),
        name: "The Phantom",
        line: "Heard every table from under the floor.",
        story: "For seven years he tuned the piano at night, for a singer who never asked who did it. When he finally came up the stairs he had a speech ready. He sat down at the wrong table, and was too shy to get up again. So now he plays cards. He still has the speech.",
        from: "under the floor",
        brought: "a tuning fork",
        plays: "quietly, in the wrong seat",
    },
    Avatar {
        key: "puppeteer",
        set: Some(4),
        name: "The Puppeteer",
        line: "Which one of them is playing?",
        story: "He carved the little sailor when his son was too ill to go out, so that it could go and see things, and come home and tell him. The boy got well, and he's a ship's doctor now. The sailor still likes to go out in the evening and have a look.",
        from: "the Candle Quarter",
        brought: "a small wooden sailor",
        plays: "ask the sailor",
    },
    Avatar {
        key: "phoenix",
        set: Some(5),
        name: "The Phoenix",
        line: "Busted out last night. Back this morning.",
        story: "She's lost everything four thousand times, and she's always back by breakfast. Beginners ask to sit next to her. On a bad night there's no better company than somebody who's had so many, and who orders pancakes for two.",
        from: "the fire",
        brought: "nothing, again",
        plays: "everything, every time",
    },
    Avatar {
        key: "dragon",
        set: Some(5),
        name: "The Young Dragon",
        line: "Sits on his chips. Literally.",
        story: "He hatched in the fireplace at Pyr, and decided that the first face he saw was his mother. It was the accountant. He's learning to count with poker chips. He can get to nine. Then he sits on them, so that they'll all be there tomorrow.",
        from: "the fireplace",
        brought: "his eggshell",
        plays: "one chip at a time",
    },
    Avatar {
        key: "smith",
        set: Some(5),
        name: "The Blacksmith",
        line: "Shuffles with tongs.",
        story: "She strikes every chip at Pyr by hand, so no two ring quite the same. People bring her things to mend: kettles, skates, a chair for a very large gentleman, once a face. She did the face in gold, so that nobody could ever call it a crack.",
        from: "the forge behind Pyr",
        brought: "a hammer",
        plays: "heavy",
    },
    Avatar {
        key: "ashqueen",
        set: Some(5),
        name: "The Ash Queen",
        line: "Burned her own castle for the insurance.",
        story: "The winter the wells froze, she burned the tables to keep her people warm. Then the doors. Then the throne. By spring the castle was gone, and every one of them was alive. She says it was for the insurance. There was no insurance.",
        from: "a hill with a nice view",
        brought: "a chair leg",
        plays: "with nothing to lose",
    },
    Avatar {
        key: "dancer",
        set: Some(5),
        name: "The Fire Dancer",
        line: "Never touches the floor. Rarely folds.",
        story: "He grew up in the coldest house in Emberwick, and danced every evening so that his little sisters would laugh instead of shiver. One night his ribbons caught fire. They didn't burn him. He took it as encouragement.",
        from: "the cold end of Emberwick",
        brought: "ribbons",
        plays: "on his toes",
    },
    Avatar {
        key: "golem",
        set: Some(5),
        name: "The Cinder Golem",
        line: "Slow to act. Impossible to move.",
        story: "He used to be part of a wall. When they took the wall down, the piece beside the daisy wouldn't budge. It was the first flower since the sun went. There are hundreds now, all from that one. One small girl is allowed to pick them. She asks first.",
        from: "a wall",
        brought: "a daisy",
        plays: "in his own time",
    },
    Avatar {
        key: "salamander",
        set: Some(5),
        name: "The Salamander",
        line: "Lives in the fireplace. Pays rent.",
        story: "He does the books at Pyr, and writes down every free supper as firewood. He never wanted children. Then something hatched in his grate and called him Mama. He's corrected it several times. He has also bought a very small chair.",
        from: "the grate, second log on the left",
        brought: "the ledger",
        plays: "to the penny",
    },
    Avatar {
        key: "lamplighter",
        set: Some(5),
        name: "The Lamplighter",
        line: "Carries the last light in.",
        story: "Each evening they walk the whole road to Pyr and light the lamps, so that anyone who's still out there knows which way to come. Nobody has seen under the hood. When the last lamp is lit they sit down, and the little flame is allowed one hand.",
        from: "the road",
        brought: "a light",
        plays: "one hand, for the flame",
    },
    Avatar {
        key: "android",
        set: Some(6),
        name: "The Android",
        line: "Feels something. It's tilt.",
        story: "Somebody threw her out with a crack across her face. She woke up beside a fire, under a big brown coat, and the crack was full of gold. She has studied feelings ever since. So far she's sure of two: gratitude, and whatever that is when you hit your card on the river.",
        from: "Tomorrow Street, by the trash cans",
        brought: "herself, in one piece",
        plays: "perfectly, until she doesn't",
    },
    Avatar {
        key: "astronaut",
        set: Some(6),
        name: "The Astronaut",
        line: "In space, no one can hear you fold.",
        story: "She went up to see if the sun was still out there. What she saw was the whole world, dark from edge to edge, with one small warm light in the middle. So she came back. The goldfish was a present from a man in waders. Nobody should go that far alone, he said.",
        from: "Tomorrow Street, and briefly the sky",
        brought: "a goldfish",
        plays: "the long view",
    },
    Avatar {
        key: "hacker",
        set: Some(6),
        name: "The Hacker",
        line: "Password is 'password'. Don't tell anyone.",
        story: "She broke into Pyr's books to find out how the house cheats. It took three weeks. It doesn't. She checked twice more. It was the first thing she'd ever found that was exactly what it said it was, so she walked down the hill to have a look at it.",
        from: "a basement on Tomorrow Street",
        brought: "seven cans of something green",
        plays: "fast, and checks everything",
    },
    Avatar {
        key: "envoy",
        set: Some(6),
        name: "The Envoy",
        line: "Came in peace. Stayed for the buffet.",
        story: "Sent across the stars to find out if anybody lived here. The first report said: \"Yes. They have shrimp.\" The second said: \"They keep one fire going for whoever is cold. Recommend we do not interfere. Recommend I stay.\" There hasn't been a third.",
        from: "a long way up",
        brought: "greetings",
        plays: "all four hands",
    },
    Avatar {
        key: "ronin",
        set: Some(6),
        name: "The Cyber Ronin",
        line: "One cut. The deck, usually.",
        story: "He carried a sword for forty years, and was sorry for thirty of them. He gave the steel to the blacksmith, and she made a kettle. It's the one on the hearth. His blade is a row of cards now. He draws it once a night, to cut the deck, and everyone goes quiet.",
        from: "a war, before Tomorrow Street",
        brought: "a kettle",
        plays: "one move",
    },
    Avatar {
        key: "hologram",
        set: Some(6),
        name: "The Hologram",
        line: "Technically isn't here. Still up two hundred.",
        story: "The real one sang at Pyr for a season, thirty years ago, and left a single recording. Somebody loved it so much that they built her out of it. There's a thin man with a splendid mustache who stands up whenever she comes in. She wasn't made to look for him. She looks for him.",
        from: "one recording",
        brought: "a new song",
        plays: "flickers when she bluffs",
    },
    Avatar {
        key: "pilot",
        set: Some(6),
        name: "The Mech Pilot",
        line: "Left it double-parked.",
        story: "She trained five years for a war that was called off on the morning she passed. She was so happy that she hugged the examiner. Now the machine is parked outside Pyr. It clears the snow, holds the bridge up when it's windy, and gets kittens down off roofs.",
        from: "Tomorrow Street",
        brought: "very large keys",
        plays: "big",
    },
    Avatar {
        key: "b1uff",
        set: Some(6),
        name: "B1-UFF",
        line: "BLUFF DETECTED. BLUFF DETECTED.",
        story: "He was built to catch people bluffing, and he's so honest that he catches himself. He had never won a hand. So on his birthday the whole table folded to him, one by one, with straight faces, and he announced every single bluff. He's kept the hat on.",
        from: "the old end of Tomorrow Street",
        brought: "a siren",
        plays: "out loud",
    },
    Avatar {
        key: "pharaoh",
        set: Some(7),
        name: "The Pharaoh",
        line: "Built bigger stacks than yours.",
        story: "History has it backward. The pyramid was for the cat. He only asked if he could be buried in the hall. He came to Pyr because her uncle had taken a job here, and she wanted to see it for herself. They don't speak while he's dealing.",
        from: "the desert, a while ago",
        brought: "her",
        plays: "in stacks",
    },
    Avatar {
        key: "viking",
        set: Some(7),
        name: "The Viking",
        line: "His daughter did the braids.",
        story: "Six cities have surrendered to him, and he's cried at one school play. His daughter does the beard on Saturdays, with ribbons and daisies she's picked herself. He never takes them out. Nobody at the table has mentioned it twice.",
        from: "the far north",
        brought: "an axe (checked at the door)",
        plays: "in a straight line",
    },
    Avatar {
        key: "oracle",
        set: Some(7),
        name: "The Oracle",
        line: "Knew you'd click on her.",
        story: "She knows how every hand will end, so she wears a blindfold to the table, and loses, and loves it. It's the only place where anything surprises her. She knows what became of the sun, too, and who was to blame. She always saves him a seat.",
        from: "a hill in an old story",
        brought: "a blindfold",
        plays: "blind, on purpose",
    },
    Avatar {
        key: "gorgon",
        set: Some(7),
        name: "The Gorgon",
        line: "Keep your eyes on the cards.",
        story: "The dark glasses are for your sake. The sparrow was an accident. She's carried it ever since, and tells it the news. There's one person in town that she can look at properly. He works on the roof. Every morning she takes up two coffees.",
        from: "an island nobody visits",
        brought: "a stone sparrow",
        plays: "behind the glasses",
    },
    Avatar {
        key: "trickster",
        set: Some(7),
        name: "The Trickster",
        line: "The joker isn't in the deck.",
        story: "A long time ago, for a joke, he took the sun. It was only meant to be for an evening. It was hotter than he'd thought, and he dropped it. He's the last to leave Pyr every night. When everyone's gone he puts another log on, and tells it he's sorry.",
        from: "the oldest story there is",
        brought: "firewood",
        plays: "for laughs, mostly",
    },
    Avatar {
        key: "valkyrie",
        set: Some(7),
        name: "The Valkyrie",
        line: "Chooses who's all in.",
        story: "She used to carry heroes home from the battlefield. These days she walks people home from Pyr when they've stayed too late, and says it's the same job with better conversation. The cup says Brenda. It isn't Brenda. She's stopped correcting them.",
        from: "the old stories",
        brought: "a spare coat",
        plays: "when she chooses",
    },
    Avatar {
        key: "genie",
        set: Some(7),
        name: "The Genie",
        line: "Three wishes. You used two on the river.",
        story: "Nine hundred years in a teapot, giving people what they asked for. The last man wished for two goldfish, and then asked him what he would like. Nobody ever had. He wanted to see what people do when they aren't wishing for things. He's had a wonderful time.",
        from: "a teapot",
        brought: "the teapot",
        plays: "delighted, win or lose",
    },
    Avatar {
        key: "reaper",
        set: Some(7),
        name: "The Reaper",
        line: "Has time. Has all the time.",
        story: "Eleven years ago he called on an old lady, and she told him to sit down, he was letting the cold in. They play every Tuesday, for the usual stakes. He's very good at cards. She doesn't know how good, and he isn't going to tell her.",
        from: "everywhere, sooner or later",
        brought: "an hourglass, on its side",
        plays: "to lose, on Tuesdays",
    },
];

/// Those who deal. (They play for nobody, and bring the cards.)
pub static DEALERS: [Avatar; 5] = [
    Avatar {
        key: "jade",
        set: None,
        name: "Jade",
        line: "Eleven years. Not one flicker.",
        story: "Nobody has ever read her face. She caught the best cheat on the river with a single look, and he's played straight ever since. She knows which card he still keeps up his sleeve. She's been waiting nine years for him to play it.",
        from: "",
        brought: "",
        plays: "",
    },
    Avatar {
        key: "mrash",
        set: None,
        name: "Mr. Ash",
        line: "The cards are always warm.",
        story: "On the first night, before anyone knew that the fire liked company, it burned right down. In the morning the ash in the grate stood up, straightened its tie, and asked whose deal it was. He remembers everyone who has ever sat down. He'll ask after your mother.",
        from: "",
        brought: "",
        plays: "",
    },
    Avatar {
        key: "shuffles",
        set: None,
        name: "Shuffles",
        line: "Riffles nine hundred cards a minute.",
        story: "He needs winding every evening, and can't reach the key. In ninety years nobody has ever forgotten. There's also a little locked door over his heart, and the key to that was lost the week he was made. He says he never thinks about it. He brings it up a lot.",
        from: "",
        brought: "",
        plays: "",
    },
    Avatar {
        key: "wrinkles",
        set: None,
        name: "Mr. Wrinkles",
        line: "Knocks one chip off the table per shift.",
        story: "They worshipped him for three thousand years, and he was bored for most of it. Then he saw a card in a window: DEALER WANTED, NIGHTS. He's never been late. The chip he knocks off the table each shift is a religious matter. Please don't pick it up.",
        from: "",
        brought: "",
        plays: "",
    },
    Avatar {
        key: "lou",
        set: None,
        name: "Lucky Lou",
        line: "Loudest jacket in Emberwick.",
        story: "He's color-blind. The shop swore that the jacket was a quiet gray, and he bought it because he doesn't like to stand out. Everybody at Pyr knows, and nobody has the heart. A famous designer keeps offering him a new one. Lou says this one goes with everything.",
        from: "",
        brought: "",
        plays: "",
    },
];

/// Who each of the bots is ([`crate::bots::persona`]): somebody who plays the way it does.
const BOTS: [(&str, &str); 21] = [
    ("Ace", "cardsharp"),
    ("Blaze", "phoenix"),
    ("Cinder", "golem"),
    ("Dusk", "count"),
    ("Ember", "dancer"),
    ("Flint", "granite"),
    ("Gale", "pirate"),
    ("Hex", "witch"),
    ("Ivy", "android"),
    ("Jinx", "fish"),
    ("Koda", "bulldog"),
    ("Lux", "jeweler"),
    ("Moss", "toad"),
    ("Nova", "hologram"),
    ("Onyx", "panther"),
    ("Pike", "bounty"),
    ("Quill", "professor"),
    ("Rook", "safecracker"),
    ("Sage", "oracle"),
    ("Tarn", "whale"),
    ("Wren", "luck"),
];

/// Everybody there is to be played as, for the roster (who's here of them is its to say).
pub(crate) fn all() -> &'static [Avatar] {
    &ALL
}

/// Who's dealing at a table as it's sent: whoever its server picked, or by its number, from a server that hasn't.
pub fn dealing(key: &str, table: TableId) -> &'static Avatar {
    DEALERS.iter().find(|a| a.key == key).unwrap_or_else(|| dealer(table))
}

/// Somebody or other, the same for the same `n`.
pub(crate) fn mixed(n: u64) -> u64 {
    let mut x = n ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Who deals at a table: any of the five, by its number (and chance, as the server makes it: `Room::made_beside`).
pub fn dealer(table: TableId) -> &'static Avatar {
    &DEALERS[(mixed(table) % DEALERS.len() as u64) as usize]
}

/// The same, among those who are dealing at the fewest tables already (`at`: how many each of the five is).
pub fn dealer_among(chance: u64, at: &[usize]) -> &'static Avatar {
    let least = at.iter().min().copied().unwrap_or(0);
    let free: Vec<&'static Avatar> = DEALERS.iter().zip(at).filter(|(_, n)| **n == least).map(|(d, _)| d).collect();
    free[(mixed(chance) % free.len() as u64) as usize]
}

/// Whether it's the name of one of the bots ("Ace"; a second of them's "Ace 2").
pub fn is_bot(name: &str) -> bool {
    let first = name.split_whitespace().next().unwrap_or(name);
    BOTS.iter().any(|(n, _)| n.eq_ignore_ascii_case(first))
}

/// A number that's a name's own.
pub(crate) fn by_letters(name: &str) -> u64 {
    name.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64))
}

/// Who each of the bots is among those who are here: whoever they always were; and for one who's been taken out, somebody who's nobody's face (the same for everybody,
/// and nobody twice while there's anybody free).
pub(crate) fn bots_among(here: &[&'static Avatar]) -> Vec<(&'static str, &'static Avatar)> {
    let mut free: Vec<&'static Avatar> = here.iter().copied().filter(|a| !BOTS.iter().any(|(_, k)| *k == a.key)).collect();
    BOTS.iter()
        .map(|(name, key)| {
            let n = mixed(by_letters(name));
            let who = here.iter().copied().find(|a| a.key == *key).unwrap_or_else(|| if free.is_empty() { here[(n % here.len() as u64) as usize] } else { free.remove((n % free.len() as u64) as usize) });
            (*name, who)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everyone_is_there_and_has_their_say() {
        let keys: HashSet<&str> = ALL.iter().chain(&DEALERS).map(|a| a.key).collect();
        let names: HashSet<&str> = ALL.iter().chain(&DEALERS).map(|a| a.name).collect();
        assert_eq!((keys.len(), names.len()), (70, 70), "two are called the same");
        for (i, _) in SETS.iter().enumerate() {
            assert_eq!(ALL.iter().filter(|a| a.set == Some(i as u8)).count(), if SETS[i].key == "rollers" { 9 } else { 8 }, "{} isn't all there", SETS[i].name);
        }
        for a in ALL.iter().chain(&DEALERS) {
            assert!(a.key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()), "{}", a.key);
            let words = a.story.split_whitespace().count();
            assert!((25..=60).contains(&words), "{}'s story is {words} words", a.name);
            assert!(!a.line.is_empty() && a.line.len() <= 60, "{}", a.name);
            // (Blue: "keep each story nice and short, but give key details")
            if a.set.is_some() {
                assert!([a.from, a.brought, a.plays].iter().all(|x| !x.is_empty() && x.len() <= 40), "{}", a.name);
            }
        }
    }

    /// Any of the five can turn up, about as often as each other, and at one table it's always the same one.
    #[test]
    fn anyone_might_be_dealing() {
        let mut seen = std::collections::BTreeMap::new();
        for id in 1..=5_000u64 {
            assert_eq!(dealer(id).key, dealer(id).key);
            *seen.entry(dealer(id).key).or_insert(0) += 1;
        }
        assert!(seen.len() == 5 && seen.values().all(|n| (850..1_150).contains(n)), "{seen:?}");
        assert_eq!((dealing("lou", 7).key, dealing("", 7).key, dealing("grandma", 7).key), ("lou", dealer(7).key, dealer(7).key));
        // One table after another isn't one dealer after another in turn.
        let run: Vec<&str> = (1..=40u64).map(|i| dealer(i).key).collect();
        assert!((0..35).any(|i| run[i] != run[i + 5]), "they go round in order");
    }

    #[test]
    fn every_bot_is_somebody_and_nobody_twice() {
        let names: Vec<&str> = crate::bots::persona::ALL.iter().map(|p| p.name).collect();
        assert_eq!(names, BOTS.iter().map(|b| b.0).collect::<Vec<_>>(), "a bot isn't anybody");
        let here = crate::roster::Roster::default();
        let of_bot = |name: &str| here.of_bot(name);
        assert_eq!(names.iter().map(|n| of_bot(n).key).collect::<HashSet<_>>().len(), names.len(), "two bots are the same person");
        assert!(BOTS.iter().all(|(n, k)| of_bot(n).key == *k));
        assert_eq!((of_bot("Flint").key, of_bot("flint").key), ("granite", "granite"));
        assert!(is_bot("Flint") && is_bot("Ace 2") && !is_bot("?") && !is_bot("Papito") && !is_bot(""));
        // A second Ace isn't the first's double, and is always who they were.
        assert_ne!(of_bot("Ace 2").key, of_bot("Ace").key);
        assert_eq!(of_bot("Ace 2").key, of_bot("Ace 2").key);
        assert!(!BOTS.iter().any(|b| b.1 == of_bot("Rook 3").key));
        // (As 0.18.0's Pyrs have them, who can't be told otherwise.)
        assert_eq!(["Ace 2", "Rook 3", "Hex 2", "Wren 4"].map(|n| of_bot(n).key), ["grandma", "bones", "grinder", "ashqueen"]);
    }
}
